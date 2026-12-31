//! Scoped invalidations captured under the same lock as their contents.
//! Subscribe first, then read the relevant state and its cursor together.
//! A different generation or a hole in the sequence requires a fresh read.

use super::{Msg, State, StateStore, id};
use crate::{ClientEvent, ConnectionState, unread};
use ss_core::Id;
use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicU64, Ordering},
};

/// A projection within one server and account. A revoked conversation must
/// be discarded immediately, even if a previous fetch has yet to finish.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum View {
    /// Replace all views following login, reconnect, removal or lag.
    Reset,
    /// Connection lifecycle.
    Status,
    /// Read cursors and badges.
    Unread,
    /// Channels, DMs and their ordering.
    Channels,
    /// Members, profiles, roles and presence.
    Members,
    /// Seats and published tracks.
    Call,
    /// The effective permissions used by multiple projections.
    Permissions,
    /// One channel's messages, reactions and read cursor.
    Conversation(Id),
    /// Access to a previously visible channel has ended.
    Revoked(Id),
}

/// Captured before releasing the writer. Generation is process-unique even
/// when an entirely new client connects as the same user at the same address.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Cursor {
    /// Authenticated server user, if any.
    pub account: Option<Id>,
    /// Changes at a session boundary.
    pub generation: u64,
    /// Contiguous within the generation, independent of ephemeral events.
    pub sequence: u64,
}

/// One committed change. All listed views have revision `cursor.sequence`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Change {
    /// Identity and sequence at commit time.
    pub cursor: Cursor,
    /// Invalidated projections.
    pub views: Vec<View>,
}

/// High-water marks for the visible views. Read through the state guard.
#[derive(Clone, Debug, Default)]
pub struct Revisions {
    cursor: Cursor,
    changed: BTreeMap<View, u64>,
}

impl Revisions {
    /// The last committed notification.
    pub const fn cursor(&self) -> Cursor {
        self.cursor
    }

    /// Revision of a view, or the baseline of the current generation.
    pub fn revision(&self, view: View) -> u64 {
        self.changed
            .get(&view)
            .copied()
            .unwrap_or(self.cursor.sequence.min(1))
    }
}

impl StateStore {
    /// A separate stream lets existing hosts keep their original events.
    /// After lag, discard pending deltas and reread the affected server.
    pub fn subscribe_views(&self) -> tokio::sync::broadcast::Receiver<Change> {
        self.1.subscribe()
    }

    /// The host installed or removed a local session, or changed its mute
    /// controls. Notify under the same lock as remote membership updates.
    pub fn local_call_changed(&self) {
        self.publish(&mut self.0.write(), vec![View::Call]);
    }

    pub(crate) fn local_playback_changed(&self) {
        self.publish(&mut self.0.write(), vec![View::Members]);
    }

    // The transport can report removal by close code without a final envelope.
    pub(crate) fn removed(&self) {
        self.clear_access(&mut self.0.write());
    }

    fn clear_access(&self, state: &mut State) {
        *state = State {
            connection: ConnectionState::Disconnected,
            revision: state.revision.wrapping_add(1),
            generation: state.generation.wrapping_add(1),
            ..State::default()
        };
        self.reset_views(state);
    }

    pub(super) fn reset_views(&self, state: &mut State) {
        static GENERATION: AtomicU64 = AtomicU64::new(1);
        state.views = Revisions {
            cursor: Cursor {
                generation: GENERATION.fetch_add(1, Ordering::Relaxed),
                account: state.own_user.as_ref().and_then(|u| id(&u.id).ok()),
                sequence: 0,
            },
            changed: BTreeMap::new(),
        };
        self.publish(state, vec![View::Reset]);
    }

    pub(super) fn publish(&self, state: &mut State, views: Vec<View>) {
        let revisions = &mut state.views;
        revisions.cursor.sequence += 1;
        for &view in &views {
            if let View::Revoked(channel) = view {
                revisions.changed.remove(&View::Conversation(channel));
            } else {
                revisions.changed.insert(view, revisions.cursor.sequence);
            }
        }
        let _ = self.1.send(Change {
            cursor: revisions.cursor,
            views,
        });
    }
}

// Compare just the affected conversation. An edit can add or remove a
// mention. A reaction cannot change the unread count or DM order.
#[derive(PartialEq)]
pub(super) struct Badge(bool, Option<u32>, u32);

impl Badge {
    pub(super) fn read(state: &State, channel: Id) -> Self {
        Self(
            unread::is_unread(state, channel),
            unread::unread_count(state, channel),
            state
                .read_states
                .get(&channel)
                .map_or(0, |read| read.mention_count),
        )
    }

    pub(super) fn conversation(self, state: &State, channel: Id) -> Vec<View> {
        let mut views = vec![View::Conversation(channel)];
        if Self::read(state, channel) != self {
            views.push(View::Unread);
        }
        views
    }
}

