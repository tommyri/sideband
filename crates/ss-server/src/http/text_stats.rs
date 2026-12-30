//! `GET /api/v1/me/text-stats`: counts of the caller's own text activity, for
//! the stats their app keeps. Only about the caller, and never any text.
use super::{
    audit::AuditState,
    member::{HttpError, caller},
};
use crate::{
    auth::Auth,
    db::text_stats::{self, TextStats},
    perms::PermissionService,
};
use axum::{
    Json, Router,
    extract::{Query, State},
    http::{HeaderMap, header},
    response::{IntoResponse, Response},
    routing::get,
};
use serde::Deserialize;
use std::sync::Arc;
use tokio::sync::Semaphore;

/// A month and a day, in milliseconds.
const LONGEST: i64 = 32 * 24 * 60 * 60 * 1000;
/// Counting can read years of messages. One at a time leaves the other
/// database connections to people who are waiting for something.
static COUNTING: Semaphore = Semaphore::const_new(1);

/// The text stats route. Mount it on the public HTTPS listener.
pub fn router(auth: Arc<Auth>, perms: Arc<PermissionService>) -> Router {
    Router::new()
        .route("/api/v1/me/text-stats", get(count))
        .with_state(AuditState { auth, perms })
}

/// Unix milliseconds. `to` is not included.
#[derive(Deserialize)]
struct Between {
    from: i64,
    to: i64,
}

async fn count(
    State(state): State<AuditState>,
    Query(Between { from, to }): Query<Between>,
    headers: HeaderMap,
) -> Result<Response, HttpError> {
    let user = caller(&state.auth, &headers).await?.user.id;
    if from < 0 || to <= from || to - from > LONGEST {
        return Err(HttpError::BadRequest("ask for at most 32 days"));
    }
    let _turn = COUNTING.acquire().await.map_err(HttpError::internal)?;
    let mut conn = state
        .perms
        .pool()
        .read()
        .await
        .map_err(HttpError::internal)?;
    let visible: Vec<_> = state
        .perms
        .visible_channels(user)
        .into_iter()
        .filter(|id| !state.perms.is_app_chat(*id))
        .collect();
    let query = text_stats::Query {
        user,
        time: from..to,
        visible: &visible,
    };
    let counts: TextStats = text_stats::count(&mut conn, &query)
        .await
        .map_err(HttpError::internal)?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(counts)).into_response())
}
