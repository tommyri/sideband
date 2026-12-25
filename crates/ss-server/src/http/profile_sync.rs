//! Member-only encrypted profile storage. The authenticated device selects the row.
use super::member::{HttpError, caller};
use crate::{
    auth::{Auth, Error},
    db::{Pool, settings},
};
use axum::{
    Router,
    body::Bytes,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{delete, get, put},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};
use sqlx::{Connection, SqliteConnection};
use ss_core::Id;
use std::sync::Arc;

mod stats;

const MAX_COPY: usize = 512 * 1024;

#[derive(Clone)]
pub(super) struct Relay {
    auth: Arc<Auth>,
    pub(super) pool: Arc<Pool>,
}

/// Authenticated public-listener routes, enabled by the server manager at runtime.
pub fn router(auth: Arc<Auth>, pool: Arc<Pool>) -> Router {
    let relay = Relay { auth, pool };
    Router::new()
        .route("/api/v1/profile-sync/status", get(status))
        .route("/api/v1/profile-sync/copy", get(read))
        .route("/api/v1/profile-sync/copy", put(write))
        .route("/api/v1/profile-sync/copy", delete(delete_copy))
        .layer(DefaultBodyLimit::max(MAX_COPY))
        .with_state(relay.clone())
        .merge(stats::router(relay.clone()))
        .merge(super::pairing::router(relay))
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Member {
    pub(super) user: Id,
    pub(super) session: Id,
    pub(super) membership_key: [u8; 32],
}

pub(super) async fn authenticated(relay: &Relay, headers: &HeaderMap) -> Result<Member, HttpError> {
    let auth = caller(&relay.auth, headers).await?;
    let encoded = headers
        .get("x-sideband-membership")
        .and_then(|v| v.to_str().ok())
        .filter(|v| v.len() == 43)
        .ok_or(HttpError::Forbidden)?;
    let membership_key = URL_SAFE_NO_PAD
        .decode(encoded)
        .ok()
        .and_then(|v| v.try_into().ok())
        .ok_or(HttpError::Forbidden)?;
    Ok(Member {
        user: auth.user.id,
        session: auth.session_id,
        membership_key,
    })
}

// Check again inside the transaction that reads/writes the copy. A disabled relay,
// expired session or revoked device must not finish a transfer authorized earlier.
pub(super) async fn authorize(
    conn: &mut SqliteConnection,
    member: &Member,
) -> Result<(), HttpError> {
    if !settings::offers_profile_sync(conn)
        .await
        .map_err(HttpError::internal)?
    {
        return Err(HttpError::NotFound);
    }
    crate::auth::load_person(conn, member.user)
        .await
        .map_err(|error| match error {
            Error::Unauthenticated | Error::Disabled | Error::Banned { .. } => HttpError::Forbidden,
            error => HttpError::internal(error),
        })?;
    let active: bool = sqlx::query_scalar(
        "SELECT EXISTS(
        SELECT 1 FROM sessions s JOIN profile_devices d ON s.profile_device_id = d.id
        JOIN profile_memberships m ON d.membership_key = m.membership_key
        WHERE s.id = ? AND s.user_id = ? AND m.user_id = s.user_id AND m.membership_key = ?
        AND s.expires_at > ? AND d.revoked_at IS NULL)",
    )
    .bind(member.session)
    .bind(member.user)
    .bind(member.membership_key.as_slice())
    .bind(ss_core::Timestamp::now().as_millis())
    .fetch_one(conn)
    .await
    .map_err(HttpError::internal)?;
    if active {
        Ok(())
    } else {
        Err(HttpError::Forbidden)
    }
}

async fn status(State(relay): State<Relay>, headers: HeaderMap) -> Result<Response, HttpError> {
    let member = authenticated(&relay, &headers).await?;
    let mut guard = relay.pool.read().await.map_err(HttpError::internal)?;
    let mut tx = guard.begin().await.map_err(HttpError::internal)?;
    authorize(&mut tx, &member).await?;
    Ok((
        StatusCode::NO_CONTENT,
        [(header::CACHE_CONTROL, "no-store")],
    )
        .into_response())
}

fn tag(digest: &[u8]) -> String {
    format!("\"{}\"", URL_SAFE_NO_PAD.encode(digest))
}

fn etag(bytes: &[u8]) -> String {
    tag(&Sha256::digest(bytes))
}

async fn stored(conn: &mut SqliteConnection, user: Id) -> Result<Option<Vec<u8>>, HttpError> {
    sqlx::query_scalar("SELECT ciphertext FROM profile_sync_copies WHERE user_id = ?")
        .bind(user)
        .fetch_optional(conn)
        .await
        .map_err(HttpError::internal)
}

