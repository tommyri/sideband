//! What the year in review tells on top of a summary: the year month by month
//! and day by day.

use super::{
    Everything, HOUR, LEAST, MINUTE, MORNING, Period, StatsMember, StatsRoom, day_of, evenings,
};
use chrono::Datelike;
use serde::Serialize;
use ss_client_core::stats::Stay;
use ts_rs::TS;

const ROOMS: usize = 4;

/// Time talking in one month.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct StatsTalk {
    #[ts(type = "number")]
    own: u64,
    #[ts(type = "number")]
    heard: u64,
}

/// More about a whole year.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct StatsYear {
    /// Who was there the most in each month.
    people: Vec<Option<StatsMember>>,
    /// Milliseconds with others for each day.
    #[ts(type = "number[]")]
    days: Vec<u64>,
    /// The rooms with the most time.
    rooms: Vec<StatsRoom>,
    /// For each month.
    talk: Vec<StatsTalk>,
    /// When the night that went on the longest ended, in minutes after
    /// midnight.
    latest: Option<u16>,
}

impl Everything {
    /// `stays` are those of `period`, a whole year.
    pub(super) fn year(&self, period: Period, stays: &[&Stay]) -> StatsYear {
        let mut months = vec![Vec::new(); 12];
        for &stay in stays {
            if let Some(day) = super::began(&stay.span) {
                months[day.month0() as usize].push(stay);
            }
        }
        let first = period.first();
        let length = first
            .zip(period.end())
            .map_or(365, |(first, end)| (end - first).num_days());
        let mut days = vec![0; usize::try_from(length).unwrap_or(365)];
        for (&hour, sums) in &self.hours {
            if let Some(day) = day_of(hour).filter(|day| period.has(*day)) {
                days[day.ordinal0() as usize] += sums.friends;
            }
        }
        let mut rooms = self.rooms(stays);
        rooms.truncate(ROOMS);
        StatsYear {
            people: months
                .iter()
                .map(|stays| Some(self.people(stays).into_iter().next()?.member))
                .collect(),
            days: days
                .into_iter()
                .map(|time| if time < LEAST { 0 } else { time })
                .collect(),
            rooms,
            talk: months
                .iter()
                .map(|stays| {
                    let (own, heard) = super::talk(stays);
                    StatsTalk { own, heard }
                })
                .collect(),
            latest: latest(stays),
        }
    }
}

/// One that went on past the next morning is later than all others.
fn latest(stays: &[&Stay]) -> Option<u16> {
    let nights = evenings(stays).into_iter().filter_map(|night| {
        let first = &night.stays.first()?.span;
        let start = super::local_hour(first.start, first.offset) - MORNING;
        let last = &night.stays.iter().max_by_key(|stay| stay.span.end)?.span;
        let end = last.end.saturating_add(i64::from(last.offset) * MINUTE);
        let morning = (start.div_euclid(24) * 24 + MORNING) * HOUR;
        Some((end - morning, night.clock()?.1))
    });
    nights.max().map(|(_, until)| until)
}
