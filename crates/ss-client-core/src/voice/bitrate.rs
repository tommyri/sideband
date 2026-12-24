//! When packet loss lowers the voice bitrate, and when it comes back.
//!
//! The rule only counts. Its caller checks the link every [`CHECK_EVERY`] and
//! passes on what the audio worker accepted, so a test can replay any link.
//! `docs/design/voice.md` explains the numbers.

use std::{collections::VecDeque, time::Duration};

/// How often the caller checks the link.
pub(super) const CHECK_EVERY: Duration = Duration::from_millis(500);

/// Loss is judged over the last 5 seconds.
const WINDOW: usize = 10;
/// Fewer packets than this in a window say nothing about the link. A silent
/// voice channel sends only a few, and losing one of them is not 8% loss.
const MIN_PACKETS: u64 = 100;
/// Loss is sustained when at least this many checks of a window saw some. One
/// outage, a path change, or late news about earlier packets is over sooner.
const SUSTAINED_CHECKS: usize = 6;
/// Sustained loss above this lowers the bitrate.
const LOWER_ABOVE_PERCENT: u64 = 8;
/// Loss up to this counts towards raising it again.
const RAISE_UP_TO_PERCENT: u64 = 4;
/// Low windows in a row before a raise, 30 seconds in all: the first covers
/// [`WINDOW`] checks and each later one adds a check.
const RAISE_AFTER: usize = 60 - WINDOW + 1;

/// Packet totals of one QUIC connection, read together.
#[derive(Debug, Clone, Copy)]
pub(super) struct LinkCounters {
    /// Tells connections apart. Totals of two connections never mix.
    pub connection: usize,
    /// Every packet that `lost` could count: voice, video and control.
    pub sent: u64,
    pub lost: u64,
}

#[derive(Debug, Clone, Copy)]
struct Check {
    sent: u64,
    lost: u64,
}

/// The bitrate rule of one voice session.
#[derive(Debug)]
pub(super) struct BitrateRule {
    min: u32,
    configured: u32,
    /// The last bitrate the worker accepted.
    current: u32,
    previous: Option<LinkCounters>,
    window: VecDeque<Check>,
    low_windows: usize,
}

impl BitrateRule {
    pub(super) fn new(min: u32, configured: u32) -> Self {
        Self {
            min,
            configured,
            current: configured,
            previous: None,
            window: VecDeque::with_capacity(WINDOW),
            low_windows: 0,
        }
    }

    /// Judge the link once more. `None` means there is no connection.
    ///
    /// Returns the bitrate the worker should change to. Nothing counts as
    /// changed until [`Self::accepted`], so a change that did not reach the
    /// worker is proposed again for as long as the link still calls for it.
    pub(super) fn check(&mut self, link: Option<LinkCounters>) -> Option<u32> {
        let previous = std::mem::replace(&mut self.previous, link);
        let check = link.zip(previous).and_then(|(now, before)| {
            (now.connection == before.connection).then_some(())?;
            Some(Check {
                sent: now.sent.checked_sub(before.sent)?,
                lost: now.lost.checked_sub(before.lost)?,
            })
        });
        let Some(check) = check else {
            // A new connection, or totals that went back: start over.
            self.forget();
            return None;
        };
        if self.window.len() == WINDOW {
            self.window.pop_front();
        }
        self.window.push_back(check);
        self.judge().filter(|target| *target != self.current)
    }

    /// The worker accepted `bitrate`. The next change needs new evidence.
    pub(super) fn accepted(&mut self, bitrate: u32) {
        self.current = bitrate;
        self.forget();
    }

    fn forget(&mut self) {
        self.window.clear();
        self.low_windows = 0;
    }