async fn read(State(relay): State<Relay>, headers: HeaderMap) -> Result<Response, HttpError> {
    let member = authenticated(&relay, &headers).await?;
    let mut guard = relay.pool.read().await.map_err(HttpError::internal)?;
    let mut tx = guard.begin().await.map_err(HttpError::internal)?;
    authorize(&mut tx, &member).await?;
    let Some(copy) = stored(&mut tx, member.user).await? else {
        return Ok((
            StatusCode::NO_CONTENT,
            [(header::CACHE_CONTROL, "no-store")],
        )
            .into_response());
    };
    let tag = etag(&copy);
    Ok((
        [
            (header::CACHE_CONTROL, "no-store"),
            (header::CONTENT_TYPE, "application/octet-stream"),
            (header::ETAG, tag.as_str()),
        ],
        copy,
    )
        .into_response())
}

// Never accept a user id or wildcard. The authenticated account owns the
// row and If-Match must still identify the copy reviewed on this device.
// The stats kept next to the copy go with it.
async fn delete_copy(
    State(relay): State<Relay>,
    headers: HeaderMap,
) -> Result<StatusCode, HttpError> {
    let member = authenticated(&relay, &headers).await?;
    let mut guard = relay.pool.write().await;
    let mut tx = guard.begin().await.map_err(HttpError::internal)?;
    authorize(&mut tx, &member).await?;
    let expected = headers
        .get(header::IF_MATCH)
        .ok_or(HttpError::PreconditionRequired)?;
    let copy = stored(&mut tx, member.user)
        .await?
        .ok_or(HttpError::PreconditionFailed)?;
    if expected != etag(&copy).as_str() {
        return Err(HttpError::PreconditionFailed);
    }
    sqlx::query("DELETE FROM profile_sync_copies WHERE user_id = ?")
        .bind(member.user)
        .execute(&mut *tx)
        .await
        .map_err(HttpError::internal)?;
    tx.commit().await.map_err(HttpError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn write(
    State(relay): State<Relay>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<StatusCode, HttpError> {
    let member = authenticated(&relay, &headers).await?;
    if body.len() < 29 || body.first() != Some(&1) {
        return Err(HttpError::BadRequest("not an encrypted profile copy"));
    }
    let mut guard = relay.pool.write().await;
    let mut tx = guard.begin().await.map_err(HttpError::internal)?;
    authorize(&mut tx, &member).await?;
    let current = stored(&mut tx, member.user).await?;
    if current.as_deref() == Some(body.as_ref()) {
        return Ok(StatusCode::NO_CONTENT);
    }
    let matches = match &current {
        None => headers.get(header::IF_NONE_MATCH).is_some_and(|v| v == "*"),
        Some(bytes) => headers
            .get(header::IF_MATCH)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v == etag(bytes)),
    };
    if !matches {
        return Err(HttpError::PreconditionFailed);
    }
    sqlx::query(
        "INSERT INTO profile_sync_copies(user_id, ciphertext) VALUES (?, ?)
         ON CONFLICT(user_id) DO UPDATE SET ciphertext = excluded.ciphertext",
    )
    .bind(member.user)
    .bind(body.as_ref())
    .execute(&mut *tx)
    .await
    .map_err(HttpError::internal)?;
    tx.commit().await.map_err(HttpError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::testing;

    #[tokio::test]
    async fn only_an_account_that_may_not_sign_in_is_forbidden() {
        let pool = testing::pool().await;
        let mut conn = pool.write().await;
        let user = testing::user(&mut conn, 1).await.id;
        settings::set(&mut conn, settings::PROFILE_SYNC, "true")
            .await
            .unwrap();
        let member = Member {
            user,
            session: testing::id(2),
            membership_key: [3; 32],
        };
        sqlx::query("UPDATE users SET disabled_at = 1")
            .execute(&mut *conn)
            .await
            .unwrap();
        assert_eq!(
            authorize(&mut conn, &member).await,
            Err(HttpError::Forbidden)
        );
        sqlx::query("ALTER TABLE bans RENAME TO bans_gone")
            .execute(&mut *conn)
            .await
            .unwrap();
        sqlx::query("UPDATE users SET disabled_at = NULL")
            .execute(&mut *conn)
            .await
            .unwrap();
        assert_eq!(
            authorize(&mut conn, &member).await,
            Err(HttpError::Internal)
        );
    }
}
