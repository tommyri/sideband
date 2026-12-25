//! Works out what the member sees from everything their computers and servers
//! have saved: one month or one year, across all servers.
//!
//! Two computers can be in voice at once. That time counts once, so times are
//! never simply added up, see [`once`]. A day runs from 06:00 to 06:00 local
//! time, so that a night stays in one piece.

use chrono::{DateTime, Datelike, NaiveDate};
use serde::Serialize;
use ss_client_core::stats::{Month, Names, Record, Span, Stay, TextMonth, TextRoomKind};
use ss_core::Id;
use std::collections::{BTreeMap, BTreeSet};
use ts_rs::TS;

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const QUARTER_HOUR: i64 = 15 * MINUTE;
/// When a day starts, in hours after midnight.
const MORNING: i64 = 6;
/// Less than this is not worth a mention.
const LEAST: u64 = 60_000;
/// Leaving for this long does not end the evening.
const SAME_EVENING: i64 = HOUR;
/// Enough to find one that the member can still open.
const MOST_LOVED: usize = 5;
const EMOJI: usize = 4;

/// One month such as `2027-10`, a year such as `2027` or its first half,
/// `2027-H1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Period {
    year: i32,
    /// The first and the last month.
    months: (u32, u32),
}

impl Period {
    pub(super) fn parse(text: &str) -> Option<Self> {
        let (year, months) = match text.split_once('-') {
            Some((year, "H1")) => (year, (1, 6)),
            Some((year, month)) => {
                let month = month.parse().ok()?;
                (year, (month, month))
            }
            None => (text, (1, 12)),
        };
        let period = Self {
            year: year.parse().ok()?,
            months,
        };
        period.first().map(|_| period)
    }

    fn first(self) -> Option<NaiveDate> {
        NaiveDate::from_ymd_opt(self.year, self.months.0, 1)
    }

    fn is_month(self) -> bool {
        self.months.0 == self.months.1
    }

    /// All of a year.
    fn is_year(self) -> bool {
        self.months == (1, 12)
    }

    /// The day after it.
    fn end(self) -> Option<NaiveDate> {
        let last = NaiveDate::from_ymd_opt(self.year, self.months.1, 1)?;
        last.checked_add_months(chrono::Months::new(1))
    }

    fn has(self, day: NaiveDate) -> bool {
        self.year == day.year() && (self.months.0..=self.months.1).contains(&day.month())
    }

    /// Whether `month`, such as `2027-10`, is in it.
    pub(super) fn has_month(self, month: &str) -> bool {
        Self::parse(month)
            .and_then(Self::first)
            .is_some_and(|day| self.has(day))
    }

    /// The year, if it is all of one.
    pub(super) fn year(self) -> Option<i32> {
        self.is_year().then_some(self.year)
    }

    /// Whether `month` is in the period before this one.
    pub(super) fn follows(self, month: &str) -> bool {
        self.before().has_month(month)
    }

    fn before(self) -> Self {
        match self.months {
            (month, last) if month == last && month > 1 => Self {
                year: self.year,
                months: (month - 1, month - 1),
            },
            months => Self {
                year: self.year - 1,
                months: if self.is_month() { (12, 12) } else { months },
            },
        }
    }

    /// The days of a month, or the months of a year.
    fn towers(self) -> usize {
        if self.is_month() {
            self.first()
                .map_or(31, |day| usize::from(day.num_days_in_month()))
        } else {
            (self.months.1 - self.months.0 + 1) as usize
        }
    }

    fn tower(self, day: NaiveDate) -> usize {
        let part = if self.is_month() {
            day.day0()
        } else {
            day.month() - self.months.0
        };
        part as usize
    }
}

impl std::fmt::Display for Period {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.months {
            (1, 12) => write!(f, "{:04}", self.year),
            (first, last) if first == last => write!(f, "{:04}-{first:02}", self.year),
            _ => write!(f, "{:04}-H1", self.year),
        }
    }
}

/// One day of a month or one month of a year.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct StatsTower {
    /// Milliseconds with others.
    #[ts(type = "number")]
    friends: u64,
    /// Milliseconds alone in a room.
    #[ts(type = "number")]
    alone: u64,
    messages: u32,
}

/// A member of one server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct StatsMember {
    server: String,
    id: String,
    /// Empty if it was never seen.
    name: String,
}

