use crate::{
    types::{ApiError, ConnectionStatus},
    views::{ViewKey, ViewStamp},
};
use serde::{Deserialize, Serialize};
use ss_client_core::{
    State,
    authority::{self, Authority},
    state::views::View,
    storage::PlaybackSettings,
    unread,
};
use ss_core::{Id, Permissions};
use ss_net::pins::ServerId;
use ts_rs::TS;

#[derive(Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ChannelView {
    pub id: String,
    pub parent_id: Option<String>,
    pub name: String,
    pub kind: i32,
    pub position: i32,
    pub profile: String,
    pub user_limit: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub can_manage_room: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub invite_only: Option<bool>,
    // Only a visible voice room on a server offering room chat. Audio
    // permissions and membership are independent of reading the conversation.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub room_chat: Option<bool>,
    pub slow_mode_seconds: u32,
    pub can_join: bool,
    pub can_speak: bool,
    pub unread: bool,
    pub mentions: u32,
}
#[derive(Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent flags serialized for the webview"
)]
pub struct MemberView {
    pub id: String,
    pub username: String,
    pub display_name: String,
    pub role_name: String,
    pub role_color: Option<String>,
    pub role_position: i32,
    pub presence: String,
    pub activity: String,
    /// `activity` is a game, open since then. Unix milliseconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub game_since: Option<i64>,
    pub can_kick: bool,
    pub can_ban: bool,
    pub can_mute: bool,
    pub can_move: bool,
    pub volume: u16,
    pub local_muted: bool,
    /// A bot account (`User.kind`), shown with a BOT tag.
    pub bot: bool,
    /// An account an operator deleted. Kept so old messages, invites and
    /// direct messages can still name it; left out of lists and pickers.
    pub deleted: bool,
    pub other_roles: Vec<String>,
    pub can_timeout: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub avatar_id: Option<String>,
}
#[derive(Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ParticipantView {
    pub user_id: String,
    pub connection_id: String,
    pub channel_id: String,
    pub muted: bool,
    pub deafened: bool,
    pub server_muted: bool,
}
#[derive(Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ActiveVoiceView {
    #[ts(as = "Option<crate::views::ViewStamp>", optional)]
    pub stamp: crate::views::ViewStamp,
    #[ts(as = "Option<String>", optional)]
    pub playback_session: String,
    pub ready: bool,
    pub server_id: String,
    pub channel_id: String,
    pub muted: bool,
    pub deafened: bool,
}
#[derive(Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ConnectedIdentity {
    pub username: String,
    pub display_name: String,
    pub profile_id: Option<String>,
}

#[derive(Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
#[allow(
    clippy::struct_excessive_bools,
    clippy::struct_field_names,
    reason = "preserve the existing can* flags in both full and partial webview replies"
)]
pub struct ServerRights {
    pub can_moderate_members: bool,
    pub can_manage_server: bool,
    pub can_manage_roles: bool,
    pub can_manage_channels: bool,
    pub can_manage_webhooks: bool,
    pub can_view_audit_log: bool,
    pub can_create_invites: bool,
    pub can_manage_invites: bool,
    // `CREATE_EMOJI`: Add emoji in the picker, and Remove on emoji you added.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub can_create_emoji: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub can_create_channels: Option<bool>,
    // Manage emoji on a server with custom emoji: the Emoji page in
    // Server administration.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub can_manage_emoji: Option<bool>,
    // Manage apps on a server that can have them.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub can_manage_apps: Option<bool>,
}

#[derive(Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ServerView {
    #[serde(flatten)]
    #[ts(flatten)]
    pub rights: ServerRights,
    pub own_user_id: String,
    pub channels: Vec<ChannelView>,
    pub direct_messages: Vec<crate::dm::DmView>,
    // The server has older conversations than `direct_messages`
    // (`Snapshot.direct_messages_next`); `load_dms` loads the next page.
    pub more_direct_messages: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub older_dm_unread: Option<u32>,
    /// The chats beside apps that this member may read.
    #[ts(as = "Option<Vec<ConversationBadge>>", optional)]
    pub app_chats: Vec<ConversationBadge>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub supports_private_rooms: Option<bool>,
    // The server offers reactions (`reactions` in its features): its
    // reaction limits are part of Server settings.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub supports_reactions: Option<bool>,
    pub members: Vec<MemberView>,
    pub participants: Vec<ParticipantView>,
    pub active_voice: Option<ActiveVoiceView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub own_identity: Option<ConnectedIdentity>,
    #[ts(as = "Option<crate::views::ViewStamp>", optional)]
    pub stamp: crate::views::ViewStamp,
}
#[derive(Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct SpeakingView {
    pub server_id: String,
    pub user_ids: Vec<String>,
}

