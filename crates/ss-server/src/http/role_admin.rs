//! Authenticated, visible guild channel permission overrides.
use super::{
    audit::AuditState,
    member::{HttpError, caller},
};
use crate::{
    auth::Auth,
    db,
    perms::{DraftRule, PermissionService},
};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::HeaderMap,
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use ss_core::{ChannelKind, Id, PermissionOverride, Permissions};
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
    let user = caller(&state.auth, &headers).await?.user.id;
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
    let user = caller(&state.auth, &headers).await?.user.id;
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
    let user = caller(&state.auth, &headers).await?.user.id;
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

#[derive(Deserialize)]
struct AccessDraft {
    roles: Vec<String>,
    proposed: Option<ProposedOverride>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProposedOverride {
    channel: String,
    role_id: String,
    allow: String,
    deny: String,
}

impl ProposedOverride {
    fn parse(self) -> Result<DraftRule, HttpError> {
        let bits = |s: &str| {
            s.parse::<u64>()
                .ok()
                .and_then(Permissions::from_bits)
                .ok_or(HttpError::BadRequest("invalid permission mask"))
        };
        Ok(DraftRule {
            channel: self
                .channel
                .parse()
                .map_err(|_| HttpError::BadRequest("invalid channel"))?,
            role: self
                .role_id
                .parse()
                .map_err(|_| HttpError::BadRequest("invalid role"))?,
            rule: PermissionOverride::new(bits(&self.allow)?, bits(&self.deny)?),
        })
    }
}

/// Explain a proposed assignment or one room exception without saving it.
async fn preview(
    State(state): State<AuditState>,
    Path(member): Path<String>,
    headers: HeaderMap,
    Json(draft): Json<AccessDraft>,
) -> Result<Json<Value>, HttpError> {
    let actor = caller(&state.auth, &headers).await?.user.id;
    let AccessDraft { roles, proposed } = draft;
    let needed = if proposed.is_some() {
        Permissions::MANAGE_CHANNELS
    } else {
        Permissions::MANAGE_ROLES
    };
    if !state.perms.holds(actor, None, needed) {
        return Err(HttpError::Forbidden);
    }
    let proposed = proposed.map(ProposedOverride::parse).transpose()?;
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
        .is_none_or(|user| user.deleted_at.is_some())
    {
        return Err(HttpError::Forbidden);
    }
    let (server, rooms) = state
        .perms
        .preview_roles(actor, member, ids, proposed)
        .map_err(|_| HttpError::Forbidden)?;
    let mut channels = Map::new();
    let mut current = Map::new();
    let mut reasons = Map::new();
    for (id, room) in rooms {
        let rules = room
            .rules
            .into_iter()
            .map(|(role, rule)| {
                json!({
                    "roleId": role.to_string(),
                    "allow": rule.allow.bits().to_string(),
                    "deny": rule.deny.bits().to_string(),
                })
            })
            .collect::<Vec<_>>();
        channels.insert(
            id.to_string(),
            Value::String(room.proposed.bits().to_string()),
        );
        current.insert(
            id.to_string(),
            Value::String(room.current.bits().to_string()),
        );
        reasons.insert(
            id.to_string(),
            json!({
                "inviteRequired": room.invite_required,
                "administrator": server.contains(Permissions::ADMINISTRATOR),
                "rules": rules,
            }),
        );
    }
    Ok(Json(json!({
        "server": server.bits().to_string(),
        "channels": channels,
        "current": current,
        "reasons": reasons,
    })))
}