/// Time or a count with one member.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct StatsWith {
    member: StatsMember,
    #[ts(type = "number")]
    amount: u64,
}

/// Time in voice with one member.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct StatsFriend {
    member: StatsMember,
    #[ts(type = "number")]
    together: u64,
    /// With nobody else there.
    #[ts(type = "number")]
    pair: u64,
}

/// Something that stood out. Which of the optional parts it has depends on
/// what it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct StatsMoment {
    /// Milliseconds, members or days.
    #[ts(type = "number")]
    amount: u64,
    /// Such as `2027-10-16`.
    day: String,
    /// The last day of a streak.
    last_day: Option<String>,
    /// Minutes after midnight.
    until: Option<u16>,
    room: Option<String>,
}

/// Time with others in one room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct StatsRoom {
    name: String,
    server: String,
    #[ts(type = "number")]
    time: u64,
}

/// One emoji the member reacted with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct StatsEmoji {
    /// The emoji, or the name of a custom one.
    text: String,
    /// Where a custom one is from.
    server: Option<String>,
    count: u32,
}

/// One of the member's messages that others reacted to. Never its text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct StatsMessage {
    server: String,
    channel: String,
    id: String,
    /// The channel, or the other member of a direct conversation.
    name: String,
    direct: bool,
    /// Unix milliseconds.
    #[ts(type = "number")]
    at: i64,
    reactions: u32,
}

/// One month or year.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct StatsSummary {
    /// It has not ended.
    current: bool,
    towers: Vec<StatsTower>,
    #[ts(type = "number")]
    friends: u64,
    #[ts(type = "number")]
    alone: u64,
    /// Days with others in voice.
    days: u32,
    /// Time with others in the month before, if all of it was recorded.
    #[ts(type = "number | null")]
    friends_before: Option<u64>,
    /// Everyone, most time first.
    people: Vec<StatsFriend>,
    /// Seven days from Monday, each with 24 hours from 06:00. Milliseconds
    /// with others or, in a period without any, messages.
    #[ts(type = "number[][]")]
    week: Vec<[u64; 24]>,
    #[ts(type = "number")]
    talked: u64,
    #[ts(type = "number")]
    heard: u64,
    night: Option<StatsMoment>,
    fullest: Option<StatsMoment>,
    streak: Option<StatsMoment>,
    speech: Option<StatsMoment>,
    home: Option<StatsRoom>,
    last_out: u32,
    first_in: u32,
    messages: u32,
    words: u32,
    replies: u32,
    files: u32,
    links: u32,
    gifs: u32,
    /// Days with messages.
    message_days: u32,
    messages_before: Option<u32>,
    emoji: Vec<StatsEmoji>,
    /// Most reactions first. The first that can be opened is shown.
    loved: Vec<StatsMessage>,
    fan: Option<StatsWith>,
    cheered: Option<StatsWith>,
    reply_buddy: Option<StatsWith>,
    #[ts(type = "number")]
    shared: u64,
    most_viewers: u32,
    #[ts(type = "number")]
    watched: u64,
    watched_days: u32,
    favourite: Option<StatsWith>,
}

/// The day that local `hour` since 1970 belongs to.
fn day_of(hour: i64) -> Option<NaiveDate> {
    let days = (hour - MORNING).div_euclid(24);
    Some(DateTime::from_timestamp(days * 86_400, 0)?.date_naive())
}

const fn local_hour(at: i64, offset: i32) -> i64 {
    at.saturating_add(offset as i64 * MINUTE).div_euclid(HOUR)
}

/// The day a record began.
fn began(span: &Span) -> Option<NaiveDate> {
    day_of(local_hour(span.start, span.offset))
}

/// `amount` milliseconds spread evenly over a record.
#[derive(Clone, Copy)]
struct Piece {
    start: i64,
    end: i64,
    offset: i32,
    amount: u64,
}

impl Piece {
    fn of(span: &Span, amount: u64) -> Self {
        Self {
            start: span.start,
            end: span.end,
            offset: span.offset,
            amount: amount.min(span.end.abs_diff(span.start)),
        }
    }

    fn length(&self) -> u128 {
        u128::from(self.end.abs_diff(self.start))
    }

    /// The part before `at`. Rounding evens out over a whole piece.
    fn until(&self, at: i64) -> u64 {
        let passed = u128::from(at.abs_diff(self.start));
        u64::try_from(u128::from(self.amount) * passed / self.length().max(1)).unwrap_or(0)
    }

