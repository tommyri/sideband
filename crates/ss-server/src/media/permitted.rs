//! Permission-aware datagram fan-out. The hot path never copies payloads or awaits.
//!
//! Forwarding takes the rooms lock for reading only, so datagrams from
//! different senders fan out in parallel on a multi-threaded runtime, and a
//! membership change waits only for the fan-outs already running.

use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use bytes::Bytes;
use parking_lot::Mutex;
use ss_core::{Id, VoiceProfile};
use ss_net::media::{self, DatagramHeader};

use crate::{media::Stats, voice::rooms::Shared};

/// Forwards datagrams for [`crate::voice::Voice`].
pub struct Forwarder {
    rooms: Arc<Shared>,
    received: AtomicU64,
    forwarded: AtomicU64,
    rejected: AtomicU64,
    dropped: AtomicU64,
    rate_limited: AtomicU64,
    budgets: Mutex<HashMap<(Id, u8), Budget>>,
}

/// Budget rate as a multiple (3/2) of the profile's maximum bitrate. With the
/// 10-byte header on every frame, the largest profile streams are 100 kb/s for
/// `voice`, 196 kb/s for `music` and 72 kb/s for `low_latency`, against budgets
/// of 144, 288 and 96 kb/s. The rest is headroom for variable bitrate.
const RATE_NUMERATOR: u64 = 3;
const RATE_DENOMINATOR: u64 = 2;
/// Traffic a sender may deliver at once, as time at the budget rate. A stream
/// that stays under the rate and is held up for no longer than this never
/// loses a packet, however the held packets arrive. It is also all that a
/// flood can have forwarded on top of the budget rate.
const BURST: Duration = Duration::from_secs(2);
/// A sender whose packets keep being dropped for this long is disconnected.
const OVER_BUDGET_LIMIT: Duration = Duration::from_secs(5);
/// Time without a drop that ends an over-budget period. A flood loses packets
/// far more often; a sender recovering from a long stall does not.
const OVER_BUDGET_GAP: Duration = Duration::from_secs(1);
/// Budgets kept before a new sender triggers a prune of quiet ones.
const PRUNE_ABOVE: usize = 256;

// Pruning removes full buckets. After a drop a bucket needs nearly BURST to
// fill, so this keeps every over-budget period that has not ended.
const _: () = assert!(BURST.as_millis() > OVER_BUDGET_GAP.as_millis() + 500);

/// A token bucket kept as the time it is full again. Counting in time rather
/// than bytes keeps it valid when the sender moves to another profile.
struct Budget {
    full_at: Instant,
    over: Option<OverBudget>,
}

struct OverBudget {
    since: Instant,
    last_drop: Instant,
}

enum LimitOutcome {
    Allowed,
    Dropped,
    Disconnect(Duration),
}

/// Result that requires action outside the synchronous forwarding path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForwardOutcome {
    /// The datagram was handled without closing the sender.
    Complete,
    /// Lasting excess requires a control notice and disconnect.
    Disconnect(Duration),
}

impl Forwarder {
    pub(crate) fn new(rooms: Arc<Shared>) -> Self {
        Self {
            rooms,
            received: AtomicU64::new(0),
            forwarded: AtomicU64::new(0),
            rejected: AtomicU64::new(0),
            dropped: AtomicU64::new(0),
            rate_limited: AtomicU64::new(0),
            budgets: Mutex::new(HashMap::new()),
        }
    }