/// A moderator moved the member, and voice follows by itself. The window hears
/// when that starts and when it is over.
#[derive(Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct VoiceMove {
    pub server_id: String,
    pub channel_id: String,
    pub ended: bool,
    /// Why voice could not follow, once it ended.
    pub error: Option<ApiError>,
}

#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct MemberAction {
    pub server_id: String,
    pub user_id: String,
    pub action: String,
    pub channel_id: Option<String>,
    pub enabled: Option<bool>,
    pub volume: Option<u16>,
    pub reason: Option<String>,
    #[ts(optional)]
    pub playback_session: Option<String>,
}

fn id(bytes: &[u8]) -> Result<Id, ApiError> {
    Id::try_from(bytes)
        .map_err(|_| ApiError::new("invalid_id", "Invalid server entity identifier."))
}
/// Playback gain as the 0–200 % volume slider value.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the gain is clamped to 0..=2, so the percentage fits u16"
)]
fn percent(gain: f32) -> u16 {
    (gain.clamp(0.0, 2.0) * 100.0).round() as u16
}

/// Whether the connected server lists `feature` in its Welcome.
pub(crate) fn has_feature(state: &State, feature: &str) -> bool {
    state
        .server
        .as_ref()
        .is_some_and(|server| server.features.iter().any(|f| f == feature))
}

pub(crate) fn supports_room_admin(state: &State) -> bool {
    state.server.as_ref().is_some_and(|server| {
        server
            .features
            .iter()
            .any(|feature| feature == "room-administration")
    })
}

fn channel_view(
    state: &State,
    channel: &ss_client_core::v1::Channel,
) -> Result<ChannelView, ApiError> {
    let key = id(&channel.id)?;
    let perms = state.permissions(key).unwrap_or_else(Permissions::empty);
    Ok(ChannelView {
        id: key.to_string(),
        parent_id: channel
            .parent_id
            .as_ref()
            .map(|p| id(p).map(|p| p.to_string()))
            .transpose()?,
        name: channel.name.clone(),
        kind: channel.kind,
        position: channel.position,
        profile: match channel.voice.as_ref().map(|v| v.profile) {
            Some(2) => "music",
            Some(3) => "low latency",
            _ => "voice",
        }
        .into(),
        user_limit: channel.voice.as_ref().and_then(|v| v.user_limit),
        invite_only: channel.invite_only.then_some(true),
        slow_mode_seconds: channel.slow_mode_seconds,
        room_chat: (channel.kind == i32::from(ss_client_core::v1::ChannelKind::Voice)
            && authority::ChatRights::of(state, key).is_some())
        .then_some(true),
        can_manage_room: channel.can_manage_room.then_some(true),
        can_join: perms.contains(Permissions::CONNECT | Permissions::VIEW_CHANNEL),
        can_speak: perms.contains(Permissions::SPEAK),
        unread: unread::is_unread(state, key),
        mentions: visible_mentions(state, key),
    })
}

fn visible_mentions(state: &State, key: Id) -> u32 {
    if !authority::visible_conversation(state, key) {
        return 0;
    }
    state.read_states.get(&key).map_or(0, |r| r.mention_count)
}

