//! Custom emoji (#78): limits, the revision marker, the built-in names, the
//! add rate and the image check.
//!
//! The emoji live in `custom_emoji` ([`crate::db::custom_emoji`]); each image
//! is an attachment row that no message, avatar or icon may use. Adding is
//! the HTTPS upload in [`crate::http::emoji`]; listing, removing and the
//! limits are the commands in `handlers/emoji.rs`.
//!
//! The adjustable [`Limits`] live in `server_settings` and are clamped, when
//! read, to the operator's ceilings from `config.toml`
//! ([`crate::config::LimitsConfig::emoji_ceilings`]). The revision marker is
//! 16 random bytes that change on every add and remove, and whenever the
//! limits in force or the ceilings change (a `SetEmojiLimits` that changes a
//! value, or a start after the operator edited `config.toml`), so a restored
//! backup cannot repeat a marker a client already trusts and a client that
//! refetches on a new marker never keeps stale limits.

pub mod icc;
pub mod image;

use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::LazyLock,
    time::{Duration, Instant},
};

use sqlx::SqliteConnection;
use ss_core::Id;
use ss_proto::{v1, validate::id_to_bytes};

use crate::db::{self, custom_emoji::CustomEmoji, settings};

/// How long a removed name stays held for `MANAGE_EMOJI`.
pub const NAME_HOLD: Duration = Duration::from_hours(30 * 24);
/// The window of the per-member add limit.
pub const ADD_WINDOW: Duration = Duration::from_mins(10);
/// Longest side of an emoji image, in pixels. Fixed, not adjustable.
pub const MAX_SIDE: u32 = 128;
/// Shortest allowed longer side of an emoji image, in pixels.
pub const MIN_LONGER_SIDE: u32 = 32;
/// Largest `ListEmoji` page.
pub const MAX_PAGE: usize = 500;

/// `server_settings` key of the image byte limit.
pub const MAX_BYTES_KEY: &str = "emoji_max_bytes";
/// `server_settings` key of the frame limit.
pub const MAX_FRAMES_KEY: &str = "emoji_max_frames";
/// `server_settings` key of the emoji count limit.
pub const MAX_COUNT_KEY: &str = "emoji_max_count";
/// `server_settings` key of the per-member add limit.
pub const ADDS_KEY: &str = "emoji_adds_per_window";
/// `server_settings` key of the revision marker, 32 hex digits.
pub const REVISION_KEY: &str = "emoji_revision";
/// `server_settings` key of the limits and ceilings clients were last told
/// of, as `image,frames,emoji,adds;` the same for the ceilings.
pub const ADVERTISED_KEY: &str = "emoji_advertised";

/// The adjustable emoji limits, or the operator's ceilings for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Largest image, in bytes.
    pub image_bytes: u64,
    /// Most frames in an animated GIF.
    pub frames: u32,
    /// Most custom emoji on the server.
    pub emoji: u32,
    /// Emoji one member may add in any [`ADD_WINDOW`].
    pub adds_per_10_minutes: u32,
}

impl Limits {
    /// A fresh server's limits: Slack's published image size and frame
    /// count, and our own count and add rate.
    pub const DEFAULT: Self = Self {
        image_bytes: 128 * 1024,
        frames: 50,
        emoji: 1000,
        adds_per_10_minutes: 30,
    };

    /// The ceilings `config.toml` starts with.
    pub const CEILINGS: Self = Self {
        image_bytes: 512 * 1024,
        frames: 100,
        emoji: 5000,
        adds_per_10_minutes: 100,
    };

    /// Each value moved into `1..=` its ceiling.
    #[must_use]
    pub fn clamped(self, ceilings: Self) -> Self {
        Self {
            image_bytes: self.image_bytes.clamp(1, ceilings.image_bytes.max(1)),
            frames: self.frames.clamp(1, ceilings.frames.max(1)),
            emoji: self.emoji.clamp(1, ceilings.emoji.max(1)),
            adds_per_10_minutes: self
                .adds_per_10_minutes
                .clamp(1, ceilings.adds_per_10_minutes.max(1)),
        }
    }

    fn encode(self) -> String {
        format!(
            "{},{},{},{}",
            self.image_bytes, self.frames, self.emoji, self.adds_per_10_minutes
        )
    }

