//! When an app's rounds start and end.
//!
//! A round is named by the date it starts in the round's own time zone. The
//! zone data comes with the server, so every operating system agrees.

use jiff::{
    Timestamp,
    civil::{Date, Time, Weekday},
    tz::{AmbiguousOffset, TimeZone, TimeZoneDatabase},
};

/// How often rounds start, and when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Rounds {
    /// Only on this day of the week. `None` starts one every day.
    pub weekday: Option<Weekday>,
    pub at: Time,
    pub zone: TimeZone,
}

/// One round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Round {
    pub day: Date,
    pub opens: i64,
    pub closes: i64,
}

/// The zone an author names, such as `Europe/Oslo`.
pub(crate) fn zone(name: &str) -> Option<TimeZone> {
    TimeZoneDatabase::bundled().get(name).ok()
}

/// A date written as `2026-12-29`, and no other way.
pub(crate) fn date(text: &str) -> Option<Date> {
    let day: Date = text.parse().ok()?;
    ((1900..=2200).contains(&day.year()) && day.to_string() == text).then_some(day)
}

impl Rounds {
    /// Days from one round to the next.
    pub fn span(&self) -> i32 {
        if self.weekday.is_some() { 7 } else { 1 }
    }

    /// Whether a round starts on `day`.
    pub fn starts_on(&self, day: Date) -> bool {
        self.weekday.is_none_or(|weekday| day.weekday() == weekday)
    }

    /// The round that starts on `day`.
    pub fn round(&self, day: Date) -> Round {
        Round {
            day,
            opens: self.start(day),
            closes: self.start(shift(day, self.span())),
        }
    }

    /// The round that is open at `now`, in milliseconds.
    pub fn open_at(&self, now: i64) -> Round {
        let local = Timestamp::from_millisecond(now).map_or(Date::constant(1970, 1, 1), |at| {
            self.zone.to_datetime(at).date()
        });
        // From the day after, so a clock that goes back over midnight or
        // skips a whole day still finds the newest round that has started.
        let mut day = shift(local, 1);
        // At most a day for the time of day, one more for the zone, and a week.
        for _ in 0..10 {
            if self.starts_on(day) && self.start(day) <= now {
                break;
            }
            day = shift(day, -1);
        }
        self.round(day)
    }

    /// When the round of `day` starts. A time the clocks skip that day moves
    /// to the next one that exists, and one that comes twice counts first.
    fn start(&self, day: Date) -> i64 {
        let at = self.zone.to_ambiguous_timestamp(day.to_datetime(self.at));
        let gap = matches!(at.offset(), AmbiguousOffset::Gap { .. });
        let Ok(before) = at.earlier() else {
            return i64::MAX;
        };
        if !gap {
            return before.as_millisecond();
        }
        // In a gap, `earlier` is just before the clocks change.
        self.zone
            .following(before)
            .next()
            .map_or(before, |change| change.timestamp())
            .as_millisecond()
    }
}

/// `day` moved by `days`. The dates used here are far from the ends of time.
pub(crate) fn shift(day: Date, days: i32) -> Date {
    day.saturating_add(jiff::Span::new().days(days))
}

#[cfg(test)]
mod tests {
    use super::{Rounds, date, zone};
    use jiff::{Timestamp, civil::Weekday};

    fn rounds(weekday: Option<Weekday>, at: &str, name: &str) -> Rounds {
        Rounds {
            weekday,
            at: at.parse().unwrap(),
            zone: zone(name).unwrap(),
        }
    }

    fn ms(text: &str) -> i64 {
        text.parse::<Timestamp>().unwrap().as_millisecond()
    }

    #[test]
    fn a_daily_round_follows_its_own_zone_through_the_year() {
        let krillion = rounds(None, "00:00", "America/New_York");
        let winter = krillion.open_at(ms("2026-12-29T12:00:00+01:00"));
        assert_eq!(winter.day.to_string(), "2026-12-29");
        assert_eq!(winter.opens, ms("2026-12-29T06:00:00+01:00"));
        assert_eq!(winter.closes, ms("2026-12-30T06:00:00+01:00"));
        // The last millisecond belongs to the round that closes.
        assert_eq!(krillion.open_at(winter.closes - 1), winter);
        assert_eq!(
            krillion.open_at(winter.closes).day.to_string(),
            "2026-12-30"
        );
        // American clocks change before European ones.
        let spring = krillion.open_at(ms("2027-03-20T12:00:00+01:00"));
        assert_eq!(spring.opens, ms("2027-03-20T05:00:00+01:00"));
    }

    #[test]
    fn a_weekly_round_starts_on_its_day() {
        let film = rounds(Some(Weekday::Monday), "18:00", "Europe/Oslo");
        let round = film.open_at(ms("2026-12-28T17:59:59+01:00"));
        assert_eq!(round.day.to_string(), "2026-12-21");
        assert_eq!(round.closes, ms("2026-12-28T18:00:00+01:00"));
        assert_eq!(film.open_at(round.closes).day.to_string(), "2026-12-28");
        assert!(!film.starts_on(date("2026-12-29").unwrap()));
    }

    #[test]
    fn a_time_the_clocks_skip_moves_to_the_next_that_exists() {
        let night = rounds(None, "02:30", "Europe/Oslo");
        let day = night.round(date("2027-03-28").unwrap());
        assert_eq!(day.opens, ms("2027-03-28T03:00:00+02:00"));
        assert_eq!(night.open_at(day.opens - 1).closes, day.opens);
        assert_eq!(night.open_at(day.opens), day);
    }

    #[test]
    fn a_time_that_comes_twice_counts_the_first_time() {
        let night = rounds(None, "02:30", "Europe/Oslo");
        let day = night.round(date("2026-10-25").unwrap());
        assert_eq!(day.opens, ms("2026-10-25T02:30:00+02:00"));
        // The second 02:30 is an hour into the same round.
        assert_eq!(night.open_at(day.opens + 3_600_000), day);
    }

    #[test]
    fn every_moment_belongs_to_exactly_one_round() {
        // Zones with odd changes: half an hour, at midnight, and a lost day.
        for (name, from) in [
            ("Australia/Lord_Howe", "2026-03-25T00:00:00Z"),
            ("America/Havana", "2026-10-25T00:00:00Z"),
            ("America/Havana", "2026-03-01T00:00:00Z"),
            ("Pacific/Apia", "2011-12-20T00:00:00Z"),
        ] {
            for weekday in [None, Some(Weekday::Friday)] {
                for at in ["00:00", "00:30", "23:59"] {
                    let rounds = rounds(weekday, at, name);
                    let start = ms(from);
                    let mut last = rounds.open_at(start);
                    for step in 0..(20 * 48) {
                        let now = start + step * 1_800_000;
                        let round = rounds.open_at(now);
                        assert!(
                            round.opens <= now && now < round.closes,
                            "{name} {at} {now}: {round:?}"
                        );
                        assert!(round.day >= last.day);
                        last = round;
                    }
                }
            }
        }
    }

    #[test]
    fn only_real_dates_in_one_form_count() {
        assert!(date("2028-02-29").is_some());
        for wrong in ["2027-02-29", "20271229", "2026-1-2", "9999-12-31", "", "x"] {
            assert!(date(wrong).is_none(), "{wrong}");
        }
        assert!(zone("Norway/Stavanger").is_none());
    }
}