fn member_view(
    state: &State,
    server: &ServerId,
    storage: &dyn PlaybackSettings,
    authority: &Authority,
    key: Id,
    member: &ss_client_core::v1::Member,
    user: &ss_client_core::v1::User,
) -> Result<MemberView, ApiError> {
    let mut roles = authority::roles(state, key);
    roles.sort_unstable_by_key(|r| {
        std::cmp::Reverse((
            r.position,
            Permissions::from_bits_truncate(r.permissions).contains(Permissions::ADMINISTRATOR),
            !r.is_default,
            &r.id,
        ))
    });
    let top = roles.first();
    let other_roles = roles
        .iter()
        .skip(1)
        .filter(|r| !r.is_default)
        .map(|r| r.name.clone())
        .collect();
    let rights = authority.rights_over(state, key);
    let presence = member.presence.as_ref();
    let (gain, local_muted) = storage
        .playback(server, key)
        .map_err(super::commands::api_error)?;
    Ok(MemberView {
        avatar_id: user
            .avatar_attachment_id
            .as_deref()
            .and_then(|bytes| Id::try_from(bytes).ok())
            .map(|id| id.to_string()),
        id: key.to_string(),
        username: user.username.clone(),
        display_name: user.display_name.clone(),
        role_name: top.map_or_else(|| "Members".into(), |r| r.name.clone()),
        other_roles,
        role_color: top
            .and_then(|r| r.color)
            .map(|c| format!("#{:06x}", c & 0x00ff_ffff)),
        role_position: top.map_or(0, |r| r.position),
        presence: match presence.map(|p| p.status) {
            Some(2) => "online",
            Some(3) => "idle",
            Some(4) => "do not disturb",
            _ => "offline",
        }
        .into(),
        activity: presence.map_or_else(String::new, |p| p.activity.clone()),
        game_since: presence.and_then(|p| p.game_since_ms),
        can_kick: rights.kick,
        can_ban: rights.ban,
        can_mute: rights.mute,
        can_move: rights.move_members,
        volume: percent(gain),
        local_muted,
        bot: user.kind == i32::from(ss_client_core::v1::UserKind::Bot),
        deleted: user.deleted,
        can_timeout: rights.timeout,
    })
}

fn channels(state: &State) -> Result<Vec<ChannelView>, ApiError> {
    state
        .channel_tree()
        .into_iter()
        .map(|channel| channel_view(state, channel))
        .collect()
}

fn members(
    state: &State,
    server: &ServerId,
    storage: &dyn PlaybackSettings,
    authority: &Authority,
) -> Result<Vec<MemberView>, ApiError> {
    state
        .members
        .iter()
        .filter_map(|(key, member)| member.user.as_ref().map(|user| (*key, member, user)))
        .map(|(key, member, user)| {
            member_view(state, server, storage, authority, key, member, user)
        })
        .collect()
}

fn participants(state: &State) -> Result<Vec<ParticipantView>, ApiError> {
    state
        .voice_states
        .values()
        .filter_map(|v| v.channel_id.as_ref().map(|channel| (v, channel)))
        .map(|(v, channel)| {
            Ok(ParticipantView {
                user_id: id(&v.user_id)?.to_string(),
                connection_id: id(&v.conn_id)?.to_string(),
                channel_id: id(channel)?.to_string(),
                muted: v.self_mute,
                deafened: v.self_deaf,
                server_muted: v.server_mute,
            })
        })
        .collect()
}

fn identity(state: &State, profile_id: Option<String>) -> Option<ConnectedIdentity> {
    state.own_user.as_ref().map(|user| ConnectedIdentity {
        username: user.username.clone(),
        display_name: user.display_name.clone(),
        profile_id,
    })
}

#[derive(Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ConversationBadge {
    id: String,
    unread: bool,
    mentions: u32,
    unread_count: Option<u32>,
}

#[derive(Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub enum ViewData {
    Permissions {
        rights: ServerRights,
    },
    Status {
        status: ConnectionStatus,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        appearance: Option<crate::types::ServerAppearance>,
    },
    Unread {
        /// Mentions and direct messages, as on the server's icon.
        total: u32,
        /// Other new messages, outside muted channels.
        other: bool,
        badges: Vec<ConversationBadge>,
        #[serde(rename = "appChats")]
        app_chats: Vec<ConversationBadge>,
    },
    Channels {
        channels: Vec<ChannelView>,
        dms: Vec<crate::dm::DmView>,
        more: bool,
        #[serde(rename = "olderDmUnread", skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        older_dm_unread: Option<u32>,
    },
    Members {
        members: Vec<MemberView>,
        identity: Option<ConnectedIdentity>,
    },
    Call {
        participants: Vec<ParticipantView>,
        active: Option<ActiveVoiceView>,
    },
}

