//! Turns samples of what is going on into records.

use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

use ss_core::Id;

use super::{Names, Record, Share, Shared, Span, Stay, Watch, month::MonthName};
use crate::voice::{Heard, SpeechTotals};

/// Samples further apart than this say nothing about the time between them:
/// the computer slept, or the app was stopped.
const LONGEST_STEP: Duration = Duration::from_secs(5);
/// A break this long, in milliseconds, starts a new record. A laptop that
/// wakes up in the same room the next morning is not one long night.
const BREAK: i64 = 10 * 60 * 1000;

/// What is going on now.
#[derive(Debug, Clone, Default)]
pub struct Sample {
    /// Time since any fixed moment. Never goes back.
    pub clock: Duration,
    /// Unix milliseconds.
    pub now: i64,
    /// Minutes ahead of UTC here.
    pub offset: i32,
    /// The voice session, if there is one.
    pub voice: Option<VoiceSample>,
    /// This member's screen share, paused ones included.
    pub share: Option<ShareSample>,
    /// Shares being watched.
    pub watching: Vec<WatchSample>,
}

/// The voice session and its room.
#[derive(Debug, Clone)]
pub struct VoiceSample {
    /// Tells one session from the next, also in the same room.
    pub session: String,
    /// The local profile whose stats these are.
    pub profile: String,
    /// Canonical address of the server.
    pub server: String,
    /// The voice room.
    pub room: Id,
    /// The names of the server, the room and everyone in `others`.
    pub names: Names,
    /// Whether the member has their seat. False while reconnecting.
    pub seated: bool,
    /// Muted by the member or a moderator.
    pub muted: bool,
    /// Deafened.
    pub deafened: bool,
    /// Everyone else in the room.
    pub others: BTreeSet<Id>,
    /// The session's counters.
    pub speech: SpeechTotals,
}

/// This member's screen share.
#[derive(Debug, Clone)]
pub struct ShareSample {
    /// Tells one share from the next.
    pub session: String,
    /// The local profile whose stats these are.
    pub profile: String,
    /// Canonical address of the server.
    pub server: String,
    /// The voice room.
    pub room: Id,
    /// The names of the server and the room.
    pub names: Names,
    /// False while paused.
    pub live: bool,
    /// What is shared.
    pub source: Shared,
    /// Current viewers.
    pub viewers: u32,
}

/// One share being watched.
#[derive(Debug, Clone)]
pub struct WatchSample {
    /// Tells one viewer from the next.
    pub session: String,
    /// The local profile whose stats these are.
    pub profile: String,
    /// Canonical address of the server.
    pub server: String,
    /// The voice room.
    pub room: Id,
    /// The names of the server, the room and `person`.
    pub names: Names,
    /// Whether there is a picture.
    pub playing: bool,
    /// Who shares.
    pub person: Id,
}

/// A record to save.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The local profile it belongs to.
    pub profile: String,
    /// Names seen with it.
    pub names: Names,
    /// The record.
    pub record: Record,
}

impl Entry {
    /// The month this is saved under, such as `2027-01`.
    pub fn month(&self) -> String {
        let span = self.record.span();
        MonthName::at(span.start, span.offset).to_string()
    }
}

/// The moment a sample was taken, and how much time it accounts for.
#[derive(Clone, Copy)]
struct Moment {
    now: i64,
    offset: i32,
    step: u64,
}

/// A share or a watched share in progress.
#[derive(Debug)]
struct Open {
    session: String,
    entry: Entry,
}

/// A stay in progress, with the counters at the last sample. Records hold differences, because a record
/// can start in the middle of a session.
#[derive(Debug)]
struct OpenStay {
    session: String,
    profile: String,
    names: Names,
    stay: Stay,
    others: BTreeSet<Id>,
    speech: SpeechTotals,
}

