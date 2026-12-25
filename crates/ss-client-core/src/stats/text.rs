//! A member's text activity on one server in one month, as that server counted
//! it. The server has the messages, so it can count again and also knows the
//! time before stats existed. Every computer can ask: the latest answer for a
//! month holds, and answers are never added together.

use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
};

use serde::{Deserialize, Serialize};
use ss_core::Id;

use super::month::MonthName;

const HOUR: i64 = 60 * 60 * 1000;
/// How old an answer about the current month may get.
const REFRESH: i64 = 6 * HOUR;
/// Late reactions and deleted messages still change a month for this long.
const SETTLED: i64 = 7 * 24 * HOUR;
/// Ten years. An account ID can claim any age.
const MOST_MONTHS: usize = 120;

/// One server's answer about one month in UTC. Quarter hours sort into the
/// member's local days later, also across the end of a month.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextMonth {
    /// Counted from here, in Unix milliseconds: the start of the month, or
    /// when the member last deleted their stats.
    pub from: i64,
    /// When this was asked, in Unix milliseconds.
    pub read: i64,
    /// The answer.
    pub counts: TextCounts,
}

/// What a member did, and what others did in return. Never any text.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TextCounts {
    /// Messages by channel.
    pub rooms: BTreeMap<Id, TextRoom>,
    /// Members they replied to.
    pub replied_to: BTreeMap<Id, u32>,
    /// Members who replied to them.
    pub replied_by: BTreeMap<Id, u32>,
    /// Reactions to the messages of others.
    pub given: Reactions,
    /// Reactions by others to their messages.
    pub received: Reactions,
    /// Their messages with the most reactions, most first.
    pub top: Vec<TopMessage>,
}

/// Messages in one channel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextRoom {
    /// What kind of channel.
    pub kind: TextRoomKind,
    /// The other member of a direct conversation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<Id>,
    /// Messages, words, replies, files, links and GIFs, in that order, by
    /// quarter hour numbered from 1970.
    pub quarters: BTreeMap<i64, [u32; 6]>,
}

/// Who could read a channel. Private ones stay out of anything shared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextRoomKind {
    /// A channel of the server.
    Channel,
    /// A direct conversation.
    Direct,
    /// A group conversation.
    Group,
}

/// Reactions by emoji and by the other member.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Reactions {
    /// By the emoji's key on that server.
    pub emoji: BTreeMap<String, EmojiCount>,
    /// By member. Posts from webhooks have nobody here.
    pub people: BTreeMap<Id, u32>,
}

/// One emoji.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct EmojiCount {
    /// How often.
    pub count: u32,
    /// The name of a custom emoji.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// One message, to open on the server later.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopMessage {
    /// The channel.
    pub room: Id,
    /// The message.
    pub id: Id,
    /// Reactions by others.
    pub reactions: u32,
}

impl TextCounts {
    /// Every channel in it.
    pub fn room_ids(&self) -> BTreeSet<Id> {
        let top = self.top.iter().map(|message| message.room);
        self.rooms.keys().copied().chain(top).collect()
    }

    /// Every other member in it.
    pub fn people(&self) -> BTreeSet<Id> {
        [
            &self.replied_to,
            &self.replied_by,
            &self.given.people,
            &self.received.people,
        ]
        .into_iter()
        .flat_map(BTreeMap::keys)
        .copied()
        .chain(self.rooms.values().filter_map(|room| room.person))
        .collect()
    }

    /// The member did nothing, and nobody reacted or replied.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Whether this can be an answer about `time`.
    pub(crate) fn answers(&self, time: &Range<i64>) -> bool {
        const QUARTER_HOUR: i64 = 15 * 60 * 1000;
        let quarters = time.start / QUARTER_HOUR..=(time.end - 1) / QUARTER_HOUR;
        self.top.len() <= 5
            && self
                .rooms
                .values()
                .flat_map(|room| room.quarters.keys())
                .all(|quarter| quarters.contains(quarter))
    }
}

