//! Role administration bridge; the server remains authoritative for every mutation.
use crate::{
    commands::{api_error, parse_server_id},
    state::AppState,
    types::ApiError,
};
use serde::{Deserialize, Serialize};
use ss_client_core::{ConnectionState, authority::Authority, v1};
use ss_core::{Id, Permissions};
use tauri::State;
use ts_rs::TS;
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct AdminRole {
    id: String,
    name: String,
    color: Option<u32>,
    permissions: String,
    position: i32,
    is_default: bool,
    editable: bool,
}
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct RoleMember {
    id: String,
    name: String,
    role_ids: Vec<String>,
    editable: bool,
}
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent flags serialized for the webview"
)]
pub struct RoleSnapshot {
    roles: Vec<AdminRole>,
    members: Vec<RoleMember>,
    administrator: bool,
    manage_roles: bool,
    manage_channels: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    supports_room_admin: Option<bool>,
    /// The server has custom emoji: Create emoji and Manage emoji apply.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    supports_custom_emoji: Option<bool>,
    /// The server has reactions: Add reactions applies.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    supports_reactions: Option<bool>,
    /// The server can have apps: Manage apps applies.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    supports_apps: Option<bool>,
    supports_v2: bool,
    create_position: Option<i32>,
}
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct RoleFields {
    name: String,
    color: Option<u32>,
    permissions: String,
}
#[derive(Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ExpectedOverride {
    allow: String,
    deny: String,
}
#[derive(Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export, export_to = "../../src/lib/generated/")]
pub enum RoleAction {
    Create {
        fields: RoleFields,
    },
    Edit {
        expected: RoleFields,
        role: String,
        fields: RoleFields,
    },
    Delete {
        role: String,
    },
    Move {
        role: String,
        before: Option<String>,
    },
    Assign {
        expected: Vec<String>,
        member: String,
        roles: Vec<String>,
    },
    Override {
        expected: ExpectedOverride,
        channel: String,
        role: String,
        allow: String,
        deny: String,
    },
}
fn guarded_error(error: ss_client_core::Error) -> ApiError {
    match error {
        ss_client_core::Error::Server { code, message, .. }
            if code == v1::ErrorCode::Conflict as i32 =>
        {
            ApiError::new("stale_role", message)
        }
        other => api_error(other),
    }
}

fn invalid(message: &str) -> ApiError {
    ApiError::new("invalid_role", message)
}
fn parse(value: &str) -> Result<Id, ApiError> {
    value.parse().map_err(|_| invalid("Invalid identifier"))
}
fn wire(value: &str) -> Result<bytes::Bytes, ApiError> {
    Ok(parse(value)?.as_bytes().to_vec().into())
}
fn display(value: &[u8]) -> Result<String, ApiError> {
    Id::try_from(value)
        .map(|v| v.to_string())
        .map_err(|_| invalid("Invalid identifier"))
}
/// A permission mask as the webview sends it, a decimal `u64`. Bits this
/// build has no name for are kept (`02-protocol.md` §7): a role from a newer
/// server keeps its grants through an edit, and the server, which rejects
/// bits it does not know with `INVALID`, validates them.
fn mask(value: &str) -> Result<u64, ApiError> {
    value
        .parse::<u64>()
        .map_err(|_| invalid("Invalid permissions"))
}
fn fields(value: &RoleFields) -> Result<(String, Option<u32>, u64), ApiError> {
    let name = value.name.trim().to_owned();
    if name.is_empty() || name.chars().count() > 100 {
        return Err(invalid("Name must be 1 to 100 characters"));
    }
    if value.color.is_some_and(|v| v > 0xFF_FF_FF) {
        return Err(invalid("Invalid color"));
    }
    Ok((name, value.color, mask(&value.permissions)?))
}
fn creation_rank(policy: &RoleSnapshot, permissions: Permissions) -> Result<i32, ApiError> {
    let position = policy
        .create_position
        .ok_or_else(|| invalid("No editable position"))?;
    let ranked = Permissions::KICK_MEMBERS
        | Permissions::BAN_MEMBERS
        | Permissions::MUTE_MEMBERS
        | Permissions::MOVE_MEMBERS;
    // A role tied with @everyone cannot moderate an ordinary member.
    if policy.administrator
        && permissions.intersects(ranked)
        && let Some(default) = policy.roles.iter().find(|r| r.is_default)
    {
        return default.position.checked_add(1).ok_or_else(|| {
            invalid("Move the default role lower before creating a moderation role")
        });
    }
    Ok(position)
}

