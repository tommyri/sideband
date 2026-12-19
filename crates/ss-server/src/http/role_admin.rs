//! Authenticated, visible guild channel permission overrides.
use super::audit::{AuditState, HttpError, caller};
use crate::{auth::Auth, db, perms::PermissionService};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::HeaderMap,
    routing::{get, post},
};
use serde_json::{Value, json};
use ss_core::{ChannelKind, Id, Permissions};
use std::sync::Arc;
/// Read overrides without exposing hidden channels or direct conversations.
pub fn router(auth: Arc<Auth>, perms: Arc<PermissionService>) -> Router {
    Router::new()
        .route("/api/v1/members/{member_id}/role-access", post(preview))
        .route("/api/v1/channels/{channel_id}/overrides", get(read))
        .route("/api/v1/channels/{channel_id}/admins", get(admins))
        .route(
            "/api/v1/channels/{channel_id}/room-access",
            get(room_access),
        )
        .with_state(AuditState { auth, perms })
}
async fn read(
    State(state): State<AuditState>,
    Path(channel): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Vec<Value>>, HttpError> {
    let user = caller(&state, &headers).await?;
    let channel = channel
        .parse::<Id>()
        .map_err(|_| HttpError::BadRequest("invalid channel"))?;
    if !state.perms.holds(user, None, Permissions::MANAGE_CHANNELS)
        && !state.perms.can_manage_room(user, channel)
    {
        return Err(HttpError::Forbidden);
    }
    state
        .perms
        .check(user, Some(channel), Permissions::VIEW_CHANNEL)
        .map_err(|_| HttpError::Forbidden)?;
    let mut conn = state
        .perms
        .pool()
        .read()
        .await
        .map_err(|_| HttpError::Internal)?;
    let row = db::channels::get(&mut conn, channel)
        .await
        .map_err(|_| HttpError::Internal)?
        .ok_or(HttpError::Forbidden)?;
    if row.deleted_at.is_some()
        || !matches!(
            row.kind,
            ChannelKind::Category | ChannelKind::Text | ChannelKind::Voice
        )
    {
        return Err(HttpError::Forbidden);
    }
    let rows = db::channels::overrides(&mut conn, channel)
        .await
        .map_err(|_| HttpError::Internal)?;
    Ok(Json(rows.into_iter().map(|r| json!({"roleId":r.role_id.to_string(),"allow":r.allow.bits().to_string(),"deny":r.deny.bits().to_string()})).collect()))
}

async fn admins(
    State(state): State<AuditState>,
    Path(channel): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Vec<String>>, HttpError> {
    let user = caller(&state, &headers).await?;
    let channel: Id = channel
        .parse()
        .map_err(|_| HttpError::BadRequest("invalid channel"))?;
    state
        .perms
        .check(user, None, Permissions::MANAGE_CHANNELS)
        .map_err(|_| HttpError::Forbidden)?;
    if !state.perms.can_manage_room(user, channel) {
        return Err(HttpError::Forbidden);
    }
    Ok(Json(
        state
            .perms
            .room_admins(channel)
            .iter()
            .map(ToString::to_string)
            .collect(),
    ))
}

async fn room_access(
    State(state): State<AuditState>,
    Path(channel): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, HttpError> {
    let user = caller(&state, &headers).await?;
    let channel: Id = channel
        .parse()
        .map_err(|_| HttpError::BadRequest("invalid channel"))?;
    let mut conn = state
        .perms
        .pool()
        .read()
        .await
        .map_err(|_| HttpError::Internal)?;
    if !state.perms.can_manage_room(user, channel) || !state.perms.invite_only(channel) {
        return Err(HttpError::Forbidden);
    }
    let people = db::users::active_member_ids(&mut conn)
        .await
        .map_err(|_| HttpError::Internal)?;
    let (invited, administrators) = state
        .perms
        .room_access(user, channel, &people)
        .ok_or(HttpError::Forbidden)?;
    Ok(Json(
        json!({ "invited": invited.iter().map(ToString::to_string).collect::<Vec<_>>(), "administrators": administrators.iter().map(ToString::to_string).collect::<Vec<_>>() }),
    ))
}

/// Compute effective access without publishing the underlying overrides.
async fn preview(
    State(state): State<AuditState>,
    Path(member): Path<String>,
    headers: HeaderMap,
    Json(roles): Json<Vec<String>>,
) -> Result<Json<Value>, HttpError> {
    let actor = caller(&state, &headers).await?;
    if !state.perms.holds(actor, None, Permissions::MANAGE_ROLES) {
        return Err(HttpError::Forbidden);
    }
    if roles.len() > crate::limits::MAX_ROLES {
        return Err(HttpError::BadRequest("too many roles"));
    }
    let member = member
        .parse::<Id>()
        .map_err(|_| HttpError::BadRequest("invalid member"))?;
    let ids = roles
        .iter()
        .map(|role| {
            role.parse::<Id>()
                .map_err(|_| HttpError::BadRequest("invalid role"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut conn = state
        .perms
        .pool()
        .read()
        .await
        .map_err(|_| HttpError::Internal)?;
    if db::users::get(&mut conn, member)
        .await
        .map_err(|_| HttpError::Internal)?
        .is_none()
    {
        return Err(HttpError::Forbidden);
    }
    let (server, rooms) = state
        .perms
        .preview_roles(actor, member, ids)
        .map_err(|_| HttpError::Forbidden)?;
    let channels = rooms
        .into_iter()
        .map(|(id, mask)| (id.to_string(), json!(mask.bits().to_string())))
        .collect::<serde_json::Map<_, _>>();
    Ok(Json(
        json!({"server":server.bits().to_string(), "channels": channels}),
    ))
}
