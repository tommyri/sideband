//! `POST /api/v1/webhooks/{id}/{token}`.
//!
//! No bearer. The body must be `application/json` (415 otherwise) and at
//! most 64 KiB. A wrong or revoked token is a 404, checked before the body.
//! A post that can't be used is a 400 that says what to fix. The thirty-first post in a
//! minute is 429 with `Retry-After`. A post that joins a group is a 202, and has
//! a higher limit.
//!
//! The settings use four more routes, for a session with `MANAGE_SERVER`,
//! with the same body and answers. `POST …/{id}/preview` checks a post and
//! returns what members would see, `…/preview/pictures/{index}` returns one
//! of its pictures, and `…/{id}/test` posts it once, marked as a test.
//! `…/{id}/groups/{group_id}/post` posts a waiting group early, without a body.

use std::{sync::Arc, time::Duration};

use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
};
use serde_json::{Value, json};
use ss_core::Id;

use super::{
    audit::{self, AuditState},
    hardening::{MAX_BODY, has_content_type, too_many_requests},
    messages::jpeg_response,
};
use crate::{
    auth::Auth,
    cards::Problem,
    handlers::{Accepted, Error, PostError, Webhooks},
    perms::PermissionService,
    previews::Thumbnails,
};

/// Webhook routes. Mount them on the public HTTPS listener.
pub fn router(webhooks: Arc<Webhooks>) -> Router {
    Router::new()
        .route("/api/v1/webhooks/{webhook_id}/{token}", post(execute))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .with_state(webhooks)
}

/// Preview and test routes for the webhook settings. Mount them on the public
/// HTTPS listener.
pub fn manager_router(
    auth: Arc<Auth>,
    perms: Arc<PermissionService>,
    webhooks: Arc<Webhooks>,
) -> Router {
    Router::new()
        .route("/api/v1/webhooks/{webhook_id}/preview", post(preview))
        .route(
            "/api/v1/webhooks/{webhook_id}/preview/pictures/{index}",
            post(preview_picture),
        )
        .route("/api/v1/webhooks/{webhook_id}/test", post(test))
        .route(
            "/api/v1/webhooks/{webhook_id}/groups/{group_id}/post",
            post(post_now),
        )
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .with_state(ManagerState {
            callers: AuditState { auth, perms },
            webhooks,
            thumbnails: Arc::default(),
        })
}

#[derive(Clone)]
struct ManagerState {
    callers: AuditState,
    webhooks: Arc<Webhooks>,
    thumbnails: Arc<Thumbnails>,
}