#[derive(Serialize, TS)]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct Updates {
    stamp: ViewStamp,
    data: Vec<ViewData>,
}

fn badge(state: &State, key: Id) -> ConversationBadge {
    ConversationBadge {
        id: key.to_string(),
        unread: unread::is_unread(state, key),
        mentions: visible_mentions(state, key),
        unread_count: unread::unread_count(state, key),
    }
}

fn app_chats(state: &State) -> Vec<ConversationBadge> {
    state
        .app_chats
        .keys()
        .map(|&key| badge(state, key))
        .collect()
}

// A read of one projection must never construct the others. In particular,
// reading unread counts or seats must never touch per-member storage.
pub fn updates(
    state: &State,
    server: &ServerId,
    storage: &dyn PlaybackSettings,
    active: Option<ActiveVoiceView>,
    profile_id: Option<String>,
    preferences: &ss_client_core::notifications::Preferences,
    keys: &[ViewKey],
) -> Result<Updates, ApiError> {
    let mut covered = Vec::new();
    let mut data = Vec::new();
    if keys.contains(&ViewKey::Status) {
        covered.push(View::Status);
        data.push(ViewData::Status {
            status: crate::commands::status(&state.connection),
            appearance: crate::types::ServerAppearance::read(state),
        });
    }
    if keys.contains(&ViewKey::Unread) {
        covered.push(View::Unread);
        let direct = state.direct_messages.iter().filter_map(|(key, dm)| {
            state
                .own_user
                .as_ref()
                .filter(|user| dm.member_ids.contains(&user.id))
                .map(|_| key)
        });
        let badges = state
            .channels
            .keys()
            .chain(direct)
            .map(|&key| badge(state, key))
            .collect();
        let mark = crate::notifications::server_mark(state, server, preferences);
        data.push(ViewData::Unread {
            total: mark.for_you,
            other: mark.other,
            badges,
            app_chats: app_chats(state),
        });
    }
    if keys.contains(&ViewKey::Channels) {
        covered.push(View::Channels);
        data.push(ViewData::Channels {
            channels: channels(state)?,
            dms: crate::dm::views(state)?,
            more: state.direct_messages_next.is_some(),
            older_dm_unread: state.older_dm_unread,
        });
    }
    if keys.contains(&ViewKey::Members) || keys.contains(&ViewKey::Permissions) {
        let authority =
            Authority::own(state).ok_or_else(|| ApiError::new("disconnected", "Not logged in."))?;
        if keys.contains(&ViewKey::Permissions) {
            covered.push(View::Permissions);
            data.push(ViewData::Permissions {
                rights: rights(state, &authority),
            });
        }
        if keys.contains(&ViewKey::Members) {
            covered.push(View::Members);
            data.push(ViewData::Members {
                members: members(state, server, storage, &authority)?,
                identity: identity(state, profile_id),
            });
        }
    }
    if keys.contains(&ViewKey::Call) {
        covered.push(View::Call);
        data.push(ViewData::Call {
            participants: participants(state)?,
            active,
        });
    }
    Ok(Updates {
        stamp: ViewStamp::snapshot(server, &state.views, &covered),
        data,
    })
}

fn rights(state: &State, authority: &Authority) -> ServerRights {
    let allowed = |permission| authority.allows(permission);
    ServerRights {
        can_moderate_members: allowed(Permissions::KICK_MEMBERS)
            || allowed(Permissions::BAN_MEMBERS),
        can_manage_server: allowed(Permissions::MANAGE_SERVER),
        can_manage_roles: allowed(Permissions::MANAGE_ROLES),
        can_create_channels: (supports_room_admin(state) && allowed(Permissions::CREATE_CHANNELS))
            .then_some(true),
        can_manage_emoji: (has_feature(state, ss_client_core::emoji::FEATURE)
            && allowed(Permissions::MANAGE_EMOJI))
        .then_some(true),
        can_manage_apps: (has_feature(state, crate::server_apps::FEATURE)
            && allowed(Permissions::MANAGE_APPS))
        .then_some(true),
        can_manage_channels: authority.can_manage_channels(),
        can_manage_webhooks: allowed(Permissions::MANAGE_SERVER),
        can_view_audit_log: allowed(Permissions::VIEW_AUDIT_LOG),
        can_create_invites: allowed(Permissions::CREATE_INVITES),
        can_manage_invites: allowed(Permissions::MANAGE_SERVER),
        can_create_emoji: allowed(Permissions::CREATE_EMOJI).then_some(true),
    }
}