    /// Forward one complete wire datagram. The payload stays opaque.
    pub fn forward(&self, sender: Id, bytes: &Bytes) -> ForwardOutcome {
        self.received.fetch_add(1, Ordering::Relaxed);
        let app_audio = media::is_app_audio(bytes);
        let parsed = if app_audio {
            DatagramHeader::parse_app_audio(bytes)
        } else {
            DatagramHeader::parse(bytes)
        };
        let Ok((header, _)) = parsed else {
            return self.reject();
        };
        let rooms = self.rooms.read();
        let Some(seat) = rooms.seat(sender) else {
            return self.reject();
        };
        if seat.flags.server_mute() || !seat.flags.can_speak() {
            return self.reject();
        }
        let (viewers, bitrate) = if app_audio {
            let Some(viewers) =
                rooms
                    .video
                    .app_audio_viewers(header.track_id, sender, seat.channel)
            else {
                return self.reject();
            };
            (
                Some(viewers),
                VoiceProfile::Music.encoder_params().max_bitrate_bps,
            )
        } else {
            if seat.track != header.track_id || seat.flags.self_mute() {
                return self.reject();
            }
            (None, seat.max_bitrate_bps)
        };
        match self.limit((sender, header.kind), bytes.len(), bitrate, Instant::now()) {
            LimitOutcome::Allowed => {}
            LimitOutcome::Dropped => {
                self.rejected.fetch_add(1, Ordering::Relaxed);
                self.rate_limited.fetch_add(1, Ordering::Relaxed);
                return ForwardOutcome::Complete;
            }
            LimitOutcome::Disconnect(wait) => {
                self.rejected.fetch_add(1, Ordering::Relaxed);
                self.rate_limited.fetch_add(1, Ordering::Relaxed);
                return ForwardOutcome::Disconnect(wait);
            }
        }
        let send = |id| {
            let Some((connection, false)) = rooms.send_target(id) else {
                return;
            };
            let delivered = if app_audio {
                media::try_send_app_audio(connection, bytes.clone())
            } else {
                connection.datagram_send_buffer_space() >= bytes.len()
                    && connection.send_datagram(bytes.clone()).is_ok()
            };
            if delivered {
                self.forwarded.fetch_add(1, Ordering::Relaxed);
            } else {
                self.dropped.fetch_add(1, Ordering::Relaxed);
            }
        };
        if let Some(viewers) = viewers {
            viewers.for_each(send);
        } else if let Some(members) = rooms.members(seat.channel) {
            members
                .iter()
                .copied()
                .filter(|id| *id != sender)
                .for_each(send);
        }
        ForwardOutcome::Complete
    }

    fn reject(&self) -> ForwardOutcome {
        self.rejected.fetch_add(1, Ordering::Relaxed);
        ForwardOutcome::Complete
    }

    fn limit(
        &self,
        sender: (Id, u8),
        bytes: usize,
        max_bitrate_bps: u32,
        now: Instant,
    ) -> LimitOutcome {
        let mut budgets = self.budgets.lock();
        // A full bucket equals a new one, so dropping it changes nothing.
        // Pruning only when a new sender arrives keeps the map to recent
        // senders without a scan per datagram.
        if budgets.len() >= PRUNE_ABOVE && !budgets.contains_key(&sender) {
            budgets.retain(|_, budget| budget.full_at > now);
        }
        let budget = budgets.entry(sender).or_insert(Budget {
            full_at: now,
            over: None,
        });
        let full_at = budget.full_at.max(now) + send_time(bytes, max_bitrate_bps);
        if full_at.duration_since(now) <= BURST {
            budget.full_at = full_at;
            return LimitOutcome::Allowed;
        }
        let since = match &budget.over {
            Some(over) if now.duration_since(over.last_drop) < OVER_BUDGET_GAP => over.since,
            _ => now,
        };
        budget.over = Some(OverBudget {
            since,
            last_drop: now,
        });
        if now.duration_since(since) >= OVER_BUDGET_LIMIT {
            LimitOutcome::Disconnect(budget.full_at.duration_since(now))
        } else {
            LimitOutcome::Dropped
        }
    }

    /// Counters since process start. Does not take the membership lock.
    pub fn stats(&self) -> Stats {
        Stats {
            received: self.received.load(Ordering::Relaxed),
            forwarded: self.forwarded.load(Ordering::Relaxed),
            rejected: self.rejected.load(Ordering::Relaxed),
            dropped: self.dropped.load(Ordering::Relaxed),
            rate_limited: self.rate_limited.load(Ordering::Relaxed),
        }
    }
}

/// How long `bytes` take at the budget rate of a profile's maximum bitrate.
fn send_time(bytes: usize, max_bitrate_bps: u32) -> Duration {
    let bits = u64::try_from(bytes).unwrap_or(u64::MAX).saturating_mul(8);
    let budget_bps = u64::from(max_bitrate_bps) * RATE_NUMERATOR / RATE_DENOMINATOR;
    Duration::from_nanos(bits.saturating_mul(1_000_000_000) / budget_bps.max(1))
}

