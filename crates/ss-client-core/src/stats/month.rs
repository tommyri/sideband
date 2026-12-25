//! One calendar month of records, as saved on this computer.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

use serde::{Deserialize, Serialize};
use ss_core::Id;

use super::{Entry, Names, Record};

const VERSION: u32 = 1;

/// Why saved records could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum MonthError {
    /// Not a month of records.
    #[error("the saved stats are damaged")]
    Damaged,
    /// Written by a newer Sideband. Leave the file alone.
    #[error("the saved stats are from a newer version of Sideband")]
    Newer,
}

/// The records that started in one month, in the member's local time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Month {
    version: u32,
    /// Goes up with every change.
    pub revision: u64,
    /// By canonical server address.
    pub names: BTreeMap<String, Names>,
    /// By ID, so in the order they started.
    #[serde(with = "records")]
    pub records: BTreeMap<Id, Record>,
}

impl Default for Month {
    fn default() -> Self {
        Self {
            version: VERSION,
            revision: 0,
            names: BTreeMap::new(),
            records: BTreeMap::new(),
        }
    }
}

impl Month {
    /// Read a saved month.
    pub fn parse(bytes: &[u8]) -> Result<Self, MonthError> {
        #[derive(Deserialize)]
        struct Version {
            version: u32,
        }
        let Version { version } = serde_json::from_slice(bytes).map_err(|_| MonthError::Damaged)?;
        if version > VERSION {
            return Err(MonthError::Newer);
        }
        serde_json::from_slice(bytes).map_err(|_| MonthError::Damaged)
    }

    /// The saved form.
    pub fn to_bytes(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec(self)
    }

    /// Add a record, or replace an earlier version of it. Saving the same
    /// records again after a failure changes nothing.
    pub fn save(&mut self, entry: Entry) {
        self.names
            .entry(entry.record.span().server.clone())
            .or_default()
            .update(entry.names);
        self.records.insert(entry.record.span().id, entry.record);
        self.revision += 1;
    }

    /// Forget every record that began before `cleared`, and the names only
    /// they used. Returns whether anything went. The revision stays: every
    /// computer that has the same version and clears it gets the same result.
    pub fn clear(&mut self, cleared: i64) -> bool {
        let before = self.records.len();
        self.records
            .retain(|_, record| record.span().start >= cleared);
        if self.records.len() == before {
            return false;
        }
        let mut used = BTreeMap::<&str, BTreeSet<Id>>::new();
        for record in self.records.values() {
            let ids = used.entry(&record.span().server).or_default();
            ids.insert(record.span().room);
            ids.extend(record.people());
        }
        self.names.retain(|server, names| {
            let Some(ids) = used.get(server.as_str()) else {
                return false;
            };
            names.rooms.retain(|id, _| ids.contains(id));
            names.people.retain(|id, _| ids.contains(id));
            true
        });
        true
    }

    /// Take back records of this same part that this computer has lost, such
    /// as after its file was damaged. The result is then newer than both.
    /// Returns whether anything changed.
    pub fn restore(&mut self, saved: Self) -> bool {
        let newer = |id: &Id, record: &Record| {
            self.records
                .get(id)
                .is_some_and(|kept| kept.span().end >= record.span().end)
        };
        let complete = saved.records.iter().all(|(id, record)| newer(id, record));
        if *self == saved || (complete && self.revision > saved.revision) {
            return false;
        }
        self.revision = self.revision.max(saved.revision) + 1;
        for (server, names) in saved.names {
            let mut names = names;
            if let Some(newer) = self.names.remove(&server) {
                names.update(newer);
            }
            self.names.insert(server, names);
        }
        for (id, record) in saved.records {
            let newer = self
                .records
                .get(&id)
                .is_some_and(|kept| kept.span().end >= record.span().end);
            if !newer {
                self.records.insert(id, record);
            }
        }
        true
    }
}

/// Saved as a list: the ID is part of each record.
mod records {
    use super::{BTreeMap, Deserialize, Id, Record};
    use serde::{Deserializer, Serializer};

    pub fn serialize<S: Serializer>(
        records: &BTreeMap<Id, Record>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(records.values())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<BTreeMap<Id, Record>, D::Error> {
        Ok(Vec::<Record>::deserialize(deserializer)?
            .into_iter()
            .map(|record| (record.span().id, record))
            .collect())
    }
}

/// A calendar month, such as `2027-01`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MonthName {
    year: i64,
    month: i64,
}