fn snapshot(state: &ss_client_core::State, room: Option<Id>) -> Result<RoleSnapshot, ApiError> {
    if state.connection != ConnectionState::Connected {
        return Err(invalid("Server is disconnected"));
    }
    if state.own_user.is_none() {
        return Err(invalid("Missing account"));
    }
    let authority = Authority::own(state).ok_or_else(|| invalid("Invalid account"))?;
    let administrator = authority.is_administrator();
    let manage_roles = authority.allows(Permissions::MANAGE_ROLES);
    let manage_channels = authority.can_manage_channels();
    let delegated = room
        .and_then(|id| state.channels.get(&id))
        .is_some_and(|channel| channel.can_manage_room);
    if !manage_roles && !manage_channels && !delegated {
        return Err(invalid(
            "Manage roles or manage channels permission is required",
        ));
    }
    let mut roles = state
        .roles
        .values()
        .map(|r| {
            Ok(AdminRole {
                id: display(&r.id)?,
                name: r.name.clone(),
                color: r.color,
                permissions: r.permissions.to_string(),
                position: r.position,
                is_default: r.is_default,
                editable: authority.can_edit_role(r),
            })
        })
        .collect::<Result<Vec<_>, ApiError>>()?;
    // An opt-in Mod on an older server may share position 1 with Admin.
    roles.sort_by_cached_key(|role| {
        std::cmp::Reverse((
            role.position,
            mask(&role.permissions).is_ok_and(|bits| bits & Permissions::ADMINISTRATOR.bits() != 0),
            role.id.clone(),
        ))
    });
    let mut members = state
        .members
        .iter()
        .filter_map(|(id, m)| m.user.as_ref().map(|u| (id, m, u)))
        // A deleted account holds no roles and cannot be given any.
        .filter(|(_, _, u)| !u.deleted)
        .map(|(id, m, u)| {
            Ok(RoleMember {
                id: id.to_string(),
                name: if u.display_name.is_empty() {
                    u.username.clone()
                } else {
                    format!("{} (@{})", u.display_name, u.username)
                },
                role_ids: m
                    .roles
                    .iter()
                    .map(|r| display(r))
                    .collect::<Result<_, _>>()?,
                editable: authority.can_set_roles_of(state, *id),
            })
        })
        .collect::<Result<Vec<_>, ApiError>>()?;
    members.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
    Ok(RoleSnapshot {
        roles,
        members,
        administrator,
        manage_roles,
        manage_channels,
        supports_room_admin: crate::voice_view::supports_room_admin(state).then_some(true),
        supports_custom_emoji: crate::voice_view::has_feature(
            state,
            ss_client_core::emoji::FEATURE,
        )
        .then_some(true),
        supports_reactions: crate::voice_view::has_feature(state, "reactions").then_some(true),
        supports_apps: crate::voice_view::has_feature(state, crate::server_apps::FEATURE)
            .then_some(true),
        supports_v2: state
            .server
            .as_ref()
            .is_some_and(|s| s.features.iter().any(|f| f == "role-management-v2")),
        create_position: authority.new_role_position(),
    })
}
#[tauri::command]
pub async fn role_admin_snapshot(
    state: State<'_, AppState>,
    server_id: String,
) -> Result<RoleSnapshot, ApiError> {
    let server = parse_server_id(&server_id)?;
    let client = state
        .client(&server)
        .ok_or_else(|| invalid("Server is disconnected"))?;
    snapshot(&client.state().read(), None)
}
#[tauri::command]
pub async fn role_access(
    state: State<'_, AppState>,
    server_id: String,
    member: String,
    roles: Vec<String>,
    proposed: Option<ss_client_core::role_admin::ProposedOverride>,
) -> Result<ss_client_core::role_admin::RoleAccess, ApiError> {
    let server = parse_server_id(&server_id)?;
    let client = state
        .client(&server)
        .ok_or_else(|| invalid("Server is disconnected"))?;
    client
        .role_access(parse(&member)?, &roles, proposed)
        .await
        .map_err(api_error)
}