/// Follows one computer's voice session, screen share and watched shares.
#[derive(Debug, Default)]
pub struct Recorder {
    /// The clock at the last sample.
    last: Option<Duration>,
    stay: Option<OpenStay>,
    /// The member's own share and the ones they watch.
    streams: Vec<Open>,
    finished: Vec<Entry>,
}

fn millis(time: Duration) -> u64 {
    u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
}

/// Growth of a counter that starts again from zero with a new voice worker.
fn grown(before: u64, after: u64) -> u64 {
    if after >= before {
        after - before
    } else {
        after
    }
}

impl Moment {
    fn span(self, server: String, room: Id) -> Span {
        Span {
            id: Id::generate(),
            server,
            room,
            start: self.now,
            end: self.now,
            offset: self.offset,
            length: 0,
        }
    }
}

impl Span {
    fn extend(&mut self, moment: Moment) {
        self.end = self.end.max(moment.now);
        self.length += moment.step;
    }

    /// Whether `moment` belongs in another record: after a long break, or in
    /// another month.
    fn over(&self, moment: Moment) -> bool {
        moment.now.saturating_sub(self.end) >= BREAK
            || MonthName::at(moment.now, moment.offset) > MonthName::at(self.start, self.offset)
    }
}

impl OpenStay {
    fn start(sample: VoiceSample, moment: Moment, continued: bool) -> Self {
        let first = !continued && sample.seated && sample.others.is_empty();
        Self {
            stay: Stay {
                span: moment.span(sample.server, sample.room),
                continued,
                with_others: 0,
                talked: 0,
                turns: 0,
                longest_turn: 0,
                muted: 0,
                deafened: 0,
                most_people: 1,
                first,
                last: false,
                people: BTreeMap::new(),
            },
            session: sample.session,
            profile: sample.profile,
            names: sample.names,
            others: BTreeSet::new(),
            speech: sample.speech,
        }
    }

    fn sample(&mut self, sample: VoiceSample, moment: Moment) {
        self.names.update(sample.names);
        let stay = &mut self.stay;
        // Counters stand still while reconnecting, so read them either way.
        let (own, before) = (sample.speech.own, self.speech.own);
        let talked = grown(millis(before.talked), millis(own.talked));
        stay.talked += talked;
        stay.turns += if own.turns >= before.turns {
            own.turns - before.turns
        } else {
            own.turns
        };
        for (&user, heard) in &sample.speech.heard {
            let before = self
                .speech
                .heard
                .get(&user)
                .map_or(Heard::default(), |heard| *heard);
            let talked = grown(millis(before.talked), millis(heard.talked));
            let overlap = grown(millis(before.overlap), millis(heard.overlap));
            if talked > 0 || overlap > 0 {
                let person = stay.people.entry(user).or_default();
                person.heard += talked;
                person.overlap += overlap;
            }
        }
        self.speech = sample.speech;
        if !sample.seated {
            return;
        }
        stay.span.extend(moment);
        if talked > 0 {
            // A turn can be older than this record.
            stay.longest_turn = stay
                .longest_turn
                .max(millis(own.turn).min(stay.span.length));
        }
        if sample.muted || sample.deafened {
            stay.muted += moment.step;
        }
        if sample.deafened {
            stay.deafened += moment.step;
        }
        if !sample.others.is_empty() {
            stay.with_others += moment.step;
        }
        for &user in &sample.others {
            let person = stay.people.entry(user).or_default();
            person.together += moment.step;
            if sample.others.len() == 1 {
                person.pair += moment.step;
            }
        }
        let people = u32::try_from(sample.others.len()).unwrap_or(u32::MAX);
        stay.most_people = stay.most_people.max(people.saturating_add(1));
        self.others = sample.others;
    }

    /// `left` is false when the member stays and only the record ends.
    fn entry(&self, left: bool) -> Entry {
        let mut stay = self.stay.clone();
        stay.last = left && stay.most_people > 1 && self.others.is_empty();
        Entry {
            profile: self.profile.clone(),
            names: self.names.clone(),
            record: Record::Stay(stay),
        }
    }
}