    fn judge(&mut self) -> Option<u32> {
        let sent: u64 = self.window.iter().map(|check| check.sent).sum();
        let lost: u64 = self.window.iter().map(|check| check.lost).sum();
        if self.window.len() < WINDOW || sent < MIN_PACKETS {
            return None;
        }
        let above = |percent: u64| lost.saturating_mul(100) > sent.saturating_mul(percent);
        if !above(RAISE_UP_TO_PERCENT) {
            self.low_windows = self.low_windows.saturating_add(1);
            return (self.low_windows >= RAISE_AFTER)
                .then(|| (self.current.saturating_mul(5) / 4).min(self.configured));
        }
        let lossy = self.window.iter().filter(|check| check.lost > 0).count();
        if lossy < SUSTAINED_CHECKS {
            // A burst is no reason to lower, nor to start the wait again.
            return None;
        }
        self.low_windows = 0;
        above(LOWER_ABOVE_PERCENT).then(|| (self.current.saturating_mul(4) / 5).max(self.min))
    }
}

#[cfg(test)]
mod tests {
    use ss_core::VoiceProfile;

    use super::*;

    /// Voice packets in one check while talking, at 20 ms a frame.
    const VOICE: u64 = 25;
    /// Screen-share packets in one check, at about 4 Mb/s.
    const VIDEO: u64 = 225;
    const MINUTE: usize = 120;

    /// A link whose worker accepts every change.
    struct Link {
        rule: BitrateRule,
        totals: LinkCounters,
        /// Hundredths of a packet still to lose.
        owed: u64,
        bitrate: u32,
    }

    impl Link {
        fn new(profile: VoiceProfile) -> Self {
            let params = profile.encoder_params();
            let mut link = Self {
                rule: BitrateRule::new(params.min_bitrate_bps, params.default_bitrate_bps),
                totals: LinkCounters {
                    connection: 1,
                    sent: 5_000,
                    lost: 400,
                },
                owed: 0,
                bitrate: params.default_bitrate_bps,
            };
            // What the connection did before voice started is not judged.
            assert_eq!(link.check(0, 0, 0), None);
            link
        }

        fn check(&mut self, voice: u64, other: u64, lost: u64) -> Option<u32> {
            self.totals.sent += voice + other;
            self.totals.lost += lost;
            let change = self.rule.check(Some(self.totals));
            if let Some(bitrate) = change {
                self.rule.accepted(bitrate);
                self.bitrate = bitrate;
            }
            change
        }

        /// Steady loss for `checks`: each change with the check it came at.
        fn steady(
            &mut self,
            checks: usize,
            voice: u64,
            other: u64,
            percent: u64,
        ) -> Vec<(usize, u32)> {
            (1..=checks)
                .filter_map(|n| {
                    self.owed += (voice + other) * percent;
                    let lost = self.owed / 100;
                    self.owed %= 100;
                    self.check(voice, other, lost).map(|bitrate| (n, bitrate))
                })
                .collect()
        }
    }

    #[test]
    fn three_lost_video_packets_beside_25_voice_packets_change_nothing() {
        let mut link = Link::new(VoiceProfile::Voice);
        for _ in 0..MINUTE {
            assert_eq!(link.check(VOICE, VIDEO, 3), None);
        }
    }

    #[test]
    fn one_or_two_percent_loss_during_a_screen_share_changes_nothing() {
        for percent in [1, 2] {
            let mut link = Link::new(VoiceProfile::Voice);
            assert_eq!(link.steady(MINUTE, VOICE, VIDEO, percent), []);
        }
    }

    #[test]
    fn sustained_loss_steps_down_every_five_seconds_to_the_profile_minimum() {
        for video in [0, VIDEO] {
            let mut link = Link::new(VoiceProfile::Voice);
            assert_eq!(
                link.steady(MINUTE, VOICE, video, 10),
                [(10, 64_000), (20, 51_200), (30, 48_000)]
            );
        }
        let mut link = Link::new(VoiceProfile::Music);
        link.steady(MINUTE, VOICE, 0, 50);
        assert_eq!(link.bitrate, 96_000);
        let mut fixed = Link::new(VoiceProfile::LowLatency);
        assert_eq!(fixed.steady(MINUTE, 50, 0, 50), []);
    }

