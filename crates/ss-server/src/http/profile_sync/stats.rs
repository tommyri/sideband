//! Encrypted parts of a member's own stats, next to their profile copy. Each
//! part has a hashed name, so the server knows only how many there are, how
//! big they are and when they change.
use super::{Relay, authenticated, authorize, tag};
use crate::http::member::HttpError;
use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{delete, get, put},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::{Connection, SqliteConnection};
use ss_core::Id;

/// Members pad parts to steps of this size, so it also limits their number.
const MIN_PART: usize = 4096;
const MAX_PART: usize = 512 * 1024;
const MAX_TOTAL: usize = 8 * 1024 * 1024;

pub(super) fn router(relay: Relay) -> Router {
    Router::new()
        .route("/api/v1/profile-sync/stats", get(list))
        .route("/api/v1/profile-sync/stats/{part}", get(read))
        .route("/api/v1/profile-sync/stats/{part}", put(write))
        .route("/api/v1/profile-sync/stats/{part}", delete(delete_part))
        .layer(DefaultBodyLimit::max(MAX_PART))
        .with_state(relay)
}

#[derive(Serialize)]
struct Part {
    name: String,
    etag: String,
}

fn parse_name(name: &str) -> Result<[u8; 32], HttpError> {
    URL_SAFE_NO_PAD
        .decode(name)
        .ok()
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or(HttpError::BadRequest("not a part name"))
}

async fn digest(
    conn: &mut SqliteConnection,
    user: Id,
    name: &[u8; 32],
) -> Result<Option<Vec<u8>>, HttpError> {
    sqlx::query_scalar("SELECT digest FROM profile_stats_parts WHERE user_id = ? AND name = ?")
        .bind(user)
        .bind(name.as_slice())
        .fetch_optional(conn)
        .await
        .map_err(HttpError::internal)
}

async fn list(State(relay): State<Relay>, headers: HeaderMap) -> Result<Response, HttpError> {
    let member = authenticated(&relay, &headers).await?;
    let mut guard = relay.pool.read().await.map_err(HttpError::internal)?;
    let mut tx = guard.begin().await.map_err(HttpError::internal)?;
    authorize(&mut tx, &member).await?;
    let parts: Vec<(Vec<u8>, Vec<u8>)> = sqlx::query_as(
        "SELECT name, digest FROM profile_stats_parts WHERE user_id = ? ORDER BY name",
    )
    .bind(member.user)
    .fetch_all(&mut *tx)
    .await
    .map_err(HttpError::internal)?;
    let parts: Vec<_> = parts
        .into_iter()
        .map(|(name, digest)| Part {
            name: URL_SAFE_NO_PAD.encode(name),
            etag: tag(&digest),
        })
        .collect();
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(parts)).into_response())
}

async fn read(
    State(relay): State<Relay>,
    Path(name): Path<String>,
    headers: HeaderMap,
) -> Result<Response, HttpError> {
    let member = authenticated(&relay, &headers).await?;
    let name = parse_name(&name)?;
    let mut guard = relay.pool.read().await.map_err(HttpError::internal)?;
    let mut tx = guard.begin().await.map_err(HttpError::internal)?;
    authorize(&mut tx, &member).await?;
    let part: Option<(Vec<u8>, Vec<u8>)> = sqlx::query_as(
        "SELECT digest, ciphertext FROM profile_stats_parts WHERE user_id = ? AND name = ?",
    )
    .bind(member.user)
    .bind(name.as_slice())
    .fetch_optional(&mut *tx)
    .await
    .map_err(HttpError::internal)?;
    let Some((digest, ciphertext)) = part else {
        return Ok((
            StatusCode::NO_CONTENT,
            [(header::CACHE_CONTROL, "no-store")],
        )
            .into_response());
    };
    Ok((
        [
            (header::CACHE_CONTROL, "no-store"),
            (header::CONTENT_TYPE, "application/octet-stream"),
            (header::ETAG, tag(&digest).as_str()),
        ],
        ciphertext,
    )
        .into_response())
}

async fn write(
    State(relay): State<Relay>,
    Path(name): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<StatusCode, HttpError> {
    let member = authenticated(&relay, &headers).await?;
    let name = parse_name(&name)?;
    if body.len() < MIN_PART || body.first() != Some(&1) {
        return Err(HttpError::BadRequest("not an encrypted part"));
    }
    let next = Sha256::digest(&body);
    let mut guard = relay.pool.write().await;
    let mut tx = guard.begin().await.map_err(HttpError::internal)?;
    authorize(&mut tx, &member).await?;
    let current = digest(&mut tx, member.user, &name).await?;
    if current.as_deref() == Some(next.as_slice()) {
        return Ok(StatusCode::NO_CONTENT);
    }
    let matches = match &current {
        None => headers.get(header::IF_NONE_MATCH).is_some_and(|v| v == "*"),
        Some(digest) => headers
            .get(header::IF_MATCH)
            .is_some_and(|v| v == tag(digest).as_str()),
    };
    // Without a copy there is nothing for the part to belong to: the member
    // has stopped keeping their profile here.
    let copy: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM profile_sync_copies WHERE user_id = ?)")
            .bind(member.user)
            .fetch_one(&mut *tx)
            .await
            .map_err(HttpError::internal)?;
    if !matches || !copy {
        return Err(HttpError::PreconditionFailed);
    }
    let others: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(length(ciphertext)), 0) FROM profile_stats_parts
         WHERE user_id = ? AND name != ?",
    )
    .bind(member.user)
    .bind(name.as_slice())
    .fetch_one(&mut *tx)
    .await
    .map_err(HttpError::internal)?;
    if usize::try_from(others).unwrap_or(usize::MAX) > MAX_TOTAL - body.len() {
        return Err(HttpError::Payload("no room for more stats"));
    }
    sqlx::query(
        "INSERT INTO profile_stats_parts(user_id, name, digest, ciphertext) VALUES (?, ?, ?, ?)
         ON CONFLICT(user_id, name) DO UPDATE
         SET digest = excluded.digest, ciphertext = excluded.ciphertext",
    )
    .bind(member.user)
    .bind(name.as_slice())
    .bind(next.as_slice())
    .bind(body.as_ref())
    .execute(&mut *tx)
    .await
    .map_err(HttpError::internal)?;
    tx.commit().await.map_err(HttpError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Deletes only the version the computer has read.
async fn delete_part(
    State(relay): State<Relay>,
    Path(name): Path<String>,
    headers: HeaderMap,
) -> Result<StatusCode, HttpError> {
    let member = authenticated(&relay, &headers).await?;
    let name = parse_name(&name)?;
    let mut guard = relay.pool.write().await;
    let mut tx = guard.begin().await.map_err(HttpError::internal)?;
    authorize(&mut tx, &member).await?;
    let expected = headers
        .get(header::IF_MATCH)
        .ok_or(HttpError::PreconditionRequired)?;
    let Some(current) = digest(&mut tx, member.user, &name).await? else {
        return Ok(StatusCode::NO_CONTENT);
    };
    if expected != tag(&current).as_str() {
        return Err(HttpError::PreconditionFailed);
    }
    sqlx::query("DELETE FROM profile_stats_parts WHERE user_id = ? AND name = ?")
        .bind(member.user)
        .bind(name.as_slice())
        .execute(&mut *tx)
        .await
        .map_err(HttpError::internal)?;
    tx.commit().await.map_err(HttpError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}
