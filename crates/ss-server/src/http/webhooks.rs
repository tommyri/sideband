//! `POST /api/v1/webhooks/{id}/{token}`.
//!
//! No bearer. The body must be `application/json` (415 otherwise) and at
//! most 64 KiB. A wrong or revoked token is a 404, checked before the body.
//! A post that can't be used is a 400 that says what to fix. The thirty-first post in a
//! minute is 429 with `Retry-After`.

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

use super::hardening::{MAX_BODY, has_content_type, too_many_requests};
use crate::{
    cards::Problem,
    handlers::{Error, PostError, Webhooks},
};

/// Webhook routes. Mount them on the public HTTPS listener.
pub fn router(webhooks: Arc<Webhooks>) -> Router {
    Router::new()
        .route("/api/v1/webhooks/{webhook_id}/{token}", post(execute))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .with_state(webhooks)
}

async fn execute(
    State(webhooks): State<Arc<Webhooks>>,
    Path((webhook_id, token)): Path<(String, String)>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, HttpError> {
    let id = webhook_id.parse::<Id>().map_err(|_| HttpError::NotFound)?;
    if !has_content_type(&headers, "application/json") {
        return Err(HttpError::Unsupported);
    }
    match webhooks.execute(id, &token, &body).await {
        Ok(posted) => {
            let mut answer = json!({ "id": posted.id.to_string() });
            if !posted.changes.is_empty() {
                answer["changes"] = json!(posted.changes);
            }
            Ok(Json(answer))
        }
        Err(PostError::Problems(problems)) => Err(HttpError::Problems(problems)),
        Err(PostError::Other(error)) => Err(match error {
            Error::NotFound(_) => HttpError::NotFound,
            Error::RateLimited(_, wait) => HttpError::RateLimited(wait),
            Error::Invalid(problem) => HttpError::Problems(vec![Problem::new("webhook", problem)]),
            Error::Refused(_)
            | Error::Forbidden(_)
            | Error::Limit(..)
            | Error::Conflict(_)
            | Error::Database(_) => HttpError::Internal,
        }),
    }
}

enum HttpError {
    NotFound,
    Problems(Vec<Problem>),
    Unsupported,
    RateLimited(Duration),
    Internal,
}

impl IntoResponse for HttpError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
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
