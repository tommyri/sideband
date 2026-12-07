//! A server's custom emoji set (#78), kept in step with the server by its
//! revision marker (`02-protocol.md`, "Custom emoji").
//!
//! The set never travels in `Welcome`; `Snapshot.emoji_revision` carries a
//! marker. [`State::emoji`](crate::State::emoji) holds the set, the marker
//! it was read at, and whether it is known to differ from the server's
//! ([`EmojiState::stale`]). A host saves the set (it is `serde`), gives a
//! saved copy back with [`crate::Client::seed_emoji`] after connecting, and
//! calls [`crate::Client::sync_emoji`] whenever the set is stale: on
//! connect, after `Resynced`, and on [`EmojiChange::Stale`].
//!
//! The rules:
//! - A `Snapshot` whose marker differs from the one held makes the set stale.
//! - An event (`EmojiCreated`, `EmojiDeleted`, `EmojiLimitsChanged`) applies
//!   only when its `previous_revision` is the marker held, which then becomes
//!   its `revision`. One whose `revision` is the marker held is already in
//!   the set. Any other makes the set stale: a change was missed.
//! - While a fetch runs, or before any set is held, events are buffered and
//!   checked the same way against the marker the fetch ends with.
//! - A fetch pages through `ListEmoji`; when a page states another marker
//!   than the first page did, the set changed meanwhile and the fetch starts
//!   again.
//!
//! Adds, removals and limit changes this client makes come back as events
//! like anyone else's; their replies never change the set.

mod http;
#[cfg(test)]
mod tests;

pub use http::{AddEmojiError, EmojiHttp, ImageError};

use crate::{Client, ClientEvent, Error};
use bytes::Bytes;
use serde::{Deserialize, Serialize};
use ss_core::Id;
use ss_proto::v1::{self, ack, client_envelope::Msg};
use std::{collections::HashMap, sync::Arc};

/// `ServerInfo.features` entry of a server with custom emoji.
pub const FEATURE: &str = "custom-emoji";
/// Events held while a fetch runs. More make the fetched set stale.
const MAX_BUFFERED: usize = 1024;
/// Fetches restarted because the set changed between pages, at most.
const MAX_RESTARTS: usize = 8;
/// Pages read in one fetch, at most (the server sends up to 500 a page).
const MAX_PAGES: usize = 1000;
/// Image types the server stores for an emoji.
pub const IMAGE_TYPES: [&str; 3] = ["image/png", "image/jpeg", "image/gif"];

/// One custom emoji, with what is needed to lay it out before its image
/// loads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomEmoji {
    /// Emoji id.
    pub id: Id,
    /// Lowercase name, typed as `:name:`.
    pub name: String,
    /// The image's attachment id. Fixed for the emoji's lifetime.
    pub attachment_id: Id,
    /// Member or bot who added it.
    pub created_by: Id,
    /// Unix milliseconds.
    pub created_at: i64,
    /// `image/png`, `image/jpeg` or `image/gif`.
    pub mime: String,
    /// Image size in bytes.
    pub size: u64,
    /// Pixel width.
    pub width: u32,
    /// Pixel height.
    pub height: u32,
    /// A GIF with more than one frame.
    pub animated: bool,
}

impl TryFrom<&v1::CustomEmoji> for CustomEmoji {
    type Error = Error;
    fn try_from(emoji: &v1::CustomEmoji) -> Result<Self, Error> {
        let id = |raw: &Bytes| {
            Id::try_from(raw.as_ref()).map_err(|_| Error::Protocol("invalid emoji id"))
        };
        if emoji.name.is_empty() || emoji.name.len() > 32 {
            return Err(Error::Protocol("invalid emoji name"));
        }
        if !IMAGE_TYPES.contains(&emoji.mime.as_str()) {
            return Err(Error::Protocol("invalid emoji image type"));
        }
        Ok(Self {
            id: id(&emoji.id)?,
            name: emoji.name.to_ascii_lowercase(),
            attachment_id: id(&emoji.attachment_id)?,
            created_by: id(&emoji.created_by)?,
            created_at: emoji.created_at,
            mime: emoji.mime.clone(),
            size: emoji.size,
            width: emoji.width,
            height: emoji.height,
            animated: emoji.animated,
        })
    }
}