/// A share or a watched share, as of this sample.
struct Now {
    session: String,
    counts: bool,
    viewers: u32,
    entry: Entry,
}

impl Open {
    fn sample(&mut self, now: Now, moment: Moment) {
        self.entry.names.update(now.entry.names);
        if now.counts {
            self.entry.record.span_mut().extend(moment);
        }
        if let Record::Share(share) = &mut self.entry.record {
            share.most_viewers = share.most_viewers.max(now.viewers);
        }
    }
}

/// Bring the open records in line with what is going on, and return the ones
/// that ended.
fn follow(open: &mut Vec<Open>, now: Vec<Now>, moment: Moment) -> Vec<Entry> {
    let mut before = std::mem::take(open);
    for now in now {
        let same = before
            .iter()
            .position(|open| open.session == now.session)
            .filter(|&at| !before[at].entry.record.span().over(moment));
        let mut current = match same {
            Some(at) => before.swap_remove(at),
            None => Open {
                session: now.session.clone(),
                entry: now.entry.clone(),
            },
        };
        // A new record accounts for no time before its first sample.
        let step = if same.is_some() { moment.step } else { 0 };
        current.sample(now, Moment { step, ..moment });
        open.push(current);
    }
    before.into_iter().map(|open| open.entry).collect()
}

impl Recorder {
    /// Take in what is going on. Call it about once a second.
    pub fn sample(&mut self, sample: Sample) {
        let step = self
            .last
            .map(|clock| sample.clock.saturating_sub(clock))
            .filter(|step| *step <= LONGEST_STEP)
            .unwrap_or_default();
        // After turning recording on, a running session is an old one.
        let resumed = self.last.is_none();
        self.last = Some(sample.clock);
        let moment = Moment {
            now: sample.now,
            offset: sample.offset,
            step: millis(step),
        };
        self.voice(sample.voice, moment, resumed);
        let share = sample.share.map(|share| Now {
            session: share.session,
            counts: share.live,
            viewers: share.viewers,
            entry: Entry {
                profile: share.profile,
                names: share.names,
                record: Record::Share(Share {
                    span: moment.span(share.server, share.room),
                    source: share.source,
                    most_viewers: 0,
                }),
            },
        });
        let watching = sample.watching.into_iter().map(|watch| Now {
            session: watch.session,
            counts: watch.playing,
            viewers: 0,
            entry: Entry {
                profile: watch.profile,
                names: watch.names,
                record: Record::Watch(Watch {
                    span: moment.span(watch.server, watch.room),
                    person: watch.person,
                }),
            },
        });
        let now = share.into_iter().chain(watching).collect();
        for entry in follow(&mut self.streams, now, moment) {
            self.finish(entry);
        }
    }

    fn voice(&mut self, sample: Option<VoiceSample>, moment: Moment, resumed: bool) {
        let same = self
            .stay
            .as_ref()
            .zip(sample.as_ref())
            .is_some_and(|(open, sample)| open.session == sample.session);
        let mut continued = resumed;
        if let Some(mut open) = self.stay.take() {
            if !same {
                self.finish(open.entry(true));
            } else if open.stay.span.over(moment) {
                self.finish(open.entry(false));
                continued = true;
            } else if let Some(sample) = sample {
                open.sample(sample, moment);
                self.stay = Some(open);
                return;
            }
        }
        self.stay = sample.map(|sample| {
            let mut open = OpenStay::start(sample.clone(), moment, continued);
            open.sample(sample, Moment { step: 0, ..moment });
            open
        });
    }

    fn finish(&mut self, entry: Entry) {
        if entry.record.span().length > 0 {
            self.finished.push(entry);
        }
    }

    /// Records that ended since the last call. Each is returned once.
    pub fn take_finished(&mut self) -> Vec<Entry> {
        std::mem::take(&mut self.finished)
    }

