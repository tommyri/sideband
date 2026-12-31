use super::id;
use crate::Error;
use ss_core::Id;
use ss_proto::v1;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Weak},
};
use tokio::sync::broadcast;

/// A history page holds at most this many messages; a shorter one reached
/// the end of the channel in the direction it was read.
const PAGE: usize = 50;
/// Above every message id: a range ending here is complete up to now.
const LATEST: Id = Id::from_bytes([0xff; 16]);

/// One ring per channel with outstanding HTTPS requests. A slow request
/// that falls behind this many changes must fetch again.
const PAGE_CHANGES: usize = 512;

#[derive(Clone)]
enum Change {
    Edit(Id, Arc<v1::Message>),
    Delete(Id),
    Reaction(Id, v1::ReactionEmoji, u32, Option<bool>),
    Pin(Id, bool),
    Evicted(Id),
    Loaded(u64, Arc<Vec<Id>>),
}

/// Each request sees only changes after it began. Tickets own the ring,
/// so completing, cancelling or failing the last fetch frees all payloads.
pub(super) struct PageTicket {
    source: Arc<broadcast::Sender<Change>>,
    changes: broadcast::Receiver<Change>,
    sequence: u64,
}

/// Sets one emoji's count on `message`. An emoji new to it goes last; a
/// count of 0 removes it.
pub(crate) fn react(
    message: &mut v1::Message,
    emoji: &v1::ReactionEmoji,
    count: u32,
    mine: Option<bool>,
) {
    let at = message.reactions.iter().position(|summary| {
        summary
            .emoji
            .as_ref()
            .is_some_and(|held| same_emoji(held, emoji))
    });
    match at {
        Some(at) if count == 0 => {
            message.reactions.remove(at);
        }
        Some(at) => {
            let summary = &mut message.reactions[at];
            summary.count = count;
            if let Some(mine) = mine {
                summary.me = mine;
            }
        }
        None if count > 0 => message.reactions.push(v1::ReactionSummary {
            emoji: Some(emoji.clone()),
            count,
            me: mine.unwrap_or(false),
        }),
        None => {}
    }
}

/// Compare Unicode without U+FE0F. Custom groups compare by ID and
/// namespace regardless of the returned fallback spelling.
pub(crate) fn same_emoji(a: &v1::ReactionEmoji, b: &v1::ReactionEmoji) -> bool {
    use v1::reaction_emoji::Kind;
    match (&a.kind, &b.kind) {
        (Some(Kind::Unicode(a)), Some(Kind::Unicode(b))) => {
            ss_core::reaction::key(a) == ss_core::reaction::key(b)
        }
        (Some(Kind::CustomId(a)), Some(Kind::CustomId(b))) => a.legacy == b.legacy && a.id == b.id,
        (Some(Kind::Custom(a)), Some(Kind::Custom(b))) => a.eq_ignore_ascii_case(b),
        _ => false,
    }
}

fn next(key: Id) -> Option<Id> {
    u128::from_be_bytes(key.as_bytes())
        .checked_add(1)
        .map(|value| Id::from_bytes(value.to_be_bytes()))
}
fn previous(key: Id) -> Option<Id> {
    u128::from_be_bytes(key.as_bytes())
        .checked_sub(1)
        .map(|value| Id::from_bytes(value.to_be_bytes()))
}

/// The ids a reconnect resync page is authoritative for: `from` inclusive,
/// `before` exclusive. `None` is open-ended.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Span {
    pub(crate) from: Option<Id>,
    pub(crate) before: Option<Id>,
}

impl Span {
    fn contains(self, key: Id) -> bool {
        self.from.is_none_or(|from| key >= from) && self.before.is_none_or(|before| key < before)
    }
}

/// How a history page was asked for, which says what it covers.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Fetch {
    /// The newest messages older than the id, or the newest of all.
    Before(Option<Id>),
    /// The oldest messages newer than the id.
    After(Id),
    /// The messages around the id.
    Around(Id),
}

/// A run of cached messages with nothing missing between them: what a host
/// shows at once. Messages outside it are separated by messages not loaded.
#[derive(Debug, Default)]
pub struct Segment<'a> {
    /// Messages in ascending id order.
    pub messages: Vec<&'a v1::Message>,
    /// Own deletion markers in the same range.
    pub deleted: Vec<&'a v1::Message>,
    /// Nothing older than the first message exists.
    pub start: bool,
    /// Nothing newer than the last message exists: the run reaches the live
    /// edge, so new messages appear at its end. After a reconnect no run
    /// does until a page of newer messages has loaded.
    pub latest: bool,
}