    /// Whether more of its time counts than of `other`'s.
    fn is_denser(&self, other: &Self) -> bool {
        u128::from(self.amount) * other.length() > u128::from(other.amount) * self.length()
    }
}

/// Give the time of each local hour since 1970. Where pieces overlap, only
/// the one with the most counts.
fn once(pieces: impl IntoIterator<Item = Piece>, mut add: impl FnMut(i64, u64)) {
    let mut pieces: Vec<_> = pieces
        .into_iter()
        .filter(|piece| piece.end > piece.start && piece.amount > 0)
        .collect();
    pieces.sort_by_key(|piece| piece.start);
    let mut edges: Vec<_> = pieces.iter().flat_map(|p| [p.start, p.end]).collect();
    edges.sort_unstable();
    edges.dedup();
    let mut waiting = pieces.into_iter().peekable();
    let mut open = Vec::<Piece>::new();
    for edge in edges.windows(2) {
        let (mut from, to) = (edge[0], edge[1]);
        open.retain(|piece| piece.end > from);
        while let Some(piece) = waiting.next_if(|piece| piece.start <= from) {
            open.push(piece);
        }
        let Some(best) = open
            .iter()
            .copied()
            .reduce(|best, piece| if piece.is_denser(&best) { piece } else { best })
        else {
            continue;
        };
        while from < to {
            let hour = local_hour(from, best.offset);
            let next = ((hour + 1) * HOUR - i64::from(best.offset) * MINUTE).min(to);
            add(hour, best.until(next) - best.until(from));
            from = next;
        }
    }
}

fn total(pieces: impl IntoIterator<Item = Piece>) -> u64 {
    let mut total = 0;
    once(pieces, |_, time| total += time);
    total
}

/// What is known about one local hour.
#[derive(Clone, Copy, Default)]
struct Hour {
    friends: u64,
    present: u64,
    messages: u32,
}

/// Everything saved, put together.
pub(super) struct Everything {
    records: Vec<Record>,
    /// The latest answer of each server for each month in UTC. The member's
    /// computers all ask, so answers are never added up.
    text: BTreeMap<(String, String), TextMonth>,
    names: BTreeMap<String, Names>,
    hours: BTreeMap<i64, Hour>,
    /// By local hour, in the order of `TextRoom::quarters`.
    counts: BTreeMap<i64, [u32; 6]>,
}

/// Amounts by server and member.
type ByMember = BTreeMap<(String, Id), u64>;

impl Everything {
    /// `months` are all saved months with their names. `offset` gives the
    /// minutes ahead of UTC here at a time.
    pub(super) fn new(mut months: Vec<(String, Month)>, offset: impl Fn(i64) -> i32) -> Self {
        // The latest name holds.
        months.sort_by(|(a, _), (b, _)| a.cmp(b));
        let mut records = BTreeMap::<Id, Record>::new();
        let mut text = BTreeMap::<(String, String), TextMonth>::new();
        let mut names = BTreeMap::<String, Names>::new();
        for (name, month) in months {
            for (server, newer) in month.names {
                let known = names.entry(server).or_default();
                if !newer.server.is_empty() {
                    known.server = newer.server;
                }
                known.rooms.extend(newer.rooms);
                known.people.extend(newer.people);
            }
            records.extend(month.records);
            for (server, answer) in month.text {
                let key = (server, name.clone());
                if text.get(&key).is_none_or(|known| known.read < answer.read) {
                    text.insert(key, answer);
                }
            }
        }
        let mut hours = BTreeMap::<i64, Hour>::new();
        let stays = || {
            records.values().filter_map(|record| match record {
                Record::Stay(stay) => Some(stay),
                _ => None,
            })
        };
        once(
            stays().map(|stay| Piece::of(&stay.span, stay.with_others)),
            |hour, time| hours.entry(hour).or_default().friends += time,
        );
        once(
            stays().map(|stay| Piece::of(&stay.span, stay.span.length)),
            |hour, time| hours.entry(hour).or_default().present += time,
        );
        let mut counts = BTreeMap::<i64, [u32; 6]>::new();
        for room in text.values().flat_map(|month| month.counts.rooms.values()) {
            for (quarter, sent) in &room.quarters {
                let at = quarter.saturating_mul(QUARTER_HOUR);
                let hour = local_hour(at, offset(at));
                hours.entry(hour).or_default().messages += sent[0];
                for (sum, sent) in counts.entry(hour).or_default().iter_mut().zip(sent) {
                    *sum += sent;
                }
            }
        }
        Self {
            records: records.into_values().collect(),
            text,
            names,
            hours,
            counts,
        }
    }

