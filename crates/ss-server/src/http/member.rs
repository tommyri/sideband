//! What the HTTP routes for a signed-in member share: the sign-in check and
//! the error answer.
//!
//! [`caller`] is the only sign-in check for `Authorization: Bearer <session>`.
//! No session, an unknown or expired one, and an account that may not sign in
//! are all `401`. A failure to find out is `500`, never `401`: signing in
//! again would not help. Bot tokens ([`super::bots`]) and webhook tokens
//! ([`super::webhooks`]) are checked by their own routes.
//!
//! [`HttpError`] is the only error those routes answer with, as `{"error"}`.
//! Every `429` it can express carries `Retry-After`. The emoji routes add
//! their documented `code` and `field` to it.

use std::time::Duration;

use axum::{
    Json,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde_json::json;

use super::hardening::too_many_requests_with_message;
use crate::{
    auth::{self, Auth, Authenticated},
    cards::Problem,
};

/// Wait stated when too many transfers are open.
pub(super) const BUSY_RETRY: Duration = Duration::from_secs(1);
/// Wait stated for a spent daily upload quota. Conservative: the window rolls.
pub(super) const QUOTA_RETRY: Duration = Duration::from_hours(24);

/// The member behind the request's session bearer.
pub(super) async fn caller(auth: &Auth, headers: &HeaderMap) -> Result<Authenticated, HttpError> {
    let token = bearer(headers).ok_or(HttpError::Unauthorized)?;
    auth.authenticate_bearer(token)
        .await
        .map_err(|error| match error {
            auth::Error::Unauthenticated | auth::Error::Disabled | auth::Error::Banned { .. } => {
                HttpError::Unauthorized
            }
            error => {
                tracing::debug!(%error, "member sign-in check failed");
                HttpError::Internal
            }
        })
}

/// The token of `Authorization: Bearer <token>`.
pub(super) fn bearer(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    value
        .strip_prefix("Bearer ")
        .filter(|token| !token.is_empty())
}

/// A refused or failed request. Messages are fixed text: nothing about the
/// database or another service reaches the caller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum HttpError {
    Unauthorized,
    Forbidden,
    /// [`Self::Forbidden`], saying what is missing.
    Denied(&'static str),
    NotFound,
    BadRequest(&'static str),
    /// A webhook post, with everything to fix in it.
    Problems(Vec<Problem>),
    Conflict(&'static str),
    Gone,
    /// `If-Match` or `If-None-Match` does not hold.
    PreconditionFailed,
    /// The request must name the version it changes in `If-Match`.
    PreconditionRequired,
    Payload(&'static str),
    Unsupported(&'static str),
    /// A spent quota, and how long until it allows another request.
    RateLimited(Duration),
    /// Too many transfers are open.
    Busy,
    /// The daily upload quota is spent.
    Quota(&'static str),
    /// A service this server asked gave no usable answer.
    Upstream,
    /// The operator has not set this feature up.
    Unavailable(&'static str),
    Internal,
}

impl HttpError {
    /// Hides why the server failed.
    pub(super) fn internal(_: impl std::fmt::Display) -> Self {
        Self::Internal
    }

    fn parts(&self) -> (StatusCode, &'static str) {
        match self {
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized"),
            Self::Forbidden => (StatusCode::FORBIDDEN, "forbidden"),
            Self::Denied(message) => (StatusCode::FORBIDDEN, message),
            Self::NotFound => (StatusCode::NOT_FOUND, "not found"),
            Self::BadRequest(message) => (StatusCode::BAD_REQUEST, message),
            Self::Problems(_) => (StatusCode::BAD_REQUEST, "post cannot be used"),
            Self::Conflict(message) => (StatusCode::CONFLICT, message),
            Self::Gone => (StatusCode::GONE, "gone"),
            Self::PreconditionFailed => (StatusCode::PRECONDITION_FAILED, "version changed"),
            Self::PreconditionRequired => {
                (StatusCode::PRECONDITION_REQUIRED, "if-match is required")
            }
            Self::Payload(message) => (StatusCode::PAYLOAD_TOO_LARGE, message),
            Self::Unsupported(message) => (StatusCode::UNSUPPORTED_MEDIA_TYPE, message),
            Self::RateLimited(_) => (StatusCode::TOO_MANY_REQUESTS, "rate limited"),
            Self::Busy => (
                StatusCode::TOO_MANY_REQUESTS,
                "too many concurrent transfers",
            ),
            Self::Quota(message) => (StatusCode::TOO_MANY_REQUESTS, message),
            Self::Upstream => (StatusCode::BAD_GATEWAY, "upstream service failed"),
            Self::Unavailable(message) => (StatusCode::SERVICE_UNAVAILABLE, message),
            Self::Internal => (StatusCode::INTERNAL_SERVER_ERROR, "internal error"),
        }
    }

    /// Body text sent with the status.
    pub(crate) fn message(self) -> &'static str {
        self.parts().1
    }
}

impl IntoResponse for HttpError {
    fn into_response(self) -> Response {
        let (status, message) = self.parts();
        match self {
            Self::Problems(problems) => super::webhooks::refused(&problems, None),
            Self::RateLimited(wait) => too_many_requests_with_message(wait, message),
            Self::Busy => too_many_requests_with_message(BUSY_RETRY, message),
            Self::Quota(_) => too_many_requests_with_message(QUOTA_RETRY, message),
            _ => (status, Json(json!({ "error": message }))).into_response(),
        }
    }
}