/// Last 200 live messages plus historical pages explicitly requested by the
/// caller. Both sets are ordered by ULID and share identity across echoes.
#[derive(Debug, Clone, Default)]
pub struct MessageCache {
    recent: BTreeMap<Id, v1::Message>,
    history: BTreeMap<Id, v1::Message>,
    deleted: BTreeMap<Id, v1::Message>,
    /// First seen in a reconnect resync page, not yet as a live event.
    unannounced: BTreeSet<Id>,
    /// Inclusive id ranges, `from` to `to`, in which every message of the
    /// channel is cached. Disjoint and never touching. A jump to an old
    /// message adds a range apart from the newest one; the messages between
    /// them are not loaded.
    known: BTreeMap<Id, Id>,
    pending: Weak<broadcast::Sender<Change>>,
    next_page: u64,
    /// How many reaction events each message has had. Who reacted can
    /// change while every count stays the same (one member takes theirs
    /// back as another adds the same emoji), so a list of names is read
    /// again when this moves. Kept while the message is cached.
    reacted: BTreeMap<Id, u32>,
    /// Set each time a host displays the channel, above every other
    /// channel's: the highest was displayed last. 0 for never.
    displayed: u64,
}
impl MessageCache {
    pub(super) fn ticket(&mut self) -> PageTicket {
        let source = self.pending.upgrade().unwrap_or_else(|| {
            let source = Arc::new(broadcast::Sender::new(PAGE_CHANGES));
            self.pending = Arc::downgrade(&source);
            source
        });
        self.next_page = self.next_page.wrapping_add(1);
        PageTicket {
            changes: source.subscribe(),
            source,
            sequence: self.next_page,
        }
    }

    pub(super) fn invalidate_pages(&mut self) {
        self.pending = Weak::new();
    }

    fn record(&self, change: impl FnOnce() -> Change) {
        if let Some(source) = self.pending.upgrade() {
            let _ = source.send(change());
        }
    }

