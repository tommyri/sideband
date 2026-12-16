//! Guild channel administration over the existing authorized control commands.
use crate::{
    commands::{api_error, parse_server_id},
    state::AppState,
    types::ApiError,
};
use serde::{Deserialize, Serialize};
use ss_client_core::{Client, ConnectionState, authority::Authority, v1};
use ss_core::{Id, VoiceProfile};
use tauri::State;
use ts_rs::TS;

#[derive(Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct AdminChannel {
    id: String,
    name: String,
    kind: i32,
    topic: String,
    parent_id: Option<String>,
    position: i32,
    profile: i32,
    bitrate: Option<u32>,
    user_limit: Option<u32>,
    slow_mode_seconds: u32,
}
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ChannelProfile {
    id: i32,
    name: String,
    min_bitrate: u32,
    max_bitrate: u32,
    default_bitrate: u32,
}
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ChannelAdminSnapshot {
    channels: Vec<AdminChannel>,
    profiles: Vec<ChannelProfile>,
}
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ChannelFields {
    name: String,
    topic: String,
    profile: i32,
    bitrate: Option<u32>,
    user_limit: Option<u32>,
}
#[derive(Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export, export_to = "../../src/lib/generated/")]
pub enum ChannelAdminAction {
    Create {
        channel_kind: i32,
        parent_id: Option<String>,
        fields: ChannelFields,
    },
    Edit {
        channel: String,
        #[ts(rename = "slowModeSeconds", optional)]
        slow_mode_seconds: Option<u32>,
        fields: ChannelFields,
    },
    Move {
        channel: String,
        parent_id: Option<String>,
        position: i32,
    },
    SetInvitation {
        channel: String,
        user: String,
        invited: bool,
    },
    SetAdmin {
        channel: String,
        user: String,
        appointed: bool,
    },
    Delete {
        channel: String,
    },
}
fn invalid(message: &str) -> ApiError {
    ApiError::new("invalid_channel", message)
}
fn parse(value: &str) -> Result<Id, ApiError> {
    value
        .parse()
        .map_err(|_| invalid("Invalid channel identifier"))
}
fn wire(value: &str) -> Result<bytes::Bytes, ApiError> {
    Ok(parse(value)?.as_bytes().to_vec().into())
}
fn display(raw: &[u8]) -> Result<String, ApiError> {
    Id::try_from(raw)
        .map(|id| id.to_string())
        .map_err(|_| invalid("Invalid channel identifier"))
}
fn project(channel: &v1::Channel) -> Result<AdminChannel, ApiError> {
    Ok(AdminChannel {
        id: display(&channel.id)?,
        name: channel.name.clone(),
        kind: channel.kind,
        topic: channel.topic.clone().unwrap_or_default(),
        parent_id: channel.parent_id.as_deref().map(display).transpose()?,
        position: channel.position,
        profile: channel.voice.as_ref().map_or(1, |v| v.profile),
        bitrate: channel.voice.as_ref().and_then(|v| v.bitrate),
        user_limit: channel.voice.as_ref().and_then(|v| v.user_limit),
        slow_mode_seconds: channel.slow_mode_seconds,
    })
}
fn profiles() -> Vec<ChannelProfile> {
    [
        (1, VoiceProfile::Voice, "Voice"),
        (2, VoiceProfile::Music, "Music"),
        (3, VoiceProfile::LowLatency, "Low latency"),
    ]
    .into_iter()
    .map(|(id, profile, name)| {
        let params = profile.encoder_params();
        ChannelProfile {
            id,
            name: name.into(),
            min_bitrate: params.min_bitrate_bps,
            max_bitrate: params.max_bitrate_bps,
            default_bitrate: params.default_bitrate_bps,
        }
    })
    .collect()
}
fn authorize(client: &Client) -> Result<(), ApiError> {
    let store = client.state();
    let snapshot = store.read();
    if snapshot.connection != ConnectionState::Connected {
        return Err(ApiError::new("disconnected", "Server is disconnected"));
    }
    let authority =
        Authority::own(&snapshot).ok_or_else(|| ApiError::new("disconnected", "Not logged in."))?;
    if !authority.can_manage_channels() {
        return Err(ApiError::new(
            "forbidden",
            "Manage channels permission is required",
        ));
    }
    Ok(())
}
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct RoomSettingsSnapshot {
    channel: AdminChannel,
    profiles: Vec<ChannelProfile>,
    // Editable role IDs and names, default role first.
    roles: Vec<(String, String)>,
}