/// The months to ask a server about now, newest first, and which time in each.
///
/// `first` is when the member joined, and nothing before `cleared` is asked.
/// `known` gives `from` and `read` of the latest answer on any computer.
pub fn text_due(
    first: i64,
    now: i64,
    cleared: i64,
    known: impl Fn(&str) -> Option<(i64, i64)>,
) -> Vec<(String, Range<i64>)> {
    let first = first.max(cleared).max(0);
    let mut due = Vec::new();
    let mut at = now;
    for _ in 0..MOST_MONTHS {
        let month = MonthName::at(at, 0);
        let time = month.time();
        if time.end <= first {
            break;
        }
        at = time.start - 1;
        let from = time.start.max(cleared);
        let read = known(&month.to_string())
            // From before the member deleted their stats.
            .filter(|(known, _)| *known >= from)
            // The clock was ahead.
            .filter(|(_, read)| *read <= now);
        let settled = time.end + SETTLED;
        let current = read.is_some_and(|(_, read)| {
            read >= settled
                || (now < settled && (read >= time.end || (now < time.end && now - read < REFRESH)))
        });
        if !current {
            due.push((month.to_string(), from..time.end));
        }
    }
    due
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 24 * HOUR;
    /// 1 January 2027, 00:00 UTC.
    const YEAR: i64 = 1_798_761_600_000;

    fn due(first: i64, now: i64, cleared: i64, known: &[(&str, i64, i64)]) -> Vec<String> {
        let known = |month: &str| {
            let found = known.iter().find(|(name, ..)| *name == month)?;
            Some((found.1, found.2))
        };
        let due = text_due(first, now, cleared, known);
        due.into_iter().map(|(month, _)| month).collect()
    }

    #[test]
    fn all_history_is_asked_for_once() {
        let first = YEAR - 40 * DAY;
        let now = YEAR + 20 * DAY;
        assert_eq!(due(first, now, 0, &[]), ["2027-01", "2026-12", "2026-11"]);
        let (december, november) = (YEAR - 31 * DAY, YEAR - 61 * DAY);
        let known = [
            ("2027-01", YEAR, now - HOUR),
            ("2026-12", december, now - HOUR),
            ("2026-11", november, now - HOUR),
        ];
        assert_eq!(due(first, now, 0, &known), [""; 0]);
        // An account cannot be older than Sideband looks.
        assert_eq!(due(0, now, 0, &[]).len(), MOST_MONTHS);
        assert_eq!(due(now + DAY, now, 0, &[]), ["2027-01"]);
    }

    #[test]
    fn a_month_is_read_while_it_changes_and_once_more_after_a_week() {
        let end = YEAR + 31 * DAY;
        for (read, now, expected) in [
            (YEAR + DAY, YEAR + DAY + REFRESH - 1, false),
            (YEAR + DAY, YEAR + DAY + REFRESH, true),
            // It ended in between.
            (end - 1, end + 1, true),
            (end + 1, end + 6 * DAY, false),
            (end + 1, end + SETTLED, true),
            (end + SETTLED, end + 900 * DAY, false),
            // The clock was wrong when it was read.
            (end + 9 * DAY, end + 8 * DAY, true),
        ] {
            let months = due(YEAR, now, 0, &[("2027-01", YEAR, read)]);
            assert_eq!(months.contains(&"2027-01".into()), expected, "{read} {now}");
        }
    }

    #[test]
    fn nothing_from_before_deleting_is_asked_for() {
        let now = YEAR + 20 * DAY;
        let cleared = YEAR + 10 * DAY;
        let known = |_: &str| Some((YEAR, now - 1));
        assert_eq!(
            text_due(YEAR - 400 * DAY, now, cleared, known),
            [("2027-01".to_owned(), cleared..YEAR + 31 * DAY)]
        );
        let known = |_: &str| Some((cleared, now - 1));
        assert_eq!(text_due(YEAR - 400 * DAY, now, cleared, known), []);
    }

    #[test]
    fn an_answer_about_another_time_is_refused() {
        let quarter = YEAR / (HOUR / 4);
        let counts = |quarter| TextCounts {
            rooms: [(
                Id::nil(),
                TextRoom {
                    kind: TextRoomKind::Channel,
                    person: None,
                    quarters: [(quarter, [1; 6])].into(),
                },
            )]
            .into(),
            ..TextCounts::default()
        };
        let time = YEAR + 1..YEAR + HOUR;
        assert!(counts(quarter).answers(&time) && counts(quarter + 3).answers(&time));
        assert!(!counts(quarter - 1).answers(&time) && !counts(quarter + 4).answers(&time));
    }
}