#[cfg(test)]
mod tests {
    use std::{
        sync::Arc,
        time::{Duration, Instant},
    };

    use ss_core::{Id, VoiceProfile};

    use super::{BURST, Forwarder, LimitOutcome, OVER_BUDGET_LIMIT, PRUNE_ABOVE};
    use crate::{events::EventBus, registry::ConnectionRegistry, voice::rooms::Shared};

    const PROFILES: [VoiceProfile; 3] = [
        VoiceProfile::Voice,
        VoiceProfile::Music,
        VoiceProfile::LowLatency,
    ];
    /// Kind and version byte, three-byte track id, sequence, timestamp.
    const MAX_HEADER: usize = 1 + 3 + 2 + 4;

    fn forwarder() -> Forwarder {
        let bus = EventBus::new();
        let registry = Arc::new(ConnectionRegistry::new(Duration::from_secs(1), bus.clone()));
        Forwarder::new(Arc::new(Shared::new(registry, bus)))
    }

    /// One microphone sender on a simulated clock.
    struct Sender {
        forwarder: Forwarder,
        key: (Id, u8),
        bitrate: u32,
        frame: Duration,
        packet: usize,
        now: Instant,
        dropped: usize,
    }

    impl Sender {
        /// Sends the largest packets the profile's encoder settings average.
        fn new(profile: VoiceProfile) -> Self {
            let params = profile.encoder_params();
            let bits = u128::from(params.max_bitrate_bps) * params.frame_size.as_millis() / 1000;
            Self {
                forwarder: forwarder(),
                key: (Id::generate(), 0),
                bitrate: params.max_bitrate_bps,
                frame: params.frame_size,
                packet: usize::try_from(bits.div_ceil(8)).unwrap() + MAX_HEADER,
                now: Instant::now(),
                dropped: 0,
            }
        }

        fn packet(&mut self) {
            match self
                .forwarder
                .limit(self.key, self.packet, self.bitrate, self.now)
            {
                LimitOutcome::Allowed => {}
                LimitOutcome::Dropped => self.dropped += 1,
                LimitOutcome::Disconnect(_) => {
                    panic!(
                        "disconnected at {} b/s, {:?} frames",
                        self.bitrate, self.frame
                    )
                }
            }
        }

        fn speak(&mut self, length: Duration) {
            let end = self.now + length;
            while self.now < end {
                self.now += self.frame;
                self.packet();
            }
        }

        /// Nothing arrives for `length`, then every held packet at once.
        fn stall(&mut self, length: Duration) {
            self.now += length;
            for _ in 0..length.as_nanos() / self.frame.as_nanos() {
                self.packet();
            }
        }
    }

    #[test]
    fn a_two_second_backlog_then_speech_is_forwarded_in_every_profile() {
        for profile in PROFILES {
            let mut sender = Sender::new(profile);
            sender.speak(Duration::from_secs(10));
            sender.stall(Duration::from_secs(2));
            sender.speak(Duration::from_secs(30));
            assert_eq!(sender.dropped, 0, "{profile}");
        }
    }

    #[test]
    fn repeated_stalls_do_not_disconnect_in_any_profile() {
        for profile in PROFILES {
            for gap in [0, 1, 3, 6] {
                let mut sender = Sender::new(profile);
                sender.speak(Duration::from_secs(1));
                for _ in 0..4 {
                    sender.stall(Duration::from_secs(2));
                    sender.speak(Duration::from_secs(gap));
                }
                sender.speak(Duration::from_secs(10));
                assert_eq!(sender.dropped, 0, "{profile}, {gap} s apart");
            }
        }
    }

    #[test]
    fn a_longer_stall_loses_packets_but_not_the_connection() {
        for profile in PROFILES {
            let mut sender = Sender::new(profile);
            for _ in 0..3 {
                sender.stall(Duration::from_secs(8));
                sender.speak(Duration::from_secs(3));
            }
            assert!(sender.dropped > 0, "{profile}");
        }
    }

