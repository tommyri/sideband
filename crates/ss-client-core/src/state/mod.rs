//! Read-only shared state, updated in control-stream order by the client worker.

mod messages;
mod paging;
pub mod views;
use crate::{ClientEvent, ConnectionState, Error};
pub(crate) use messages::{Fetch, Span};
pub use messages::{MessageCache, Segment};
pub(crate) use paging::WelcomePages;
use parking_lot::{RwLock, RwLockReadGuard};
use ss_core::{Id, Permissions};
use ss_proto::{
    v1::{self, server_envelope::Msg},
    validate::id_from_bytes,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use views::View;

/// A consistent view of one server. Maps use validated ULIDs; voice uses the
/// connection id because a member can have several simultaneous sessions.
#[derive(Debug, Clone, Default)]
pub struct State {
    /// Projection revisions read atomically with this snapshot.
    pub views: views::Revisions,
    /// Current lifecycle. Old state is retained during reconnect, then replaced.
    pub connection: ConnectionState,
    /// Public server description.
    pub server: Option<v1::ServerInfo>,
    /// Authenticated profile.
    pub own_user: Option<v1::User>,
    /// This client's connection, the key of its own entry in `voice_states`
    /// and the `conn_id` of its own tracks. Other devices signed in to the
    /// same account have other connections. `None` from older servers.
    pub own_conn: Option<Id>,
    /// Guild channels keyed by id. Use `channel_tree` for display order.
    pub channels: BTreeMap<Id, v1::Channel>,
    /// Direct and group conversations.
    pub direct_messages: BTreeMap<Id, v1::Channel>,
    /// Chats beside the apps that this device follows. The server sends one
    /// while the member may read it.
    pub app_chats: BTreeMap<Id, AppChat>,
    /// Set when the server sent only the most recently active conversations.
    /// [`crate::Client::list_dms`] loads the rest; `None` once all are here.
    pub direct_messages_next: Option<bytes::Bytes>,
    /// Unread messages beyond the current page, capped at 100 by the server.
    /// None after a live change affects a not-yet-loaded conversation.
    pub older_dm_unread: Option<u32>,
    /// Roles keyed by id.
    pub roles: BTreeMap<Id, v1::Role>,
    /// Members received so far, including current presence and role ids.
    pub members: BTreeMap<Id, v1::Member>,
    /// Active voice memberships keyed by connection id.
    pub voice_states: BTreeMap<Id, v1::VoiceState>,
    /// Media track descriptions.
    pub tracks: BTreeMap<u32, v1::Track>,
    /// Own read cursors.
    pub read_states: BTreeMap<Id, v1::ReadState>,
    /// DMs whose `unread_count` in `read_states` starts from a server count
    /// (`dm-unread-counts`) and has followed every live message since. Use
    /// [`crate::unread::unread_count`] rather than reading it directly.
    pub unread_counted: BTreeSet<Id>,
    /// Unread messages about a topic this member followed when they were
    /// posted, by channel. Each counts as a mention for this member.
    pub followed: BTreeMap<Id, BTreeSet<Id>>,
    /// Recent messages plus explicitly loaded historical pages.
    pub messages: BTreeMap<Id, MessageCache>,
    /// Invites observed since connect, for authorized users.
    pub invites: BTreeMap<Id, v1::Invite>,
    /// Profile sessions only: the membership's recovery-grant generation from
    /// the latest Welcome. Grants for other devices are signed at this value.
    pub profile_grant_generation: Option<u64>,
    /// Session generation, advanced only when a Welcome snapshot is installed.
    pub generation: u64,
    /// The custom emoji set and whether it is current ([`crate::emoji`]).
    /// Kept across snapshots and checked against each one's marker.
    pub emoji: crate::emoji::EmojiState,
    /// Monotonic local revision, advanced by every change.
    pub revision: u64,
}

// Match the server's @everyone word-boundary rule. Explicit mention IDs are
// already canonical bytes on the wire, including alias spellings in content.
pub(crate) fn mentions_user(message: &v1::Message, own: &bytes::Bytes) -> bool {
    if message
        .author
        .as_ref()
        .is_some_and(|author| author.id == own)
    {
        return false;
    }
    message.mentions.contains(own)
        || message
            .content
            .match_indices("@everyone")
            .any(|(index, _)| {
                message.content[..index]
                    .chars()
                    .next_back()
                    .is_none_or(|c| !c.is_ascii_alphanumeric())
                    && message.content[index + "@everyone".len()..]
                        .chars()
                        .next()
                        .is_none_or(|c| !c.is_ascii_alphanumeric())
            })
}

impl State {
    /// Whether a current message mentions the signed-in user (including @everyone).
    pub fn mentions_me(&self, message: &v1::Message) -> bool {
        self.own_user
            .as_ref()
            .is_some_and(|own| mentions_user(message, &own.id))
    }

    /// Whether a current message alerts the signed-in user the way a mention
    /// does: it mentions them, or it is about a topic they follow.
    pub fn alerts_me(&self, message: &v1::Message) -> bool {
        self.mentions_me(message)
            || id(&message.channel_id)
                .ok()
                .zip(id(&message.id).ok())
                .is_some_and(|(channel, key)| self.follows(channel, key))
    }

    fn follows(&self, channel: Id, message: Id) -> bool {
        self.followed
            .get(&channel)
            .is_some_and(|messages| messages.contains(&message))
    }

    /// Depth-first channel tree, siblings sorted by (position, id). Missing
    /// parents and cycles cannot hide a visible channel or recurse forever.
    pub fn channel_tree(&self) -> Vec<&v1::Channel> {
        let mut children: BTreeMap<Option<Id>, Vec<(Id, &v1::Channel)>> = BTreeMap::new();
        for (&key, channel) in &self.channels {
            let parent = channel
                .parent_id
                .as_deref()
                .and_then(|raw| id(raw).ok())
                .filter(|parent| self.channels.contains_key(parent));
            children.entry(parent).or_default().push((key, channel));
        }
        for siblings in children.values_mut() {
            siblings.sort_by_key(|(key, channel)| (channel.position, *key));
        }
        let mut stack: Vec<_> = children
            .get(&None)
            .into_iter()
            .flatten()
            .rev()
            .copied()
            .collect();
        let mut visited = std::collections::BTreeSet::new();
        let mut result = Vec::new();
        loop {
            if let Some((key, channel)) = stack.pop() {
                if !visited.insert(key) {
                    continue;
                }
                result.push(channel);
                stack.extend(
                    children
                        .get(&Some(key))
                        .into_iter()
                        .flatten()
                        .rev()
                        .copied(),
                );
            } else if let Some((&key, channel)) =
                self.channels.iter().find(|(key, _)| !visited.contains(key))
            {
                stack.push((key, channel));
            } else {
                break;
            }
        }
        result
    }

    /// Server-resolved permissions. None means an older server did not supply
    /// them; never guess by ignoring channel overrides.
    ///
    /// Bits a newer server grants that this build has no name for are left
    /// out: no feature here could use them. The channel keeps the raw mask.
    pub fn permissions(&self, channel: Id) -> Option<Permissions> {
        self.conversation(channel)?
            .effective_permissions
            .map(Permissions::from_bits_truncate)
    }

    /// A channel, a direct conversation or the chat beside an app.
    pub fn conversation(&self, channel: Id) -> Option<&v1::Channel> {
        self.channels
            .get(&channel)
            .or_else(|| self.direct_messages.get(&channel))
            .or_else(|| self.app_chats.get(&channel).map(|chat| &chat.channel))
    }
}

/// The chat beside an app.
#[derive(Clone, Debug)]
pub struct AppChat {
    /// Its channel.
    pub channel: v1::Channel,
    /// The `watch_id`s of the app it came with.
    watches: BTreeSet<u32>,
}

/// The session and the live updates for one history request.
pub(crate) struct Ticket {
    generation: u64,
    page: messages::PageTicket,
}

/// Cloneable read handle. Callers cannot mutate the mirror.
#[derive(Clone)]
pub struct StateStore(
    Arc<RwLock<State>>,
    tokio::sync::broadcast::Sender<views::Change>,
);

impl Default for StateStore {
    fn default() -> Self {
        Self(Arc::default(), tokio::sync::broadcast::channel(128).0)
    }
}

impl StateStore {
    /// Borrow the current snapshot. Drop the guard before awaiting anything.
    pub fn read(&self) -> RwLockReadGuard<'_, State> {
        self.0.read()
    }
    /// Retain the current live window as explicitly loaded history for a host
    /// displaying this channel. Call before reading a presentation snapshot.
    /// Other channels retain the normal bounded live window. Edits/deletions
    /// still update this cache in control-stream order.
    pub fn retain_loaded_messages(&self, channel: Id) {
        let mut state = self.0.write();
        let last = state.messages.values().map(MessageCache::displayed).max();
        if let Some(cache) = state.messages.get_mut(&channel) {
            cache.retain_loaded();
            if last != Some(cache.displayed()) || last == Some(0) {
                cache.set_displayed(last.unwrap_or(0) + 1);
            }
        }
    }
    /// How recently a host displayed `channel` (higher is later, 0 is
    /// never), or `None` once its cached messages or access to it are gone.
    pub(crate) fn displayed(&self, channel: Id) -> Option<u64> {
        let state = self.0.read();
        crate::authority::ChatRights::of(&state, channel)?;
        state.messages.get(&channel).map(MessageCache::displayed)
    }
    /// Owned copy for hosts that cannot retain a read guard.
    pub fn snapshot(&self) -> State {
        self.0.read().clone()
    }
    pub(crate) fn connection(&self, value: ConnectionState) {
        let mut state = self.0.write();
        if state.connection == value {
            return;
        }
        let ended = matches!(
            value,
            ConnectionState::Disconnected | ConnectionState::Failed(_)
        ) || (matches!(value, ConnectionState::Reconnecting { .. })
            && !matches!(state.connection, ConnectionState::Reconnecting { .. }));
        state.connection = value;
        if ended {
            self.reset_views(&mut state);
        } else {
            // The same seat becomes ready when restoration completes, even
            // when the server has no voice membership delta to send.
            self.publish(&mut state, vec![View::Status, View::Call]);
        }
    }

    pub(crate) fn welcome(&self, welcome: &v1::Welcome) -> Result<Option<WelcomePages>, Error> {
        self.install(welcome, ConnectionState::Connected)
    }

    pub(crate) fn install(
        &self,
        welcome: &v1::Welcome,
        connection: ConnectionState,
    ) -> Result<Option<WelcomePages>, Error> {
        let snapshot = welcome
            .snapshot
            .as_ref()
            .ok_or(Error::Protocol("missing snapshot"))?;
        let user = welcome
            .user
            .as_ref()
            .ok_or(Error::Protocol("missing own user"))?;
        let account = id(&user.id)?;
        let own_conn = if welcome.conn_id.is_empty() {
            None
        } else {
            Some(id(&welcome.conn_id)?)
        };
        let mut next = State {
            server: welcome.server_info.clone(),
            own_user: Some(user.clone()),
            own_conn,
            profile_grant_generation: welcome.profile_grant_generation,
            connection,
            ..State::default()
        };
        for channel in snapshot.channels.iter().chain(&snapshot.direct_messages) {
            next.channel(channel.clone())?;
        }
        next.older_dm_unread = snapshot
            .direct_messages_next
            .as_ref()
            .map(|_| snapshot.older_dm_unread);
        next.direct_messages_next
            .clone_from(&snapshot.direct_messages_next);
        for role in &snapshot.roles {
            next.roles.insert(id(&role.id)?, role.clone());
        }
        for member in &snapshot.members {
            next.member(member.clone())?;
        }
        for voice in &snapshot.voice_states {
            next.voice_states.insert(id(&voice.conn_id)?, voice.clone());
        }
        for track in &snapshot.tracks {
            next.tracks.insert(track.track_id, track.clone());
        }
        let counts = crate::unread::counts_dm_unread(&next);
        for read in &snapshot.read_states {
            let key = id(&read.channel_id)?;
            if counts && next.direct_messages.contains_key(&key) {
                next.unread_counted.insert(key);
            }
            next.read_states.insert(key, read.clone());
        }
        let mut state = self.0.write();
        next.generation = state.generation.wrapping_add(1);
        let pages = welcome
            .paging
            .as_ref()
            .map(|start| WelcomePages::new(start, account, next.generation))
            .transpose()?;
        if state.own_user.as_ref().is_some_and(|own| own.id == user.id) {
            next.messages = std::mem::take(&mut state.messages);
            next.messages.retain(|channel, _| {
                next.channels.contains_key(channel) || next.direct_messages.contains_key(channel)
            });
            next.followed = std::mem::take(&mut state.followed);
            next.followed
                .retain(|channel, _| next.messages.contains_key(channel));
            // Messages sent in between are in neither the cache nor the
            // snapshot.
            for cache in next.messages.values_mut() {
                cache.disconnected();
            }
        }
        next.revision = state.revision.wrapping_add(1);
        next.emoji = std::mem::take(&mut state.emoji);
        let supported = next
            .server
            .as_ref()
            .is_some_and(|server| server.features.iter().any(|f| f == crate::emoji::FEATURE));
        next.emoji
            .install(supported, snapshot.emoji_revision.as_deref());
        *state = next;
        self.reset_views(&mut state);
        Ok(pages)
    }

    /// See [`crate::Client::seed_emoji`].
    pub(crate) fn seed_emoji(&self, set: crate::emoji::EmojiSet) -> bool {
        let mut state = self.0.write();
        let seeded = state.emoji.seed(set);
        if seeded {
            state.revision = state.revision.wrapping_add(1);
        }
        seeded
    }

    /// Start an emoji fetch for the current snapshot, if one is needed.
    pub(crate) fn begin_emoji(&self) -> Option<u64> {
        let mut state = self.0.write();
        if state.connection != ConnectionState::Connected {
            return None;
        }
        state.emoji.begin()
    }

    pub(crate) fn finish_emoji(
        &self,
        fetch: u64,
        set: crate::emoji::EmojiSet,
    ) -> Result<crate::emoji::EmojiChange, Error> {
        let mut state = self.0.write();
        let change = state.emoji.finish(fetch, set)?;
        state.revision = state.revision.wrapping_add(1);
        Ok(change)
    }

    pub(crate) fn abandon_emoji(&self, fetch: u64) {
        self.0.write().emoji.abandon(fetch);
    }

    /// Merges a `ListDms` page fetched for snapshot `generation`. Live
    /// copies already held win: the page is never newer than an event.
    pub(crate) fn direct_page(&self, generation: u64, page: &v1::DmPage) -> Result<(), Error> {
        let mut state = self.0.write();
        if state.generation != generation {
            return Err(Error::StateChanged);
        }
        let mut fresh = BTreeSet::new();
        for channel in &page.channels {
            let key = id(&channel.id)?;
            if !state.direct_messages.contains_key(&key) {
                state.channel(channel.clone())?;
                fresh.insert(key);
            }
        }
        let counts = crate::unread::counts_dm_unread(&state);
        for read in &page.read_states {
            let key = id(&read.channel_id)?;
            // An entry made from live messages has no server count, and one
            // for a conversation new to this state has seen no live message.
            let held = state.read_states.contains_key(&key);
            if held && (state.unread_counted.contains(&key) || !fresh.contains(&key)) {
                continue;
            }
            state.read_states.insert(key, read.clone());
            if counts {
                state.unread_counted.insert(key);
            }
        }
        state.older_dm_unread = page.next.as_ref().map(|_| page.older_dm_unread);
        state.direct_messages_next.clone_from(&page.next);
        state.revision = state.revision.wrapping_add(1);
        self.publish(&mut state, vec![View::Channels, View::Unread]);
        Ok(())
    }

    pub(crate) fn apply(&self, message: Msg) -> Result<ClientEvent, Error> {
        let mut state = self.0.write();
        let input = views::Input::capture(&state, &message);
        let event = state.apply(message)?;
        state.revision = state.revision.wrapping_add(1);
        input.commit(self, &mut state, &event);
        Ok(event)
    }

    /// Note where a history fetch starts, for [`Self::history`].
    pub(crate) fn ticket(&self, channel: Id) -> Result<Ticket, Error> {
        let mut state = self.0.write();
        if state.connection != ConnectionState::Connected {
            return Err(Error::Disconnected);
        }
        if crate::authority::ChatRights::of(&state, channel).is_none() {
            return Err(Error::StateChanged);
        }
        Ok(Ticket {
            generation: state.views.cursor().generation,
            page: state.messages.entry(channel).or_default().ticket(),
        })
    }

    /// Merge and return the same reconciled rows under the store lock.
    pub(crate) fn history(
        &self,
        channel: Id,
        ticket: Ticket,
        fetch: Fetch,
        page: Vec<v1::Message>,
        partial: bool,
    ) -> Result<Vec<v1::Message>, Error> {
        let mut state = self.0.write();
        if state.views.cursor().generation != ticket.generation
            || state.connection != ConnectionState::Connected
            || crate::authority::ChatRights::of(&state, channel).is_none()
        {
            return Err(Error::StateChanged);
        }
        let before = views::Badge::read(&state, channel);
        let rows = state
            .messages
            .get_mut(&channel)
            .ok_or(Error::StateChanged)?
            .merge(ticket.page, page, fetch, partial)?;
        state.revision = state.revision.wrapping_add(1);
        let changed = before.conversation(&state, channel);
        self.publish(&mut state, changed);
        Ok(rows)
    }

    /// Loaded channels and the oldest cached id: how far back a reconnect
    /// resync re-reads each one.
    pub(crate) fn resync_floors(&self) -> Vec<(Id, Id)> {
        self.0
            .read()
            .messages
            .iter()
            .filter_map(|(&channel, cache)| cache.floor().map(|floor| (channel, floor)))
            .collect()
    }

    /// Merge a reconnect resync page fetched for snapshot `generation`: the
    /// page replaces the cached messages in `span`, except those `live`
    /// events brought since the fetch began. Runs while connected,
    /// concurrently with live events.
    pub(crate) fn resync(
        &self,
        generation: u64,
        channel: Id,
        span: Span,
        page: Vec<v1::Message>,
        live: impl Fn(&Id) -> bool,
    ) -> Result<(), Error> {
        let mut state = self.0.write();
        if state.generation != generation || state.conversation(channel).is_none() {
            return Err(Error::StateChanged);
        }
        let before = views::Badge::read(&state, channel);
        state
            .messages
            .entry(channel)
            .or_default()
            .replace(span, page, live)?;
        state.revision = state.revision.wrapping_add(1);
        let changed = before.conversation(&state, channel);
        self.publish(&mut state, changed);
        Ok(())
    }
}