/// The adjustable emoji limits, or the operator's ceilings for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmojiLimits {
    /// Largest image, in bytes.
    pub image_bytes: u64,
    /// Most frames in an animated GIF.
    pub frames: u32,
    /// Most custom emoji on the server.
    pub emoji: u32,
    /// Emoji one member may add in any 10 minutes.
    pub adds_per_10_minutes: u32,
}

impl From<&v1::EmojiLimits> for EmojiLimits {
    fn from(limits: &v1::EmojiLimits) -> Self {
        Self {
            image_bytes: limits.image_bytes,
            frames: limits.frames,
            emoji: limits.emoji,
            adds_per_10_minutes: limits.adds_per_10_minutes,
        }
    }
}

/// A server's whole emoji set at one revision marker, with its limits and
/// ceilings. This is what a host saves to disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmojiSet {
    /// The marker this set was read at, or reached by chained events.
    #[serde(with = "hex")]
    pub revision: Vec<u8>,
    /// Oldest first.
    pub emoji: Vec<CustomEmoji>,
    /// The limits in force.
    pub limits: EmojiLimits,
    /// The operator's ceilings.
    pub ceilings: EmojiLimits,
}

impl EmojiSet {
    /// The emoji whose image is `attachment`.
    pub fn by_attachment(&self, attachment: Id) -> Option<&CustomEmoji> {
        self.emoji.iter().find(|e| e.attachment_id == attachment)
    }
    /// The emoji with this id.
    pub fn by_id(&self, id: Id) -> Option<&CustomEmoji> {
        self.emoji.iter().find(|e| e.id == id)
    }
}

/// What an emoji event or fetch did to the held set
/// ([`ClientEvent::EmojiChanged`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmojiChange {
    /// An emoji was added.
    Created(CustomEmoji),
    /// An emoji was removed; drop its cached image.
    Deleted(CustomEmoji),
    /// The limits in force changed.
    LimitsChanged,
    /// A fetch replaced the whole set; reconcile cached images with it.
    Replaced,
    /// The set differs from the server's. Call [`Client::sync_emoji`].
    Stale,
    /// Nothing visible changed: the event was held for a fetch, or the set
    /// already includes it.
    Unchanged,
}

/// One emoji event from the server.
#[derive(Debug, Clone)]
pub(crate) enum EmojiEvent {
    Created(v1::EmojiCreated),
    Deleted(v1::EmojiDeleted),
    Limits(v1::EmojiLimitsChanged),
}

impl EmojiEvent {
    fn revision(&self) -> &[u8] {
        match self {
            Self::Created(e) => &e.revision,
            Self::Deleted(e) => &e.revision,
            Self::Limits(e) => &e.revision,
        }
    }
    fn previous(&self) -> &[u8] {
        match self {
            Self::Created(e) => &e.previous_revision,
            Self::Deleted(e) => &e.previous_revision,
            Self::Limits(e) => &e.previous_revision,
        }
    }
}

/// The custom emoji part of [`crate::State`].
#[derive(Debug, Clone, Default)]
pub struct EmojiState {
    set: Option<Arc<EmojiSet>>,
    supported: bool,
    stale: bool,
    /// The running fetch, if any.
    fetch: Option<u64>,
    /// Last fetch number handed out. Survives snapshots, so a fetch begun
    /// before a reconnect can never finish after it.
    fetches: u64,
    buffered: Vec<EmojiEvent>,
    overflowed: bool,
    /// `Snapshot.emoji_revision` of the installed snapshot.
    marker: Option<Bytes>,
}