    /// All loaded messages in ascending ULID order, without duplicate echoes.
    pub fn ordered(&self) -> Vec<&v1::Message> {
        let mut merged: BTreeMap<_, _> = self.history.iter().collect();
        merged.extend(self.recent.iter());
        merged.into_values().collect()
    }
    /// Retain messages explicitly requested by a presentation host alongside
    /// loaded history, so the rolling live window cannot create visible gaps.
    pub(super) fn retain_loaded(&mut self) {
        self.history.extend(self.recent.clone());
    }
    pub(super) const fn displayed(&self) -> u64 {
        self.displayed
    }
    pub(super) const fn set_displayed(&mut self, order: u64) {
        self.displayed = order;
    }
    /// The connection was replaced, so newer messages may be missing: the
    /// newest range ends at its last cached message until a page read since
    /// then reaches the newest. Live messages start a range of their own.
    pub(super) fn disconnected(&mut self) {
        let Some((&from, &to)) = self.known.last_key_value() else {
            return;
        };
        if to == LATEST {
            let last = [&self.recent, &self.history, &self.deleted]
                .into_iter()
                .filter_map(|rows| rows.range(from..).next_back())
                .map(|(key, _)| *key)
                .max();
            self.known.insert(from, last.unwrap_or(from));
        }
    }
    /// The oldest cached id, or the highest id for a channel that was loaded
    /// and is empty: any page reaches that. `None` when nothing was loaded.
    pub(super) fn floor(&self) -> Option<Id> {
        match self.oldest() {
            Some(message) => id(&message.id).ok(),
            None => (!self.known.is_empty()).then_some(LATEST),
        }
    }
    /// Number retained from live traffic (at most 200).
    pub fn recent_len(&self) -> usize {
        self.recent.len()
    }
    /// Number of explicitly loaded historical messages.
    pub fn history_len(&self) -> usize {
        self.history.len()
    }
    pub(super) fn get(&self, key: Id) -> Option<&v1::Message> {
        self.recent.get(&key).or_else(|| self.history.get(&key))
    }
    /// Applies a reaction event to the cached copies of message `key`:
    /// `count` is the emoji's count after the change, and `mine` is set when
    /// the change was this member's own. Not cached: nothing to change.
    pub(super) fn react(
        &mut self,
        key: Id,
        emoji: &v1::ReactionEmoji,
        count: u32,
        mine: Option<bool>,
    ) {
        self.record(|| Change::Reaction(key, emoji.clone(), count, mine));
        if self.get(key).is_none() {
            return;
        }
        let revision = self.reacted.entry(key).or_insert(0);
        *revision = revision.wrapping_add(1);
        for message in [self.recent.get_mut(&key), self.history.get_mut(&key)]
            .into_iter()
            .flatten()
        {
            react(message, emoji, count, mine);
        }
    }
    /// Marks the cached copies of message `key` as pinned or not.
    pub(super) fn pin(&mut self, key: Id, pinned: bool) {
        self.record(|| Change::Pin(key, pinned));
        for message in [self.recent.get_mut(&key), self.history.get_mut(&key)]
            .into_iter()
            .flatten()
        {
            message.pinned = pinned;
        }
    }
    /// Replaces the author of every cached message by `user`, whose account
    /// was deleted.
    pub(super) fn author_deleted(&mut self, user: &v1::User) {
        for message in [&mut self.recent, &mut self.history, &mut self.deleted]
            .into_iter()
            .flat_map(BTreeMap::values_mut)
        {
            if let Some(author) = &mut message.author
                && author.id == user.id
            {
                author.clone_from(user);
            }
        }
    }
    /// How many reaction events message `key` has had since it was cached
    /// (see [`MessageCache`]); 0 for none.
    pub fn reaction_revision(&self, key: Id) -> u32 {
        self.reacted.get(&key).copied().unwrap_or(0)
    }
    pub(super) fn newest(&self) -> Option<&v1::Message> {
        self.ordered().last().copied()
    }
    pub(super) fn oldest(&self) -> Option<&v1::Message> {
        self.ordered().first().copied()
    }
    /// Whether `key` came from a reconnect resync page and its live
    /// `MessageCreated` has not been seen. The page is read from the
    /// database and can overtake the event, which must still count as new.
    pub(crate) fn unannounced(&self, key: Id) -> bool {
        self.unannounced.contains(&key)
    }
    /// Own-message deletion markers observed in this session, with bodies/files erased.
    pub fn deleted(&self) -> Vec<&v1::Message> {
        self.deleted.values().collect()
    }
    pub(super) fn tombstone(&mut self, key: Id, mut message: v1::Message) {
        self.remove(key);
        message.content.clear();
        message.gif_id = None;
        message.emoji_refs.clear();
        message.attachments.clear();
        message.link_previews.clear();
        message.mentions.clear();
        message.reply_to = None;
        // Deleting a message deletes its reactions (#79).
        message.reactions.clear();
        message.pinned = false;
        self.deleted.insert(key, message);
    }
    pub(super) fn remove(&mut self, key: Id) {
        self.record(|| Change::Delete(key));
        self.recent.remove(&key);
        self.history.remove(&key);
        self.unannounced.remove(&key);
        self.reacted.remove(&key);
    }
    pub(super) fn upsert(&mut self, message: v1::Message, created: bool) -> Result<(), Error> {
        let key = id(&message.id)?;
        if self.deleted.contains_key(&key) {
            return Ok(());
        }
        if created {
            self.unannounced.remove(&key);
        } else {
            self.record(|| Change::Edit(key, Arc::new(message.clone())));
        }
        if let Some(old) = self.history.get_mut(&key) {
            *old = message.clone();
        }
        if created || self.recent.contains_key(&key) {
            self.recent.insert(key, message);
        }
        if created {
            // Live messages arrive in order: the newest range stays complete.
            self.cover(key, LATEST);
        }
        while self.recent.len() > 200 {
            if let Some((evicted, _)) = self.recent.pop_first()
                && !self.history.contains_key(&evicted)
            {
                self.record(|| Change::Evicted(evicted));
                self.uncover(evicted);
                self.reacted.remove(&evicted);
            }
        }
        Ok(())
    }
    #[cfg(test)]
    pub(super) fn load(
        &mut self,
        page: Vec<v1::Message>,
        fetch: Fetch,
        partial: bool,
    ) -> Result<(), Error> {
        let ticket = self.ticket();
        self.merge(ticket, page, fetch, partial).map(|_| ())
    }