#[tauri::command]
pub async fn room_settings_snapshot(
    state: State<'_, AppState>,
    server_id: String,
    channel: String,
) -> Result<RoomSettingsSnapshot, ApiError> {
    let client = state
        .client(&parse_server_id(&server_id)?)
        .ok_or_else(|| invalid("Server is disconnected"))?;
    let store = client.state();
    let snapshot = store.read();
    let room = snapshot
        .channels
        .get(&parse(&channel)?)
        .filter(|room| room.can_manage_room && snapshot.connection == ConnectionState::Connected)
        .ok_or_else(|| invalid("You no longer manage this room."))?;
    let authority = Authority::own(&snapshot).ok_or_else(|| invalid("Missing account"))?;
    let mut roles: Vec<_> = snapshot
        .roles
        .values()
        .filter(|role| {
            authority.can_edit_role(role) || (role.is_default && !authority.can_manage_channels())
        })
        .collect();
    roles.sort_by_key(|role| (!role.is_default, role.position));
    Ok(RoomSettingsSnapshot {
        channel: project(room)?,
        profiles: profiles(),
        roles: roles
            .into_iter()
            .map(|role| Ok((display(&role.id)?, role.name.clone())))
            .collect::<Result<_, ApiError>>()?,
    })
}

#[derive(Serialize, TS)]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct RoomAccess {
    invited: Vec<String>,
    administrators: Vec<String>,
}

#[tauri::command]
pub async fn room_access(
    state: State<'_, AppState>,
    server_id: String,
    channel: String,
) -> Result<RoomAccess, ApiError> {
    let client = state
        .client(&parse_server_id(&server_id)?)
        .ok_or_else(|| invalid("Server is disconnected"))?;
    let room = guild(&client, &channel)?;
    if !room.invite_only || !room.can_manage_room {
        return Err(invalid("You no longer manage this private room."));
    }
    let access = client
        .room_access(parse(&channel)?)
        .await
        .map_err(api_error)?;
    Ok(RoomAccess {
        invited: access.invited,
        administrators: access.administrators,
    })
}

#[tauri::command]
pub async fn room_admins(
    state: State<'_, AppState>,
    server_id: String,
    channel: String,
) -> Result<Vec<String>, ApiError> {
    let client = state
        .client(&parse_server_id(&server_id)?)
        .ok_or_else(|| invalid("Server is disconnected"))?;
    authorize(&client)?;
    client
        .room_admins(parse(&channel)?)
        .await
        .map_err(api_error)
}

