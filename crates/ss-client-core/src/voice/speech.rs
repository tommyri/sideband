//! Time spent actually talking, for the member's own stats.
//!
//! The speaking indicator is no measure of speech: an open microphone keeps
//! it on in a silent room, and so does a held push-to-talk key. This counts
//! 10 ms quanta that carry sound, and joins them over short pauses.

use std::{collections::HashMap, time::Duration};

use ss_core::Id;

/// One capture or playback quantum.
const QUANTUM: Duration = Duration::from_millis(10);
/// RMS that counts as speech: -40 dBFS, where voice activation opens by default.
const SPEECH_POWER: f32 = 1e-4;
/// A pause this long, in quanta, ends a turn. Shorter ones are part of it.
const PAUSE: u32 = 100;
/// A shorter sound, such as a click or a cough, is not a turn.
const SHORTEST_TURN: u32 = 30;
/// Someone counts as talking this moment for this many quanta after a sound.
const RECENT: u32 = 20;

/// How long someone has talked since the voice session started.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Speech {
    /// Time in turns, short pauses included.
    pub talked: Duration,
    /// Turns so far, a running one included.
    pub turns: u32,
    /// Length of the running turn, or of the last one.
    pub turn: Duration,
}

/// Another member, as far as this client played them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Heard {
    /// Time they talked while this client could hear them.
    pub talked: Duration,
    /// Time they and this member talked at once.
    pub overlap: Duration,
}

/// Counters of one voice session. They only grow, except [`Speech::turn`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SpeechTotals {
    /// What this member said into the room.
    pub own: Speech,
    /// Everyone heard so far.
    pub heard: HashMap<Id, Heard>,
}

#[derive(Default)]
struct Meter {
    /// Quanta from the start of the turn to its last sound.
    turn: u32,
    /// Quanta since that sound.
    quiet: u32,
    talked: u32,
    turns: u32,
}

impl Meter {
    fn push(&mut self, sound: bool) {
        if !sound {
            self.quiet = self.quiet.saturating_add(1);
            return;
        }
        let counted = self.counted();
        self.turn = if self.turn == 0 || self.quiet >= PAUSE {
            1
        } else {
            self.turn.saturating_add(self.quiet).saturating_add(1)
        };
        self.quiet = 0;
        if self.turn < SHORTEST_TURN {
            return;
        }
        if counted == 0 {
            self.turns = self.turns.saturating_add(1);
        }
        self.talked = self.talked.saturating_add(self.turn - counted);
    }

    /// The part of the running turn that is in `talked` already.
    fn counted(&self) -> u32 {
        if self.quiet < PAUSE && self.turn >= SHORTEST_TURN {
            self.turn
        } else {
            0
        }
    }

    fn talking(&self) -> bool {
        self.turn >= SHORTEST_TURN && self.quiet < RECENT
    }

    fn total(&self) -> Speech {
        Speech {
            talked: QUANTUM * self.talked,
            turns: self.turns,
            turn: if self.turn >= SHORTEST_TURN {
                QUANTUM * self.turn
            } else {
                Duration::ZERO
            },
        }
    }
}

#[derive(Default)]
struct Other {
    meter: Meter,
    overlap: u32,
}

/// Owned by the voice graph, on the worker thread.
#[derive(Default)]
pub(super) struct SpeechMeter {
    own: Meter,
    /// Playback quanta since the last captured one. A stopped microphone must
    /// not leave its last word standing.
    stalled: u32,
    others: HashMap<Id, Other>,
}

/// Whether a quantum of samples is loud enough for speech.
fn sound(samples: &[f32]) -> bool {
    let power = samples.iter().map(|s| s * s).sum::<f32>();
    #[allow(
        clippy::cast_precision_loss,
        reason = "a quantum has 960 samples at most"
    )]
    let count = samples.len() as f32;
    // False for NaN and for an empty quantum.
    power >= SPEECH_POWER * count && count > 0.0
}

impl SpeechMeter {
    /// Count one captured quantum. `open` is whether it may leave this client.
    pub fn captured(&mut self, samples: &[f32], open: bool) {
        self.stalled = 0;
        self.own.push(open && sound(samples));
    }