    /// The months with time with others or messages, oldest first.
    pub(super) fn months(&self) -> Vec<String> {
        let mut months = BTreeMap::<(i32, u32), (u64, u32)>::new();
        for (&hour, sums) in &self.hours {
            if let Some(day) = day_of(hour) {
                let month = months.entry((day.year(), day.month())).or_default();
                month.0 += sums.friends;
                month.1 += sums.messages;
            }
        }
        months
            .into_iter()
            .filter(|(_, (friends, messages))| *friends >= LEAST || *messages > 0)
            .map(|((year, month), _)| format!("{year:04}-{month:02}"))
            .collect()
    }

    /// When recording began.
    fn voice_began(&self) -> Option<NaiveDate> {
        let first = self.records.iter().map(Record::span);
        began(first.min_by_key(|span| span.start)?)
    }

    pub(super) fn voice_from(&self) -> Option<String> {
        self.voice_began().map(|day| day.to_string())
    }

    /// When messages are counted from, if the member has deleted their stats.
    /// Otherwise they are counted from when they joined.
    pub(super) fn text_from(&self, offset: impl Fn(i64) -> i32) -> Option<String> {
        let first = self.text.values().map(|text| text.from).min()?;
        let start = DateTime::from_timestamp_millis(first)?;
        if start.day() == 1 && start.time() == chrono::NaiveTime::MIN {
            return None;
        }
        let local = first + i64::from(offset(first)) * MINUTE;
        Some(
            DateTime::from_timestamp_millis(local)?
                .date_naive()
                .to_string(),
        )
    }

    fn member(&self, (server, id): (String, Id)) -> StatsMember {
        let name = self.names.get(&server).and_then(|n| n.people.get(&id));
        StatsMember {
            name: name.cloned().unwrap_or_default(),
            server,
            id: id.to_string(),
        }
    }

    fn most(&self, amounts: ByMember, least: u64) -> Option<StatsWith> {
        let (member, amount) = amounts
            .into_iter()
            .filter(|(_, amount)| *amount >= least)
            // The first of equals, so that it stays the same.
            .reduce(|best, next| if next.1 > best.1 { next } else { best })?;
        Some(StatsWith {
            member: self.member(member),
            amount,
        })
    }

    fn room(&self, server: &str, room: Id) -> Option<String> {
        self.names.get(server)?.rooms.get(&room).cloned()
    }

    /// The stays that began in a period.
    fn stays(&self, period: Period) -> Vec<&Stay> {
        self.records
            .iter()
            .filter_map(|record| match record {
                Record::Stay(stay) => Some(stay),
                _ => None,
            })
            .filter(|stay| began(&stay.span).is_some_and(|day| period.has(day)))
            .collect()
    }

    /// Work out one period. `now` and `offset` give the member's own day.
    pub(super) fn summary(&self, period: Period, now: i64, offset: i32) -> StatsSummary {
        let mut summary = StatsSummary {
            current: day_of(local_hour(now, offset)).is_some_and(|day| period.has(day)),
            ..StatsSummary::default()
        };
        self.add_hours(period, &mut summary);
        let stays = self.stays(period);
        summary.people = self.people(&stays);
        (summary.talked, summary.heard) = talk(&stays);
        self.add_moments(&stays, &mut summary);
        self.add_streams(period, &mut summary);
        self.add_text(period, &mut summary);
        summary
    }