impl MonthName {
    /// The local month at `at` Unix milliseconds, `offset` minutes ahead of UTC.
    pub(super) fn at(at: i64, offset: i32) -> Self {
        let local = at.saturating_add(i64::from(offset) * 60_000);
        // Days since 1 March of year 0, in 400-year eras. March comes first so
        // that a leap day ends its year.
        let days = local.div_euclid(86_400_000) + 719_468;
        let era = days.div_euclid(146_097);
        let day = days.rem_euclid(146_097);
        let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
        let day_of_year = day - (365 * year + year / 4 - year / 100);
        let from_march = (5 * day_of_year + 2) / 153;
        let month = if from_march < 10 {
            from_march + 3
        } else {
            from_march - 9
        };
        Self {
            year: era * 400 + year + i64::from(month <= 2),
            month,
        }
    }
}

impl fmt::Display for MonthName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}", self.year, self.month)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months_follow_local_time_and_leap_years() {
        for (at, offset, month) in [
            (0, 0, "1970-01"),
            (-1, 0, "1969-12"),
            // 31 December 2026, 23:30 UTC.
            (1_798_759_800_000, 0, "2026-12"),
            (1_798_759_800_000, 60, "2027-01"),
            (1_798_759_800_000, -480, "2026-12"),
            // 29 February and 1 March 2028.
            (1_835_438_400_000, 0, "2028-02"),
            (1_835_481_600_000, 0, "2028-03"),
            // 1 March 2100, which has no leap day.
            (4_107_542_400_000, 0, "2100-03"),
            (4_107_542_399_999, 0, "2100-02"),
        ] {
            assert_eq!(MonthName::at(at, offset).to_string(), month, "{at}");
        }
    }

    fn share(at: i64, server: &str, room: u8) -> Entry {
        use crate::stats::{Share, Shared, Span};
        let id = |n: u8| Id::from_bytes([n; 16]);
        Entry {
            profile: "primary".into(),
            names: Names {
                server: server.into(),
                rooms: [(id(room), format!("Room {room}"))].into(),
                people: BTreeMap::new(),
            },
            record: Record::Share(Share {
                span: Span {
                    id: id(u8::try_from(at).unwrap()),
                    server: server.into(),
                    room: id(room),
                    start: at,
                    end: at + 1,
                    offset: 0,
                    length: 1,
                },
                source: Shared::Screen,
                most_viewers: 0,
            }),
        }
    }

    #[test]
    fn clearing_also_forgets_names_only_the_old_records_used() {
        let mut month = Month::default();
        for entry in [share(1, "a", 1), share(2, "b", 1), share(3, "b", 2)] {
            month.save(entry);
        }
        assert!(!month.clear(1));
        assert!(month.clear(3));
        assert!(!month.clear(3));
        let mut expected = Month::default();
        expected.save(share(3, "b", 2));
        expected.revision = 3;
        assert_eq!(month, expected);
    }

    #[test]
    fn a_damaged_month_gets_its_records_back() {
        let mut saved = Month::default();
        for entry in [share(1, "a", 1), share(2, "a", 2)] {
            saved.save(entry);
        }
        let mut longer = share(2, "a", 2);
        longer.record.span_mut().end = 9;
        let mut month = Month::default();
        month.save(longer.clone());
        assert!(month.restore(saved.clone()));
        assert!(!month.restore(saved));
        assert_eq!(month.revision, 3);
        assert_eq!(month.records.len(), 2);
        assert_eq!(
            month.records.values().last(),
            Some(&longer.record),
            "the later version is kept"
        );
        assert_eq!(month.names["a"].rooms.len(), 2);
    }

    #[test]
    fn a_newer_file_is_told_apart_from_a_damaged_one() {
        let saved = Month::default().to_bytes().unwrap();
        assert_eq!(Month::parse(&saved), Ok(Month::default()));
        assert_eq!(
            Month::parse(br#"{"version":2,"records":"other"}"#),
            Err(MonthError::Newer)
        );
        for damaged in [&b""[..], b"{}", b"null", &saved[..saved.len() - 1]] {
            assert_eq!(Month::parse(damaged), Err(MonthError::Damaged));
        }
    }
}