    /// Records still going on, to save in case the app does not get to end
    /// them. Saving the finished one later replaces them.
    pub fn running(&self) -> Vec<Entry> {
        self.stay
            .iter()
            .map(|open| open.entry(false))
            .chain(self.streams.iter().map(|open| open.entry.clone()))
            .filter(|entry| entry.record.span().length > 0)
            .collect()
    }

    /// End everything where it was at the last sample. `left` is false when
    /// only recording stops and the member stays in the room.
    pub fn stop(&mut self, left: bool) {
        if let Some(open) = self.stay.take() {
            self.finish(open.entry(left));
        }
        for open in std::mem::take(&mut self.streams) {
            self.finish(open.entry);
        }
        self.last = None;
    }

    /// Drop everything about one profile without saving it. What is still
    /// going on is recorded anew from the next sample.
    pub fn discard(&mut self, profile: &str) {
        self.finished.retain(|entry| entry.profile != profile);
        self.streams.retain(|open| open.entry.profile != profile);
        if self.stay.take_if(|open| open.profile == profile).is_some() {
            self.last = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::Speech;

    /// 31 December 2026, 22:00 UTC.
    const EVENING: i64 = 1_798_754_400_000;

    struct Evening {
        recorder: Recorder,
        sample: Sample,
        room: Id,
    }

    impl Evening {
        fn new() -> Self {
            let mut recorder = Recorder::default();
            let sample = Sample {
                now: EVENING,
                offset: 60,
                ..Sample::default()
            };
            recorder.sample(sample.clone());
            Self {
                recorder,
                sample,
                room: Id::generate(),
            }
        }

        fn join(&mut self, session: &str, others: &[Id]) {
            self.sample.voice = Some(VoiceSample {
                session: session.into(),
                profile: "primary".into(),
                server: "one.example:443".into(),
                room: self.room,
                names: Names {
                    server: "One".into(),
                    rooms: [(self.room, "Green Room".into())].into(),
                    people: others.iter().map(|&id| (id, "Mina".into())).collect(),
                },
                seated: true,
                muted: false,
                deafened: false,
                others: others.iter().copied().collect(),
                speech: SpeechTotals::default(),
            });
            self.recorder.sample(self.sample.clone());
        }

        fn voice(&mut self) -> &mut VoiceSample {
            self.sample.voice.as_mut().unwrap()
        }

        fn pass(&mut self, seconds: u32) {
            for _ in 0..seconds {
                self.sample.clock += Duration::from_secs(1);
                self.sample.now += 1000;
                self.recorder.sample(self.sample.clone());
            }
        }

        fn leave(&mut self) -> Vec<Entry> {
            self.sample.voice = None;
            self.pass(1);
            self.recorder.take_finished()
        }
    }

    fn stay(entry: &Entry) -> &Stay {
        let Record::Stay(stay) = &entry.record else {
            panic!("not a stay: {entry:?}");
        };
        stay
    }

    fn one(entries: &[Entry]) -> &Stay {
        assert_eq!(entries.len(), 1, "{entries:?}");
        stay(&entries[0])
    }

    #[test]
    fn a_stay_counts_company_apart_from_waiting_alone() {
        let mut evening = Evening::new();
        let (mina, jules) = (Id::generate(), Id::generate());
        evening.join("a", &[]);
        evening.pass(60);
        evening.voice().others = [mina].into();
        evening.pass(30);
        evening.voice().others = [mina, jules].into();
        evening.pass(20);
        evening.voice().others = [jules].into();
        evening.pass(10);
        let finished = evening.leave();
        let stay = one(&finished);
        assert_eq!((stay.span.length, stay.with_others), (120_000, 60_000));
        assert_eq!(stay.people[&mina].together, 50_000);
        assert_eq!(stay.people[&mina].pair, 30_000);
        assert_eq!(stay.people[&jules].pair, 10_000);
        assert_eq!(stay.most_people, 3);
        assert!(stay.first && !stay.last && !stay.continued);
        assert_eq!(stay.span.end - stay.span.start, 120_000);
        assert_eq!(finished[0].names.rooms[&stay.span.room], "Green Room");
        assert_eq!(evening.recorder.take_finished(), []);
    }

    #[test]
    fn the_last_one_out_is_whoever_stays_after_the_others() {
        let mut evening = Evening::new();
        evening.join("a", &[Id::generate()]);
        evening.pass(5);
        evening.voice().others.clear();
        evening.pass(5);
        let finished = evening.leave();
        assert!(one(&finished).last && !one(&finished).first);

        evening.join("b", &[]);
        evening.pass(5);
        assert!(!one(&evening.leave()).last, "nobody came");
    }

    #[test]
    fn talking_is_counted_from_the_sessions_counters() {
        let mut evening = Evening::new();
        let mina = Id::generate();
        evening.join("a", &[mina]);
        evening.pass(60);
        evening.voice().speech = SpeechTotals {
            own: Speech {
                talked: Duration::from_secs(20),
                turns: 3,
                turn: Duration::from_secs(12),
            },
            heard: [(
                mina,
                Heard {
                    talked: Duration::from_secs(30),
                    overlap: Duration::from_secs(2),
                },
            )]
            .into(),
        };
        evening.pass(1);
        // A new voice worker counts from zero.
        evening.voice().speech.own.talked = Duration::from_secs(5);
        evening.voice().speech.own.turns = 1;
        evening.pass(1);
        let finished = evening.leave();
        let stay = one(&finished);
        assert_eq!((stay.talked, stay.turns), (25_000, 4));
        assert_eq!(stay.longest_turn, 12_000);
        assert_eq!(stay.people[&mina].heard, 30_000);
        assert_eq!(stay.people[&mina].overlap, 2_000);
    }

    #[test]
    fn muted_and_deafened_time_is_kept() {
        let mut evening = Evening::new();
        evening.join("a", &[]);
        evening.voice().muted = true;
        evening.pass(10);
        evening.voice().muted = false;
        evening.voice().deafened = true;
        evening.pass(5);
        let finished = evening.leave();
        assert_eq!(one(&finished).muted, 15_000);
        assert_eq!(one(&finished).deafened, 5_000);
    }

    #[test]
    fn reconnecting_and_sleep_do_not_count() {
        let mut evening = Evening::new();
        evening.join("a", &[Id::generate()]);
        evening.pass(10);
        evening.voice().seated = false;
        evening.pass(30);
        evening.voice().seated = true;
        evening.pass(10);
        // Five minutes asleep. Some systems count it on this clock.
        evening.sample.clock += Duration::from_secs(300);
        evening.sample.now += 300_000;
        evening.pass(10);
        let finished = evening.leave();
        let stay = one(&finished);
        assert_eq!(stay.span.length, 29_000);
        assert_eq!(stay.span.end - stay.span.start, 360_000);
    }

    #[test]
    fn waking_up_the_next_morning_starts_a_new_record() {
        let mut evening = Evening::new();
        evening.join("a", &[]);
        evening.pass(10);
        evening.sample.now += 8 * 3_600_000;
        evening.pass(10);
        let finished = evening.leave();
        assert_eq!(finished.len(), 2);
        let (night, morning) = (stay(&finished[0]), stay(&finished[1]));
        assert_eq!(night.span.length, 10_000);
        assert!(!night.last && morning.continued && !morning.first);
    }

    #[test]
    fn a_month_ends_at_local_midnight() {
        let mut evening = Evening::new();
        let mina = Id::generate();
        evening.join("a", &[mina]);
        evening.voice().speech.own.talked = Duration::from_secs(40);
        // 23:00 here. One hour and ten seconds take it past New Year.
        evening.pass(3610);
        let finished = evening.leave();
        assert_eq!(finished.len(), 2);
        assert_eq!(finished[0].month(), "2026-12");
        assert_eq!(finished[1].month(), "2027-01");
        let (old, new) = (stay(&finished[0]), stay(&finished[1]));
        assert!(new.continued && !old.last);
        // At most one sample is lost where the record changes.
        let total = old.span.length + new.span.length;
        assert!((3_608_000..=3_610_000).contains(&total), "{total}");
        assert_eq!((old.talked, new.talked), (40_000, 0));
    }

    #[test]
    fn rejoining_the_same_room_is_another_stay() {
        let mut evening = Evening::new();
        evening.join("a", &[]);
        evening.pass(5);
        evening.join("b", &[]);
        evening.pass(5);
        let finished = evening.leave();
        assert_eq!(finished.len(), 2);
        assert_ne!(finished[0].record.span().id, finished[1].record.span().id);
    }

    #[test]
    fn shares_count_live_time_and_the_largest_audience() {
        let mut evening = Evening::new();
        let mina = Id::generate();
        evening.sample.share = Some(ShareSample {
            session: "s".into(),
            profile: "primary".into(),
            server: "one.example:443".into(),
            room: evening.room,
            names: Names::default(),
            live: true,
            source: Shared::Window,
            viewers: 2,
        });
        evening.sample.watching = vec![WatchSample {
            session: "w".into(),
            profile: "primary".into(),
            server: "one.example:443".into(),
            room: evening.room,
            names: Names::default(),
            playing: true,
            person: mina,
        }];
        evening.pass(11);
        let share = evening.sample.share.as_mut().unwrap();
        (share.live, share.viewers) = (false, 1);
        evening.sample.watching.clear();
        evening.pass(20);
        evening.sample.share = None;
        evening.pass(1);
        let finished = evening.recorder.take_finished();
        let [watch, share] = &finished[..] else {
            panic!("{finished:?}");
        };
        assert_eq!(watch.record.span().length, 10_000);
        assert!(matches!(&watch.record, Record::Watch(watch) if watch.person == mina));
        assert_eq!(share.record.span().length, 10_000);
        assert!(matches!(&share.record, Record::Share(share) if share.most_viewers == 2));
    }

    #[test]
    fn a_running_record_is_replaced_by_the_finished_one() {
        let mut evening = Evening::new();
        evening.join("a", &[]);
        assert!(evening.recorder.running().is_empty(), "nothing to save yet");
        evening.pass(60);
        let mut month = super::super::Month::default();
        for entry in evening.recorder.running() {
            month.save(entry);
        }
        evening.pass(60);
        for entry in evening.leave() {
            month.save(entry);
        }
        assert_eq!((month.records.len(), month.revision), (1, 2));
        let saved = super::super::Month::parse(&month.to_bytes().unwrap()).unwrap();
        assert_eq!(saved, month);
        let record = saved.records.values().next().unwrap();
        assert_eq!(record.span().length, 120_000);
        assert_eq!(saved.names["one.example:443"].server, "One");
    }

    #[test]
    fn discarded_time_never_comes_back() {
        let mut evening = Evening::new();
        evening.join("a", &[]);
        evening.voice().speech.own.talked = Duration::from_secs(30);
        evening.pass(60);
        evening.recorder.discard("primary");
        evening.pass(11);
        let finished = evening.leave();
        let stay = one(&finished);
        assert_eq!((stay.span.length, stay.talked), (10_000, 0));
        assert!(stay.continued && !stay.first);
    }

    #[test]
    fn stopping_ends_what_is_going_on() {
        let mut evening = Evening::new();
        evening.join("a", &[]);
        evening.pass(10);
        evening.recorder.stop(true);
        assert_eq!(one(&evening.recorder.take_finished()).span.length, 10_000);
        assert_eq!(evening.recorder.running(), []);
    }
}