pub fn snapshot(
    state: &State,
    server: &ServerId,
    storage: &dyn PlaybackSettings,
    active_voice: Option<ActiveVoiceView>,
    profile_id: Option<String>,
) -> Result<ServerView, ApiError> {
    let authority =
        Authority::own(state).ok_or_else(|| ApiError::new("disconnected", "Not logged in."))?;
    Ok(ServerView {
        stamp: crate::views::ViewStamp::snapshot(
            server,
            &state.views,
            &[
                View::Channels,
                View::Members,
                View::Unread,
                View::Call,
                View::Permissions,
            ],
        ),
        rights: rights(state, &authority),
        supports_private_rooms: has_feature(state, "invite-only-rooms").then_some(true),
        supports_reactions: has_feature(state, ss_client_core::reactions::FEATURE).then_some(true),
        own_user_id: authority.user().to_string(),
        own_identity: identity(state, profile_id),
        channels: channels(state)?,
        direct_messages: crate::dm::views(state)?,
        more_direct_messages: state.direct_messages_next.is_some(),
        older_dm_unread: state.older_dm_unread,
        app_chats: app_chats(state),
        members: members(state, server, storage, &authority)?,
        participants: participants(state)?,
        active_voice,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_client_core::{storage::MemoryStorage, v1};

    #[test]
    fn offline_member_keeps_all_assigned_roles_in_rank_order() {
        let own = Id::generate();
        let server = ServerId::new("localhost", 5781).unwrap();
        let storage = MemoryStorage::default();
        let user = v1::User {
            id: bytes::Bytes::copy_from_slice(&own.as_bytes()),
            username: "mina".into(),
            ..Default::default()
        };
        let mut state = State {
            own_user: Some(user.clone()),
            ..Default::default()
        };
        let mut member = v1::Member {
            user: Some(user),
            ..Default::default()
        };
        for (name, position, is_default) in [
            ("Audio crew", 0, false),
            ("Moderator", 1, false),
            ("@everyone", 0, true),
        ] {
            let id = Id::generate();
            let role = v1::Role {
                id: bytes::Bytes::copy_from_slice(&id.as_bytes()),
                name: name.into(),
                position,
                is_default,
                ..Default::default()
            };
            if !is_default {
                member.roles.push(role.id.clone());
            }
            state.roles.insert(id, role);
        }
        state.members.insert(own, member);
        let view = snapshot(&state, &server, &storage, None, Some("studio".into())).unwrap();
        let identity = view.own_identity.as_ref().unwrap();
        assert_eq!(identity.username, "mina");
        assert_eq!(identity.profile_id.as_deref(), Some("studio"));
        assert_eq!(view.members.len(), 1);
        let mina = &view.members[0];
        assert_eq!(mina.presence, "offline");
        assert_eq!(mina.role_name, "Moderator");
        assert_eq!(mina.other_roles, ["Audio crew"]);
    }

    #[test]
    fn room_chat_requires_both_the_feature_and_view_but_no_voice_seat() {
        let room = Id::generate();
        let project = |feature: bool, permissions: Permissions, kind: v1::ChannelKind| {
            let mut state = State {
                server: Some(v1::ServerInfo {
                    features: feature
                        .then(|| "voice-room-chat".into())
                        .into_iter()
                        .collect(),
                    ..Default::default()
                }),
                ..Default::default()
            };
            state.channels.insert(
                room,
                v1::Channel {
                    id: room.as_bytes().to_vec().into(),
                    kind: kind.into(),
                    effective_permissions: Some(permissions.bits()),
                    ..Default::default()
                },
            );
            channel_view(&state, &state.channels[&room]).unwrap()
        };
        let view = Permissions::VIEW_CHANNEL;
        let visible = project(true, view, v1::ChannelKind::Voice);
        assert_eq!(visible.room_chat, Some(true));
        assert!(!visible.can_join);
        for hidden in [
            project(false, view, v1::ChannelKind::Voice),
            project(true, Permissions::CONNECT, v1::ChannelKind::Voice),
            project(true, view, v1::ChannelKind::Text),
        ] {
            assert!(
                serde_json::to_value(hidden)
                    .unwrap()
                    .get("roomChat")
                    .is_none()
            );
        }
    }

    #[test]
    fn manage_emoji_and_apps_need_the_permission_and_the_feature() {
        let server = ServerId::new("localhost", 5781).unwrap();
        let storage = MemoryStorage::default();
        let own = Id::generate();
        let role = Id::generate();
        let bytes = |id: Id| bytes::Bytes::copy_from_slice(&id.as_bytes());
        let user = v1::User {
            id: bytes(own),
            username: "mina".into(),
            ..Default::default()
        };
        let view = |permissions: Permissions, features: &[&str]| {
            let mut state = State {
                own_user: Some(user.clone()),
                server: Some(v1::ServerInfo {
                    features: features.iter().map(|f| (*f).into()).collect(),
                    ..Default::default()
                }),
                ..Default::default()
            };
            state.members.insert(
                own,
                v1::Member {
                    user: Some(user.clone()),
                    roles: vec![bytes(role)],
                    ..Default::default()
                },
            );
            state.roles.insert(
                role,
                v1::Role {
                    id: bytes(role),
                    name: "Emoji crew".into(),
                    position: 1,
                    permissions: permissions.bits(),
                    ..Default::default()
                },
            );
            snapshot(&state, &server, &storage, None, None).unwrap()
        };
        let feature = ss_client_core::emoji::FEATURE;
        let manage =
            |permissions, features: &[&str]| view(permissions, features).rights.can_manage_emoji;
        assert_eq!(manage(Permissions::MANAGE_EMOJI, &[feature]), Some(true));
        assert_eq!(manage(Permissions::ADMINISTRATOR, &[feature]), Some(true));
        assert_eq!(manage(Permissions::MANAGE_EMOJI, &[]), None);
        let apps =
            |permissions, features: &[&str]| view(permissions, features).rights.can_manage_apps;
        let feature = crate::server_apps::FEATURE;
        assert_eq!(apps(Permissions::MANAGE_APPS, &[feature]), Some(true));
        assert_eq!(apps(Permissions::MANAGE_APPS, &[]), None);
        assert_eq!(apps(Permissions::MANAGE_EMOJI, &[feature]), None);
        assert_eq!(manage(Permissions::CREATE_EMOJI, &[feature]), None);
        // Reactions (#79) follow the server's feature, whatever the role.
        let reactions = ss_client_core::reactions::FEATURE;
        let supports = |features: &[&str]| view(Permissions::empty(), features).supports_reactions;
        assert_eq!(supports(&[reactions]), Some(true));
        assert_eq!(supports(&[feature]), None);
    }

    #[test]
    fn scoped_updates_match_the_same_fields_in_the_full_snapshot() {
        let server = ServerId::new("localhost", 443).unwrap();
        let storage = MemoryStorage::default();
        let user = Id::generate();
        let room = Id::generate();
        let own = v1::User {
            id: user.as_bytes().to_vec().into(),
            ..Default::default()
        };
        let mut state = State {
            own_user: Some(own.clone()),
            ..Default::default()
        };
        state.members.insert(
            user,
            v1::Member {
                user: Some(own),
                ..Default::default()
            },
        );
        state.channels.insert(
            room,
            v1::Channel {
                id: room.as_bytes().to_vec().into(),
                kind: 2,
                last_message_id: Some(Id::generate().as_bytes().to_vec().into()),
                ..Default::default()
            },
        );
        let full =
            serde_json::to_value(snapshot(&state, &server, &storage, None, None).unwrap()).unwrap();
        for (key, field) in [
            (ViewKey::Members, "members"),
            (ViewKey::Channels, "channels"),
            (ViewKey::Call, "participants"),
            (ViewKey::Permissions, "rights"),
            (ViewKey::Unread, "badges"),
        ] {
            let part = updates(
                &state,
                &server,
                &storage,
                None,
                None,
                &ss_client_core::notifications::Preferences::default(),
                std::slice::from_ref(&key),
            )
            .unwrap();
            let value = serde_json::to_value(part).unwrap();
            assert_eq!(value["data"].as_array().unwrap().len(), 1);
            assert_eq!(
                value["stamp"]["views"][0]["key"],
                serde_json::to_value(&key).unwrap()
            );
            let data = &value["data"][0];
            if key != ViewKey::Members {
                assert!(data.get("members").is_none());
            }
            match key {
                ViewKey::Unread => {
                    assert_eq!(data["total"], 0);
                    assert_eq!(data["other"], true);
                    assert_eq!(data[field][0]["unread"], full["channels"][0]["unread"]);
                }
                ViewKey::Permissions => {
                    assert_eq!(data[field]["canManageRoles"], full["canManageRoles"]);
                }
                _ => assert_eq!(data[field], full[field]),
            }
        }
    }

    #[test]
    fn snapshots_preserve_usernames_and_fail_closed_without_channel_permissions() {
        let server = ServerId::new("localhost", 5781).unwrap();
        let storage = MemoryStorage::default();
        let own = Id::generate();
        let other = Id::generate();
        let role = Id::generate();
        let channel = Id::generate();
        let bytes = |id: Id| bytes::Bytes::copy_from_slice(&id.as_bytes());
        let user = |id: Id, username: &str| v1::User {
            id: bytes(id),
            username: username.into(),
            display_name: "Same nickname".into(),
            ..Default::default()
        };
        let mut state = State {
            own_user: Some(user(own, "moderator")),
            ..Default::default()
        };
        state.members.insert(
            own,
            v1::Member {
                user: Some(user(own, "moderator")),
                roles: vec![bytes(role)],
                ..Default::default()
            },
        );
        state.members.insert(
            other,
            v1::Member {
                user: Some(user(other, "real_account")),
                ..Default::default()
            },
        );
        state.roles.insert(
            role,
            v1::Role {
                id: bytes(role),
                name: "Moderators".into(),
                position: 10,
                permissions: (Permissions::MUTE_MEMBERS | Permissions::MOVE_MEMBERS).bits(),
                color: Some(0x12_34_56),
                ..Default::default()
            },
        );
        state.channels.insert(
            channel,
            v1::Channel {
                id: bytes(channel),
                name: "Voice".into(),
                kind: 3,
                ..Default::default()
            },
        );
        let view = snapshot(&state, &server, &storage, None, None).unwrap();
        assert!(!view.channels[0].can_join);
        assert!(!view.channels[0].can_speak);
        assert!(!view.more_direct_messages);
        let target = view
            .members
            .iter()
            .find(|m| m.id == other.to_string())
            .unwrap();
        assert_eq!(target.username, "real_account");
        assert_eq!(target.display_name, "Same nickname");
        assert!(target.can_mute && target.can_move);
        assert!(!target.can_kick && !target.can_ban);
        state
            .members
            .get_mut(&other)
            .unwrap()
            .roles
            .push(bytes(role));
        let view = snapshot(&state, &server, &storage, None, None).unwrap();
        let equal = view
            .members
            .iter()
            .find(|m| m.id == other.to_string())
            .unwrap();
        // An equal role can be moved (issue #113) but not server-muted.
        assert!(!equal.can_mute);
        assert!(equal.can_move);
        let own_view = view
            .members
            .iter()
            .find(|m| m.id == own.to_string())
            .unwrap();
        assert!(!own_view.can_move, "moving yourself is joining");
        state.direct_messages_next = Some(bytes::Bytes::from_static(b"cursor"));
        let view = snapshot(&state, &server, &storage, None, None).unwrap();
        assert!(view.more_direct_messages, "older DMs are offered");
    }
}