#[tauri::command]
pub async fn channel_admin_snapshot(
    state: State<'_, AppState>,
    server_id: String,
) -> Result<ChannelAdminSnapshot, ApiError> {
    let server = parse_server_id(&server_id)?;
    let client = state
        .client(&server)
        .ok_or_else(|| invalid("Server is disconnected"))?;
    authorize(&client)?;
    let channels = client
        .state()
        .read()
        .channel_tree()
        .into_iter()
        .map(project)
        .collect::<Result<_, _>>()?;
    Ok(ChannelAdminSnapshot {
        channels,
        profiles: profiles(),
    })
}
fn guild(client: &Client, channel: &str) -> Result<v1::Channel, ApiError> {
    client
        .state()
        .read()
        .channels
        .get(&parse(channel)?)
        .filter(|c| matches!(c.kind, 1..=3))
        .cloned()
        .ok_or_else(|| invalid("Channel is unavailable. Refresh the list."))
}
fn fields(
    input: ChannelFields,
    kind: i32,
) -> Result<(String, String, Option<v1::VoiceSettings>), ApiError> {
    let name = input.name.trim().to_owned();
    if name.is_empty() || name.chars().count() > 64 {
        return Err(invalid("Name must be 1 to 64 characters"));
    }
    if input.topic.chars().count() > 1024 {
        return Err(invalid("Topic must be at most 1024 characters"));
    }
    let voice = if kind == 3 {
        let profile = profiles()
            .into_iter()
            .find(|p| p.id == input.profile)
            .ok_or_else(|| invalid("Unknown voice profile"))?;
        if input
            .bitrate
            .is_some_and(|rate| rate < profile.min_bitrate || rate > profile.max_bitrate)
        {
            return Err(invalid("Bitrate is outside the profile range"));
        }
        if input.user_limit.is_some_and(|limit| limit > 99) {
            return Err(invalid("User limit must be 0 to 99"));
        }
        Some(v1::VoiceSettings {
            profile: input.profile,
            bitrate: input.bitrate,
            user_limit: input.user_limit,
        })
    } else {
        None
    };
    Ok((name, input.topic, voice))
}
#[tauri::command]
pub async fn channel_admin_action(
    state: State<'_, AppState>,
    server_id: String,
    action: ChannelAdminAction,
) -> Result<(), ApiError> {
    perform(&state, &server_id, action).await
}
async fn perform(
    state: &AppState,
    server: &str,
    action: ChannelAdminAction,
) -> Result<(), ApiError> {
    let server = parse_server_id(server)?;
    let client = state
        .client(&server)
        .ok_or_else(|| invalid("Server is disconnected"))?;
    match &action {
        ChannelAdminAction::Edit { channel, .. }
        | ChannelAdminAction::SetInvitation { channel, .. }
        | ChannelAdminAction::Delete { channel }
            if guild(&client, channel)?.can_manage_room => {}
        _ => authorize(&client)?,
    }
    match action {
        ChannelAdminAction::Create {
            channel_kind,
            parent_id,
            fields: input,
        } => {
            create_guild_channel(&client, channel_kind, parent_id.as_deref(), input).await?;
        }
        ChannelAdminAction::Edit {
            channel,
            slow_mode_seconds,
            fields: input,
        } => {
            let current = guild(&client, &channel)?;
            let (name, topic, voice) = fields(input, current.kind)?;
            client
                .update_channel(v1::UpdateChannel {
                    channel_id: current.id,
                    name: Some(name),
                    slow_mode_seconds,
                    topic: Some(topic),
                    voice,
                    ..Default::default()
                })
                .await
                .map_err(api_error)?;
        }
        ChannelAdminAction::Move {
            channel,
            parent_id,
            position,
        } => {
            let current = guild(&client, &channel)?;
            if position < 0 {
                return Err(invalid("Position cannot be negative"));
            }
            client
                .move_channel(v1::MoveChannel {
                    channel_id: current.id,
                    parent_id: parent_id.as_deref().map(wire).transpose()?,
                    position,
                })
                .await
                .map_err(api_error)?;
        }
        ChannelAdminAction::SetInvitation {
            channel,
            user,
            invited,
        } => {
            client
                .set_room_invitation(v1::SetRoomInvitation {
                    channel_id: wire(&channel)?,
                    user_id: wire(&user)?,
                    invited,
                })
                .await
                .map_err(api_error)?;
        }
        ChannelAdminAction::SetAdmin {
            channel,
            user,
            appointed,
        } => {
            client
                .set_channel_admin(v1::SetChannelAdmin {
                    channel_id: wire(&channel)?,
                    user_id: wire(&user)?,
                    appointed,
                })
                .await
                .map_err(api_error)?;
        }
        ChannelAdminAction::Delete { channel } => {
            let current = guild(&client, &channel)?;
            client
                .delete_channel(v1::DeleteChannel {
                    channel_id: current.id,
                })
                .await
                .map_err(api_error)?;
        }
    }
    Ok(())
}

async fn create_guild_channel(
    client: &Client,
    channel_kind: i32,
    parent: Option<&str>,
    input: ChannelFields,
) -> Result<(), ApiError> {
    if !(1..=3).contains(&channel_kind) {
        return Err(invalid("Choose category, text or voice"));
    }
    if channel_kind == 1 && parent.is_some() {
        return Err(invalid("Categories cannot be nested"));
    }
    let (name, topic, voice) = fields(input, channel_kind)?;
    let _ = client
        .create_channel(v1::CreateChannel {
            kind: channel_kind,
            name,
            topic: Some(topic),
            voice,
            parent_id: parent.map(wire).transpose()?,
            position: i32::MAX,
        })
        .await
        .map_err(api_error)?;
    Ok(())
}

#[cfg(test)]
mod tests;