    /// Use the original response to determine coverage, before live
    /// deletions shorten the page or remove one of its endpoints.
    /// A partial page hit the server's byte budget, not the end of history.
    pub(super) fn merge(
        &mut self,
        mut ticket: PageTicket,
        page: Vec<v1::Message>,
        fetch: Fetch,
        partial: bool,
    ) -> Result<Vec<v1::Message>, Error> {
        if !self.pending.ptr_eq(&Arc::downgrade(&ticket.source)) {
            return Err(Error::StateChanged);
        }
        // Validate the complete page before changing anything.
        let mut page: BTreeMap<_, _> = page
            .into_iter()
            .map(|message| Ok((id(&message.id)?, message)))
            .collect::<Result<_, Error>>()?;
        let full = partial || page.len() >= PAGE;
        let first = page.first_key_value().map(|(key, _)| *key);
        let last = page.last_key_value().map(|(key, _)| *key);
        // A short page reached the end of the channel in its direction.
        let (from, to) = match fetch {
            Fetch::Before(before) => (
                if full { first } else { Some(Id::nil()) },
                before.map_or(Some(LATEST), previous),
            ),
            Fetch::After(after) => (next(after), if full { last } else { Some(LATEST) }),
            Fetch::Around(_) if full => (first, last),
            Fetch::Around(_) => (Some(Id::nil()), Some(LATEST)),
        };
        let mut evicted = BTreeSet::new();
        // Replay absolute counts in control-stream order. An edit carries
        // the message body but neither its reactions nor its pin. Even rows not yet cached when
        // the event arrived must reflect both kinds of change.
        loop {
            match ticket.changes.try_recv() {
                Ok(Change::Edit(key, edited)) => {
                    if let Some(row) = page.get_mut(&key) {
                        let reactions = std::mem::take(&mut row.reactions);
                        let pinned = row.pinned;
                        row.clone_from(&edited);
                        row.reactions = reactions;
                        row.pinned = pinned;
                    }
                }
                Ok(Change::Delete(key)) => {
                    page.remove(&key);
                }
                Ok(Change::Reaction(key, emoji, count, mine)) => {
                    if let Some(row) = page.get_mut(&key) {
                        react(row, &emoji, count, mine);
                    }
                }
                Ok(Change::Pin(key, pinned)) => {
                    if let Some(row) = page.get_mut(&key) {
                        row.pinned = pinned;
                    }
                }
                Ok(Change::Evicted(key)) => {
                    evicted.insert(key);
                }
                Ok(Change::Loaded(sequence, keys)) => {
                    if sequence > ticket.sequence {
                        for &key in keys.iter() {
                            if let Some(row) = page.get_mut(&key)
                                && let Some(current) = self.get(key)
                            {
                                row.clone_from(current);
                            }
                        }
                    }
                }
                Err(broadcast::error::TryRecvError::Empty) => break,
                Err(_) => return Err(Error::StateChanged),
            }
        }
        page.retain(|key, _| !self.deleted.contains_key(key));
        for (&key, message) in &mut page {
            if let Some(current) = self.recent.get(&key) {
                message.clone_from(current);
            } else {
                self.history.insert(key, message.clone());
            }
        }
        if let (Some(from), Some(to)) = (from, to) {
            self.cover(from, to);
        }
        // A burst may have pushed live rows out of the rolling window
        // between the server snapshot and this response.
        for key in evicted {
            if self.get(key).is_none() {
                self.uncover(key);
            }
        }
        if ticket.source.receiver_count() > 1 {
            self.record(|| {
                Change::Loaded(ticket.sequence, Arc::new(page.keys().copied().collect()))
            });
        }
        Ok(page.into_values().collect())
    }

    /// Record that every message in `from..=to` is cached, merging the
    /// ranges it overlaps or touches.
    fn cover(&mut self, mut from: Id, mut to: Id) {
        if from > to {
            return;
        }
        let reach = next(to).unwrap_or(to);
        let floor = previous(from);
        let merged: Vec<(Id, Id)> = self
            .known
            .range(..=reach)
            .rev()
            .take_while(|(_, end)| floor.is_none_or(|floor| **end >= floor))
            .map(|(start, end)| (*start, *end))
            .collect();
        for (start, end) in merged {
            self.known.remove(&start);
            from = from.min(start);
            to = to.max(end);
        }
        self.known.insert(from, to);
    }