    /// The wire form.
    #[must_use]
    pub fn to_proto(self) -> v1::EmojiLimits {
        v1::EmojiLimits {
            image_bytes: self.image_bytes,
            frames: self.frames,
            emoji: self.emoji,
            adds_per_10_minutes: self.adds_per_10_minutes,
        }
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// The limits in force: the stored values, or the defaults where a value is
/// missing or unreadable, clamped to `ceilings`.
pub async fn limits(conn: &mut SqliteConnection, ceilings: Limits) -> Result<Limits, db::Error> {
    let defaults = Limits::DEFAULT;
    let stored = Limits {
        image_bytes: setting(conn, MAX_BYTES_KEY)
            .await?
            .unwrap_or(defaults.image_bytes),
        frames: setting(conn, MAX_FRAMES_KEY)
            .await?
            .unwrap_or(defaults.frames),
        emoji: setting(conn, MAX_COUNT_KEY)
            .await?
            .unwrap_or(defaults.emoji),
        adds_per_10_minutes: setting(conn, ADDS_KEY)
            .await?
            .unwrap_or(defaults.adds_per_10_minutes),
    };
    Ok(stored.clamped(ceilings))
}

/// Stores the values a `SetEmojiLimits` names and leaves the others'
/// stored values alone, so a ceiling the operator lowers for a while does
/// not become a field's value for good. The caller checked each against
/// its ceiling.
pub async fn store_limits(
    conn: &mut SqliteConnection,
    command: &v1::SetEmojiLimits,
) -> Result<(), db::Error> {
    if let Some(value) = command.image_bytes {
        settings::set(conn, MAX_BYTES_KEY, &value.to_string()).await?;
    }
    if let Some(value) = command.frames {
        settings::set(conn, MAX_FRAMES_KEY, &value.to_string()).await?;
    }
    if let Some(value) = command.emoji {
        settings::set(conn, MAX_COUNT_KEY, &value.to_string()).await?;
    }
    if let Some(value) = command.adds_per_10_minutes {
        settings::set(conn, ADDS_KEY, &value.to_string()).await?;
    }
    Ok(())
}

/// A change of the revision marker: the marker before it and the new one.
/// Every event that moves the marker carries both, so a client that holds
/// another marker than `previous` knows it missed a change and refetches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Revision {
    /// The marker just before the change.
    pub previous: Vec<u8>,
    /// The new marker.
    pub current: Vec<u8>,
}

/// Records `limits` and `ceilings` as advertised to clients, and changes
/// the revision marker if they differ from what was last advertised, so a
/// client that refetches only on a new marker never keeps stale limits.
/// Called at startup (the operator may have edited `config.toml`) and after
/// `SetEmojiLimits`. Returns the marker change when there was one.
pub async fn advertise(
    conn: &mut SqliteConnection,
    limits: Limits,
    ceilings: Limits,
) -> Result<Option<Revision>, db::Error> {
    let advertised = format!("{};{}", limits.encode(), ceilings.encode());
    let previous = settings::get(conn, ADVERTISED_KEY).await?;
    if previous.is_some_and(|setting| setting.value == advertised) {
        return Ok(None);
    }
    settings::set(conn, ADVERTISED_KEY, &advertised).await?;
    Ok(Some(bump_revision(conn).await?))
}

/// At startup: the limits in force under `ceilings`, advertised.
pub async fn advertise_at_start(pool: &db::Pool, ceilings: Limits) -> Result<(), db::Error> {
    use sqlx::Connection;
    let mut guard = pool.write().await;
    let mut tx = guard.begin().await?;
    let current = limits(&mut tx, ceilings).await?;
    advertise(&mut tx, current, ceilings).await?;
    tx.commit().await?;
    Ok(())
}

async fn setting<T: std::str::FromStr>(
    conn: &mut SqliteConnection,
    key: &str,
) -> Result<Option<T>, db::Error> {
    Ok(settings::get(conn, key)
        .await?
        .and_then(|setting| setting.value.trim().parse().ok()))
}

/// The current revision marker. A database without one (it cannot happen
/// after the migration) reads as 16 zero bytes, which no fresh marker is.
pub async fn revision(conn: &mut SqliteConnection) -> Result<Vec<u8>, db::Error> {
    let stored = settings::get(conn, REVISION_KEY).await?;
    Ok(stored
        .and_then(|setting| unhex(&setting.value))
        .unwrap_or_else(|| vec![0; 16]))
}

/// Stores a new random revision marker and returns it with the one it
/// replaced. Callers hold the write lock, so the pairs chain.
pub async fn bump_revision(conn: &mut SqliteConnection) -> Result<Revision, db::Error> {
    let previous = revision(conn).await?;
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| db::Error::Corrupt("os random failed"))?;
    settings::set(conn, REVISION_KEY, &hex(&bytes)).await?;
    Ok(Revision {
        previous,
        current: bytes.to_vec(),
    })
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    let text = text.trim();
    if text.len() != 32 || !text.is_ascii() {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(text.get(at..at + 2)?, 16).ok())
        .collect()
}

