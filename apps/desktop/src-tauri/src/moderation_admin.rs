//! Member moderation bridge. Every mutation is authorized and audited by the server.
use crate::{
    commands::{api_error, parse_server_id},
    state::AppState,
    types::ApiError,
};
use serde::{Deserialize, Serialize};
use ss_client_core::v1;
use ss_core::{Id, Timestamp};
use tauri::State;
use ts_rs::TS;
/// A member's public administrative metadata, excluding session credentials.
#[derive(Deserialize, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/generated/")]
#[serde(rename_all = "camelCase")]
#[allow(clippy::struct_excessive_bools)] // Independent account state and action capabilities in the wire projection.
pub struct ModerationMember {
    /// User ULID.
    pub id: String,
    /// Login name.
    pub username: String,
    /// Display name.
    pub name: String,
    /// Roles, highest first, including everyone.
    pub roles: Vec<String>,
    /// Account creation timestamp, decimal Unix milliseconds.
    pub joined_at: String,
    /// Most recent session activity, not an exact offline timestamp.
    pub last_session_at: Option<String>,
    /// Disabled account.
    pub disabled: bool,
    /// An active ban exists.
    pub banned: bool,
    /// Permission and hierarchy allow kicking.
    pub can_kick: bool,
    /// Permission and hierarchy allow banning.
    pub can_ban: bool,
    /// The caller may remove this member's devices and delete the account.
    pub can_manage_account: bool,
    /// Holds the administrator permission, which protects the account from deletion.
    pub administrator: bool,
}
/// An active ban; expired and lifted entries are omitted.
#[derive(Deserialize, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/generated/")]
#[serde(rename_all = "camelCase")]
pub struct ModerationBan {
    /// Ban ULID and cursor.
    pub id: String,
    /// Target user ULID.
    pub user_id: String,
    /// Target login name.
    pub username: String,
    /// Target display name.
    pub name: String,
    /// Target roles, highest first.
    pub roles: Vec<String>,
    /// Moderator-provided reason.
    pub reason: String,
    /// Decimal Unix milliseconds.
    pub created_at: String,
    /// Expiration; none is permanent.
    pub expires_at: Option<String>,
    /// Moderator login name.
    pub banned_by: String,
    /// Permission and hierarchy allow lifting the ban.
    pub can_unban: bool,
}
/// A bounded page; exactly one collection is populated.
#[derive(Deserialize, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/generated/")]
#[serde(rename_all = "camelCase")]
pub struct ModerationPage {
    /// Member results.
    pub members: Vec<ModerationMember>,
    /// Ban results.
    pub bans: Vec<ModerationBan>,
    /// Pass as `before` for the next page.
    pub next_cursor: Option<String>,
    /// Whether the caller may inspect bans.
    pub can_ban: bool,
}