    #[test]
    fn small_steady_loss_recovers_one_step_every_thirty_seconds() {
        for percent in [0, 2] {
            let mut link = Link::new(VoiceProfile::Voice);
            link.steady(30, VOICE, 0, 10);
            assert_eq!(link.bitrate, 48_000);
            assert_eq!(
                link.steady(3 * MINUTE, VOICE, 0, percent),
                [(60, 60_000), (120, 75_000), (180, 80_000)]
            );
        }
    }

    /// Between the two thresholds the bitrate stays wherever it is.
    #[test]
    fn loss_between_the_thresholds_moves_the_bitrate_neither_way() {
        let mut link = Link::new(VoiceProfile::Voice);
        assert_eq!(link.steady(MINUTE, VOICE, VIDEO, 6), []);
        link.steady(10, VOICE, VIDEO, 10);
        assert_eq!(link.bitrate, 64_000);
        assert_eq!(link.steady(5 * MINUTE, VOICE, VIDEO, 6), []);
        // It also starts the wait for low loss again.
        assert_eq!(link.steady(40, VOICE, VIDEO, 0), []);
        assert_eq!(link.steady(20, VOICE, VIDEO, 6), []);
        assert_eq!(link.steady(40, VOICE, VIDEO, 0), []);
    }

    #[test]
    fn a_few_packets_prove_nothing() {
        let mut link = Link::new(VoiceProfile::Voice);
        for _ in 0..MINUTE {
            assert_eq!(link.check(1, 3, 1), None);
        }
        // Nor do they show that the link is good again.
        let mut link = Link::new(VoiceProfile::Voice);
        link.steady(10, VOICE, 0, 10);
        assert_eq!(link.bitrate, 64_000);
        assert_eq!(link.steady(5 * MINUTE, 0, 4, 0), []);
    }

    /// QUIC finds lost acknowledgements only once the peer answers something,
    /// so a listener's losses arrive together, long after those packets left.
    #[test]
    fn late_losses_after_silence_neither_lower_nor_block_recovery() {
        let mut link = Link::new(VoiceProfile::Voice);
        link.steady(10, VOICE, 0, 10);
        assert_eq!(link.bitrate, 64_000);
        let mut changes = Vec::new();
        for _ in 0..4 {
            changes.extend(link.steady(29, 0, 15, 0));
            // 3% of 30 checks, and 9% of the last ten.
            changes.extend(link.check(0, 15, 14).map(|bitrate| (30, bitrate)));
        }
        let bitrates: Vec<_> = changes.iter().map(|(_, bitrate)| *bitrate).collect();
        assert_eq!(bitrates, [80_000]);
    }

    /// Two seconds of heavy loss, as on a path change, are not sustained.
    #[test]
    fn a_short_outage_changes_nothing() {
        let mut link = Link::new(VoiceProfile::Voice);
        for _ in 0..10 {
            assert_eq!(link.steady(4, VOICE, VIDEO, 60), []);
            assert_eq!(link.steady(16, VOICE, VIDEO, 0), []);
        }
    }

    #[test]
    fn a_reconnect_starts_the_judgement_over() {
        // The next connection's totals can be lower or higher.
        for (sent, lost) in [(0, 0), (90_000, 9_000)] {
            for gap in [false, true] {
                let mut link = Link::new(VoiceProfile::Voice);
                assert_eq!(link.steady(9, VOICE, 0, 20), []);
                if gap {
                    assert_eq!(link.rule.check(None), None);
                }
                link.totals = LinkCounters {
                    connection: 2,
                    sent,
                    lost,
                };
                assert_eq!(link.check(0, 0, 0), None);
                assert_eq!(link.steady(9, VOICE, 0, 20), []);
                assert_eq!(link.steady(1, VOICE, 0, 20), [(1, 64_000)]);
            }
        }
    }

    #[test]
    fn totals_that_go_back_start_the_judgement_over() {
        let mut link = Link::new(VoiceProfile::Voice);
        assert_eq!(link.steady(9, VOICE, 0, 20), []);
        link.totals.sent = 10;
        link.totals.lost = 0;
        assert_eq!(link.check(0, 0, 0), None);
        assert_eq!(link.steady(9, VOICE, 0, 20), []);
    }
}