/// Details intentionally absent from the legacy event, saved before the
/// envelope is moved into the reducer.
pub(super) enum Input {
    Message(Id, Badge, Option<bytes::Bytes>),
    Read(Id),
    Created(Id),
    Channel(Id, Badge),
    Revoke(Id),
    Permissions,
    Left,
    /// An account was deleted.
    Deleted,
    Other,
}

impl Input {
    pub(super) fn capture(state: &State, message: &Msg) -> Self {
        let row = match message {
            Msg::MessageCreated(e) => e.message.as_ref(),
            Msg::MessageUpdated(e) => e.message.as_ref(),
            Msg::MessageDeleted(e) => e.message.as_ref(),
            Msg::ChannelCreated(e) => {
                return e
                    .channel
                    .as_ref()
                    .and_then(|c| id(&c.id).ok())
                    .map_or(Self::Other, Self::Created);
            }
            Msg::ChannelDeleted(e) => {
                return e
                    .channel
                    .as_ref()
                    .and_then(|c| id(&c.id).ok())
                    .map_or(Self::Other, Self::Revoke);
            }
            Msg::ChannelUpdated(e) => {
                return e
                    .channel
                    .as_ref()
                    .and_then(|c| id(&c.id).ok())
                    .map_or(Self::Other, |key| {
                        Self::Channel(key, Badge::read(state, key))
                    });
            }
            Msg::ReadStateUpdated(e) => return id(&e.channel_id).map_or(Self::Other, Self::Read),
            Msg::MemberRolesUpdated(_)
            | Msg::RoleCreated(_)
            | Msg::RoleUpdated(_)
            | Msg::RoleDeleted(_) => return Self::Permissions,
            Msg::MemberLeft(_) => return Self::Left,
            Msg::MemberUpdated(e)
                if e.member
                    .as_ref()
                    .and_then(|m| m.user.as_ref())
                    .is_some_and(|user| user.deleted) =>
            {
                return Self::Deleted;
            }
            _ => return Self::Other,
        };
        let Some(channel) = row.and_then(|m| id(&m.channel_id).ok()) else {
            return Self::Other;
        };
        Self::Message(
            channel,
            Badge::read(state, channel),
            state
                .direct_messages
                .get(&channel)
                .and_then(|dm| dm.last_message_id.clone()),
        )
    }

    pub(super) fn commit(self, store: &StateStore, state: &mut State, event: &ClientEvent) {
        use View::{Call, Channels, Conversation, Members, Permissions, Revoked, Unread};
        let views = match (event, self) {
            (ClientEvent::Removed { .. }, _) => return store.clear_access(state),
            (ClientEvent::MessagesChanged { channel }, input) => {
                if state.conversation(*channel).is_none() {
                    return;
                }
                if let Self::Message(key, before, newest) = input {
                    let mut changed = before.conversation(state, key);
                    if state
                        .direct_messages
                        .get(&key)
                        .and_then(|dm| dm.last_message_id.as_ref())
                        != newest.as_ref()
                    {
                        changed.push(Channels);
                    }
                    changed
                } else {
                    vec![Conversation(*channel)]
                }
            }
            (ClientEvent::ReadStatesChanged, Self::Read(channel)) => {
                let mut changed = vec![Unread, Conversation(channel)];
                if state.direct_messages_next.is_some() && state.older_dm_unread.is_none() {
                    changed.push(Channels);
                }
                changed
            }
            (ClientEvent::ChannelsChanged, Self::Revoke(channel)) => {
                vec![Revoked(channel), Channels, Unread, Call]
            }
            (ClientEvent::ChannelsChanged, Self::Created(channel)) => {
                vec![Channels, Unread, Conversation(channel)]
            }
            (ClientEvent::ChannelsChanged, Self::Channel(channel, badge)) => {
                let mut changed = vec![Channels, Permissions, Conversation(channel)];
                if Badge::read(state, channel) != badge {
                    changed.push(Unread);
                }
                changed
            }
            (ClientEvent::ChannelsChanged, _) => vec![Channels, Unread],
            (ClientEvent::MembersChanged, Self::Permissions) => {
                vec![Members, Permissions, Channels]
            }
            (ClientEvent::MembersChanged, Self::Left) => vec![Members, Call],
            // Loaded messages show another author now.
            (ClientEvent::MembersChanged, Self::Deleted) => [Members, Call]
                .into_iter()
                .chain(state.messages.keys().copied().map(Conversation))
                .collect(),
            (ClientEvent::MembersChanged, _) => vec![Members],
            (ClientEvent::VoiceChanged, _) => vec![Call],
            (ClientEvent::ServerSettingsChanged(_), _) => vec![View::Status],
            (ClientEvent::AppWatchEnded(_), _) => vec![Unread],
            (ClientEvent::AppUpdate(update), _) if update.reset || update.chat.is_some() => {
                vec![Unread]
            }
            _ => return,
        };
        store.publish(state, views);
    }
}