    /// `key` left the cache although it still exists: the range holding it
    /// splits around it. Parts with no cached message are dropped.
    fn uncover(&mut self, key: Id) {
        let Some((&from, &to)) = self.known.range(..=key).next_back() else {
            return;
        };
        if to < key {
            return;
        }
        self.known.remove(&from);
        for (start, end) in [(Some(from), previous(key)), (next(key), Some(to))] {
            if let (Some(start), Some(end)) = (start, end)
                && start <= end
                && self.holds(start, end)
            {
                self.known.insert(start, end);
            }
        }
    }

    fn holds(&self, from: Id, to: Id) -> bool {
        self.recent.range(from..=to).next().is_some()
            || self.history.range(from..=to).next().is_some()
            || self.deleted.range(from..=to).next().is_some()
    }

    /// The gapless run around `anchor`, or the newest run when `anchor` is
    /// `None` or not cached.
    pub fn segment(&self, anchor: Option<Id>) -> Segment<'_> {
        let cached = |key: &Id| self.get(*key).is_some() || self.deleted.contains_key(key);
        let range = |key: Id| {
            self.known
                .range(..=key)
                .next_back()
                .filter(|(_, to)| **to >= key)
                .map_or((key, key), |(from, to)| (*from, *to))
        };
        let (from, to) = match anchor.filter(cached) {
            Some(anchor) => range(anchor),
            None => match self.known.last_key_value() {
                Some((from, to)) if *to == LATEST => (*from, *to),
                _ => match self.newest().and_then(|m| id(&m.id).ok()) {
                    Some(newest) => range(newest),
                    None => return Segment::default(),
                },
            },
        };
        let within =
            |message: &&v1::Message| id(&message.id).is_ok_and(|key| (from..=to).contains(&key));
        Segment {
            messages: self.ordered().into_iter().filter(within).collect(),
            deleted: self.deleted.values().filter(within).collect(),
            start: from == Id::nil(),
            latest: to == LATEST,
        }
    }

    /// Make the cache match `page` within `span`, a page re-read after a
    /// reconnect. A cached message in the span that the page lacks was
    /// deleted while offline and goes, unless `live` says a live event
    /// brought it since the fetch began. Page entries replace cached copies
    /// (edits made while offline); own deletion markers stay.
    pub(super) fn replace(
        &mut self,
        span: Span,
        page: Vec<v1::Message>,
        live: impl Fn(&Id) -> bool,
    ) -> Result<(), Error> {
        // Validate the complete page before changing anything.
        let page: Vec<_> = page
            .into_iter()
            .map(|message| Ok((id(&message.id)?, message)))
            .collect::<Result<_, Error>>()?;
        let fetched: BTreeSet<Id> = page.iter().map(|(key, _)| *key).collect();
        self.invalidate_pages();
        let first = page.first().map(|(key, _)| *key);
        let gone: Vec<Id> = self
            .recent
            .keys()
            .chain(self.history.keys())
            .filter(|key| span.contains(**key) && !fetched.contains(key) && !live(key))
            .copied()
            .collect();
        for key in gone {
            self.remove(key);
        }
        for (key, message) in page {
            if self.deleted.contains_key(&key) {
                continue;
            }
            let recent = self.recent.get_mut(&key);
            let known = recent.is_some() || self.history.contains_key(&key);
            if let Some(old) = recent {
                old.clone_from(&message);
            }
            if !known {
                self.unannounced.insert(key);
            }
            if !known || self.history.contains_key(&key) {
                self.history.insert(key, message);
            }
        }
        // A page can come back filtered by live deletes, so its length does
        // not show the channel's first message: only `from` or an empty page
        // does. Dropped older messages are then simply not cached.
        let from = span.from.or(first).unwrap_or(Id::nil());
        if span.from.is_none() {
            // Out of pages: what was older is gone, and so is its coverage,
            // also in a range that reaches into the page.
            self.known = std::mem::take(&mut self.known)
                .into_iter()
                .filter(|(_, end)| *end >= from)
                .map(|(start, end)| (start.max(from), end))
                .collect();
        }
        if let Some(to) = span.before.map_or(Some(LATEST), previous) {
            self.cover(from, to);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn displayed_messages_survive_live_eviction_but_follow_edits_and_deletes() {
        let mut cache = MessageCache::default();
        let message = |value: u128| v1::Message {
            id: value.to_be_bytes().to_vec().into(),
            content: value.to_string(),
            ..Default::default()
        };
        cache.upsert(message(1), true).unwrap();
        cache.retain_loaded();
        for value in 2..=202 {
            cache.upsert(message(value), true).unwrap();
        }
        assert_eq!(cache.recent_len(), 200);
        assert_eq!(cache.ordered()[0].content, "1");
        let mut edited = message(1);
        edited.content = "edited".into();
        cache.upsert(edited, false).unwrap();
        assert_eq!(cache.ordered()[0].content, "edited");
        cache.remove(Id::from_bytes(1_u128.to_be_bytes()));
        assert!(cache.ordered().iter().all(|m| m.content != "edited"));
    }

    fn message(value: u128) -> v1::Message {
        page(value..value + 1).remove(0)
    }
    fn page(ids: std::ops::Range<u128>) -> Vec<v1::Message> {
        ids.map(|value| v1::Message {
            id: value.to_be_bytes().to_vec().into(),
            ..Default::default()
        })
        .collect()
    }
    fn key(value: u128) -> Id {
        Id::from_bytes(value.to_be_bytes())
    }
    fn run(cache: &MessageCache, anchor: u128) -> Vec<u128> {
        cache
            .segment(Some(key(anchor)))
            .messages
            .iter()
            .map(|m| u128::from_be_bytes(m.id[..].try_into().unwrap()))
            .collect()
    }
    #[test]
    fn only_outstanding_pages_retain_changes_and_lag_never_partially_applies() {
        let mut cache = MessageCache::default();
        let cancelled = cache.ticket();
        cache.remove(key(1));
        drop(cancelled);
        assert!(cache.pending.upgrade().is_none());

        let failed = cache.ticket();
        assert!(
            cache
                .merge(
                    failed,
                    vec![v1::Message::default()],
                    Fetch::Before(None),
                    false
                )
                .is_err()
        );
        assert!(cache.pending.upgrade().is_none());

        let lagged = cache.ticket();
        for _ in 0..PAGE_CHANGES {
            cache.remove(key(1));
        }
        let current = cache.ticket();
        cache.remove(key(2));
        assert!(matches!(
            cache.merge(lagged, page(1..4), Fetch::Before(None), false),
            Err(Error::StateChanged)
        ));
        assert_eq!(cache.history_len(), 0);
        assert!(!cache.segment(None).latest);
        cache
            .merge(current, page(2..4), Fetch::Before(None), false)
            .unwrap();
        assert_eq!(run(&cache, 3), [3]);
        assert!(cache.pending.upgrade().is_none());
    }

    #[test]
    fn history_does_not_hide_a_gap_left_by_live_eviction() {
        let mut cache = MessageCache::default();
        let ticket = cache.ticket();
        for row in page(51..252) {
            cache.upsert(row, true).unwrap();
        }
        cache
            .merge(ticket, page(1..51), Fetch::Before(None), false)
            .unwrap();
        assert_eq!(run(&cache, 10), (1..51).collect::<Vec<_>>());
        assert!(!cache.segment(Some(key(10))).latest);
        assert_eq!(run(&cache, 200), (52..252).collect::<Vec<_>>());
        cache
            .load(page(51..101), Fetch::After(key(50)), false)
            .unwrap();
        assert_eq!(run(&cache, 10), (1..252).collect::<Vec<_>>());
    }

    #[test]
    fn a_resync_that_drops_older_messages_forgets_their_coverage() {
        let mut cache = MessageCache::default();
        cache
            .load(page(1000..1050), Fetch::Before(None), false)
            .unwrap();
        cache
            .load(page(100..150), Fetch::Around(key(120)), false)
            .unwrap();
        // Out of resync pages: everything older than the page goes.
        let span = Span {
            from: None,
            before: Some(key(1000)),
        };
        cache.replace(span, page(950..1000), |_| false).unwrap();
        assert_eq!(run(&cache, 1000), (950..1050).collect::<Vec<_>>());
        assert!(!cache.segment(None).start);
        // Pages around the dropped run must not be joined through it.
        cache
            .load(page(140..190), Fetch::Around(key(160)), false)
            .unwrap();
        cache
            .load(page(50..100), Fetch::Before(Some(key(100))), false)
            .unwrap();
        assert_eq!(run(&cache, 160), (140..190).collect::<Vec<_>>());
        assert_eq!(run(&cache, 60), (50..100).collect::<Vec<_>>());
    }
    #[test]
    fn a_resync_out_of_pages_leaves_dropped_messages_loadable() {
        // Loaded from the first message to 400, then live from 500.
        let mut cache = MessageCache::default();
        cache
            .load(page(1..41), Fetch::Before(Some(key(41))), false)
            .unwrap();
        cache.cover(key(41), key(400));
        cache.upsert(message(400), true).unwrap();
        assert!(cache.segment(None).start);
        let span = Span {
            from: None,
            before: Some(key(400)),
        };
        cache.replace(span, page(350..400), |_| false).unwrap();
        assert_eq!(run(&cache, 400), (350..401).collect::<Vec<_>>());
        assert!(
            !cache.segment(None).start,
            "messages 1 to 349 can no longer be loaded"
        );
    }

    #[test]
    fn a_new_connection_ends_the_newest_run_at_its_last_message() {
        let mut cache = MessageCache::default();
        cache.load(page(1..11), Fetch::Before(None), false).unwrap();
        assert!(cache.segment(None).latest);
        cache.disconnected();
        assert_eq!(run(&cache, 10), (1..11).collect::<Vec<_>>());
        assert!(cache.segment(None).start && !cache.segment(None).latest);
        // A live message does not join it: 11 to 14 may exist.
        cache.upsert(message(15), true).unwrap();
        assert_eq!(run(&cache, 15), [15]);
        assert!(cache.segment(None).latest);
        assert_eq!(run(&cache, 10), (1..11).collect::<Vec<_>>());
        // A second outage before anything was loaded keeps both gaps.
        cache.disconnected();
        assert!(!cache.segment(None).latest);
        cache.upsert(message(20), true).unwrap();
        assert_eq!(run(&cache, 20), [20]);
        assert_eq!(run(&cache, 15), [15]);
        // The first catch-up page joins what it reaches, without duplicates.
        let span = Span {
            from: Some(key(8)),
            before: None,
        };
        cache.replace(span, page(8..21), |_| false).unwrap();
        assert_eq!(run(&cache, 1), (1..21).collect::<Vec<_>>());
        assert!(cache.segment(None).latest);
    }

    #[test]
    fn an_empty_channel_is_also_out_of_date_after_a_new_connection() {
        let mut cache = MessageCache::default();
        assert_eq!(cache.floor(), None);
        cache.load(Vec::new(), Fetch::Before(None), false).unwrap();
        cache.disconnected();
        assert!(!cache.segment(None).latest);
        // Still to be caught up after another outage.
        cache.disconnected();
        assert_eq!(cache.floor(), Some(LATEST));
        cache.upsert(message(5), true).unwrap();
        assert!(!cache.segment(None).start);
        cache
            .load(page(3..5), Fetch::Before(Some(key(5))), false)
            .unwrap();
        assert_eq!(run(&cache, 5), [3, 4, 5]);
        assert!(cache.segment(None).start && cache.segment(None).latest);
    }

    #[test]
    fn short_pages_mark_the_ends_of_the_channel() {
        let mut cache = MessageCache::default();
        cache
            .load(page(10..20), Fetch::Around(key(15)), false)
            .unwrap();
        let segment = cache.segment(None);
        assert!(segment.start && segment.latest);
        let mut cache = MessageCache::default();
        cache
            .load(page(10..60), Fetch::Around(key(30)), false)
            .unwrap();
        cache
            .load(page(60..70), Fetch::After(key(59)), false)
            .unwrap();
        let segment = cache.segment(Some(key(30)));
        assert!(!segment.start && segment.latest);
        assert_eq!(segment.messages.len(), 60);
        // An empty channel is one complete, empty run.
        let mut cache = MessageCache::default();
        cache.load(Vec::new(), Fetch::Before(None), false).unwrap();
        let segment = cache.segment(None);
        assert!(segment.start && segment.latest && segment.messages.is_empty());
    }
}