    /// Floods for a minute at most. Returns when the sender was disconnected
    /// and how many bytes had been forwarded by then.
    fn flood(profile: VoiceProfile, times_budget: u32) -> (Duration, usize) {
        let forwarder = forwarder();
        let key = (Id::generate(), 0);
        let bitrate = profile.encoder_params().max_bitrate_bps;
        let packet = 1_000;
        let budget_bytes = f64::from(bitrate) * 1.5 / 8.0;
        let interval = Duration::from_secs_f64(1_000.0 / (budget_bytes * f64::from(times_budget)));
        let start = Instant::now();
        let mut now = start;
        let mut passed = 0;
        while now - start < Duration::from_secs(60) {
            match forwarder.limit(key, packet, bitrate, now) {
                LimitOutcome::Allowed => passed += packet,
                LimitOutcome::Dropped => {}
                LimitOutcome::Disconnect(_) => return (now - start, passed),
            }
            now += interval;
        }
        panic!("{profile} flood at {times_budget} times the budget was never disconnected");
    }

    #[test]
    fn a_sustained_flood_is_bounded_and_disconnected_in_every_profile() {
        for profile in PROFILES {
            for times_budget in [2, 10, 100] {
                let (elapsed, forwarded) = flood(profile, times_budget);
                assert!(elapsed >= OVER_BUDGET_LIMIT, "{profile}: {elapsed:?}");
                // At twice the budget the burst lasts BURST, then the limit runs.
                let latest = BURST + OVER_BUDGET_LIMIT + Duration::from_millis(200);
                assert!(elapsed <= latest, "{profile}: {elapsed:?}");
                let budget = f64::from(profile.encoder_params().max_bitrate_bps) * 1.5 / 8.0;
                let most = budget * (BURST + elapsed).as_secs_f64();
                let forwarded = f64::from(u32::try_from(forwarded).unwrap());
                assert!(forwarded <= most, "{profile}: {forwarded} of {most} bytes");
            }
        }
    }

    #[test]
    fn flooding_app_audio_leaves_the_microphone_budget_intact() {
        let mut sender = Sender::new(VoiceProfile::Voice);
        let app = (sender.key.0, ss_net::media::APP_AUDIO);
        let music = VoiceProfile::Music.encoder_params().max_bitrate_bps;
        let start = sender.now;
        let mut disconnected = false;
        while !disconnected && sender.now - start < Duration::from_secs(60) {
            sender.speak(sender.frame);
            for _ in 0..10 {
                disconnected |= matches!(
                    sender.forwarder.limit(app, 1_000, music, sender.now),
                    LimitOutcome::Disconnect(_)
                );
            }
        }
        assert!(disconnected);
        sender.stall(Duration::from_secs(2));
        assert_eq!(sender.dropped, 0);
    }

    #[test]
    fn flooding_the_microphone_leaves_the_app_audio_budget_intact() {
        let forwarder = forwarder();
        let id = Id::generate();
        let now = Instant::now();
        for _ in 0..1_000 {
            forwarder.limit((id, 0), 1_000, 96_000, now);
        }
        assert!(matches!(
            forwarder.limit((id, 0), 1_000, 96_000, now),
            LimitOutcome::Dropped
        ));
        assert!(matches!(
            forwarder.limit((id, ss_net::media::APP_AUDIO), 1_000, 192_000, now),
            LimitOutcome::Allowed
        ));
    }

    #[test]
    fn budgets_of_quiet_senders_are_dropped() {
        let forwarder = forwarder();
        let start = Instant::now();
        for _ in 0..PRUNE_ABOVE {
            forwarder.limit((Id::generate(), 0), 100, 64_000, start);
        }
        // Still over budget when the prune runs, so its state must survive.
        let flooder = (Id::generate(), 0);
        for _ in 0..1_000 {
            forwarder.limit(flooder, 1_000, 64_000, start);
        }
        let later = start + Duration::from_secs(1);
        forwarder.limit((Id::generate(), 0), 100, 64_000, later);
        let budgets = forwarder.budgets.lock();
        assert_eq!(budgets.len(), 2);
        assert!(budgets.contains_key(&flooder));
    }
}
