//! Unread conversations, derived from the mirrored server state.
//!
//! Hosts show these in channel lists, DM lists and server badges; deriving
//! them in one place keeps every view in agreement.

use crate::State;
use bytes::Bytes;
use ss_core::Id;

/// The newest message known for a conversation: the later of the newest
/// cached message and the server's `last_message_id`. Message ids are ULIDs,
/// so byte order is time order.
#[must_use]
pub fn newest_message(state: &State, channel: Id) -> Option<&Bytes> {
    let cached = state
        .messages
        .get(&channel)
        .and_then(|cache| cache.ordered().last().map(|m| &m.id));
    let known = state
        .conversation(channel)
        .and_then(|c| c.last_message_id.as_ref());
    cached.max(known)
}

/// Whether `channel` is the user's conversation with themselves: a 1:1 DM
/// they are the only member of. A group everyone else left is not.
#[must_use]
pub fn is_own_dm(state: &State, channel: Id) -> bool {
    let own = state.own_user.as_ref().map(|user| &user.id);
    state.direct_messages.get(&channel).is_some_and(|dm| {
        dm.kind == i32::from(crate::v1::ChannelKind::Dm)
            && matches!(dm.member_ids.as_slice(), [only] if Some(only) == own)
    })
}

/// Whether a conversation has a message newer than the user's read cursor.
/// Never for [`is_own_dm`]: the user wrote everything in it, on this device
/// or another.
#[must_use]
pub fn is_unread(state: &State, channel: Id) -> bool {
    if !crate::authority::visible_conversation(state, channel) || is_own_dm(state, channel) {
        return false;
    }
    newest_message(state, channel).is_some_and(|newest| {
        state
            .read_states
            .get(&channel)
            .is_none_or(|read| read.last_read_message_id < *newest)
    })
}

/// Server feature: `ReadState.unread_count` and `ReadStateUpdated.unread_count`
/// count each DM's and group DM's unread messages.
pub const DM_UNREAD_COUNTS: &str = "dm-unread-counts";

/// Whether the server reports DM unread counts ([`DM_UNREAD_COUNTS`]).
#[must_use]
pub fn counts_dm_unread(state: &State) -> bool {
    state
        .server
        .as_ref()
        .is_some_and(|server| server.features.iter().any(|f| f == DM_UNREAD_COUNTS))
}

/// Messages someone else wrote after the read cursor in a DM, a group DM or
/// the chat beside an app:
/// the server's count, kept current by live messages, deletions and reads on
/// any device. `None` when the server does not report counts, or for a
/// conversation announced with history since sign-in, until it is read;
/// show [`is_unread`] then.
#[must_use]
pub fn unread_count(state: &State, channel: Id) -> Option<u32> {
    (counts_dm_unread(state)
        && (state.direct_messages.contains_key(&channel) || state.app_chats.contains_key(&channel))
        && state.unread_counted.contains(&channel))
    .then(|| {
        state
            .read_states
            .get(&channel)
            .map_or(0, |read| read.unread_count)
    })
}

/// Guild channels plus the direct conversations the user belongs to that
/// have unread messages.
#[must_use]
pub fn unread_conversations(state: &State) -> usize {
    let own = state.own_user.as_ref().map(|u| &u.id);
    let direct = state
        .direct_messages
        .iter()
        .filter(|(_, dm)| own.is_some_and(|own| dm.member_ids.contains(own)))
        .map(|(id, _)| id);
    state
        .channels
        .keys()
        .chain(direct)
        .filter(|id| is_unread(state, **id))
        .count()
}

/// What a server's icon says about its unread messages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ServerMark {
    /// Messages for the user: mentions in channels and unread direct messages.
    pub for_you: u32,
    /// Anything else that is new.
    pub other: bool,
}