#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ModerationAction {
    kind: String,
    user_id: String,
    reason: String,
    duration_seconds: Option<u32>,
}
fn invalid(message: &str) -> ApiError {
    ApiError::new("invalid_moderation", message)
}
fn expiry(seconds: Option<u32>, now: i64) -> Result<Option<i64>, ApiError> {
    seconds
        .map(|value| {
            if !matches!(value, 3600 | 86_400 | 604_800 | 2_592_000) {
                return Err(invalid("Choose a supported ban duration"));
            }
            now.checked_add(i64::from(value) * 1000)
                .ok_or_else(|| invalid("Invalid expiration"))
        })
        .transpose()
}
#[tauri::command]
pub async fn get_moderation_page(
    state: State<'_, AppState>,
    server_id: String,
    bans: bool,
    before: Option<String>,
    query: String,
) -> Result<ModerationPage, ApiError> {
    let server = parse_server_id(&server_id)?;
    let before = before
        .map(|value| value.parse::<Id>().map_err(|_| invalid("Invalid cursor")))
        .transpose()?;
    let session = {
        let client = state
            .client(&server)
            .ok_or_else(|| invalid("Server is disconnected"))?;
        client.attachment_session().await.map_err(api_error)?
    };
    let page = session
        .moderation_page(bans, before, &query)
        .await
        .map_err(api_error)?;
    // Both DTOs deliberately share the same bounded public wire representation.
    serde_json::from_value(serde_json::to_value(page).map_err(|_| invalid("Invalid page"))?)
        .map_err(|_| invalid("Invalid page"))
}
/// One device that can sign in to a member's account. The server knows no name.
#[derive(Serialize, TS)]
#[ts(export, export_to = "../../src/lib/generated/")]
#[serde(rename_all = "camelCase")]
pub struct ModerationDevice {
    /// Device ULID.
    pub id: String,
    /// Decimal Unix milliseconds.
    pub added_at: String,
    /// Decimal Unix milliseconds; none when it is signed out.
    pub last_used_at: Option<String>,
    /// It is connected now.
    pub connected: bool,
}
fn member_id(value: &str) -> Result<Id, ApiError> {
    value.parse().map_err(|_| invalid("Invalid member"))
}
/// Lists the devices of another member, for an administrator.
#[tauri::command]
pub async fn get_member_devices(
    state: State<'_, AppState>,
    server_id: String,
    user_id: String,
) -> Result<Vec<ModerationDevice>, ApiError> {
    let server = parse_server_id(&server_id)?;
    let user = member_id(&user_id)?;
    let devices = state
        .client(&server)
        .ok_or_else(|| invalid("Server is disconnected"))?
        .member_devices(user)
        .await
        .map_err(api_error)?;
    Ok(devices
        .into_iter()
        .map(|device| ModerationDevice {
            id: device.id,
            added_at: device.added_at,
            last_used_at: device.last_used_at,
            connected: device.connected,
        })
        .collect())
}
/// Removes a lost device from another member's account.
#[tauri::command]
pub async fn remove_member_device(
    state: State<'_, AppState>,
    server_id: String,
    user_id: String,
    device_id: String,
) -> Result<(), ApiError> {
    let server = parse_server_id(&server_id)?;
    let user = member_id(&user_id)?;
    let device: Id = device_id.parse().map_err(|_| invalid("Invalid device"))?;
    state
        .client(&server)
        .ok_or_else(|| invalid("Server is disconnected"))?
        .remove_member_device(v1::RemoveMemberDevice {
            user_id: user.as_bytes().to_vec().into(),
            device_id: device.as_bytes().to_vec().into(),
        })
        .await
        .map_err(api_error)
}
/// Deletes another member's account for good.
#[tauri::command]
pub async fn delete_member(
    state: State<'_, AppState>,
    server_id: String,
    user_id: String,
) -> Result<(), ApiError> {
    let server = parse_server_id(&server_id)?;
    let user = member_id(&user_id)?;
    state
        .client(&server)
        .ok_or_else(|| invalid("Server is disconnected"))?
        .delete_member(v1::DeleteMember {
            user_id: user.as_bytes().to_vec().into(),
        })
        .await
        .map_err(api_error)
}
#[tauri::command]
pub async fn moderate_member(
    state: State<'_, AppState>,
    server_id: String,
    action: ModerationAction,
) -> Result<(), ApiError> {
    let server = parse_server_id(&server_id)?;
    let user = action
        .user_id
        .parse::<Id>()
        .map_err(|_| invalid("Invalid member"))?;
    if action.reason.chars().count() > 500 {
        return Err(invalid("Reason must be at most 500 characters"));
    }
    let user_id = user.as_bytes().to_vec().into();
    let client = state
        .client(&server)
        .ok_or_else(|| invalid("Server is disconnected"))?;
    match action.kind.as_str() {
        "kick" => {
            client
                .kick_user(v1::KickUser {
                    user_id,
                    reason: action.reason,
                })
                .await
        }
        "ban" => {
            client
                .ban_user(v1::BanUser {
                    user_id,
                    reason: action.reason,
                    expires_at: expiry(action.duration_seconds, Timestamp::now().as_millis())?,
                })
                .await
        }
        "timeout" => {
            client
                .set_member_timeout(v1::SetMemberTimeout {
                    user_id,
                    duration_seconds: action
                        .duration_seconds
                        .ok_or_else(|| invalid("Missing timeout duration"))?,
                    reason: action.reason,
                })
                .await
        }
        "unban" => client.unban_user(v1::UnbanUser { user_id }).await,
        _ => return Err(invalid("Unknown moderation action")),
    }
    .map_err(api_error)
}

/// The target and authorized moderators fetch this directly. Never put a
/// private reason into the app-wide event history.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct PostingStatus {
    #[ts(type = "number | null")]
    timeout_until: Option<i64>,
    reason: String,
    #[ts(type = "number | null")]
    slow_mode_until: Option<i64>,
    #[ts(type = "number")]
    server_time: i64,
}

#[tauri::command]
pub async fn get_posting_status(
    state: State<'_, AppState>,
    server_id: String,
    user_id: Option<String>,
    channel_id: Option<String>,
) -> Result<PostingStatus, ApiError> {
    let server = parse_server_id(&server_id)?;
    let parse = |value: String| {
        value
            .parse::<Id>()
            .map(|id| bytes::Bytes::copy_from_slice(&id.as_bytes()))
            .map_err(|_| invalid("Invalid member or room"))
    };
    let status = state
        .client(&server)
        .ok_or_else(|| invalid("Server is disconnected"))?
        .get_posting_status(v1::GetPostingStatus {
            user_id: user_id.map(parse).transpose()?,
            channel_id: channel_id.map(parse).transpose()?,
        })
        .await
        .map_err(api_error)?;
    Ok(PostingStatus {
        timeout_until: status.timeout_until,
        reason: status.reason,
        slow_mode_until: status.slow_mode_until,
        server_time: status.server_time,
    })
}

#[cfg(test)]
mod tests {
    use super::expiry;
    #[test]
    fn ban_presets_are_bounded_and_computed_at_submission() {
        assert_eq!(expiry(None, 1000).unwrap(), None);
        for seconds in [3600, 86_400, 604_800, 2_592_000] {
            assert_eq!(
                expiry(Some(seconds), 1000).unwrap(),
                Some(1000 + i64::from(seconds) * 1000)
            );
        }
        assert!(expiry(Some(0), 1000).is_err());
        assert!(expiry(Some(60), 1000).is_err());
        assert!(expiry(Some(3600), i64::MAX).is_err());
    }
}