impl EmojiState {
    /// The held set: fetched, given back by the host, or reached from one
    /// of those by chained events. `None` until one of those happens.
    pub fn set(&self) -> Option<&Arc<EmojiSet>> {
        self.set.as_ref()
    }
    /// Whether the server advertises custom emoji. Without it there is no
    /// set and management stays hidden.
    pub fn supported(&self) -> bool {
        self.supported
    }
    /// Whether the held set is known to differ from the server's, or none is
    /// held. [`Client::sync_emoji`] fetches it.
    pub fn stale(&self) -> bool {
        self.stale
    }
    /// Whether a fetch is running.
    pub fn fetching(&self) -> bool {
        self.fetch.is_some()
    }

    /// A new `Snapshot`. A fetch begun before it is void.
    pub(crate) fn install(&mut self, supported: bool, marker: Option<&[u8]>) {
        self.fetch = None;
        self.buffered.clear();
        self.overflowed = false;
        self.supported = supported;
        self.marker = marker.map(Bytes::copy_from_slice);
        if !supported {
            self.set = None;
            self.stale = false;
            return;
        }
        self.stale = match (&self.set, marker) {
            (Some(set), Some(marker)) => set.revision != marker,
            _ => true,
        };
    }

    /// A copy the host saved earlier. Taken only while no set is held, so it
    /// never replaces a newer one; held events are then checked against it.
    pub(crate) fn seed(&mut self, set: EmojiSet) -> bool {
        if !self.supported || self.set.is_some() || self.fetch.is_some() {
            return false;
        }
        let current = self
            .marker
            .as_deref()
            .is_some_and(|marker| marker == set.revision.as_slice());
        self.set = Some(Arc::new(set));
        self.stale = !current;
        self.replay();
        true
    }

    pub(crate) fn event(&mut self, event: EmojiEvent) -> EmojiChange {
        if self.fetch.is_some() || self.set.is_none() {
            if self.buffered.len() < MAX_BUFFERED {
                self.buffered.push(event);
            } else {
                self.overflowed = true;
            }
            return EmojiChange::Unchanged;
        }
        self.chain(&event)
    }

    /// Applies `event` to the held set when it follows the held marker.
    fn chain(&mut self, event: &EmojiEvent) -> EmojiChange {
        let Some(held) = self.set.as_mut() else {
            self.stale = true;
            return EmojiChange::Stale;
        };
        if event.revision() == held.revision.as_slice() {
            return EmojiChange::Unchanged;
        }
        if event.previous() != held.revision.as_slice() || event.revision().is_empty() {
            self.stale = true;
            return EmojiChange::Stale;
        }
        // Checked before anything changes, so a malformed event leaves the
        // set as it was (and stale).
        let change = match event {
            EmojiEvent::Created(e) => e
                .emoji
                .as_ref()
                .ok_or(Error::Protocol("missing emoji"))
                .and_then(CustomEmoji::try_from)
                .map(EmojiChange::Created),
            EmojiEvent::Deleted(e) => e
                .emoji
                .as_ref()
                .ok_or(Error::Protocol("missing emoji"))
                .and_then(CustomEmoji::try_from)
                .map(EmojiChange::Deleted),
            EmojiEvent::Limits(e) => match (&e.limits, &e.ceilings) {
                (Some(_), Some(_)) => Ok(EmojiChange::LimitsChanged),
                _ => Err(Error::Protocol("missing emoji limits")),
            },
        };
        let Ok(change) = change else {
            self.stale = true;
            return EmojiChange::Stale;
        };
        let set = Arc::make_mut(held);
        set.revision = event.revision().to_vec();
        match (&change, event) {
            (EmojiChange::Created(emoji), _) => {
                set.emoji
                    .retain(|held| held.id != emoji.id && held.name != emoji.name);
                set.emoji.push(emoji.clone());
            }
            (EmojiChange::Deleted(emoji), _) => set.emoji.retain(|held| held.id != emoji.id),
            (EmojiChange::LimitsChanged, EmojiEvent::Limits(e)) => {
                if let (Some(limits), Some(ceilings)) = (&e.limits, &e.ceilings) {
                    set.limits = limits.into();
                    set.ceilings = ceilings.into();
                }
            }
            _ => {}
        }
        change
    }