async fn preview(
    State(state): State<ManagerState>,
    Path(webhook_id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, HttpError> {
    let user = audit::caller(&state.callers, &headers).await?;
    let id = webhook_id.parse().map_err(|_| HttpError::NotFound)?;
    let shown = state.webhooks.preview(user, id, &body).await?;
    Ok(Json(json!({
        "name": shown.name,
        "content": shown.content,
        "card": shown.card,
        "topic": shown.topic,
        "group": shown.group,
        "changes": shown.changes,
    })))
}

async fn preview_picture(
    State(state): State<ManagerState>,
    Path((webhook_id, index)): Path<(String, String)>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, HttpError> {
    let user = audit::caller(&state.callers, &headers).await?;
    let id = webhook_id.parse().map_err(|_| HttpError::NotFound)?;
    let index = index.parse().map_err(|_| HttpError::NotFound)?;
    let picture = state
        .webhooks
        .preview_picture(user, id, &body, index)
        .await?;
    let jpeg = state
        .thumbnails
        .get(state.callers.perms.pool(), &picture, &picture)
        .await
        .ok_or(HttpError::NotFound)?;
    Ok(jpeg_response(jpeg))
}

async fn test(
    State(state): State<ManagerState>,
    Path(webhook_id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, HttpError> {
    let user = audit::caller(&state.callers, &headers).await?;
    let id = webhook_id.parse().map_err(|_| HttpError::NotFound)?;
    Ok(answer(&state.webhooks.test(user, id, &body).await?))
}

async fn post_now(
    State(state): State<ManagerState>,
    Path((webhook_id, group_id)): Path<(String, String)>,
    headers: HeaderMap,
) -> Result<Json<Value>, HttpError> {
    let user = audit::caller(&state.callers, &headers).await?;
    let id = webhook_id.parse().map_err(|_| HttpError::NotFound)?;
    let group = group_id.parse().map_err(|_| HttpError::NotFound)?;
    let posted = state
        .webhooks
        .post_now(user, id, group)
        .await
        .map_err(PostError::from)?;
    Ok(Json(json!({ "id": posted.to_string() })))
}

fn answer(accepted: &Accepted) -> Response {
    let (status, mut answer, changes) = match accepted {
        Accepted::Posted(posted) => (
            StatusCode::OK,
            json!({ "id": posted.id.to_string() }),
            posted.changes.as_slice(),
        ),
        Accepted::Waiting { waiting, changes } => (
            StatusCode::ACCEPTED,
            json!({
                "waiting": waiting.posts,
                "postsAt": chrono::DateTime::from_timestamp_millis(waiting.post_at)
                    .map(|at| at.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)),
            }),
            changes.as_slice(),
        ),
        Accepted::Repeated => (StatusCode::OK, json!({ "repeated": true }), [].as_slice()),
    };
    if !changes.is_empty() {
        answer["changes"] = json!(changes);
    }
    (status, Json(answer)).into_response()
}

async fn execute(
    State(webhooks): State<Arc<Webhooks>>,
    Path((webhook_id, token)): Path<(String, String)>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, HttpError> {
    let id = webhook_id.parse::<Id>().map_err(|_| HttpError::NotFound)?;
    if !has_content_type(&headers, "application/json") {
        return Err(HttpError::Unsupported);
    }
    Ok(answer(&webhooks.execute(id, &token, &body).await?))
}

impl From<PostError> for HttpError {
    fn from(error: PostError) -> Self {
        match error {
            PostError::Problems(problems) => Self::Problems(problems),
            PostError::Other(error) => match error {
                Error::NotFound(_) => Self::NotFound,
                Error::Forbidden(_) => Self::Forbidden,
                Error::RateLimited(_, wait) => Self::RateLimited(wait),
                Error::Invalid(problem) => Self::Problems(vec![Problem::new("webhook", problem)]),
                Error::Refused(_) | Error::Limit(..) | Error::Conflict(_) | Error::Database(_) => {
                    Self::Internal
                }
            },
        }
    }
}

impl From<audit::HttpError> for HttpError {
    fn from(error: audit::HttpError) -> Self {
        match error {
            audit::HttpError::Unauthorized => Self::Unauthorized,
            audit::HttpError::Forbidden => Self::Forbidden,
            audit::HttpError::BadRequest(_) | audit::HttpError::Internal => Self::Internal,
        }
    }
}

enum HttpError {
    Unauthorized,
    Forbidden,
    NotFound,
    Problems(Vec<Problem>),
    Unsupported,
    RateLimited(Duration),
    Internal,
}

impl IntoResponse for HttpError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized"),
            Self::Forbidden => (StatusCode::FORBIDDEN, "forbidden"),
            Self::NotFound => (StatusCode::NOT_FOUND, "not found"),
            Self::Problems(problems) => return refused(&problems, None),
            Self::Unsupported => (
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "content type must be application/json",
            ),
            Self::RateLimited(wait) => return too_many_requests(wait),
            Self::Internal => (StatusCode::INTERNAL_SERVER_ERROR, "internal error"),
        };
        (status, Json(json!({ "error": message }))).into_response()
    }
}

/// A 400 with the first problem for people reading a log, and all of them.
/// The bot API adds its error `code`.
pub(super) fn refused(problems: &[Problem], code: Option<&str>) -> Response {
    let error = problems.first().map(ToString::to_string);
    let mut answer = json!({ "error": error, "problems": problems });
    if let Some(code) = code {
        answer["code"] = json!(code);
    }
    (StatusCode::BAD_REQUEST, Json(answer)).into_response()
}