pub(crate) fn id(bytes: &[u8]) -> Result<Id, Error> {
    id_from_bytes(bytes).map_err(|_| Error::Protocol("invalid entity id"))
}

impl State {
    fn channel(&mut self, channel: v1::Channel) -> Result<(), Error> {
        // Masks stay raw, unknown bits included (`02-protocol.md` §7): a
        // newer server may grant bits this build has no name for.
        let key = id(&channel.id)?;
        if self.permissions(key)
            != channel
                .effective_permissions
                .map(Permissions::from_bits_truncate)
            && let Some(cache) = self.messages.get_mut(&key)
        {
            cache.invalidate_pages();
        }
        self.channels.remove(&key);
        self.direct_messages.remove(&key);
        if matches!(
            v1::ChannelKind::try_from(channel.kind),
            Ok(v1::ChannelKind::Dm | v1::ChannelKind::GroupDm)
        ) {
            self.direct_messages.insert(key, channel);
        } else {
            self.channels.insert(key, channel);
        }
        Ok(())
    }
    /// The chat that came with an update of an app, if the member can read one.
    fn app_chat(&mut self, update: &v1::AppUpdate) -> Result<(), Error> {
        let sent = update
            .chat
            .as_ref()
            .map(|chat| {
                let channel = chat
                    .channel
                    .as_ref()
                    .ok_or(Error::Protocol("missing channel"))?;
                Ok::<_, Error>((id(&channel.id)?, channel, chat.read_state.as_ref()))
            })
            .transpose()?;
        if update.reset || sent.is_some() {
            self.leave_app_chats(update.watch_id, sent.as_ref().map(|(key, ..)| *key));
        }
        let Some((key, channel, read)) = sent else {
            return Ok(());
        };
        let chat = self.app_chats.entry(key).or_insert_with(|| AppChat {
            channel: channel.clone(),
            watches: BTreeSet::new(),
        });
        chat.channel.clone_from(channel);
        chat.watches.insert(update.watch_id);
        if let Some(read) = read {
            self.read_states.insert(key, read.clone());
            self.unread_counted.insert(key);
        }
        Ok(())
    }

    /// Forgets the chats that came with `watch`, except `kept`.
    fn leave_app_chats(&mut self, watch: u32, kept: Option<Id>) {
        let left: Vec<Id> = self
            .app_chats
            .iter_mut()
            .filter_map(|(key, chat)| {
                (Some(*key) != kept && chat.watches.remove(&watch) && chat.watches.is_empty())
                    .then_some(*key)
            })
            .collect();
        for key in left {
            self.app_chats.remove(&key);
            self.messages.remove(&key);
            self.followed.remove(&key);
            self.read_states.remove(&key);
            self.unread_counted.remove(&key);
        }
    }

    fn member(&mut self, member: v1::Member) -> Result<(), Error> {
        let user = member
            .user
            .as_ref()
            .ok_or(Error::Protocol("missing member profile"))?;
        let key = id(&user.id)?;
        if self.own_user.as_ref().is_some_and(|own| own.id == user.id) {
            self.own_user = Some(user.clone());
        }
        if user.deleted {
            // Loaded messages name their author, who is "Deleted member" now.
            for cache in self.messages.values_mut() {
                cache.author_deleted(user);
            }
        }
        self.members.insert(key, member);
        Ok(())
    }
    fn message(
        &mut self,
        message: Option<v1::Message>,
        deleted: bool,
        created: bool,
    ) -> Result<ClientEvent, Error> {
        let mut message = message.ok_or(Error::Protocol("missing message"))?;
        let channel = id(&message.channel_id)?;
        let key = id(&message.id)?;
        if self.conversation(channel).is_none() {
            return Ok(ClientEvent::MessagesChanged { channel });
        }
        let followed = self.follows(channel, key);
        let cache = self.messages.entry(channel).or_default();
        // Message events carry no reactions or pin (`Message.reactions`): an
        // edit, a late link preview, or a creation a resync page overtook
        // keeps the ones already held.
        if let Some(held) = cache.get(key) {
            if message.reactions.is_empty() {
                message.reactions.clone_from(&held.reactions);
            }
            message.pinned = held.pinned;
        }
        // Message events do not carry a refreshed read state. Maintain the live
        // delta over the server's snapshot count, deduplicating cached echoes.
        // ReadStateUpdated remains authoritative and replaces this count.
        if let Some(own) = self.own_user.as_ref() {
            // A resync page that overtook this event is not an earlier copy:
            // the snapshot did not count the message, so this event does.
            let previous = cache
                .get(key)
                .filter(|_| !(created && cache.unannounced(key)));
            let before = previous.is_some_and(|m| followed || mentions_user(m, &own.id));
            let after = !deleted
                && (created || previous.is_some())
                && (followed || mentions_user(&message, &own.id));
            // DM unread counts: a new message from someone else adds one, and
            // deleting one takes it away. Every message after the cursor
            // that still exists is in the count, cached or not.
            let from_other = message
                .author
                .as_ref()
                .is_none_or(|author| author.id != own.id);
            let counts = self.direct_messages.contains_key(&channel)
                || self.app_chats.contains_key(&channel);
            let unread = if !counts || !from_other {
                0
            } else if deleted {
                -1
            } else {
                i8::from(created && previous.is_none())
            };
            if before != after || unread != 0 {
                let read = self
                    .read_states
                    .entry(channel)
                    .or_insert_with(|| v1::ReadState {
                        channel_id: message.channel_id.clone(),
                        last_read_message_id: Id::nil().as_bytes().to_vec().into(),
                        ..Default::default()
                    });
                if message.id > read.last_read_message_id {
                    if before != after {
                        read.mention_count = if after {
                            read.mention_count.saturating_add(1)
                        } else {
                            read.mention_count.saturating_sub(1)
                        };
                    }
                    read.unread_count = match unread {
                        1 => read.unread_count.saturating_add(1),
                        -1 => read.unread_count.saturating_sub(1),
                        _ => read.unread_count,
                    };
                }
            }
        }
        if deleted {
            if cache.get(key).is_some()
                && self.own_user.as_ref().is_some_and(|own| {
                    message
                        .author
                        .as_ref()
                        .is_some_and(|author| author.id == own.id)
                })
            {
                cache.tombstone(key, message.clone());
            } else {
                cache.remove(key);
            }
        } else {
            cache.upsert(message.clone(), created)?;
        }
        let counted = match self.app_chats.get_mut(&channel) {
            Some(chat) => Some(&mut chat.channel),
            None => self.direct_messages.get_mut(&channel),
        };
        if let Some(dm) = counted {
            if deleted && dm.last_message_id.as_ref() == Some(&message.id) {
                dm.last_message_id = cache.newest().map(|m| m.id.clone());
            } else if created
                && dm
                    .last_message_id
                    .as_ref()
                    .is_none_or(|last| last < &message.id)
            {
                dm.last_message_id = Some(message.id);
            }
        }
        Ok(ClientEvent::MessagesChanged { channel })
    }

