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
use parking_lot::{Mutex, RwLock};
use ss_core::{Id, VoiceProfile};
use ss_net::media::{self, DatagramHeader};

use crate::{media::Stats, voice::rooms::Rooms};

/// Forwards datagrams for [`crate::voice::Voice`].
pub struct Forwarder {
    rooms: Arc<RwLock<Rooms>>,
    received: AtomicU64,
    forwarded: AtomicU64,
    rejected: AtomicU64,
    dropped: AtomicU64,
    rate_limited: AtomicU64,
    budgets: Mutex<HashMap<(Id, u8), Budget>>,
}

const WINDOW: Duration = Duration::from_secs(1);
const DISCONNECT_AFTER: u8 = 3;
/// Budgets kept before a new sender triggers a prune of quiet ones.
const PRUNE_ABOVE: usize = 256;

struct Budget {
    started: Instant,
    bytes: usize,
    violations: u8,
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
    /// Repeated excess datagrams require a control notice and disconnect.
    Disconnect(Duration),
}

impl Forwarder {
    pub(crate) fn new(rooms: Arc<RwLock<Rooms>>) -> Self {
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
        match self.limit((sender, header.kind), bytes.len(), bitrate) {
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

    fn limit(&self, sender: (Id, u8), bytes: usize, max_bitrate_bps: u32) -> LimitOutcome {
        let now = Instant::now();
        let mut budgets = self.budgets.lock();
        // A budget older than WINDOW is reset on its next use, so dropping it
        // changes nothing. Pruning only when a new sender arrives keeps the map
        // to recent senders without a scan per datagram.
        if budgets.len() >= PRUNE_ABOVE && !budgets.contains_key(&sender) {
            budgets.retain(|_, budget| now.duration_since(budget.started) < WINDOW);
        }
        let budget = budgets.entry(sender).or_insert(Budget {
            started: now,
            bytes: 0,
            violations: 0,
        });
        if now.duration_since(budget.started) >= WINDOW {
            budget.started = now;
            budget.bytes = 0;
            budget.violations = 0;
        }
        let max_bytes = usize::try_from(max_bitrate_bps).unwrap_or(usize::MAX) * 3 / 2 / 8;
        if budget.bytes.saturating_add(bytes) <= max_bytes {
            budget.bytes += bytes;
            return LimitOutcome::Allowed;
        }
        budget.violations = budget.violations.saturating_add(1);
        if budget.violations >= DISCONNECT_AFTER {
            LimitOutcome::Disconnect(WINDOW.saturating_sub(now.duration_since(budget.started)))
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

#[cfg(test)]
mod tests {
    use std::{sync::Arc, time::Duration};

    use parking_lot::RwLock;
    use ss_core::Id;

    use super::{Forwarder, LimitOutcome, PRUNE_ABOVE, WINDOW};
    use crate::{registry::ConnectionRegistry, voice::rooms::Rooms};

    #[test]
    fn exhausting_the_app_audio_budget_leaves_the_microphone_budget_intact() {
        let registry = Arc::new(ConnectionRegistry::new(Duration::from_secs(1)));
        let forwarder = Forwarder::new(Arc::new(RwLock::new(Rooms::new(registry))));
        let id = Id::generate();
        let app = (id, ss_net::media::APP_AUDIO);
        assert!(matches!(
            forwarder.limit(app, 36_000, 192_000),
            LimitOutcome::Allowed
        ));
        assert!(matches!(
            forwarder.limit(app, 1, 192_000),
            LimitOutcome::Dropped
        ));
        assert!(matches!(
            forwarder.limit((id, 0), 300, 80_000),
            LimitOutcome::Allowed
        ));
    }

    #[test]
    fn budgets_of_quiet_senders_are_dropped() {
        let registry = Arc::new(ConnectionRegistry::new(Duration::from_secs(1)));
        let forwarder = Forwarder::new(Arc::new(RwLock::new(Rooms::new(registry))));
        for _ in 0..PRUNE_ABOVE {
            forwarder.limit((Id::generate(), 0), 100, 64_000);
        }
        std::thread::sleep(WINDOW + Duration::from_millis(20));
        forwarder.limit((Id::generate(), 0), 100, 64_000);
        assert_eq!(forwarder.budgets.lock().len(), 1);
    }
}
