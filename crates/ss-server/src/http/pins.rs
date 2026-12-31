//! `GET /api/v1/channels/{id}/pins`: the channel's pinned messages, the newest
//! pin first. A channel the caller cannot view is a 404, as is one that has no
//! pins of its own, such as a direct message.

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Path, State},
    http::HeaderMap,
    response::{IntoResponse, Response},
    routing::get,
};
use serde_json::{Value, json};
use sqlx::Connection;
use ss_core::{ChannelKind, Id, Permissions};

use super::{
    audit::AuditState,
    member::{HttpError, caller},
    messages::message_json,
};
use crate::{
    auth::Auth,
    db::{self, channels, messages, pins, users},
    perms::PermissionService,
};

/// The pin list route.
pub fn router(auth: Arc<Auth>, perms: Arc<PermissionService>) -> Router {
    Router::new()
        .route("/api/v1/channels/{channel_id}/pins", get(list))
        .with_state(AuditState { auth, perms })
}

async fn list(
    State(state): State<AuditState>,
    Path(channel): Path<String>,
    headers: HeaderMap,
) -> Result<Response, HttpError> {
    let user = caller(&state.auth, &headers).await?.user.id;
    let channel = channel
        .parse::<Id>()
        .map_err(|_| HttpError::BadRequest("id must be a ULID"))?;
    let visible = || {
        state
            .perms
            .check(user, Some(channel), Permissions::VIEW_CHANNEL)
            .map_err(|_| HttpError::NotFound)
    };
    visible()?;
    let mut conn = state
        .perms
        .pool()
        .read()
        .await
        .map_err(|_| HttpError::Internal)?;
    let mut conn = conn.begin().await.map_err(|_| HttpError::Internal)?;
    let kind = channels::get(&mut conn, channel)
        .await
        .map_err(|_| HttpError::Internal)?
        .map(|row| row.kind);
    if !matches!(kind, Some(ChannelKind::Text | ChannelKind::Voice)) {
        return Err(HttpError::NotFound);
    }
    let rows = rows(&mut conn, channel)
        .await
        .map_err(|_| HttpError::Internal)?;
    // Access can end while the list is read.
    visible()?;
    Ok(Json(rows).into_response())
}

/// Each message as in a history page, without its reactions, and its pin.
async fn rows(
    conn: &mut sqlx::SqliteConnection,
    channel: Id,
) -> Result<Vec<Value>, crate::handlers::Error> {
    let pins = pins::list(conn, channel).await?;
    let ids: Vec<Id> = pins.iter().map(|pin| pin.message_id).collect();
    let mut refs = db::emoji_refs::load(conn, &ids).await?;
    let mut rows = Vec::with_capacity(pins.len());
    for pin in pins {
        let Some(message) = messages::get(conn, pin.message_id).await? else {
            continue;
        };
        let mut wire = crate::handlers::messages::to_proto_with_refs(
            conn,
            &message,
            refs.remove(&message.id).unwrap_or_default(),
        )
        .await?;
        wire.pinned = true;
        let by = users::get(conn, pin.pinned_by).await?;
        rows.push(json!({
            "message": message_json(&wire),
            "pinnedBy": by.map(|user| user.display_name),
            "pinnedAt": pin.pinned_at.to_string(),
        }));
    }
    Ok(rows)
}