    /// A `ReactionAdded` (`added`) or `ReactionRemoved`: the emoji's count
    /// becomes the event's, and the member's own flag follows their own
    /// changes. Events arrive in the order the server stored them, so the
    /// last count is the server's.
    fn reaction(
        &mut self,
        message: &[u8],
        channel: &[u8],
        user: &[u8],
        emoji: &v1::ReactionEmoji,
        count: u32,
        added: bool,
    ) -> Result<ClientEvent, Error> {
        let channel = id(channel)?;
        let key = id(message)?;
        let mine = self
            .own_user
            .as_ref()
            .is_some_and(|own| own.id.as_ref() == user)
            .then_some(added);
        if let Some(cache) = self.messages.get_mut(&channel) {
            cache.react(key, emoji, count, mine);
        }
        Ok(ClientEvent::MessagesChanged { channel })
    }

    /// A `MessagePinned` or `MessageUnpinned`.
    fn pin(&mut self, message: &[u8], channel: &[u8], pinned: bool) -> Result<ClientEvent, Error> {
        let channel = id(channel)?;
        let key = id(message)?;
        if let Some(cache) = self.messages.get_mut(&channel) {
            cache.pin(key, pinned);
        }
        Ok(ClientEvent::MessagesChanged { channel })
    }

    #[allow(clippy::too_many_lines, reason = "exhaustive protocol event reducer")]
    fn apply(&mut self, message: Msg) -> Result<ClientEvent, Error> {
        use ClientEvent as E;
        Ok(match message {
            Msg::ChannelCreated(event) => {
                let channel = event.channel.ok_or(Error::Protocol("missing channel"))?;
                let key = id(&channel.id)?;
                // A new conversation without messages has nothing unread; one
                // announced with history has no server count here.
                let new = !self.direct_messages.contains_key(&key);
                let empty = channel.last_message_id.is_none();
                self.channel(channel)?;
                if new && self.direct_messages.contains_key(&key) {
                    if empty {
                        self.unread_counted.insert(key);
                    } else if self.older_dm_unread.is_some_and(|n| n > 0) {
                        // This thread may already be included in the subtotal.
                        self.older_dm_unread = None;
                    }
                }
                E::ChannelsChanged
            }
            Msg::ChannelUpdated(event) => {
                self.channel(event.channel.ok_or(Error::Protocol("missing channel"))?)?;
                E::ChannelsChanged
            }
            Msg::ChannelDeleted(event) => {
                let key = id(&event.channel.ok_or(Error::Protocol("missing channel"))?.id)?;
                self.channels.remove(&key);
                self.direct_messages.remove(&key);
                self.messages.remove(&key);
                self.followed.remove(&key);
                self.read_states.remove(&key);
                self.unread_counted.remove(&key);
                self.voice_states.retain(|_, voice| {
                    voice.channel_id.as_deref().and_then(|raw| id(raw).ok()) != Some(key)
                });
                self.tracks
                    .retain(|_, track| id(&track.channel_id).ok() != Some(key));
                E::ChannelsChanged
            }
            Msg::MemberJoined(event) => {
                self.member(event.member.ok_or(Error::Protocol("missing member"))?)?;
                E::MembersChanged
            }
            Msg::MemberUpdated(event) => {
                self.member(event.member.ok_or(Error::Protocol("missing member"))?)?;
                E::MembersChanged
            }
            Msg::MemberLeft(event) => {
                let user = event
                    .member
                    .and_then(|m| m.user)
                    .ok_or(Error::Protocol("missing member"))?;
                self.members.remove(&id(&user.id)?);
                self.voice_states
                    .retain(|_, voice| voice.user_id != user.id);
                self.tracks.retain(|_, track| track.user_id != user.id);
                E::MembersChanged
            }
            Msg::PresenceUpdated(event) => {
                if let Some(member) = self.members.get_mut(&id(&event.user_id)?) {
                    member.presence = Some(v1::Presence {
                        status: event.status,
                        activity: event.activity,
                        game_since_ms: event.game_since_ms,
                    });
                }
                E::MembersChanged
            }
            Msg::MemberRolesUpdated(event) => {
                if let Some(member) = self.members.get_mut(&id(&event.user_id)?) {
                    member.roles = event.role_ids;
                }
                E::MembersChanged
            }
            Msg::RoleCreated(event) => {
                let role = event.role.ok_or(Error::Protocol("missing role"))?;
                self.roles.insert(id(&role.id)?, role);
                E::MembersChanged
            }
            Msg::RoleUpdated(event) => {
                let role = event.role.ok_or(Error::Protocol("missing role"))?;
                self.roles.insert(id(&role.id)?, role);
                E::MembersChanged
            }
            Msg::RoleDeleted(event) => {
                let role = event.role.ok_or(Error::Protocol("missing role"))?;
                self.roles.remove(&id(&role.id)?);
                for member in self.members.values_mut() {
                    member.roles.retain(|key| key != &role.id);
                }
                E::MembersChanged
            }
            Msg::VoiceStateUpdated(event) => {
                let key = id(&event.conn_id)?;
                if event.channel_id.is_none() {
                    self.voice_states.remove(&key);
                    self.tracks
                        .retain(|_, track| track.conn_id != event.conn_id);
                } else {
                    self.voice_states.insert(
                        key,
                        v1::VoiceState {
                            user_id: event.user_id,
                            conn_id: event.conn_id,
                            channel_id: event.channel_id,
                            self_mute: event.self_mute,
                            self_deaf: event.self_deaf,
                            server_mute: event.server_mute,
                        },
                    );
                }
                E::VoiceChanged
            }
            Msg::TrackAdded(event) => {
                self.tracks.insert(
                    event.track_id,
                    v1::Track {
                        track_id: event.track_id,
                        user_id: event.user_id,
                        conn_id: event.conn_id,
                        kind: event.kind,
                        codec: event.codec,
                        channel_id: event.channel_id,
                        media_id: event.media_id,
                        app_audio: event.app_audio,
                        renditions: event.renditions,
                    },
                );
                E::VoiceChanged
            }
            Msg::TrackRemoved(event) => {
                self.tracks.remove(&event.track_id);
                E::VoiceChanged
            }
            Msg::MessageCreated(event) => {
                if event.followed
                    && let Some(message) = &event.message
                {
                    self.followed
                        .entry(id(&message.channel_id)?)
                        .or_default()
                        .insert(id(&message.id)?);
                }
                return self.message(event.message, false, true);
            }
            Msg::MessageUpdated(event) => return self.message(event.message, false, false),
            Msg::MessageDeleted(event) => return self.message(event.message, true, false),
            Msg::ReadStateUpdated(event) => {
                let key = id(&event.channel_id)?;
                // Reads on two devices at once can arrive in either order,
                // and the cursor only advances.
                if self
                    .read_states
                    .get(&key)
                    .is_some_and(|held| held.last_read_message_id > event.last_read_message_id)
                {
                    return Ok(E::ReadStatesChanged);
                }
                if let Some(followed) = self.followed.get_mut(&key)
                    && let Ok(read) = id(&event.last_read_message_id)
                {
                    followed.retain(|message| *message > read);
                }
                self.read_states.insert(
                    key,
                    v1::ReadState {
                        channel_id: event.channel_id,
                        last_read_message_id: event.last_read_message_id,
                        mention_count: event.mention_count,
                        unread_count: event.unread_count,
                    },
                );
                // The server's count, for a DM even if not yet listed here:
                // its messages arrive only after its `ChannelCreated`.
                if !self.channels.contains_key(&key) {
                    if !self.direct_messages.contains_key(&key)
                        && !self.app_chats.contains_key(&key)
                    {
                        // Another device read a thread outside our current page.
                        self.older_dm_unread = None;
                    }
                    self.unread_counted.insert(key);
                }
                E::ReadStatesChanged
            }
            Msg::TypingStarted(event) => E::Typing {
                channel: id(&event.channel_id)?,
                user: id(&event.user_id)?,
            },
            Msg::InviteCreated(event) => {
                let invite = event.invite.ok_or(Error::Protocol("missing invite"))?;
                self.invites.insert(id(&invite.id)?, invite);
                E::InvitesChanged
            }
            Msg::InviteRevoked(event) => {
                self.invites.remove(&id(&event
                    .invite
                    .ok_or(Error::Protocol("missing invite"))?
                    .id)?);
                E::InvitesChanged
            }
            Msg::Kicked(event) => E::Removed {
                banned: false,
                signed_out: false,
                cause: v1::SignOutCause::Unspecified,
                reason: event.reason,
            },
            Msg::Banned(event) => E::Removed {
                banned: true,
                signed_out: false,
                cause: v1::SignOutCause::Unspecified,
                reason: event.reason,
            },
            // The token is dead: like a kick, the client must not reconnect.
            Msg::SessionRevoked(event) => E::Removed {
                banned: false,
                signed_out: true,
                cause: event.cause(),
                reason: event.reason,
            },
            Msg::ServerNotice(event) => E::Notice(event.text),
            Msg::Error(error) => E::ServerError(error),
            Msg::RequestKeyframe(event) => E::KeyframeRequested {
                track: event.track_id,
                rendition: event.rendition,
            },
            Msg::SubscriberStats(event) => E::SubscriberStats {
                track: event.track_id,
                renditions: event.renditions,
                media_id: event.media_id,
                revision: event.revision,
                full_probes: event.full_probes,
            },
            Msg::SubscriberHint(event) => E::SubscriberHint {
                track: event.track_id,
                max_height: event.max_height,
                max_fps: event.max_fps,
                viewer_count: event.viewer_count,
            },
            Msg::EmojiCreated(event) => {
                E::EmojiChanged(self.emoji.event(crate::emoji::EmojiEvent::Created(event)))
            }
            Msg::EmojiDeleted(event) => {
                E::EmojiChanged(self.emoji.event(crate::emoji::EmojiEvent::Deleted(event)))
            }
            Msg::EmojiLimitsChanged(event) => {
                E::EmojiChanged(self.emoji.event(crate::emoji::EmojiEvent::Limits(event)))
            }
            Msg::ServerSettingsChanged(event) => {
                if let Some(server) = &mut self.server {
                    server.name.clone_from(&event.name);
                    server.has_public_icon = event.has_public_icon;
                    server.profile_sync = event.profile_sync;
                }
                E::ServerSettingsChanged(event)
            }
            Msg::WelcomePageChanged(_) => E::WelcomePageChanged,
            Msg::UploadPeriodChanged(_) => E::UploadPeriodChanged,
            Msg::MemberTimeoutChanged(event) => E::MemberTimeoutChanged {
                user: id(&event.user_id)?,
            },
            Msg::TopicFollowChanged(event) => E::TopicFollowChanged {
                topic: id(&event.topic_id)?,
                followed: event.followed,
            },
            Msg::AppUpdate(event) => {
                self.app_chat(&event)?;
                E::AppUpdate(Box::new(event))
            }
            Msg::AppWatchEnded(event) => {
                self.leave_app_chats(event.watch_id, None);
                E::AppWatchEnded(event.watch_id)
            }
            Msg::AppsUpdated(event) => E::AppsUpdated(event.apps),
            Msg::ReactionLimitsChanged(event) => E::ReactionLimitsChanged(event),
            Msg::MessagePinned(event) => {
                return self.pin(&event.message_id, &event.channel_id, true);
            }
            Msg::MessageUnpinned(event) => {
                return self.pin(&event.message_id, &event.channel_id, false);
            }
            Msg::ReactionAdded(event) => {
                let emoji = event.emoji.ok_or(Error::Protocol("missing emoji"))?;
                return self.reaction(
                    &event.message_id,
                    &event.channel_id,
                    &event.user_id,
                    &emoji,
                    event.count,
                    true,
                );
            }
            Msg::ReactionRemoved(event) => {
                let emoji = event.emoji.ok_or(Error::Protocol("missing emoji"))?;
                return self.reaction(
                    &event.message_id,
                    &event.channel_id,
                    &event.user_id,
                    &emoji,
                    event.count,
                    false,
                );
            }
            Msg::Welcome(_) | Msg::Ack(_) | Msg::Pong(_) => {
                return Err(Error::Protocol("unsolicited response"));
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_proto::validate::id_to_bytes as wire;

    /// The chat beside an app is here for as long as the app says so.
    #[test]
    fn an_apps_chat_comes_with_it_and_counts_what_is_new() {
        let (own, other, chat, next) = (
            Id::generate(),
            Id::generate(),
            Id::generate(),
            Id::generate(),
        );
        let user = |id| v1::User {
            id: wire(id),
            ..Default::default()
        };
        let mut state = State {
            own_user: Some(user(own)),
            server: Some(v1::ServerInfo {
                features: vec![crate::unread::DM_UNREAD_COUNTS.into()],
                ..Default::default()
            }),
            ..Default::default()
        };
        let update = |watch_id, reset, chat: Option<Id>| {
            Msg::AppUpdate(v1::AppUpdate {
                watch_id,
                reset,
                chat: chat.map(|id| v1::AppChat {
                    channel: Some(v1::Channel {
                        id: wire(id),
                        kind: v1::ChannelKind::App.into(),
                        effective_permissions: Some(Permissions::DIRECT_MESSAGE.bits()),
                        ..Default::default()
                    }),
                    read_state: Some(v1::ReadState {
                        channel_id: wire(id),
                        unread_count: 2,
                        ..Default::default()
                    }),
                }),
                ..Default::default()
            })
        };
        let said = |by| {
            Msg::MessageCreated(v1::MessageCreated {
                message: Some(v1::Message {
                    id: wire(Id::generate()),
                    channel_id: wire(chat),
                    author: Some(user(by)),
                    ..Default::default()
                }),
                ..Default::default()
            })
        };
        // Before the member may read it, it isn't there.
        state.apply(update(1, true, None)).unwrap();
        state.apply(said(other)).unwrap();
        assert!(state.conversation(chat).is_none() && state.messages.is_empty());

        state.apply(update(1, false, Some(chat))).unwrap();
        state.apply(update(2, true, Some(chat))).unwrap();
        state.apply(said(other)).unwrap();
        state.apply(said(own)).unwrap();
        assert_eq!(crate::unread::unread_count(&state, chat), Some(3));
        assert!(crate::authority::ChatRights::of(&state, chat).unwrap().send);
        assert_eq!(crate::unread::unread_conversations(&state), 0);

        // The next round has another. This one stays while it is looked at.
        state.apply(update(1, true, Some(next))).unwrap();
        assert!(state.conversation(chat).is_some() && state.conversation(next).is_some());
        state
            .apply(Msg::AppWatchEnded(v1::AppWatchEnded { watch_id: 2 }))
            .unwrap();
        assert!(state.conversation(chat).is_none() && !state.messages.contains_key(&chat));
        assert_eq!(crate::unread::unread_count(&state, chat), None);
    }

    #[test]
    fn live_mentions_deduplicate_follow_edits_deletes_and_respect_read_cursors() {
        let own = Id::generate();
        let other = Id::generate();
        let channel = Id::generate();
        let key = Id::generate();
        let mut state = State {
            own_user: Some(v1::User {
                id: wire(own),
                ..Default::default()
            }),
            ..Default::default()
        };
        state.channels.insert(
            channel,
            v1::Channel {
                id: wire(channel),
                ..Default::default()
            },
        );
        let mut message = v1::Message {
            id: wire(key),
            channel_id: wire(channel),
            author: Some(v1::User {
                id: wire(other),
                ..Default::default()
            }),
            mentions: vec![wire(own)],
            ..Default::default()
        };
        state.message(Some(message.clone()), false, true).unwrap();
        state.message(Some(message.clone()), false, true).unwrap();
        assert_eq!(state.read_states[&channel].mention_count, 1);
        message.mentions.clear();
        state.message(Some(message.clone()), false, false).unwrap();
        assert_eq!(state.read_states[&channel].mention_count, 0);
        message.content = "hello @everyone!".into();
        state.message(Some(message.clone()), false, false).unwrap();
        assert_eq!(state.read_states[&channel].mention_count, 1);
        state.message(Some(message.clone()), true, false).unwrap();
        assert_eq!(state.read_states[&channel].mention_count, 0);
        // No count for already-read messages, self-mentions or embedded words.
        state
            .read_states
            .get_mut(&channel)
            .unwrap()
            .last_read_message_id = wire(key);
        state.message(Some(message.clone()), false, true).unwrap();
        assert_eq!(state.read_states[&channel].mention_count, 0);
        message.author.as_mut().unwrap().id = wire(own);
        assert!(!mentions_user(&message, &wire(own)));
        message.author.as_mut().unwrap().id = wire(other);
        for content in ["mail@everyone", "@everyoneElse"] {
            message.content = content.into();
            assert!(!mentions_user(&message, &wire(own)));
        }
    }

    #[test]
    fn a_post_about_a_followed_topic_counts_once_until_it_is_read_or_deleted() {
        let (own, channel) = (Id::generate(), Id::generate());
        let mut state = State {
            own_user: Some(v1::User {
                id: wire(own),
                ..Default::default()
            }),
            ..Default::default()
        };
        state.channels.insert(
            channel,
            v1::Channel {
                id: wire(channel),
                ..Default::default()
            },
        );
        // IDs made in one millisecond sort either way.
        let mut ids = [Id::generate(), Id::generate(), Id::generate()];
        ids.sort_unstable();
        let post = |id: Id, mentions: Vec<bytes::Bytes>| v1::Message {
            id: wire(id),
            channel_id: wire(channel),
            webhook_name: Some("Jellyfin".into()),
            mentions,
            ..Default::default()
        };
        let created = |message: &v1::Message, followed| {
            Msg::MessageCreated(v1::MessageCreated {
                message: Some(message.clone()),
                nonce: None,
                followed,
            })
        };
        let count = |state: &State| state.read_states[&channel].mention_count;
        let (first, both, last) = (
            post(ids[0], vec![]),
            post(ids[1], vec![wire(own)]),
            post(ids[2], vec![]),
        );
        // An echo adds nothing, and neither does mentioning a follower.
        state.apply(created(&first, true)).unwrap();
        state.apply(created(&first, true)).unwrap();
        state.apply(created(&both, true)).unwrap();
        state.apply(created(&last, false)).unwrap();
        assert_eq!(count(&state), 2);
        assert!(state.alerts_me(&first) && !state.mentions_me(&first));
        assert!(!state.alerts_me(&last));
        let edited = v1::MessageUpdated {
            message: Some(both.clone()),
            ..Default::default()
        };
        state.apply(Msg::MessageUpdated(edited)).unwrap();
        assert_eq!(count(&state), 2);
        let deleted = |message: &v1::Message| {
            Msg::MessageDeleted(v1::MessageDeleted {
                message: Some(message.clone()),
                ..Default::default()
            })
        };
        state.apply(deleted(&both)).unwrap();
        assert_eq!(count(&state), 1);
        let read = v1::ReadStateUpdated {
            channel_id: wire(channel),
            last_read_message_id: both.id.clone(),
            ..Default::default()
        };
        state.apply(Msg::ReadStateUpdated(read)).unwrap();
        assert_eq!(state.followed[&channel].len(), 0);
        state.apply(deleted(&first)).unwrap();
        assert_eq!(count(&state), 0);
    }

    fn dm(key: Id, last: Option<Id>) -> v1::Channel {
        v1::Channel {
            id: wire(key),
            kind: v1::ChannelKind::Dm.into(),
            last_message_id: last.map(wire),
            ..Default::default()
        }
    }
    fn from(author: Id, key: Id, channel: Id) -> v1::Message {
        v1::Message {
            author: Some(v1::User {
                id: wire(author),
                ..Default::default()
            }),
            ..message(key, channel, "hi")
        }
    }
    /// A store signed in as `own` to a server that reports DM unread counts
    /// when `counts`, with `dm` never read and holding two unread messages.
    fn dm_store(counts: bool, own: Id, dm: Id, newest: Id) -> StateStore {
        let store = StateStore::default();
        store
            .welcome(&v1::Welcome {
                user: Some(v1::User {
                    id: wire(own),
                    ..Default::default()
                }),
                server_info: Some(v1::ServerInfo {
                    features: if counts {
                        vec![crate::unread::DM_UNREAD_COUNTS.into()]
                    } else {
                        Vec::new()
                    },
                    ..Default::default()
                }),
                snapshot: Some(v1::Snapshot {
                    direct_messages: vec![self::dm(dm, Some(newest))],
                    read_states: vec![v1::ReadState {
                        channel_id: wire(dm),
                        unread_count: 2,
                        ..Default::default()
                    }],
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap();
        store
    }

    #[test]
    fn dm_unread_counts_add_others_messages_once_and_follow_deletes_and_reads() {
        use crate::unread::unread_count;
        let (own, other, dm) = (Id::generate(), Id::generate(), Id::generate());
        let mut keys: Vec<Id> = (0..6).map(|_| Id::generate()).collect();
        keys.sort();
        let store = dm_store(true, own, dm, keys[1]);
        let count = || unread_count(&store.read(), dm);
        assert_eq!(count(), Some(2));
        let created = |message| {
            store
                .apply(Msg::MessageCreated(v1::MessageCreated {
                    message: Some(message),
                    nonce: None,
                    followed: false,
                }))
                .unwrap();
        };
        // A new message from someone else counts once, an echo or an edit
        // does not, and the user's own never does.
        created(from(other, keys[2], dm));
        created(from(other, keys[2], dm));
        created(from(own, keys[3], dm));
        store
            .apply(Msg::MessageUpdated(v1::MessageUpdated {
                message: Some(from(other, keys[2], dm)),
                nonce: None,
            }))
            .unwrap();
        assert_eq!(count(), Some(3));
        // Deleting an unread message, loaded here or not, takes it away.
        let deleted = |message| {
            store
                .apply(Msg::MessageDeleted(v1::MessageDeleted {
                    message: Some(message),
                    nonce: None,
                }))
                .unwrap();
        };
        deleted(from(other, keys[2], dm));
        deleted(from(other, keys[0], dm));
        deleted(from(own, keys[3], dm));
        assert_eq!(count(), Some(1));
        // A read on any device replaces the count; read messages stay out.
        store
            .apply(Msg::ReadStateUpdated(v1::ReadStateUpdated {
                channel_id: wire(dm),
                last_read_message_id: wire(keys[4]),
                ..Default::default()
            }))
            .unwrap();
        assert_eq!(count(), Some(0));
        deleted(from(other, keys[1], dm));
        assert_eq!(count(), Some(0));
        created(from(other, keys[5], dm));
        assert_eq!(count(), Some(1));
        // Older servers report no count.
        let old = dm_store(false, own, dm, keys[1]);
        assert_eq!(unread_count(&old.read(), dm), None);
        assert!(crate::unread::is_unread(&old.read(), dm));
    }

    /// Reads on two devices at once can reach a third in either order.
    #[test]
    fn a_late_read_update_does_not_move_the_cursor_back() {
        let (own, dm) = (Id::generate(), Id::generate());
        let mut keys: Vec<Id> = (0..3).map(|_| Id::generate()).collect();
        keys.sort();
        let store = dm_store(true, own, dm, keys[0]);
        let read = |key, count| {
            store
                .apply(Msg::ReadStateUpdated(v1::ReadStateUpdated {
                    channel_id: wire(dm),
                    last_read_message_id: wire(key),
                    mention_count: count,
                    unread_count: count,
                }))
                .unwrap();
            let read = store.read().read_states[&dm].clone();
            assert_eq!(read.mention_count, read.unread_count);
            (read.last_read_message_id, read.unread_count)
        };
        assert_eq!(read(keys[2], 1), (wire(keys[2]), 1));
        assert_eq!(read(keys[1], 2), (wire(keys[2]), 1));
        // The same position still brings a newer count.
        assert_eq!(read(keys[2], 0), (wire(keys[2]), 0));
    }

    #[test]
    fn another_device_reading_an_unloaded_dm_invalidates_the_subtotal() {
        let store = dm_store(true, Id::generate(), Id::generate(), Id::generate());
        let generation = store.read().generation;
        let page = v1::DmPage {
            older_dm_unread: 4,
            next: Some(wire(Id::generate())),
            ..Default::default()
        };
        store.direct_page(generation, &page).unwrap();
        assert_eq!(store.read().older_dm_unread, Some(4));
        store
            .apply(Msg::ReadStateUpdated(v1::ReadStateUpdated {
                channel_id: wire(Id::generate()),
                last_read_message_id: wire(Id::generate()),
                ..Default::default()
            }))
            .unwrap();
        assert_eq!(store.read().older_dm_unread, None);
    }

    #[test]
    fn a_dm_count_is_known_from_the_server_or_from_an_empty_start() {
        use crate::unread::unread_count;
        let (own, other) = (Id::generate(), Id::generate());
        let (welcomed, new, announced, paged) = (
            Id::generate(),
            Id::generate(),
            Id::generate(),
            Id::generate(),
        );
        let store = dm_store(true, own, welcomed, Id::generate());
        let generation = store.read().generation;
        let created = |channel| {
            store
                .apply(Msg::ChannelCreated(v1::ChannelCreated {
                    channel: Some(channel),
                }))
                .unwrap();
        };
        let message = |channel| {
            store
                .apply(Msg::MessageCreated(v1::MessageCreated {
                    message: Some(from(other, Id::generate(), channel)),
                    nonce: None,
                    followed: false,
                }))
                .unwrap();
        };
        // A conversation created now starts at zero; one announced with
        // history is unknown until the server counts it.
        created(dm(new, None));
        created(dm(announced, Some(Id::generate())));
        message(new);
        message(announced);
        assert_eq!(unread_count(&store.read(), new), Some(1));
        assert_eq!(unread_count(&store.read(), announced), None);
        assert!(crate::unread::is_unread(&store.read(), announced));
        // Announcing a listed conversation again changes nothing.
        created(dm(announced, None));
        assert_eq!(unread_count(&store.read(), announced), None);
        // A page counts conversations new to this state and leaves the
        // count made from live messages unknown.
        let page = v1::DmPage {
            older_dm_unread: 0,
            channels: vec![dm(paged, Some(Id::generate())), dm(announced, None)],
            read_states: [(paged, 4), (announced, 9)]
                .map(|(channel, unread_count)| v1::ReadState {
                    channel_id: wire(channel),
                    unread_count,
                    ..Default::default()
                })
                .into(),
            next: None,
        };
        store.direct_page(generation, &page).unwrap();
        assert_eq!(unread_count(&store.read(), paged), Some(4));
        assert_eq!(unread_count(&store.read(), announced), None);
        store
            .apply(Msg::ReadStateUpdated(v1::ReadStateUpdated {
                channel_id: wire(announced),
                last_read_message_id: wire(Id::generate()),
                unread_count: 3,
                ..Default::default()
            }))
            .unwrap();
        assert_eq!(unread_count(&store.read(), announced), Some(3));
        store
            .apply(Msg::ChannelDeleted(v1::ChannelDeleted {
                channel: Some(dm(announced, None)),
            }))
            .unwrap();
        assert!(!store.read().unread_counted.contains(&announced));
    }

    #[test]
    fn deleted_own_messages_keep_only_markers_and_never_resurrect_from_history() {
        let own = Id::generate();
        let channel = Id::generate();
        let key = Id::generate();
        let mut state = State {
            own_user: Some(v1::User {
                id: wire(own),
                ..Default::default()
            }),
            ..Default::default()
        };
        state.channels.insert(
            channel,
            v1::Channel {
                id: wire(channel),
                ..Default::default()
            },
        );
        let message = v1::Message {
            id: wire(key),
            channel_id: wire(channel),
            author: state.own_user.clone(),
            content: "erase this body".into(),
            ..Default::default()
        };
        state.message(Some(message.clone()), false, true).unwrap();
        state
            .messages
            .get_mut(&channel)
            .unwrap()
            .react(key, &unicode("👍"), 2, Some(true));
        state.message(Some(message.clone()), true, false).unwrap();
        let cache = state.messages.get_mut(&channel).unwrap();
        assert_eq!(cache.deleted().len(), 1);
        assert_eq!(cache.deleted()[0].content, "");
        // Its reactions went with it (#79).
        assert_eq!(cache.deleted()[0].reactions, []);
        cache
            .load(vec![message.clone()], Fetch::Before(None), false)
            .unwrap();
        assert_eq!(cache.ordered().len(), 0);
        let mut other = message;
        other.id = wire(Id::generate());
        other.author.as_mut().unwrap().id = wire(Id::generate());
        state.message(Some(other.clone()), false, true).unwrap();
        state.message(Some(other), true, false).unwrap();
        assert_eq!(state.messages[&channel].deleted().len(), 1);
    }

    fn channel(key: Id, position: i32) -> v1::Channel {
        v1::Channel {
            id: wire(key),
            kind: v1::ChannelKind::Text.into(),
            position,
            effective_permissions: Some(Permissions::EVERYONE.bits()),
            ..Default::default()
        }
    }
    fn message(key: Id, channel: Id, content: &str) -> v1::Message {
        v1::Message {
            id: wire(key),
            channel_id: wire(channel),
            content: content.into(),
            ..Default::default()
        }
    }
    fn store() -> (StateStore, Id, Id) {
        let user = Id::generate();
        let key = Id::generate();
        let store = StateStore::default();
        store
            .welcome(&v1::Welcome {
                user: Some(v1::User {
                    id: wire(user),
                    ..Default::default()
                }),
                snapshot: Some(v1::Snapshot {
                    channels: vec![channel(key, 0)],
                    members: vec![v1::Member {
                        user: Some(v1::User {
                            id: wire(user),
                            ..Default::default()
                        }),
                        ..Default::default()
                    }],
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap();
        (store, key, user)
    }
    fn unicode(text: &str) -> v1::ReactionEmoji {
        v1::ReactionEmoji {
            kind: Some(v1::reaction_emoji::Kind::Unicode(text.into())),
        }
    }
    fn reacted(user: Id, message: Id, channel: Id, emoji: &str, count: u32, added: bool) -> Msg {
        let (message_id, channel_id, user_id, emoji) = (
            wire(message),
            wire(channel),
            wire(user),
            Some(unicode(emoji)),
        );
        if added {
            Msg::ReactionAdded(v1::ReactionAdded {
                message_id,
                channel_id,
                user_id,
                emoji,
                count,
            })
        } else {
            Msg::ReactionRemoved(v1::ReactionRemoved {
                message_id,
                channel_id,
                user_id,
                emoji,
                count,
            })
        }
    }
    fn reactions(store: &StateStore, channel: Id, key: Id) -> Vec<(String, u32, bool)> {
        let state = store.read();
        let message = state.messages[&channel].get(key).unwrap();
        message
            .reactions
            .iter()
            .map(|summary| {
                let text = match summary.emoji.as_ref().and_then(|e| e.kind.as_ref()) {
                    Some(v1::reaction_emoji::Kind::Unicode(text)) => text.clone(),
                    Some(v1::reaction_emoji::Kind::CustomId(custom)) => {
                        format!(":{}:", custom.name)
                    }
                    Some(v1::reaction_emoji::Kind::Custom(name)) => format!(":{name}:"),
                    None => String::new(),
                };
                (text, summary.count, summary.me)
            })
            .collect()
    }
    #[test]
    fn scoped_changes_track_badges_separately_from_edits_and_reactions() {
        use View::{Call, Channels, Conversation, Members, Permissions, Revoked, Unread};
        let (store, room, user) = store();
        let key = Id::generate();
        let mut events = store.subscribe_views();
        let mut cursor = store.read().views.cursor();
        let chat = Conversation(room);
        let mut mention = message(key, room, "edited");
        mention.mentions.push(wire(user));
        for (input, expected) in [
            (
                Msg::MessageCreated(v1::MessageCreated {
                    message: Some(message(key, room, "hi")),
                    nonce: None,
                    followed: false,
                }),
                vec![chat, Unread],
            ),
            (reacted(user, key, room, "👍", 1, true), vec![chat]),
            (
                Msg::MessageUpdated(v1::MessageUpdated {
                    message: Some(message(key, room, "plain edit")),
                    nonce: None,
                }),
                vec![chat],
            ),
            (
                Msg::MessageUpdated(v1::MessageUpdated {
                    message: Some(mention),
                    nonce: None,
                }),
                vec![chat, Unread],
            ),
            (
                Msg::ReadStateUpdated(v1::ReadStateUpdated {
                    channel_id: wire(room),
                    last_read_message_id: wire(key),
                    ..Default::default()
                }),
                vec![Unread, chat],
            ),
            (
                Msg::MemberUpdated(v1::MemberUpdated {
                    member: Some(v1::Member {
                        user: Some(v1::User {
                            id: wire(user),
                            display_name: "River".into(),
                            ..Default::default()
                        }),
                        ..Default::default()
                    }),
                }),
                vec![Members],
            ),
            (
                Msg::MemberRolesUpdated(v1::MemberRolesUpdated {
                    user_id: wire(user),
                    role_ids: vec![],
                }),
                vec![Members, Permissions, Channels],
            ),
            (
                Msg::ChannelUpdated(v1::ChannelUpdated {
                    channel: Some(channel(room, 1)),
                }),
                vec![Channels, Permissions, chat],
            ),
            (
                Msg::VoiceStateUpdated(v1::VoiceStateUpdated {
                    user_id: wire(user),
                    conn_id: wire(Id::generate()),
                    channel_id: Some(wire(room)),
                    ..Default::default()
                }),
                vec![Call],
            ),
            (
                Msg::ChannelDeleted(v1::ChannelDeleted {
                    channel: Some(channel(room, 1)),
                }),
                vec![Revoked(room), Channels, Unread, Call],
            ),
        ] {
            store.apply(input).unwrap();
            let event = events.try_recv().unwrap();
            assert_eq!(event.views, expected);
            let state = store.read();
            assert_eq!(event.cursor, state.views.cursor());
            assert_eq!(event.cursor.account, Some(user));
            assert_eq!(event.cursor.sequence, cursor.sequence + 1);
            for view in expected {
                if let Revoked(channel) = view {
                    assert!(!state.messages.contains_key(&channel));
                } else {
                    assert_eq!(state.views.revision(view), event.cursor.sequence);
                }
            }
            cursor = event.cursor;
        }
        assert!(events.is_empty());
    }

    #[test]
    fn scoped_history_cannot_cross_accounts_or_survive_a_revocation() {
        let (store, room, user) = store();
        let mut events = store.subscribe_views();
        let load = || {
            store
                .history(
                    room,
                    store.ticket(room).unwrap(),
                    Fetch::Before(None),
                    vec![message(Id::generate(), room, "history")],
                    false,
                )
                .unwrap();
        };
        load();
        assert_eq!(
            events.try_recv().unwrap().views,
            [View::Conversation(room), View::Unread]
        );
        let reconnect = |account| {
            store
                .welcome(&v1::Welcome {
                    user: Some(v1::User {
                        id: wire(account),
                        ..Default::default()
                    }),
                    snapshot: Some(v1::Snapshot {
                        channels: vec![channel(room, 0)],
                        ..Default::default()
                    }),
                    ..Default::default()
                })
                .unwrap();
        };
        reconnect(user);
        assert_eq!(events.try_recv().unwrap().views, [View::Reset]);
        assert!(store.read().messages.contains_key(&room));
        reconnect(Id::generate());
        assert_eq!(events.try_recv().unwrap().views, [View::Reset]);
        assert!(store.read().messages.is_empty());

        for by_close_code in [false, true] {
            reconnect(user);
            load();
            let mut changes = store.subscribe_views();
            if by_close_code {
                store.removed();
            } else {
                store
                    .apply(Msg::SessionRevoked(v1::SessionRevoked::default()))
                    .unwrap();
            }
            let reset = changes.try_recv().unwrap();
            assert_eq!(reset.views, [View::Reset]);
            assert_eq!(reset.cursor.account, None);
            let state = store.read();
            assert_eq!(state.views.cursor(), reset.cursor);
            assert!(state.messages.is_empty());
            assert!(state.channels.is_empty());
        }
    }

    #[test]
    fn scoped_snapshots_order_concurrent_updates_and_reject_previous_sessions() {
        let (store, room, user) = store();
        let mut events = store.subscribe_views();
        let saved = store.read();
        let before = saved.views.cursor();
        let key = Id::generate();
        let worker = store.clone();
        let started = std::sync::Arc::new(std::sync::Barrier::new(2));
        let ready = started.clone();
        let writer = std::thread::spawn(move || {
            ready.wait();
            worker
                .apply(Msg::MessageCreated(v1::MessageCreated {
                    message: Some(message(key, room, "hi")),
                    nonce: None,
                    followed: false,
                }))
                .unwrap();
        });
        started.wait();
        assert!(!saved.messages.contains_key(&room));
        assert!(events.is_empty());
        drop(saved);
        writer.join().unwrap();
        let first = events.try_recv().unwrap();
        assert_eq!(first.cursor.sequence, before.sequence + 1);
        store
            .apply(reacted(user, key, room, "👍", 1, true))
            .unwrap();
        let second = events.try_recv().unwrap();
        assert!(second.cursor.sequence > before.sequence + 1);
        let fresh = store.snapshot();
        assert_eq!(fresh.views.cursor(), second.cursor);
        assert!(first.cursor.sequence < fresh.views.revision(View::Conversation(room)));
        assert_eq!(fresh.views.revision(View::Unread), first.cursor.sequence);
        store.connection(ConnectionState::Disconnected);
        let ended = events.try_recv().unwrap();
        assert_eq!(ended.views, [View::Reset]);
        assert_ne!(ended.cursor.generation, second.cursor.generation);
        let welcome = v1::Welcome {
            user: Some(v1::User {
                id: wire(user),
                ..Default::default()
            }),
            snapshot: Some(v1::Snapshot::default()),
            ..Default::default()
        };
        store.welcome(&welcome).unwrap();
        let rejoined = events.try_recv().unwrap();
        assert_eq!(rejoined.cursor.account, before.account);
        assert_ne!(rejoined.cursor.generation, ended.cursor.generation);
        let replacement = StateStore::default();
        replacement.welcome(&welcome).unwrap();
        assert_ne!(
            replacement.read().views.cursor().generation,
            rejoined.cursor.generation
        );
    }

    #[test]
    fn restoring_the_connection_also_invalidates_call_readiness() {
        let (store, _, _) = store();
        store.connection(ConnectionState::Restoring);
        let mut changes = store.subscribe_views();
        store.connection(ConnectionState::Connected);
        assert_eq!(
            changes.try_recv().unwrap().views,
            [View::Status, View::Call]
        );
        store.connection(ConnectionState::Connected);
        assert!(changes.is_empty());
    }

    #[test]
    fn desktop_reaction_burst_updates_only_the_open_conversation() {
        let (store, channel, own) = store();
        let key = Id::generate();
        let other = Id::generate();
        store
            .apply(Msg::MessageCreated(v1::MessageCreated {
                message: Some(message(key, channel, "hi")),
                nonce: None,
                followed: false,
            }))
            .unwrap();
        let before = store.read().views.revision(View::Unread);
        let mut events = store.subscribe_views();
        // Same sequence as the compact-call browser test.
        for index in 0..99 {
            let added = index % 2 == 0;
            store
                .apply(reacted(other, key, channel, "🔥", u32::from(added), added))
                .unwrap();
        }
        store
            .apply(reacted(own, key, channel, "🔥", 2, true))
            .unwrap();
        assert_eq!(events.len(), 100);
        while let Ok(change) = events.try_recv() {
            assert_eq!(change.views, [View::Conversation(channel)]);
        }
        assert_eq!(store.read().views.revision(View::Unread), before);
        assert_eq!(reactions(&store, channel, key), [("🔥".into(), 2, true)]);
    }

    #[test]
    fn every_reaction_event_moves_the_message_revision_even_at_the_same_count() {
        let (store, channel, _) = store();
        let key = Id::generate();
        let (alice, bob) = (Id::generate(), Id::generate());
        store
            .apply(Msg::MessageCreated(v1::MessageCreated {
                message: Some(message(key, channel, "hi")),
                nonce: None,
                followed: false,
            }))
            .unwrap();
        let revision = |key| store.read().messages[&channel].reaction_revision(key);
        assert_eq!(revision(key), 0);
        store
            .apply(reacted(alice, key, channel, "👍", 1, true))
            .unwrap();
        // Alice takes hers back as Bob adds his: the count is 1 again.
        store
            .apply(reacted(alice, key, channel, "👍", 0, false))
            .unwrap();
        store
            .apply(reacted(bob, key, channel, "👍", 1, true))
            .unwrap();
        assert_eq!(revision(key), 3);
        // A deleted message's count goes with it.
        store
            .apply(Msg::MessageDeleted(v1::MessageDeleted {
                message: Some(message(key, channel, "")),
                nonce: None,
            }))
            .unwrap();
        assert_eq!(revision(key), 0);
        // A message that is not cached keeps nothing.
        let elsewhere = Id::generate();
        store
            .apply(reacted(bob, elsewhere, channel, "👍", 1, true))
            .unwrap();
        assert_eq!(revision(elsewhere), 0);
    }
    /// A page read before a pin, and an edit during it, arrive after both.
    #[test]
    fn a_page_overtaken_by_a_pin_and_an_edit_shows_both() {
        let (store, channel, _) = store();
        let key = Id::generate();
        let ticket = store.ticket(channel).unwrap();
        let pinned = Msg::MessagePinned(v1::MessagePinned {
            message_id: wire(key),
            channel_id: wire(channel),
        });
        store.apply(pinned).unwrap();
        store
            .apply(Msg::MessageUpdated(v1::MessageUpdated {
                message: Some(message(key, channel, "edited")),
                nonce: None,
            }))
            .unwrap();
        let page = vec![message(key, channel, "before")];
        let rows = store
            .history(channel, ticket, Fetch::Before(None), page, false)
            .unwrap();
        assert_eq!((&*rows[0].content, rows[0].pinned), ("edited", true));
        store
            .apply(Msg::MessageUnpinned(v1::MessageUnpinned {
                message_id: wire(key),
                channel_id: wire(channel),
            }))
            .unwrap();
        assert!(!store.read().messages[&channel].get(key).unwrap().pinned);
    }
    #[test]
    fn reaction_events_set_counts_own_flags_and_order() {
        let (store, channel, own) = store();
        let key = Id::generate();
        let other = Id::generate();
        store
            .apply(Msg::MessageCreated(v1::MessageCreated {
                message: Some(message(key, channel, "hi")),
                nonce: None,
                followed: false,
            }))
            .unwrap();
        let event = store
            .apply(reacted(other, key, channel, "👍", 1, true))
            .unwrap();
        assert!(matches!(event, ClientEvent::MessagesChanged { channel: c } if c == channel));
        store
            .apply(reacted(own, key, channel, "🎉", 1, true))
            .unwrap();
        // Typed without U+FE0F, the catalog's heart is the same emoji.
        store
            .apply(reacted(own, key, channel, "\u{2764}\u{FE0F}", 1, true))
            .unwrap();
        store
            .apply(reacted(own, key, channel, "👍", 2, true))
            .unwrap();
        assert_eq!(
            reactions(&store, channel, key),
            [
                ("👍".into(), 2, true),
                ("🎉".into(), 1, true),
                ("\u{2764}\u{FE0F}".into(), 1, true)
            ]
        );
        // Another member's change leaves this member's own flag alone.
        store
            .apply(reacted(other, key, channel, "🎉", 2, true))
            .unwrap();
        store
            .apply(reacted(other, key, channel, "👍", 1, false))
            .unwrap();
        store
            .apply(reacted(own, key, channel, "\u{2764}", 0, false))
            .unwrap();
        assert_eq!(
            reactions(&store, channel, key),
            [("👍".into(), 1, true), ("🎉".into(), 2, true)]
        );
        // An edit carries no reactions; the held ones stay.
        store
            .apply(Msg::MessageUpdated(v1::MessageUpdated {
                message: Some(message(key, channel, "edited")),
                nonce: None,
            }))
            .unwrap();
        assert_eq!(reactions(&store, channel, key).len(), 2);
        // An event for a message that is not cached changes nothing.
        store
            .apply(reacted(other, Id::generate(), channel, "👍", 1, true))
            .unwrap();
    }
    #[test]
    fn concurrent_adds_and_removes_end_at_the_last_stored_count() {
        // The server stores changes one at a time and publishes each with the
        // count after it, in that order. Interleaved adds and removes from
        // many members, applied in that order, end at the server's count
        // whatever the interleaving; this member's flag follows only its own.
        let (store, channel, own) = store();
        let key = Id::generate();
        store
            .apply(Msg::MessageCreated(v1::MessageCreated {
                message: Some(message(key, channel, "hi")),
                nonce: None,
                followed: false,
            }))
            .unwrap();
        let members: Vec<Id> = std::iter::once(own)
            .chain((0..7).map(|_| Id::generate()))
            .collect();
        let mut held = std::collections::BTreeSet::new();
        let mut seed = 0x9e37_79b9_u32;
        for _ in 0..500 {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let member = members[usize::try_from(seed >> 16).unwrap() % members.len()];
            let added = held.insert(member);
            if !added {
                held.remove(&member);
            }
            let count = u32::try_from(held.len()).unwrap();
            store
                .apply(reacted(member, key, channel, "🔥", count, added))
                .unwrap();
            let now = reactions(&store, channel, key);
            if count == 0 {
                assert_eq!(now, []);
            } else {
                assert_eq!(now, [("🔥".into(), count, held.contains(&own))]);
            }
        }
    }
    /// #79: a reaction is not a new message. Another member's or this
    /// member's reaction, on a read message or an unread one, in a channel
    /// or a DM, leaves the read state, the unread counts, the mentions and
    /// the conversation's newest message as they were, and is reported as
    /// changed messages, never as a received one.
    #[test]
    fn reactions_leave_unread_state_mentions_and_the_newest_message_alone() {
        use crate::unread::{is_unread, unread_conversations, unread_count};
        let (own, other, dm) = (Id::generate(), Id::generate(), Id::generate());
        let mut keys: Vec<Id> = (0..4).map(|_| Id::generate()).collect();
        keys.sort();
        let [held, read, unread, dm_message] = keys[..] else {
            unreachable!()
        };
        // A DM with two unread messages from the server's count.
        let store = dm_store(true, own, dm, held);
        let general = Id::generate();
        store
            .apply(Msg::ChannelCreated(v1::ChannelCreated {
                channel: Some(channel(general, 0)),
            }))
            .unwrap();
        let mention = |key| v1::Message {
            mentions: vec![wire(own)],
            ..from(other, key, general)
        };
        for message in [mention(read), mention(unread), from(other, dm_message, dm)] {
            store
                .apply(Msg::MessageCreated(v1::MessageCreated {
                    message: Some(message),
                    nonce: None,
                    followed: false,
                }))
                .unwrap();
        }
        store
            .apply(Msg::ReadStateUpdated(v1::ReadStateUpdated {
                channel_id: wire(general),
                last_read_message_id: wire(read),
                mention_count: 1,
                ..Default::default()
            }))
            .unwrap();
        let seen = |store: &StateStore| {
            let state = store.read();
            (
                state.read_states.clone(),
                state.unread_counted.clone(),
                [general, dm].map(|channel| {
                    (
                        is_unread(&state, channel),
                        unread_count(&state, channel),
                        crate::unread::newest_message(&state, channel).cloned(),
                    )
                }),
                unread_conversations(&state),
                state.direct_messages[&dm].last_message_id.clone(),
            )
        };
        let before = seen(&store);
        // The fixture is what it says: one mention left and a DM count of 3.
        assert_eq!(before.0[&general].mention_count, 1);
        assert_eq!(before.2[1].1, Some(3));
        assert!(before.2[0].0 && before.2[1].0);
        for (channel, key) in [(general, read), (general, unread), (dm, dm_message)] {
            for (user, count, added) in [
                (other, 1, true),
                (own, 2, true),
                (own, 1, false),
                (other, 0, false),
            ] {
                let event = store
                    .apply(reacted(user, key, channel, "👍", count, added))
                    .unwrap();
                assert!(
                    matches!(event, ClientEvent::MessagesChanged { channel: c } if c == channel),
                    "{event:?}"
                );
                assert_eq!(seen(&store), before);
            }
        }
        // Reactions were applied: the message held one while it lasted.
        store
            .apply(reacted(other, read, general, "🎉", 1, true))
            .unwrap();
        assert_eq!(reactions(&store, general, read), [("🎉".into(), 1, false)]);
        assert_eq!(seen(&store), before);
    }
    #[test]
    fn history_pages_bring_reactions_and_a_partial_page_is_not_the_start() {
        let (store, channel, _) = store();
        let keys = {
            let mut keys: Vec<Id> = (0..3).map(|_| Id::generate()).collect();
            keys.sort();
            keys
        };
        let page: Vec<v1::Message> = keys
            .iter()
            .map(|key| {
                let mut wire_message = message(*key, channel, "old");
                wire_message.reactions = vec![v1::ReactionSummary {
                    emoji: Some(unicode("👍")),
                    count: 3,
                    me: true,
                }];
                wire_message
            })
            .collect();
        let ticket = store.ticket(channel).unwrap();
        store
            .history(channel, ticket, Fetch::Before(None), page, true)
            .unwrap();
        let state = store.read();
        let cache = &state.messages[&channel];
        assert_eq!(cache.get(keys[0]).unwrap().reactions[0].count, 3);
        // Three messages, but cut short by the server: older ones remain.
        assert!(!cache.segment(None).start);
    }
    #[test]
    fn recent_ring_history_edits_deletes_and_echoes_share_identity() {
        let (store, channel, _) = store();
        let keys: Vec<_> = (0..205).map(|_| Id::generate()).collect();
        // ULIDs created in one millisecond need not be generated in sort order.
        let mut keys = keys;
        keys.sort();
        for key in &keys {
            store
                .apply(Msg::MessageCreated(v1::MessageCreated {
                    message: Some(message(*key, channel, "first")),
                    nonce: None,
                    followed: false,
                }))
                .unwrap();
        }
        assert_eq!(store.read().messages[&channel].recent_len(), 200);
        let ticket = store.ticket(channel).unwrap();
        store
            .history(
                channel,
                ticket,
                Fetch::Before(Some(keys[10])),
                keys[..10]
                    .iter()
                    .map(|key| message(*key, channel, "history"))
                    .collect(),
                false,
            )
            .unwrap();
        assert_eq!(store.read().messages[&channel].ordered().len(), 205);
        let ticket = store.ticket(channel).unwrap();
        let first = keys[0];
        let last = keys[204];
        for key in [first, last] {
            store
                .apply(Msg::MessageUpdated(v1::MessageUpdated {
                    message: Some(message(key, channel, "edited")),
                    nonce: None,
                }))
                .unwrap();
        }
        store
            .apply(Msg::MessageCreated(v1::MessageCreated {
                message: Some(message(last, channel, "echo")),
                nonce: Some("dedupe".into()),
                followed: false,
            }))
            .unwrap();
        assert_eq!(store.read().messages[&channel].ordered().len(), 205);
        assert_eq!(
            store.read().messages[&channel].ordered()[0].content,
            "edited"
        );
        store
            .apply(Msg::MessageDeleted(v1::MessageDeleted {
                message: Some(message(first, channel, "")),
                nonce: None,
            }))
            .unwrap();
        assert_eq!(store.read().messages[&channel].ordered().len(), 204);
        assert_eq!(
            store
                .history(
                    channel,
                    ticket,
                    Fetch::Before(None),
                    vec![message(first, channel, "stale")],
                    false
                )
                .unwrap(),
            []
        );
    }
    #[test]
    fn visibility_revocation_purges_private_cache_and_media() {
        let (store, channel, user) = store();
        let conn = Id::generate();
        store
            .apply(Msg::MessageCreated(v1::MessageCreated {
                message: Some(message(Id::generate(), channel, "private")),
                nonce: None,
                followed: false,
            }))
            .unwrap();
        store
            .apply(Msg::VoiceStateUpdated(v1::VoiceStateUpdated {
                user_id: wire(user),
                conn_id: wire(conn),
                channel_id: Some(wire(channel)),
                ..Default::default()
            }))
            .unwrap();
        store
            .apply(Msg::TrackAdded(v1::TrackAdded {
                track_id: 7,
                conn_id: wire(conn),
                user_id: wire(user),
                channel_id: wire(channel),
                ..Default::default()
            }))
            .unwrap();
        store
            .apply(Msg::ReadStateUpdated(v1::ReadStateUpdated {
                channel_id: wire(channel),
                last_read_message_id: wire(Id::generate()),
                mention_count: 2,
                ..Default::default()
            }))
            .unwrap();
        store
            .apply(Msg::ChannelDeleted(v1::ChannelDeleted {
                channel: Some(v1::Channel {
                    id: wire(channel),
                    ..Default::default()
                }),
            }))
            .unwrap();
        let state = store.read();
        assert!(
            state.channels.is_empty()
                && state.messages.is_empty()
                && state.tracks.is_empty()
                && state.voice_states.is_empty()
                && state.read_states.is_empty()
        );
    }
    #[test]
    fn tree_order_is_depth_first_and_malformed_cycles_cannot_loop() {
        let (store, root, _) = store();
        let child = Id::generate();
        let sibling = Id::generate();
        let mut c = channel(child, 99);
        c.parent_id = Some(wire(root));
        store
            .apply(Msg::ChannelCreated(v1::ChannelCreated { channel: Some(c) }))
            .unwrap();
        store
            .apply(Msg::ChannelCreated(v1::ChannelCreated {
                channel: Some(channel(sibling, 1)),
            }))
            .unwrap();
        assert_eq!(
            store
                .read()
                .channel_tree()
                .iter()
                .map(|c| id(&c.id).unwrap())
                .collect::<Vec<_>>(),
            [root, child, sibling]
        );
        let mut c = channel(root, 0);
        c.parent_id = Some(wire(child));
        store
            .apply(Msg::ChannelUpdated(v1::ChannelUpdated { channel: Some(c) }))
            .unwrap();
        assert_eq!(store.read().channel_tree().len(), 3);
    }
    #[test]
    fn snapshot_replaces_stale_state_and_missing_permissions_stay_unknown() {
        let (store, key, _) = store();
        assert_eq!(store.read().permissions(key), Some(Permissions::EVERYONE));
        let mut c = channel(key, 0);
        c.effective_permissions = None;
        store
            .apply(Msg::ChannelUpdated(v1::ChannelUpdated { channel: Some(c) }))
            .unwrap();
        assert_eq!(store.read().permissions(key), None);
        let mut welcome = v1::Welcome {
            user: store.read().own_user.clone(),
            snapshot: Some(v1::Snapshot::default()),
            ..Default::default()
        };
        store.welcome(&welcome).unwrap();
        assert!(store.read().channels.is_empty());
        welcome.user = None;
        let before = store.read().revision;
        assert!(store.welcome(&welcome).is_err());
        assert_eq!(store.read().revision, before);
    }
    #[test]
    fn permission_bits_from_a_newer_server_are_kept_raw_and_read_as_known() {
        // A bit this build has no name for, as a newer server could grant.
        let future = 1_u64 << 40;
        let raw = Permissions::EVERYONE.bits() | future;
        let (store, key, _) = store();
        let mut c = channel(key, 0);
        c.effective_permissions = Some(raw);
        let welcome = v1::Welcome {
            user: store.read().own_user.clone(),
            snapshot: Some(v1::Snapshot {
                channels: vec![c.clone()],
                ..Default::default()
            }),
            ..Default::default()
        };
        store.welcome(&welcome).unwrap();
        // Decisions see only what this build knows; the wire copy is intact.
        assert_eq!(store.read().permissions(key), Some(Permissions::EVERYONE));
        assert_eq!(store.read().channels[&key].effective_permissions, Some(raw));
        c.effective_permissions = Some(Permissions::VIEW_CHANNEL.bits() | future);
        store
            .apply(Msg::ChannelUpdated(v1::ChannelUpdated { channel: Some(c) }))
            .unwrap();
        assert_eq!(
            store.read().permissions(key),
            Some(Permissions::VIEW_CHANNEL)
        );
    }
    #[test]
    fn reconnect_snapshot_keeps_the_cache_and_resync_pages_replace_their_span() {
        let (store, channel_id, _) = store();
        let mut keys: Vec<_> = (0..5).map(|_| Id::generate()).collect();
        keys.sort();
        let [older, edited, gone, live, new] = keys[..] else {
            unreachable!()
        };
        for (key, content) in [
            (older, "older"),
            (edited, "draft"),
            (gone, "deleted offline"),
        ] {
            store
                .apply(Msg::MessageCreated(v1::MessageCreated {
                    message: Some(message(key, channel_id, content)),
                    nonce: None,
                    followed: false,
                }))
                .unwrap();
        }
        let welcome = v1::Welcome {
            user: store.read().own_user.clone(),
            snapshot: Some(v1::Snapshot {
                channels: vec![channel(channel_id, 0)],
                ..Default::default()
            }),
            ..Default::default()
        };
        store
            .install(
                &welcome,
                ConnectionState::Reconnecting {
                    attempt: 1,
                    delay: std::time::Duration::from_secs(2),
                },
            )
            .unwrap();
        assert_eq!(store.resync_floors(), vec![(channel_id, older)]);
        let generation = store.read().generation;
        let all = Span {
            from: None,
            before: None,
        };
        assert!(matches!(
            store.resync(
                generation.wrapping_sub(1),
                channel_id,
                all,
                vec![message(new, channel_id, "stale")],
                |_| false,
            ),
            Err(Error::StateChanged)
        ));
        // Resync pages merge after `Connected`, alongside live events. A
        // message a live event brought during the fetch stays.
        store.connection(ConnectionState::Connected);
        store
            .apply(Msg::MessageCreated(v1::MessageCreated {
                message: Some(message(live, channel_id, "live")),
                nonce: None,
                followed: false,
            }))
            .unwrap();
        let contents = || {
            store.read().messages[&channel_id]
                .ordered()
                .iter()
                .map(|message| message.content.clone())
                .collect::<Vec<_>>()
        };
        // The page covers `edited` and newer: `older` is outside its span.
        store
            .resync(
                generation,
                channel_id,
                Span {
                    from: Some(edited),
                    before: None,
                },
                vec![
                    message(edited, channel_id, "final"),
                    message(new, channel_id, "missed"),
                ],
                |key| *key == live,
            )
            .unwrap();
        assert_eq!(contents(), ["older", "final", "live", "missed"]);
        // A last page reaching the channel's start leaves nothing older.
        store
            .resync(
                generation,
                channel_id,
                Span {
                    from: None,
                    before: Some(edited),
                },
                Vec::new(),
                |_| false,
            )
            .unwrap();
        assert_eq!(contents(), ["final", "live", "missed"]);
    }
    #[test]
    fn history_merges_live_changes_for_cached_and_unloaded_rows() {
        let (store, room, own) = store();
        let keys: Vec<_> = (1u128..=52)
            .map(|n| Id::from_bytes(n.to_be_bytes()))
            .collect();
        let mut page = serve(&keys[..50], room, Fetch::Before(None));
        for row in &mut page {
            row.reactions.push(v1::ReactionSummary {
                emoji: Some(unicode("👍")),
                count: 1,
                me: false,
            });
        }
        store
            .history(
                room,
                store.ticket(room).unwrap(),
                Fetch::Around(keys[1]),
                page[1..3].to_vec(),
                true,
            )
            .unwrap();
        let ticket = store.ticket(room).unwrap();
        for key in [keys[1], keys[3]] {
            store.apply(reacted(own, key, room, "👍", 2, true)).unwrap();
            store
                .apply(Msg::MessageUpdated(v1::MessageUpdated {
                    message: Some(message(key, room, "edited")),
                    nonce: None,
                }))
                .unwrap();
            store
                .apply(reacted(Id::generate(), key, room, "👍", 3, true))
                .unwrap();
        }
        store
            .apply(reacted(own, keys[4], room, "👍", 0, false))
            .unwrap();
        for key in [keys[0], keys[2]] {
            store
                .apply(Msg::MessageDeleted(v1::MessageDeleted {
                    message: Some(message(key, room, "")),
                    nonce: None,
                }))
                .unwrap();
        }
        store
            .apply(Msg::MessageCreated(v1::MessageCreated {
                message: Some(message(keys[50], room, "new")),
                nonce: None,
                followed: false,
            }))
            .unwrap();
        let reads = store.read().read_states.clone();
        let mut views = store.subscribe_views();
        let rows = store
            .history(room, ticket, Fetch::Before(None), page, false)
            .unwrap();
        assert_eq!(rows.len(), 48);
        assert_eq!(rows[0].content, "edited");
        assert_eq!(rows[1].content, "edited");
        assert_eq!(rows[1].reactions[0].count, 3);
        assert!(rows[1].reactions[0].me);
        assert_eq!(rows[2].reactions, []);
        assert_eq!(views.try_recv().unwrap().views, [View::Conversation(room)]);
        assert_eq!(store.read().read_states, reads);
        for key in [keys[1], keys[3]] {
            assert_eq!(reactions(&store, room, key), [("👍".into(), 3, true)]);
            assert_eq!(
                store.read().messages[&room].get(key).unwrap().content,
                "edited"
            );
        }
        assert_eq!(reactions(&store, room, keys[4]), []);
        let mut expected = keys[..51].to_vec();
        let _ = expected.remove(2);
        let _ = expected.remove(0);
        assert_eq!(shown(&store, room, None), (expected, false, true));
    }

    #[test]
    fn overlapping_history_closes_a_jump_gap_without_undoing_the_newer_response() {
        let (store, room, own) = store();
        let keys: Vec<_> = (1u128..=140)
            .map(|n| Id::from_bytes(n.to_be_bytes()))
            .collect();
        fetch(&store, &keys, room, Fetch::Before(None));
        let jump = Fetch::Around(keys[24]);
        let ticket = store.ticket(room).unwrap();
        store
            .apply(reacted(own, keys[24], room, "👍", 1, true))
            .unwrap();
        store
            .history(room, ticket, jump, serve(&keys, room, jump), false)
            .unwrap();
        assert_eq!(shown(&store, room, Some(keys[24])).0, keys[..50]);
        assert_eq!(shown(&store, room, None).0, keys[90..]);
        assert_eq!(reactions(&store, room, keys[24]), [("👍".into(), 1, true)]);

        let forward = Fetch::After(keys[49]);
        let back = Fetch::Before(Some(keys[90]));
        let slow = store.ticket(room).unwrap();
        let fast = store.ticket(room).unwrap();
        let mut fresh = serve(&keys, room, back);
        fresh[20].content = "newer response".into();
        store
            .apply(reacted(own, keys[60], room, "👍", 1, true))
            .unwrap();
        store.history(room, fast, back, fresh, false).unwrap();
        store
            .apply(reacted(own, keys[60], room, "👍", 0, false))
            .unwrap();
        let reply = store
            .history(room, slow, forward, serve(&keys, room, forward), false)
            .unwrap();
        assert_eq!(reply[10].content, "newer response");
        assert_eq!(reply[10].reactions, []);
        assert_eq!(shown(&store, room, Some(keys[24])), (keys, false, true));
    }

    #[test]
    fn history_must_not_cross_a_loss_of_access_or_resync() {
        let (store, room, _) = store();
        let stale = |ticket| {
            assert!(matches!(
                store.history(
                    room,
                    ticket,
                    Fetch::Before(None),
                    vec![message(Id::generate(), room, "private")],
                    false
                ),
                Err(Error::StateChanged)
            ));
        };
        let ticket = store.ticket(room).unwrap();
        store
            .apply(Msg::ChannelDeleted(v1::ChannelDeleted {
                channel: Some(channel(room, 0)),
            }))
            .unwrap();
        assert!(store.ticket(room).is_err());
        store
            .apply(Msg::ChannelCreated(v1::ChannelCreated {
                channel: Some(channel(room, 0)),
            }))
            .unwrap();
        // Regranting even the same room id must not revive an older request.
        let live = store.ticket(room).unwrap();
        stale(ticket);
        let update = |permissions| {
            let mut value = channel(room, 0);
            value.effective_permissions = permissions;
            store
                .apply(Msg::ChannelUpdated(v1::ChannelUpdated {
                    channel: Some(value),
                }))
                .unwrap();
        };
        update(Some(0));
        assert!(store.ticket(room).is_err());
        update(None);
        assert!(store.ticket(room).is_err());
        update(Some(Permissions::EVERYONE.bits()));
        stale(live);

        let generation = store.read().generation;
        let ticket = store.ticket(room).unwrap();
        store
            .resync(
                generation,
                room,
                Span {
                    from: None,
                    before: None,
                },
                Vec::new(),
                |_| false,
            )
            .unwrap();
        stale(ticket);
        assert_eq!(
            store.read().messages[&room].ordered(),
            [] as [&v1::Message; 0]
        );
        let ticket = store.ticket(room).unwrap();
        store.removed();
        stale(ticket);
        assert!(store.read().messages.is_empty());
    }

    #[test]
    fn history_loads_while_unrelated_events_arrive_continuously() {
        let (store, channel, user) = store();
        let other = Id::generate();
        store
            .apply(Msg::ChannelCreated(v1::ChannelCreated {
                channel: Some(channel_with(other)),
            }))
            .unwrap();
        let running = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let applied = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let spammer = std::thread::spawn({
            let (store, running, applied) = (store.clone(), running.clone(), applied.clone());
            move || {
                use std::sync::atomic::Ordering::Relaxed;
                let conn = Id::generate();
                while running.load(Relaxed) {
                    for event in [
                        Msg::TypingStarted(v1::TypingStarted {
                            channel_id: wire(channel),
                            user_id: wire(user),
                        }),
                        Msg::PresenceUpdated(v1::PresenceUpdated {
                            user_id: wire(user),
                            status: v1::PresenceStatus::Idle.into(),
                            ..v1::PresenceUpdated::default()
                        }),
                        Msg::VoiceStateUpdated(v1::VoiceStateUpdated {
                            user_id: wire(user),
                            conn_id: wire(conn),
                            channel_id: Some(wire(other)),
                            ..Default::default()
                        }),
                        // Messages in another channel are unrelated too.
                        Msg::MessageCreated(v1::MessageCreated {
                            message: Some(message(Id::generate(), other, "elsewhere")),
                            ..Default::default()
                        }),
                    ] {
                        store.apply(event).unwrap();
                        applied.fetch_add(1, Relaxed);
                    }
                }
            }
        });
        let mut keys: Vec<_> = (0..120).map(|_| Id::generate()).collect();
        keys.sort();
        let mut before = None;
        for page in keys.rchunks(50) {
            let ticket = store.ticket(channel).unwrap();
            // The HTTPS request is in flight while events keep arriving.
            let seen = applied.load(std::sync::atomic::Ordering::Relaxed);
            while applied.load(std::sync::atomic::Ordering::Relaxed) < seen + 8 {
                std::thread::yield_now();
            }
            let page = page.iter().map(|k| message(*k, channel, "old")).collect();
            store
                .history(channel, ticket, Fetch::Before(before), page, false)
                .unwrap();
            before = store.read().messages[&channel]
                .ordered()
                .first()
                .map(|m| id(&m.id).unwrap());
        }
        running.store(false, std::sync::atomic::Ordering::Relaxed);
        spammer.join().unwrap();
        let state = store.read();
        let segment = state.messages[&channel].segment(None);
        assert_eq!(segment.messages.len(), 120);
        assert!(segment.start && segment.latest);
        // A deletion in this channel removes only the deleted row.
        drop(state);
        let ticket = store.ticket(channel).unwrap();
        store
            .apply(Msg::MessageDeleted(v1::MessageDeleted {
                message: Some(message(keys[0], channel, "")),
                nonce: None,
            }))
            .unwrap();
        assert_eq!(
            store
                .history(
                    channel,
                    ticket,
                    Fetch::Around(keys[0]),
                    vec![message(keys[0], channel, "deleted meanwhile")],
                    false
                )
                .unwrap(),
            []
        );
        // A new snapshot invalidates the entire response.
        let ticket = store.ticket(channel).unwrap();
        let welcome = v1::Welcome {
            user: store.read().own_user.clone(),
            snapshot: Some(v1::Snapshot {
                channels: vec![channel_with(channel)],
                ..Default::default()
            }),
            ..Default::default()
        };
        store.welcome(&welcome).unwrap();
        assert!(matches!(
            store.history(channel, ticket, Fetch::Before(None), Vec::new(), false),
            Err(Error::StateChanged)
        ));
    }
    fn channel_with(key: Id) -> v1::Channel {
        channel(key, 0)
    }
    /// A server's history for one channel: `all` ascending.
    fn serve(all: &[Id], channel: Id, fetch: Fetch) -> Vec<v1::Message> {
        let index = |key: Id| all.partition_point(|k| *k < key);
        let range = match fetch {
            Fetch::Before(before) => {
                let end = before.map_or(all.len(), index);
                end.saturating_sub(50)..end
            }
            Fetch::After(after) => {
                let start = all.partition_point(|k| *k <= after);
                start..(start + 50).min(all.len())
            }
            Fetch::Around(around) => {
                let at = index(around);
                let start = at.saturating_sub(24).min(all.len().saturating_sub(50));
                start..(start + 50).min(all.len())
            }
        };
        all[range]
            .iter()
            .map(|k| message(*k, channel, "history"))
            .collect()
    }
    fn fetch(store: &StateStore, all: &[Id], channel: Id, fetch: Fetch) -> usize {
        let ticket = store.ticket(channel).unwrap();
        let page = serve(all, channel, fetch);
        let len = page.len();
        store.history(channel, ticket, fetch, page, false).unwrap();
        len
    }
    fn shown(store: &StateStore, channel: Id, anchor: Option<Id>) -> (Vec<Id>, bool, bool) {
        let state = store.read();
        let segment = state.messages[&channel].segment(anchor);
        (
            segment
                .messages
                .iter()
                .map(|m| id(&m.id).unwrap())
                .collect(),
            segment.start,
            segment.latest,
        )
    }
    #[test]
    fn after_a_jump_every_message_up_to_the_newest_can_be_loaded() {
        let (store, channel, _) = store();
        let mut all: Vec<_> = (0..400).map(|_| Id::generate()).collect();
        all.sort();
        fetch(&store, &all, channel, Fetch::Before(None));
        let target = all[100];
        fetch(&store, &all, channel, Fetch::Around(target));
        // The newest run stays as it was; the jump shows its own run, which
        // does not reach the newest messages.
        let (latest, _, at_latest) = shown(&store, channel, None);
        assert_eq!(latest, all[350..]);
        assert!(at_latest);
        let (around, start, at_latest) = shown(&store, channel, Some(target));
        assert_eq!(around, all[76..126]);
        assert!(!start && !at_latest);
        // Load newer from the end of the jump's run until it joins the newest.
        loop {
            let (run, _, at_latest) = shown(&store, channel, Some(target));
            if at_latest {
                break;
            }
            fetch(&store, &all, channel, Fetch::After(*run.last().unwrap()));
        }
        let (run, _, _) = shown(&store, channel, Some(target));
        assert_eq!(run, all[76..]);
        assert_eq!(shown(&store, channel, None).0, all[76..]);
        // Load older from the top reaches the channel's first message.
        while !shown(&store, channel, None).1 {
            let top = shown(&store, channel, None).0[0];
            fetch(&store, &all, channel, Fetch::Before(Some(top)));
        }
        assert_eq!(shown(&store, channel, None).0, all);
    }
    #[test]
    fn loading_older_from_the_newest_run_joins_a_jumped_to_run() {
        let (store, channel, _) = store();
        let mut all: Vec<_> = (0..200).map(|_| Id::generate()).collect();
        all.sort();
        fetch(&store, &all, channel, Fetch::Before(None));
        fetch(&store, &all, channel, Fetch::Around(all[60]));
        fetch(&store, &all, channel, Fetch::Before(Some(all[150])));
        assert_eq!(shown(&store, channel, None).0, all[100..]);
        fetch(&store, &all, channel, Fetch::Before(Some(all[100])));
        // The page reached the jump's run (36..86): one run, nothing missing.
        assert_eq!(shown(&store, channel, None).0, all[36..]);
        assert_eq!(shown(&store, channel, Some(all[60])).0, all[36..]);
    }
    #[test]
    fn live_messages_evicted_unseen_leave_a_loadable_gap() {
        let (store, channel, _) = store();
        let mut all: Vec<_> = (0..300).map(|_| Id::generate()).collect();
        all.sort();
        // The channel was open: its newest 50 were loaded.
        fetch(&store, &all[..50], channel, Fetch::Before(None));
        // Then 250 arrive while another channel is shown; the live window
        // keeps 200, so 50 are no longer cached.
        for key in &all[50..] {
            store
                .apply(Msg::MessageCreated(v1::MessageCreated {
                    message: Some(message(*key, channel, "live")),
                    nonce: None,
                    followed: false,
                }))
                .unwrap();
        }
        assert_eq!(shown(&store, channel, None).0, all[100..]);
        assert_eq!(shown(&store, channel, Some(all[10])).0, all[..50]);
        fetch(&store, &all, channel, Fetch::Before(Some(all[100])));
        assert_eq!(shown(&store, channel, None).0, all);
    }
    #[test]
    fn own_profile_presence_roles_and_voice_sessions_reduce_independently() {
        let (store, channel, user) = store();
        let role = Id::generate();
        let conn1 = Id::generate();
        let conn2 = Id::generate();
        store
            .apply(Msg::RoleCreated(v1::RoleCreated {
                role: Some(v1::Role {
                    id: wire(role),
                    ..Default::default()
                }),
            }))
            .unwrap();
        store
            .apply(Msg::MemberRolesUpdated(v1::MemberRolesUpdated {
                user_id: wire(user),
                role_ids: vec![wire(role)],
            }))
            .unwrap();
        store
            .apply(Msg::PresenceUpdated(v1::PresenceUpdated {
                user_id: wire(user),
                status: v1::PresenceStatus::Idle.into(),
                activity: "reading".into(),
                game_since_ms: None,
            }))
            .unwrap();
        assert_eq!(
            store.read().members[&user]
                .presence
                .as_ref()
                .unwrap()
                .activity,
            "reading"
        );
        for conn in [conn1, conn2] {
            store
                .apply(Msg::VoiceStateUpdated(v1::VoiceStateUpdated {
                    user_id: wire(user),
                    conn_id: wire(conn),
                    channel_id: Some(wire(channel)),
                    ..Default::default()
                }))
                .unwrap();
        }
        store
            .apply(Msg::VoiceStateUpdated(v1::VoiceStateUpdated {
                user_id: wire(user),
                conn_id: wire(conn1),
                ..Default::default()
            }))
            .unwrap();
        assert_eq!(store.read().voice_states.len(), 1);
        assert!(store.read().voice_states.contains_key(&conn2));
        store
            .apply(Msg::RoleDeleted(v1::RoleDeleted {
                role: Some(v1::Role {
                    id: wire(role),
                    ..Default::default()
                }),
            }))
            .unwrap();
        assert_eq!(store.read().members[&user].roles, [] as [bytes::Bytes; 0]);
        let member = v1::Member {
            user: Some(v1::User {
                id: wire(user),
                display_name: "New".into(),
                ..Default::default()
            }),
            ..Default::default()
        };
        store
            .apply(Msg::MemberUpdated(v1::MemberUpdated {
                member: Some(member),
            }))
            .unwrap();
        assert_eq!(store.read().own_user.as_ref().unwrap().display_name, "New");
    }
}