static BUILT_IN: LazyLock<HashSet<String>> = LazyLock::new(|| {
    #[derive(serde::Deserialize)]
    struct Catalog {
        emoji: Vec<Entry>,
    }
    #[derive(serde::Deserialize)]
    struct Entry {
        name: String,
        #[serde(default)]
        aliases: Vec<String>,
    }
    // The file is checked by ss-core's tests; a broken one refuses nothing
    // rather than taking the server down.
    serde_json::from_str::<Catalog>(ss_core::emoji::CATALOG_JSON)
        .map(|catalog| {
            catalog
                .emoji
                .into_iter()
                .flat_map(|entry| std::iter::once(entry.name).chain(entry.aliases))
                .map(|name| name.to_ascii_lowercase())
                .collect()
        })
        .unwrap_or_default()
});

/// Whether `name` (lowercase) is a shortcode, primary or alias, in the
/// built-in catalog.
#[must_use]
pub fn is_built_in(name: &str) -> bool {
    BUILT_IN.contains(name)
}

/// The wire form of a stored emoji.
#[must_use]
pub fn to_proto(emoji: &CustomEmoji) -> v1::CustomEmoji {
    v1::CustomEmoji {
        id: id_to_bytes(emoji.id),
        name: emoji.name.clone(),
        attachment_id: id_to_bytes(emoji.attachment_id),
        created_by: id_to_bytes(emoji.created_by),
        created_at: emoji.created_at,
        mime: emoji.mime.clone(),
        size: u64::try_from(emoji.size).unwrap_or(0),
        width: u32::try_from(emoji.width).unwrap_or(0),
        height: u32::try_from(emoji.height).unwrap_or(0),
        animated: emoji.animated,
    }
}

/// The per-member add limit: a sliding [`ADD_WINDOW`] of the adds each
/// member made in this process. A slot is reserved before any image byte is
/// read and given back if the add fails, so only emoji that were added
/// count. Every reservation drops the adds that left the window, for every
/// member, and a member whose window is empty leaves the map then, so the
/// map holds only members who added in the last ten minutes.
#[derive(Default)]
pub struct AddWindow {
    adds: parking_lot::Mutex<HashMap<Id, VecDeque<Instant>>>,
}

/// A reserved add. Dropping it without [`AddSlot::keep`] gives it back.
pub struct AddSlot<'a> {
    window: &'a AddWindow,
    member: Id,
    at: Instant,
    kept: bool,
}

impl AddWindow {
    /// Reserves one add for `member` when fewer than `limit` fall in the
    /// window, or says how long until enough have left it for one more: the
    /// oldest, or later when the limit was lowered below what the member
    /// already added.
    pub fn reserve(&self, member: Id, limit: u32) -> Result<AddSlot<'_>, Duration> {
        self.reserve_at(member, limit, Instant::now())
    }

    fn reserve_at(&self, member: Id, limit: u32, now: Instant) -> Result<AddSlot<'_>, Duration> {
        let mut adds = self.adds.lock();
        adds.retain(|_, recent| {
            while recent
                .front()
                .is_some_and(|at| now.saturating_duration_since(*at) >= ADD_WINDOW)
            {
                recent.pop_front();
            }
            !recent.is_empty()
        });
        let recent = adds.entry(member).or_default();
        let limit = usize::try_from(limit).unwrap_or(usize::MAX);
        if recent.len() >= limit {
            // One more fits once all but `limit - 1` have left.
            let leaving = recent
                .get(recent.len().saturating_sub(limit.max(1)))
                .copied()
                .unwrap_or(now);
            return Err(ADD_WINDOW.saturating_sub(now.saturating_duration_since(leaving)));
        }
        recent.push_back(now);
        Ok(AddSlot {
            window: self,
            member,
            at: now,
            kept: false,
        })
    }
}

impl AddSlot<'_> {
    /// Counts the add.
    pub fn keep(mut self) {
        self.kept = true;
    }
}