    /// Everything that comes from adding up hours.
    fn add_hours(&self, period: Period, summary: &mut StatsSummary) {
        let mut days = BTreeMap::<NaiveDate, Hour>::new();
        let mut before = Hour::default();
        let earlier = period.before();
        for (&hour, sums) in &self.hours {
            let Some(day) = day_of(hour) else { continue };
            if earlier.has(day) {
                before.friends += sums.friends;
                before.messages += sums.messages;
            }
            if period.has(day) {
                let total = days.entry(day).or_default();
                total.friends += sums.friends;
                total.present += sums.present;
                total.messages += sums.messages;
            }
        }
        summary.towers = vec![StatsTower::default(); period.towers()];
        let mut friendly = Vec::new();
        for (&day, sums) in &days {
            let alone = sums.present.saturating_sub(sums.friends);
            if let Some(tower) = summary.towers.get_mut(period.tower(day)) {
                tower.friends += sums.friends;
                tower.alone += alone;
                tower.messages += sums.messages;
            }
            summary.friends += sums.friends;
            summary.alone += alone;
            summary.message_days += u32::from(sums.messages > 0);
            if sums.friends >= LEAST {
                friendly.push(day);
            }
        }
        summary.days = u32::try_from(friendly.len()).unwrap_or(u32::MAX);
        summary.streak = streak(&friendly);
        let voice = summary.friends >= LEAST;
        summary.week = vec![[0; 24]; 7];
        for (&hour, sums) in &self.hours {
            let Some(day) = day_of(hour).filter(|day| period.has(*day)) else {
                continue;
            };
            let row = &mut summary.week[day.weekday().num_days_from_monday() as usize];
            let column = usize::try_from((hour - MORNING).rem_euclid(24)).unwrap_or(0);
            row[column] += if voice {
                sums.friends
            } else {
                u64::from(sums.messages)
            };
        }
        let mut sent = [0; 6];
        for (&hour, counts) in &self.counts {
            if day_of(hour).is_some_and(|day| period.has(day)) {
                for (sum, count) in sent.iter_mut().zip(counts) {
                    *sum += count;
                }
            }
        }
        [
            summary.messages,
            summary.words,
            summary.replies,
            summary.files,
            summary.links,
            summary.gifs,
        ] = sent;
        let complete = earlier
            .first()
            .zip(self.voice_began())
            .is_some_and(|(first, began)| began <= first);
        summary.friends_before = (complete && before.friends >= LEAST).then_some(before.friends);
        summary.messages_before = (before.messages > 0).then_some(before.messages);
    }

    /// Everyone in some stays, most time first.
    fn people(&self, stays: &[&Stay]) -> Vec<StatsFriend> {
        let mut people = BTreeMap::<(String, Id), [Vec<Piece>; 2]>::new();
        for stay in stays {
            for (&id, person) in &stay.people {
                let [together, pair] = people.entry((stay.span.server.clone(), id)).or_default();
                together.push(Piece::of(&stay.span, person.together));
                pair.push(Piece::of(&stay.span, person.pair));
            }
        }
        let mut people: Vec<_> = people
            .into_iter()
            .map(|(member, [together, pair])| StatsFriend {
                member: self.member(member),
                together: total(together),
                pair: total(pair),
            })
            .filter(|friend| friend.together >= LEAST)
            .collect();
        people.sort_by_key(|friend| std::cmp::Reverse(friend.together));
        people
    }

    /// The rooms of some stays, most time first, up to one without a name.
    fn rooms(&self, stays: &[&Stay]) -> Vec<StatsRoom> {
        let mut rooms = BTreeMap::<(&str, Id), Vec<Piece>>::new();
        for stay in stays {
            rooms
                .entry((&stay.span.server, stay.span.room))
                .or_default()
                .push(Piece::of(&stay.span, stay.with_others));
        }
        let mut rooms: Vec<_> = rooms
            .into_iter()
            .map(|(room, pieces)| (room, total(pieces)))
            .filter(|(_, time)| *time >= LEAST)
            .collect();
        rooms.sort_by_key(|(_, time)| std::cmp::Reverse(*time));
        rooms
            .into_iter()
            .map_while(|((server, room), time)| {
                Some(StatsRoom {
                    name: self.room(server, room)?,
                    server: self.names.get(server)?.server.clone(),
                    time,
                })
            })
            .collect()
    }

    fn add_moments(&self, stays: &[&Stay], summary: &mut StatsSummary) {
        summary.night = longest_night(stays);
        // The first of equals.
        let fullest = stays
            .iter()
            .filter(|stay| stay.most_people > 1)
            .reduce(|a, b| if b.most_people > a.most_people { b } else { a });
        summary.fullest = fullest.and_then(|stay| self.moment(stay, u64::from(stay.most_people)));
        let speech = stays
            .iter()
            .filter(|stay| stay.longest_turn >= 1000)
            .reduce(|a, b| {
                if b.longest_turn > a.longest_turn {
                    b
                } else {
                    a
                }
            });
        summary.speech = speech.and_then(|stay| self.moment(stay, stay.longest_turn));
        summary.home = self.rooms(stays).into_iter().next();
        for stay in stays {
            summary.last_out += u32::from(stay.last);
            // Nobody else came, so there was nobody to be before.
            summary.first_in += u32::from(stay.first && stay.with_others > 0);
        }
    }

