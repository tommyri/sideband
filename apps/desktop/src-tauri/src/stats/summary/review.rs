//! The half-year review and the year in review: a period as a story, and what
//! kind of member this is. January to June 2027 was practice for the years.

use super::{
    Everything, HOUR, Period, Piece, StatsMember, StatsSummary, day_of, evenings, local_hour,
    longest, total, year::StatsYear,
};
use chrono::{Datelike, NaiveDate};
use serde::Serialize;
use ss_client_core::stats::Stay;
use ss_core::Id;
use std::collections::BTreeMap;
use ts_rs::TS;

/// The first year with a review, and the only one with a half-year review.
const FIRST: i32 = 2027;
/// Home offers a review for this long after its period.
const OFFERED: chrono::Months = chrono::Months::new(1);
/// Members by name on the longest night.
const NAMED: usize = 3;
/// With less than this in voice, the rules about voice say nothing.
const ENOUGH: u64 = 10 * HOUR.unsigned_abs();
const ENOUGH_EVENINGS: usize = 10;
const ENOUGH_TIMES: u32 = 5;

/// What stands out about a member.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub enum StatsTraitKind {
    NightOwl,
    EarlyBird,
    Host,
    LastOut,
    Storyteller,
    Listener,
    Showrunner,
    Regular,
    Wordsmith,
}

/// One trait and the numbers behind it: `amount` out of `of`, which are
/// milliseconds, evenings or days. For a wordsmith they are messages and
/// milliseconds with others.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct StatsTrait {
    kind: StatsTraitKind,
    #[ts(type = "number")]
    amount: u64,
    #[ts(type = "number")]
    of: u64,
}

/// More about the longest night.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct StatsNight {
    /// Minutes after midnight.
    from: u16,
    until: u16,
    /// Those who were there the longest.
    people: Vec<StatsMember>,
    others: u32,
}

/// January to June, or a whole year.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct StatsReview {
    /// Such as `2027` or `2027-H1`.
    period: String,
    /// Such as `2027-01`, or later for someone who was new.
    first_month: String,
    last_month: String,
    /// The first day in voice, if that was later.
    voice_from: Option<String>,
    /// Something in it could not be read.
    pub(in crate::stats) missed: bool,
    summary: StatsSummary,
    night: Option<StatsNight>,
    /// Strongest first. Empty when none fits clearly.
    traits: Vec<StatsTrait>,
    /// More about a whole year.
    year: Option<StatsYear>,
}

impl StatsReview {
    /// Not all of the time before is known, so there is nothing to compare.
    pub(in crate::stats) const fn forget_before(&mut self) {
        self.summary.friends_before = None;
    }
}

/// The first day of a review, and the first when Home no longer offers it.
fn told(period: Period) -> Option<(NaiveDate, NaiveDate)> {
    let end = period.end()?;
    let from = if period.is_year() && period.year >= FIRST {
        // Before the holidays. The last days are added as they come.
        NaiveDate::from_ymd_opt(period.year, 12, 15)?
    } else if period.year == FIRST && period.months == (1, 6) {
        end
    } else {
        return None;
    };
    Some((from, end.checked_add_months(OFFERED)?))
}

pub(in crate::stats) fn is_open(period: Period, now: i64, offset: i32) -> bool {
    told(period)
        .zip(day_of(local_hour(now, offset)))
        .is_some_and(|((from, _), today)| today >= from)
}

/// The period that Home offers a review of.
pub(in crate::stats) fn offered(now: i64, offset: i32) -> Option<Period> {
    let today = day_of(local_hour(now, offset))?;
    let year = |year| Period {
        year,
        months: (1, 12),
    };
    let half = Period {
        year: FIRST,
        months: (1, 6),
    };
    [half, year(today.year()), year(today.year() - 1)]
        .into_iter()
        .find(|period| told(*period).is_some_and(|(from, until)| (from..until).contains(&today)))
}

/// How far over its limit a share is, if it is.
#[allow(clippy::cast_precision_loss, reason = "compares shares")]
fn strength(amount: u64, of: u64, least: f64) -> Option<f64> {
    let strength = amount as f64 / of.max(1) as f64 / least;
    (strength >= 1.0).then_some(strength)
}

impl Everything {
    /// `None` when there is nothing in the period.
    pub(in crate::stats) fn review(
        &self,
        period: Period,
        now: i64,
        offset: i32,
    ) -> Option<StatsReview> {
        let months = self.months();
        if !months.iter().any(|month| period.has_month(month)) {
            return None;
        }
        let start = period.first()?;
        let first_month = months
            .first()
            .filter(|month| period.has_month(month))
            .cloned()
            .unwrap_or_else(|| start.format("%Y-%m").to_string());
        let told = Period::parse(&first_month)?.first()?;
        let summary = self.summary(period, now, offset);
        let stays = self.stays(period);
        Some(StatsReview {
            period: period.to_string(),
            voice_from: self
                .voice_began()
                .filter(|began| *began > told && period.has(*began))
                .map(|began| began.to_string()),
            first_month,
            last_month: period.end()?.pred_opt()?.format("%Y-%m").to_string(),
            missed: false,
            night: self.night(&stays),
            traits: self.traits(period, &stays, &summary, day_of(local_hour(now, offset))?),
            year: period.is_year().then(|| self.year(period, &stays)),
            summary,
        })
    }