/// Sum up a server for its icon. `muted` channels only add their mentions;
/// direct messages always count.
#[must_use]
pub fn server_mark(state: &State, muted: impl Fn(Id) -> bool) -> ServerMark {
    let mentions = |id: &Id| state.read_states.get(id).map_or(0, |r| r.mention_count);
    let mut mark = ServerMark::default();
    for id in state.channels.keys() {
        if !crate::authority::visible_conversation(state, *id) {
            continue;
        }
        let count = mentions(id);
        mark.for_you = mark.for_you.saturating_add(count);
        mark.other |= count == 0 && !muted(*id) && is_unread(state, *id);
    }
    let own = state.own_user.as_ref().map(|u| &u.id);
    for (id, dm) in &state.direct_messages {
        if !own.is_some_and(|own| dm.member_ids.contains(own)) || !is_unread(state, *id) {
            continue;
        }
        // Without a count, a dot says that something is there.
        let count = unread_count(state, *id).unwrap_or_else(|| mentions(id));
        mark.for_you = mark.for_you.saturating_add(count);
        mark.other |= count == 0;
    }
    if state.direct_messages_next.is_some() {
        match state.older_dm_unread {
            Some(count) => mark.for_you = mark.for_you.saturating_add(count),
            None => mark.other = true,
        }
    }
    mark
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v1;

    fn bytes(id: Id) -> Bytes {
        id.as_bytes().to_vec().into()
    }

    /// Message ids in a fixed order; generated ids within one millisecond
    /// are not ordered.
    fn message(n: u8) -> Bytes {
        vec![n; 16].into()
    }

    fn state_with(channel: Id, last: Option<Bytes>) -> State {
        let mut state = State::default();
        state.channels.insert(
            channel,
            v1::Channel {
                id: bytes(channel),
                last_message_id: last,
                ..Default::default()
            },
        );
        state
    }

    #[test]
    fn a_channel_is_unread_until_the_cursor_reaches_its_newest_message() {
        let channel = Id::generate();
        let (older, newer) = (message(1), message(2));
        assert!(!is_unread(&state_with(channel, None), channel));
        let mut state = state_with(channel, Some(newer.clone()));
        assert!(is_unread(&state, channel));
        state.read_states.insert(
            channel,
            v1::ReadState {
                last_read_message_id: older,
                ..Default::default()
            },
        );
        assert!(is_unread(&state, channel));
        state
            .read_states
            .get_mut(&channel)
            .unwrap()
            .last_read_message_id = newer;
        assert!(!is_unread(&state, channel));
        assert_eq!(unread_conversations(&state), 0);
    }

    #[test]
    fn notes_to_yourself_are_never_unread() {
        let (own, dm) = (bytes(Id::generate()), Id::generate());
        let mut state = State {
            own_user: Some(v1::User {
                id: own.clone(),
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut unread = |kind: v1::ChannelKind, members: Vec<Bytes>| {
            state.direct_messages.insert(
                dm,
                v1::Channel {
                    id: bytes(dm),
                    kind: kind.into(),
                    member_ids: members,
                    last_message_id: Some(message(1)),
                    effective_permissions: Some(ss_core::Permissions::DIRECT_MESSAGE.bits()),
                    ..Default::default()
                },
            );
            (is_unread(&state, dm), unread_conversations(&state))
        };
        let other = bytes(Id::generate());
        assert_eq!(
            unread(v1::ChannelKind::Dm, vec![own.clone()]),
            (false, 0),
            "a note written on another device"
        );
        assert_eq!(
            unread(v1::ChannelKind::Dm, vec![own.clone(), other]),
            (true, 1)
        );
        assert_eq!(
            unread(v1::ChannelKind::GroupDm, vec![own.clone()]),
            (true, 1),
            "the others left messages behind"
        );
    }

    #[test]
    fn counts_guild_channels_and_only_own_direct_messages() {
        let channel = Id::generate();
        let mut state = state_with(channel, Some(message(1)));
        let own = Id::generate();
        state.own_user = Some(v1::User {
            id: bytes(own),
            ..Default::default()
        });
        for members in [vec![bytes(own)], vec![bytes(Id::generate())]] {
            let dm = Id::generate();
            state.direct_messages.insert(
                dm,
                v1::Channel {
                    id: bytes(dm),
                    member_ids: members,
                    last_message_id: Some(message(1)),
                    ..Default::default()
                },
            );
        }
        assert_eq!(unread_conversations(&state), 2);
    }

    #[test]
    fn a_server_counts_messages_for_you_and_keeps_muted_channels_quiet() {
        let channel = Id::generate();
        let mut state = state_with(channel, Some(message(2)));
        let mark = |state: &State, muted| {
            let mark = server_mark(state, |_| muted);
            (mark.for_you, mark.other)
        };
        assert_eq!(mark(&state, false), (0, true), "ordinary messages");
        assert_eq!(mark(&state, true), (0, false), "muted");
        state.read_states.insert(
            channel,
            v1::ReadState {
                last_read_message_id: message(1),
                mention_count: 2,
                ..Default::default()
            },
        );
        assert_eq!(mark(&state, false), (2, false), "mentions");
        assert_eq!(mark(&state, true), (2, false), "mentions while muted");

        let (own, dm) = (Id::generate(), Id::generate());
        state.own_user = Some(v1::User {
            id: bytes(own),
            ..Default::default()
        });
        state.direct_messages.insert(
            dm,
            v1::Channel {
                id: bytes(dm),
                kind: v1::ChannelKind::Dm.into(),
                member_ids: vec![bytes(own), bytes(Id::generate())],
                last_message_id: Some(message(2)),
                effective_permissions: Some(ss_core::Permissions::DIRECT_MESSAGE.bits()),
                ..Default::default()
            },
        );
        assert_eq!(mark(&state, true), (2, true), "a server without DM counts");
        state.server = Some(v1::ServerInfo {
            features: vec![DM_UNREAD_COUNTS.into()],
            ..Default::default()
        });
        state.unread_counted.insert(dm);
        state.read_states.insert(
            dm,
            v1::ReadState {
                unread_count: 3,
                ..Default::default()
            },
        );
        assert_eq!(
            mark(&state, true),
            (5, false),
            "direct messages always count"
        );
        state.direct_messages_next = Some(message(1));
        assert_eq!(mark(&state, true), (5, true), "older ones are unknown");
        state.older_dm_unread = Some(4);
        assert_eq!(mark(&state, true), (9, false));
    }
}