#[tauri::command]
pub async fn role_overrides(
    state: State<'_, AppState>,
    server_id: String,
    channel: String,
) -> Result<Vec<ss_client_core::role_admin::ChannelOverride>, ApiError> {
    let server = parse_server_id(&server_id)?;
    let client = state
        .client(&server)
        .ok_or_else(|| invalid("Server is disconnected"))?;
    client
        .channel_overrides(parse(&channel)?)
        .await
        .map_err(api_error)
}
#[tauri::command]
pub async fn role_admin_action(
    state: State<'_, AppState>,
    server_id: String,
    action: RoleAction,
) -> Result<(), ApiError> {
    perform(&state, &server_id, action).await
}

fn role_update(
    policy: &RoleSnapshot,
    role: &str,
    input: &RoleFields,
    expected: RoleFields,
) -> Result<v1::UpdateRole, ApiError> {
    let (name, color, permissions) = fields(input)?;
    if color.is_none()
        && !policy.supports_v2
        && policy
            .roles
            .iter()
            .any(|r| r.id == role && r.color.is_some())
    {
        return Err(invalid("Update the server to clear role colors"));
    }
    Ok(v1::UpdateRole {
        expected: Some(v1::ExpectedRoleFields {
            name: expected.name,
            color: expected.color,
            permissions: mask(&expected.permissions)?,
        }),
        role_id: wire(role)?,
        name: Some(name),
        color,
        permissions: Some(permissions),
        clear_color: color.is_none(),
        position: None,
    })
}

async fn perform(state: &AppState, server: &str, action: RoleAction) -> Result<(), ApiError> {
    let server = parse_server_id(server)?;
    let client = state
        .client(&server)
        .ok_or_else(|| invalid("Server is disconnected"))?;
    // Room delegates may write access rules without opening server role administration.
    let room = match &action {
        RoleAction::Override { channel, .. } => Some(parse(channel)?),
        _ => None,
    };
    let policy = snapshot(&client.state().read(), room)?;
    match action {
        RoleAction::Create { fields: input } => {
            let (name, color, permissions) = fields(&input)?;
            let position = creation_rank(&policy, Permissions::from_bits_truncate(permissions))?;
            client
                .create_role(v1::CreateRole {
                    name,
                    color,
                    permissions,
                    position,
                })
                .await
                .map_err(api_error)?;
        }
        RoleAction::Edit {
            expected,
            role,
            fields: input,
        } => {
            client
                .update_role(role_update(&policy, &role, &input, expected)?)
                .await
                .map_err(guarded_error)?;
        }
        RoleAction::Delete { role } => client
            .delete_role(v1::DeleteRole {
                role_id: wire(&role)?,
            })
            .await
            .map_err(api_error)?,
        RoleAction::Move { role, before } => {
            if !policy.supports_v2 {
                return Err(invalid("Update the server to reorder roles"));
            }
            client
                .move_role(v1::MoveRole {
                    role_id: wire(&role)?,
                    before_role_id: before.as_deref().map(wire).transpose()?,
                })
                .await
                .map_err(api_error)?;
        }
        RoleAction::Assign {
            member,
            roles,
            expected,
        } => client
            .set_user_roles(v1::SetUserRoles {
                expected: Some(v1::ExpectedAssignments {
                    role_ids: expected
                        .iter()
                        .map(|id| wire(id))
                        .collect::<Result<_, _>>()?,
                }),
                user_id: wire(&member)?,
                role_ids: roles.iter().map(|id| wire(id)).collect::<Result<_, _>>()?,
            })
            .await
            .map_err(guarded_error)?,
        RoleAction::Override {
            expected,
            channel,
            role,
            allow,
            deny,
        } => client
            .set_channel_override(v1::SetChannelOverride {
                expected: Some(v1::ExpectedOverride {
                    allow: mask(&expected.allow)?,
                    deny: mask(&expected.deny)?,
                }),
                channel_id: wire(&channel)?,
                role_id: wire(&role)?,
                allow: mask(&allow)?,
                deny: mask(&deny)?,
            })
            .await
            .map_err(guarded_error)?,
    }
    Ok(())
}

#[cfg(test)]
mod tests;