    fn moment(&self, stay: &Stay, amount: u64) -> Option<StatsMoment> {
        Some(StatsMoment {
            amount,
            day: began(&stay.span)?.to_string(),
            last_day: None,
            until: None,
            room: self.room(&stay.span.server, stay.span.room),
        })
    }

    fn add_streams(&self, period: Period, summary: &mut StatsSummary) {
        let mut shared = Vec::new();
        let mut watched = BTreeMap::<(String, Id), Vec<Piece>>::new();
        for record in &self.records {
            let span = record.span();
            if !began(span).is_some_and(|day| period.has(day)) {
                continue;
            }
            let piece = Piece::of(span, span.length);
            match record {
                Record::Stay(_) => {}
                Record::Share(share) => {
                    summary.most_viewers = summary.most_viewers.max(share.most_viewers);
                    shared.push(piece);
                }
                Record::Watch(watch) => watched
                    .entry((span.server.clone(), watch.person))
                    .or_default()
                    .push(piece),
            }
        }
        summary.shared = total(shared);
        let mut days = BTreeMap::<Option<NaiveDate>, u64>::new();
        // Watching two at once is still one evening.
        once(watched.values().flatten().copied(), |hour, time| {
            *days.entry(day_of(hour)).or_default() += time;
            summary.watched += time;
        });
        let watched_days = days.values().filter(|time| **time >= LEAST).count();
        summary.watched_days = u32::try_from(watched_days).unwrap_or(u32::MAX);
        let times = watched
            .into_iter()
            .map(|(member, pieces)| (member, total(pieces)))
            .collect();
        summary.favourite = self.most(times, LEAST);
    }

    /// Reactions and replies. Servers count them by month in UTC.
    fn add_text(&self, period: Period, summary: &mut StatsSummary) {
        let mut emoji = BTreeMap::<(String, Option<String>), u32>::new();
        let (mut fans, mut cheered, mut replies) =
            (ByMember::new(), ByMember::new(), ByMember::new());
        for ((server, month), text) in &self.text {
            if !period.has_month(month) {
                continue;
            }
            let counts = &text.counts;
            for (key, used) in &counts.given.emoji {
                let key = match &used.name {
                    Some(name) => (name.clone(), Some(server.clone())),
                    None => (key.clone(), None),
                };
                *emoji.entry(key).or_default() += used.count;
            }
            let add = |sums: &mut ByMember, counts: &BTreeMap<Id, u32>| {
                for (&id, &count) in counts {
                    *sums.entry((server.clone(), id)).or_default() += u64::from(count);
                }
            };
            add(&mut fans, &counts.received.people);
            add(&mut cheered, &counts.given.people);
            add(&mut replies, &counts.replied_to);
            add(&mut replies, &counts.replied_by);
            summary.loved.extend(counts.top.iter().filter_map(|top| {
                let room = counts.rooms.get(&top.room);
                let direct = room.is_some_and(|room| room.kind == TextRoomKind::Direct);
                let name = match room.and_then(|room| room.person) {
                    Some(person) => self.names.get(server)?.people.get(&person).cloned(),
                    None => self.room(server, top.room),
                };
                Some(StatsMessage {
                    server: server.clone(),
                    channel: top.room.to_string(),
                    id: top.id.to_string(),
                    name: name?,
                    direct,
                    at: i64::try_from(top.id.timestamp_ms()).ok()?,
                    reactions: top.reactions,
                })
            }));
        }
        summary
            .loved
            .sort_by_key(|message| std::cmp::Reverse((message.reactions, message.at)));
        summary.loved.truncate(MOST_LOVED);
        summary.emoji = emoji
            .into_iter()
            .map(|((text, server), count)| StatsEmoji {
                text,
                server,
                count,
            })
            .collect();
        summary
            .emoji
            .sort_by_key(|emoji| std::cmp::Reverse(emoji.count));
        summary.emoji.truncate(EMOJI);
        summary.fan = self.most(fans, 1);
        summary.cheered = self.most(cheered, 1);
        summary.reply_buddy = self.most(replies, 1);
    }
}