    /// Walk both sides of the installed marker. Only its proven ancestors
    /// are already included. Apply descendants in revision order even when
    /// the server published them out of order. A fork or gap needs a fetch.
    fn replay(&mut self) {
        let events = std::mem::take(&mut self.buffered);
        self.stale |= std::mem::take(&mut self.overflowed);
        let Some(set) = self.set.as_ref() else {
            return;
        };
        let marker = set.revision.clone();
        let mut by_revision = HashMap::new();
        let mut by_previous = HashMap::new();
        for event in &events {
            if event.revision().is_empty()
                || event.previous() == event.revision()
                || by_revision.insert(event.revision(), event).is_some()
                || by_previous.insert(event.previous(), event).is_some()
            {
                self.stale = true;
                return;
            }
        }

        let mut accounted = 0;
        let mut ancestor = marker.as_slice();
        while let Some(event) = by_revision.remove(ancestor) {
            ancestor = event.previous();
            if ancestor == marker {
                self.stale = true;
                return;
            }
            accounted += 1;
        }
        let mut next = marker.as_slice();
        while let Some(event) = by_previous.remove(next) {
            if self.chain(event) == EmojiChange::Stale {
                return;
            }
            next = event.revision();
            accounted += 1;
        }
        self.stale |= accounted != events.len();
    }

    /// Starts a fetch when the set is stale and none is running.
    pub(crate) fn begin(&mut self) -> Option<u64> {
        if !self.supported || !self.stale || self.fetch.is_some() {
            return None;
        }
        self.fetches = self.fetches.wrapping_add(1);
        self.fetch = Some(self.fetches);
        Some(self.fetches)
    }

    /// Installs a fetched set, then the events held meanwhile.
    pub(crate) fn finish(&mut self, fetch: u64, set: EmojiSet) -> Result<EmojiChange, Error> {
        if self.fetch != Some(fetch) {
            return Err(Error::StateChanged);
        }
        self.fetch = None;
        self.set = Some(Arc::new(set));
        self.stale = false;
        self.replay();
        Ok(EmojiChange::Replaced)
    }

    /// Ends a fetch that failed. The set stays stale; held events wait for
    /// the next fetch.
    pub(crate) fn abandon(&mut self, fetch: u64) {
        if self.fetch == Some(fetch) {
            self.fetch = None;
        }
    }
}

/// Ends a fetch whose future was dropped before it finished.
struct FetchGuard<'a> {
    store: &'a crate::StateStore,
    fetch: Option<u64>,
}

impl Drop for FetchGuard<'_> {
    fn drop(&mut self) {
        if let Some(fetch) = self.fetch {
            self.store.abandon_emoji(fetch);
        }
    }
}

impl Client {
    /// Give back a set saved by an earlier run, so emoji render before the
    /// first fetch and a fetch is skipped when its marker is current. Taken
    /// only while this client holds no set; returns whether it was taken.
    pub fn seed_emoji(&self, set: EmojiSet) -> bool {
        self.store.seed_emoji(set)
    }

    /// Fetch the whole set through `ListEmoji` when it is stale, the server
    /// has custom emoji and no fetch is running. Returns whether a fetch ran
    /// and installed a set; it may still be stale afterwards when an event
    /// held meanwhile did not chain, so callers loop while
    /// [`EmojiState::stale`] holds. Sends [`EmojiChange::Replaced`].
    pub async fn sync_emoji(&self) -> Result<bool, Error> {
        let Some(fetch) = self.store.begin_emoji() else {
            return Ok(false);
        };
        let mut guard = FetchGuard {
            store: &self.store,
            fetch: Some(fetch),
        };
        let set = self.list_all_emoji().await?;
        guard.fetch = None;
        let change = self.store.finish_emoji(fetch, set)?;
        let _ = self.events.send(ClientEvent::EmojiChanged(change));
        Ok(true)
    }

