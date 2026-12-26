//! A member's own record of their time in voice and screen sharing, and of
//! how much they write.
//!
//! Facts are recorded and stats are worked out later, so a new stat can cover
//! time that has already passed. The host samples what is going on once a
//! second, owns the files and reads the clock. Only the member can read their
//! stats: they leave the computer encrypted, for the member's sync servers and
//! backups.
//!
//! Text activity is counted by each server, see [`TextMonth`].
//!
//! Never add sound, message text, window titles or anything about a room the
//! member is not in. The plan is in `docs/plan/notes/usage-stats.md`.

mod month;
mod part;
mod recorder;
mod text;

pub use month::{Month, MonthError};
pub use part::{PartId, pack, unpack};
pub use recorder::{Entry, Recorder, Sample, ShareSample, VoiceSample, WatchSample};
pub use text::{
    EmojiCount, Reactions, TextCounts, TextMonth, TextRoom, TextRoomKind, TopMessage, text_due,
};

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ss_core::Id;

/// Where and when something happened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Span {
    /// Names this record. Saving it again replaces the earlier version.
    pub id: Id,
    /// Canonical address of the server.
    pub server: String,
    /// The voice room.
    pub room: Id,
    /// Unix milliseconds.
    pub start: i64,
    /// Unix milliseconds. Sleep and lost connections can make this later than
    /// `start` plus `length`.
    pub end: i64,
    /// Minutes ahead of UTC where the member was at the start.
    pub offset: i32,
    /// Milliseconds that count.
    pub length: u64,
}

/// One other member during a stay. All times are milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    /// In the same room.
    pub together: u64,
    /// In the same room with nobody else there.
    pub pair: u64,
    /// They talked and this member could hear it.
    pub heard: u64,
    /// Both talked at once.
    pub overlap: u64,
}

/// One stay in a voice room. All times are milliseconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stay {
    /// Where and when.
    #[serde(flatten)]
    pub span: Span,
    /// The stay had already begun when this record did: a new month started,
    /// the computer woke up, or recording was turned on in the middle.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub continued: bool,
    /// Part of the length with at least one other member there.
    pub with_others: u64,
    /// Time spent talking.
    pub talked: u64,
    /// Times this member started talking.
    pub turns: u32,
    /// The longest turn.
    pub longest_turn: u64,
    /// Muted, deafened included.
    pub muted: u64,
    /// Deafened.
    pub deafened: u64,
    /// Most members in the room at once, this one included.
    pub most_people: u32,
    /// Nobody was there on arrival.
    pub first: bool,
    /// Others had been there, and all had left.
    pub last: bool,
    /// Everyone else who was there, by member ID on that server.
    pub people: BTreeMap<Id, Person>,
}

/// What was shared. Never which window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Shared {
    /// A whole screen.
    Screen,
    /// One window.
    Window,
    /// The system's own picker does not say.
    Unknown,
}

/// One screen share by this member. Pauses do not count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Share {
    /// Where and when.
    #[serde(flatten)]
    pub span: Span,
    /// Screen or window.
    pub source: Shared,
    /// Most viewers at once.
    pub most_viewers: u32,
}

/// One share this member watched. Only time with a picture counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Watch {
    /// Where and when.
    #[serde(flatten)]
    pub span: Span,
    /// Who shared.
    pub person: Id,
}

/// One saved fact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Record {
    /// Time in a voice room.
    Stay(Stay),
    /// A screen share.
    Share(Share),
    /// A watched share.
    Watch(Watch),
}

impl Record {
    /// The part every record has.
    pub const fn span(&self) -> &Span {
        match self {
            Self::Stay(stay) => &stay.span,
            Self::Share(share) => &share.span,
            Self::Watch(watch) => &watch.span,
        }
    }

    /// The other members in it.
    fn people(&self) -> Vec<Id> {
        match self {
            Self::Stay(stay) => stay.people.keys().copied().collect(),
            Self::Share(_) => Vec::new(),
            Self::Watch(watch) => vec![watch.person],
        }
    }

    const fn span_mut(&mut self) -> &mut Span {
        match self {
            Self::Stay(stay) => &mut stay.span,
            Self::Share(share) => &mut share.span,
            Self::Watch(watch) => &mut watch.span,
        }
    }
}

/// Names on one server when they were last seen, so that a year still reads
/// well after someone leaves or a server closes.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Names {
    /// The server.
    pub server: String,
    /// Voice rooms and text channels.
    #[serde(default)]
    pub rooms: BTreeMap<Id, String>,
    /// Members.
    #[serde(default)]
    pub people: BTreeMap<Id, String>,
}

impl Names {
    fn update(&mut self, newer: Self) {
        if !newer.server.is_empty() {
            self.server = newer.server;
        }
        self.rooms.extend(newer.rooms);
        self.people.extend(newer.people);
    }
}