    fn night(&self, stays: &[&Stay]) -> Option<StatsNight> {
        let night = longest(evenings(stays))?;
        let (from, until) = night.clock()?;
        let mut people = BTreeMap::<(String, Id), Vec<Piece>>::new();
        for stay in &night.stays {
            for (&id, person) in &stay.people {
                people
                    .entry((stay.span.server.clone(), id))
                    .or_default()
                    .push(Piece::of(&stay.span, person.together));
            }
        }
        let mut people: Vec<_> = people
            .into_iter()
            .map(|(member, pieces)| (member, total(pieces)))
            .collect();
        people.sort_by_key(|(_, time)| std::cmp::Reverse(*time));
        let others = people.len().saturating_sub(NAMED);
        people.truncate(NAMED);
        Some(StatsNight {
            from,
            until,
            people: people.into_iter().map(|(id, _)| self.member(id)).collect(),
            others: u32::try_from(others).unwrap_or(u32::MAX),
        })
    }

    /// Time with others between two hours of the day.
    fn between(&self, period: Period, hours: std::ops::Range<i64>) -> u64 {
        self.hours
            .iter()
            .filter(|(hour, _)| hours.contains(&hour.rem_euclid(24)))
            .filter(|(hour, _)| day_of(**hour).is_some_and(|day| period.has(day)))
            .map(|(_, sums)| sums.friends)
            .sum()
    }

    fn traits(
        &self,
        period: Period,
        stays: &[&Stay],
        summary: &StatsSummary,
        today: NaiveDate,
    ) -> Vec<StatsTrait> {
        use StatsTraitKind::{
            EarlyBird, Host, LastOut, Listener, NightOwl, Regular, Showrunner, Storyteller,
            Wordsmith,
        };
        let friends = summary.friends;
        let mut found = Vec::new();
        let mut add = |kind, amount, of, strength: Option<f64>| {
            found.extend(strength.map(|strength| (strength, StatsTrait { kind, amount, of })));
        };
        if friends < ENOUGH {
            // Hundreds of messages for every hour of talk.
            let messages = u64::from(summary.messages);
            let strength = (messages >= 500).then_some(1.0);
            add(Wordsmith, messages, friends, strength);
        }
        let evenings = evenings(stays).len();
        if friends >= ENOUGH && evenings >= ENOUGH_EVENINGS {
            let night = self.between(period, 0..6);
            add(NightOwl, night, friends, strength(night, friends, 0.25));
            let morning = self.between(period, 6..12);
            add(
                EarlyBird,
                morning,
                friends,
                strength(morning, friends, 0.25),
            );
            let evenings = evenings as u64;
            for (kind, times) in [(Host, summary.first_in), (LastOut, summary.last_out)] {
                if times >= ENOUGH_TIMES {
                    let times = u64::from(times).min(evenings);
                    add(kind, times, evenings, strength(times, evenings, 0.3));
                }
            }
            let talk = summary.talked + summary.heard;
            if talk >= ENOUGH / 10 {
                // In a room of four, a fair share is a quarter.
                let together: u64 = summary.people.iter().map(|friend| friend.together).sum();
                let fair = talk.saturating_mul(friends) / (friends + together).max(1);
                let much = strength(summary.talked, fair, 1.5);
                add(Storyteller, summary.talked, talk, much);
                add(
                    Listener,
                    summary.talked,
                    talk,
                    strength(fair, summary.talked, 2.0),
                );
            }
            if summary.shared >= ENOUGH / 2 {
                let much = strength(summary.shared, friends, 0.2);
                add(Showrunner, summary.shared, friends, much);
            }
            if let Some(length) = self.recorded_days(period, today) {
                let days = u64::from(summary.days);
                add(Regular, days, length, strength(days, length, 0.6));
            }
        }
        found.sort_by(|(a, _), (b, _)| b.total_cmp(a));
        found.into_iter().map(|(_, found)| found).collect()
    }

    /// Days in the period since recording began, up to `today`.
    fn recorded_days(&self, period: Period, today: NaiveDate) -> Option<u64> {
        let from: NaiveDate = period.first()?.max(self.voice_began()?);
        let end = period.end()?.min(today.succ_opt()?);
        let days = end.signed_duration_since(from).num_days();
        u64::try_from(days).ok().filter(|days| *days > 0)
    }
}