    async fn list_all_emoji(&self) -> Result<EmojiSet, Error> {
        collect_pages(|cursor| async move {
            let reply = self
                .command(Msg::ListEmoji(v1::ListEmoji { cursor, limit: 0 }))
                .await?;
            match reply.result {
                Some(ack::Result::EmojiPage(page)) => Ok(page),
                _ => Err(Error::Protocol("expected an emoji page")),
            }
        })
        .await
    }

    /// Remove a custom emoji (`DeleteEmoji`). The held set changes when the
    /// `EmojiDeleted` event arrives, not here.
    pub async fn delete_emoji(&self, emoji: Id) -> Result<(), Error> {
        self.command(Msg::DeleteEmoji(v1::DeleteEmoji {
            emoji_id: emoji.as_bytes().to_vec().into(),
        }))
        .await
        .map(|_| ())
    }

    /// Change the adjustable limits (`SetEmojiLimits`); `None` keeps a
    /// value. Returns the limits now in force. The held set changes when
    /// `EmojiLimitsChanged` arrives, not here.
    pub async fn set_emoji_limits(&self, limits: v1::SetEmojiLimits) -> Result<EmojiLimits, Error> {
        match self.command(Msg::SetEmojiLimits(limits)).await?.result {
            Some(ack::Result::EmojiLimits(limits)) => Ok((&limits).into()),
            _ => Err(Error::Protocol("expected emoji limits")),
        }
    }
}

/// Pages through `ListEmoji` with `page(cursor)` and returns the whole set
/// at one marker. When a page states another marker than the first, the set
/// changed between pages and the fetch starts again from the oldest emoji.
pub(crate) async fn collect_pages<F, Fut>(mut page: F) -> Result<EmojiSet, Error>
where
    F: FnMut(Option<Bytes>) -> Fut,
    Fut: std::future::Future<Output = Result<v1::EmojiPage, Error>>,
{
    let mut restarts = 0;
    'fetch: loop {
        let mut cursor = None;
        let mut marker: Option<Bytes> = None;
        let mut emoji = Vec::new();
        for _ in 0..MAX_PAGES {
            let page = page(cursor).await?;
            if page.revision.is_empty() {
                return Err(Error::Protocol("emoji page without a revision"));
            }
            match &marker {
                None => marker = Some(page.revision.clone()),
                Some(first) if *first != page.revision => {
                    restarts += 1;
                    if restarts > MAX_RESTARTS {
                        return Err(Error::Protocol("the emoji set kept changing"));
                    }
                    continue 'fetch;
                }
                Some(_) => {}
            }
            for item in &page.emoji {
                emoji.push(CustomEmoji::try_from(item)?);
            }
            let (Some(limits), Some(ceilings)) = (&page.limits, &page.ceilings) else {
                return Err(Error::Protocol("emoji page without limits"));
            };
            match page.next {
                Some(next) if !next.is_empty() => cursor = Some(next),
                _ => {
                    return Ok(EmojiSet {
                        revision: page.revision.to_vec(),
                        emoji,
                        limits: limits.into(),
                        ceilings: ceilings.into(),
                    });
                }
            }
        }
        return Err(Error::Protocol("too many emoji pages"));
    }
}

/// The marker as lowercase hex in saved sets.
mod hex {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};
    use std::fmt::Write;

    pub fn serialize<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
        let mut text = String::with_capacity(bytes.len() * 2);
        for byte in bytes {
            let _ = write!(text, "{byte:02x}");
        }
        serializer.serialize_str(&text)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
        let text = String::deserialize(deserializer)?;
        if text.len() % 2 != 0 || text.len() > 128 {
            return Err(D::Error::custom("invalid revision"));
        }
        (0..text.len())
            .step_by(2)
            .map(|at| {
                text.get(at..at + 2)
                    .and_then(|pair| u8::from_str_radix(pair, 16).ok())
                    .ok_or_else(|| D::Error::custom("invalid revision"))
            })
            .collect()
    }
}