impl Drop for AddSlot<'_> {
    fn drop(&mut self) {
        if self.kept {
            return;
        }
        let mut adds = self.window.adds.lock();
        if let Some(recent) = adds.get_mut(&self.member) {
            if let Some(index) = recent.iter().rposition(|at| *at == self.at) {
                recent.remove(index);
            }
            if recent.is_empty() {
                adds.remove(&self.member);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ADD_WINDOW, AddWindow, BUILT_IN, Limits, hex, is_built_in, unhex};
    use ss_core::Id;
    use std::time::Duration;

    #[test]
    fn limits_clamp_into_one_to_the_ceiling() {
        let ceilings = Limits {
            image_bytes: 1000,
            frames: 10,
            emoji: 5,
            adds_per_10_minutes: 3,
        };
        assert_eq!(Limits::DEFAULT.clamped(ceilings), ceilings);
        let zero = Limits {
            image_bytes: 0,
            frames: 0,
            emoji: 0,
            adds_per_10_minutes: 0,
        };
        assert_eq!(
            zero.clamped(ceilings),
            Limits {
                image_bytes: 1,
                frames: 1,
                emoji: 1,
                adds_per_10_minutes: 1,
            }
        );
        assert_eq!(Limits::DEFAULT.clamped(Limits::CEILINGS), Limits::DEFAULT);
    }

    #[test]
    fn revision_markers_round_trip_through_hex() {
        let bytes: Vec<u8> = (0..16).collect();
        assert_eq!(unhex(&hex(&bytes)), Some(bytes));
        assert_eq!(unhex("abc"), None);
        assert_eq!(unhex(&"zz".repeat(16)), None);
    }

    #[test]
    fn built_in_names_come_from_the_shared_catalog() {
        assert!(is_built_in("smile"));
        assert!(is_built_in("+1"));
        assert!(!is_built_in("partyparrot"));
        // Aliases count, Slack's and the names kept from before #99 alike.
        assert!(is_built_in("thumbsup"));
        assert!(is_built_in("thinking_face"));
        assert!(is_built_in("thinking"));
        assert!(is_built_in("taco"));
    }

    #[test]
    fn every_catalog_name_and_alias_is_built_in() {
        let catalog: serde_json::Value =
            serde_json::from_str(ss_core::emoji::CATALOG_JSON).unwrap();
        let mut count = 0;
        for entry in catalog["emoji"].as_array().unwrap() {
            let aliases = entry["aliases"].as_array().unwrap();
            for name in std::iter::once(&entry["name"]).chain(aliases) {
                assert!(is_built_in(name.as_str().unwrap()), "{name}");
                count += 1;
            }
        }
        assert_eq!(count, BUILT_IN.len());
    }

    #[test]
    fn the_add_window_counts_kept_adds_and_returns_failed_ones() {
        let window = AddWindow::default();
        let member = Id::generate();
        window.reserve(member, 2).unwrap().keep();
        drop(window.reserve(member, 2).unwrap());
        window.reserve(member, 2).unwrap().keep();
        let wait = window.reserve(member, 2).err().unwrap();
        assert!(wait <= ADD_WINDOW && wait > ADD_WINDOW / 2, "{wait:?}");
        window.reserve(Id::generate(), 2).unwrap().keep();
        // A higher limit lets the member add again at once.
        window.reserve(member, 3).unwrap().keep();
    }

    #[test]
    fn after_a_lowered_limit_the_wait_lasts_until_one_more_fits() {
        let window = AddWindow::default();
        let member = Id::generate();
        let start = std::time::Instant::now();
        let minute = Duration::from_mins(1);
        for at in 0..3 {
            window
                .reserve_at(member, 3, start + minute * at)
                .unwrap()
                .keep();
        }
        let now = start + minute * 4;
        // At the limit: the oldest add's leaving frees a slot.
        assert_eq!(
            window.reserve_at(member, 3, now).err(),
            Some(Duration::from_mins(6))
        );
        // Lowered to 1: two of the three must leave first.
        assert_eq!(
            window.reserve_at(member, 1, now).err(),
            Some(Duration::from_mins(8))
        );
        assert!(
            window
                .reserve_at(member, 1, start + ADD_WINDOW + minute * 2)
                .is_ok()
        );
    }

    #[test]
    fn members_leave_the_add_window_once_their_adds_expire() {
        let window = AddWindow::default();
        let (ada, bea) = (Id::generate(), Id::generate());
        let start = std::time::Instant::now();
        window.reserve_at(ada, 5, start).unwrap().keep();
        window.reserve_at(bea, 5, start).unwrap().keep();
        assert_eq!(window.adds.lock().len(), 2);
        // A refused or failed add leaves nothing behind either.
        drop(window.reserve_at(bea, 5, start).unwrap());
        assert_eq!(window.adds.lock().len(), 2);
        let later = start + ADD_WINDOW;
        window.reserve_at(ada, 5, later).unwrap().keep();
        let members = window.adds.lock();
        assert_eq!(members.len(), 1);
        assert_eq!(
            members.get(&ada).map(std::collections::VecDeque::len),
            Some(1)
        );
    }
}