    /// Count one quantum decoded for `user`. `audible` is false while they
    /// are muted here or this member is deafened.
    pub fn played(&mut self, user: Id, samples: &[f32], audible: bool) {
        let sound = audible && sound(samples);
        if !sound && !self.others.contains_key(&user) {
            return;
        }
        let own = self.own.talking() && self.stalled < RECENT;
        let other = self.others.entry(user).or_default();
        other.meter.push(sound);
        if own && audible && other.meter.talking() {
            other.overlap = other.overlap.saturating_add(1);
        }
    }

    /// Call once per playback quantum.
    pub fn rendered(&mut self) {
        self.stalled = self.stalled.saturating_add(1);
    }

    pub fn totals(&self) -> SpeechTotals {
        SpeechTotals {
            own: self.own.total(),
            heard: self
                .others
                .iter()
                .filter(|(_, other)| other.meter.talked > 0)
                .map(|(&user, other)| {
                    (
                        user,
                        Heard {
                            talked: QUANTUM * other.meter.talked,
                            overlap: QUANTUM * other.overlap,
                        },
                    )
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VOICE: [f32; 480] = [0.1; 480];
    const ROOM: [f32; 480] = [0.002; 480];

    fn say(meter: &mut SpeechMeter, quanta: u32) {
        for _ in 0..quanta {
            meter.captured(&VOICE, true);
        }
    }
    fn wait(meter: &mut SpeechMeter, quanta: u32) {
        for _ in 0..quanta {
            meter.captured(&ROOM, true);
        }
    }

    #[test]
    fn an_open_microphone_in_a_quiet_room_is_not_talking() {
        let mut meter = SpeechMeter::default();
        wait(&mut meter, 6000);
        assert_eq!(meter.totals(), SpeechTotals::default());
    }

    #[test]
    fn a_muted_microphone_never_counts() {
        let mut meter = SpeechMeter::default();
        for _ in 0..500 {
            meter.captured(&VOICE, false);
        }
        assert_eq!(meter.totals(), SpeechTotals::default());
    }

    #[test]
    fn short_pauses_belong_to_a_turn_and_long_ones_end_it() {
        let mut meter = SpeechMeter::default();
        say(&mut meter, 100);
        wait(&mut meter, 50);
        say(&mut meter, 100);
        let own = meter.totals().own;
        assert_eq!((own.turns, own.talked.as_millis()), (1, 2500));
        assert_eq!(own.turn, own.talked);
        // The pause after the last word is not talking.
        wait(&mut meter, 300);
        assert_eq!(meter.totals().own.talked.as_millis(), 2500);
        say(&mut meter, 40);
        let own = meter.totals().own;
        assert_eq!((own.turns, own.talked.as_millis()), (2, 2900));
        assert_eq!(own.turn.as_millis(), 400);
    }

    #[test]
    fn a_click_is_not_a_turn() {
        let mut meter = SpeechMeter::default();
        for _ in 0..5 {
            say(&mut meter, 3);
            wait(&mut meter, 200);
        }
        assert_eq!(meter.totals().own, Speech::default());
    }

    #[test]
    fn others_count_only_while_audible_and_overlap_needs_both() {
        let mut meter = SpeechMeter::default();
        let (mina, quiet) = (Id::generate(), Id::generate());
        for quantum in 0..400 {
            meter.captured(&VOICE, quantum < 200);
            meter.played(mina, &VOICE, quantum >= 100);
            meter.played(quiet, &VOICE, false);
            meter.rendered();
        }
        let totals = meter.totals();
        assert_eq!(totals.own.talked.as_millis(), 2000);
        assert_eq!(totals.heard[&mina].talked.as_millis(), 3000);
        // Her turn counts from 300 ms in, and his voice lingers for 200 ms.
        let overlap = totals.heard[&mina].overlap.as_millis();
        assert!((800..=1000).contains(&overlap), "{overlap}");
        assert!(!totals.heard.contains_key(&quiet));
    }

    #[test]
    fn a_stopped_microphone_does_not_keep_talking_over_people() {
        let mut meter = SpeechMeter::default();
        let mina = Id::generate();
        say(&mut meter, 100);
        for _ in 0..1000 {
            meter.played(mina, &VOICE, true);
            meter.rendered();
        }
        assert_eq!(meter.totals().heard[&mina].overlap, Duration::ZERO);
    }

    #[test]
    fn broken_samples_are_silence() {
        assert!(!sound(&[f32::NAN; 480]));
        assert!(!sound(&[]));
    }
}