/// How long the member and everyone else talked.
fn talk(stays: &[&Stay]) -> (u64, u64) {
    let talked = total(stays.iter().map(|stay| Piece::of(&stay.span, stay.talked)));
    // Several can talk at once, so this can be longer than the stay. The time
    // of every member still counts once.
    let mut heard = BTreeMap::<(&str, Id), Vec<Piece>>::new();
    for stay in stays {
        for (&id, person) in &stay.people {
            heard
                .entry((&stay.span.server, id))
                .or_default()
                .push(Piece::of(&stay.span, person.heard));
        }
    }
    (talked, heard.into_values().map(total).sum())
}

/// The most days in a row. `days` are in order.
fn streak(days: &[NaiveDate]) -> Option<StatsMoment> {
    let mut best: Option<(NaiveDate, NaiveDate, u64)> = None;
    let mut now: Option<(NaiveDate, NaiveDate, u64)> = None;
    for &day in days {
        now = Some(match now {
            Some((first, last, length)) if last.succ_opt() == Some(day) => (first, day, length + 1),
            _ => (day, day, 1),
        });
        if now.map(|run| run.2) > best.map(|run| run.2) {
            best = now;
        }
    }
    let (first, last, length) = best.filter(|run| run.2 > 1)?;
    Some(StatsMoment {
        amount: length,
        day: first.to_string(),
        last_day: Some(last.to_string()),
        until: None,
        room: None,
    })
}

/// Stays with less than an hour between them, in order.
struct Evening<'a> {
    stays: Vec<&'a Stay>,
    /// Milliseconds with others.
    time: u64,
}

impl Evening<'_> {
    /// Minutes after midnight when it began and ended.
    fn clock(&self) -> Option<(u16, u16)> {
        let minute = |at: i64, offset: i32| {
            let minute = at.saturating_add(i64::from(offset) * MINUTE) / MINUTE;
            u16::try_from(minute.rem_euclid(24 * 60)).ok()
        };
        let first = &self.stays.first()?.span;
        let last = &self.stays.iter().max_by_key(|stay| stay.span.end)?.span;
        Some((
            minute(first.start, first.offset)?,
            minute(last.end, last.offset)?,
        ))
    }
}

/// Every evening with others.
fn evenings<'a>(stays: &[&'a Stay]) -> Vec<Evening<'a>> {
    let mut stays: Vec<_> = stays
        .iter()
        .copied()
        .filter(|stay| stay.with_others > 0)
        .collect();
    stays.sort_by_key(|stay| stay.span.start);
    let mut evenings = Vec::<Evening>::new();
    let mut until = i64::MIN;
    for stay in stays {
        if evenings.is_empty() || stay.span.start.saturating_sub(until) > SAME_EVENING {
            evenings.push(Evening {
                stays: Vec::new(),
                time: 0,
            });
            until = i64::MIN;
        }
        until = until.max(stay.span.end);
        if let Some(evening) = evenings.last_mut() {
            evening.stays.push(stay);
        }
    }
    for evening in &mut evenings {
        let pieces = evening.stays.iter();
        evening.time = total(pieces.map(|stay| Piece::of(&stay.span, stay.with_others)));
    }
    evenings.retain(|evening| evening.time >= LEAST);
    evenings
}

/// The first of equals.
fn longest<'a>(evenings: impl IntoIterator<Item = Evening<'a>>) -> Option<Evening<'a>> {
    let evenings = evenings.into_iter();
    evenings.reduce(|a, b| if b.time > a.time { b } else { a })
}

fn longest_night(stays: &[&Stay]) -> Option<StatsMoment> {
    let night = longest(evenings(stays))?;
    Some(StatsMoment {
        amount: night.time,
        day: began(&night.stays.first()?.span)?.to_string(),
        last_day: None,
        until: night.clock().map(|(_, until)| until),
        room: None,
    })
}

/// Months that are damaged and would be missed in `period`. One that is not
/// among `months` is always missed: the member cannot go there.
pub(super) fn missed(
    damaged: &BTreeSet<String>,
    months: &[String],
    period: Option<Period>,
) -> bool {
    damaged
        .iter()
        .any(|month| period.is_none_or(|p| p.has_month(month)) || !months.contains(month))
}

pub(super) mod review;
mod year;

#[cfg(test)]
mod tests;
