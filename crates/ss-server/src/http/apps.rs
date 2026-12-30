//! `/api/v1/apps`: an app's file, which is too large for a control frame.
//!
//! `POST …/check` and `POST …/{app_id}/check` say whether a file can be
//! installed or used as an update, and save nothing. `POST /api/v1/apps`
//! installs it, and `PUT …/{app_id}/file` updates with it. All four need
//! `MANAGE_APPS`, which is checked before the file is read. `GET
//! …/{app_id}/file` is for those who can use the app or manage apps.
//!
//! A file that can't be used is a `400` with `{"error", "code", "app"}`:
//! `code` says why, and `app` is the app here that it is about, or `null`.

use std::sync::Arc;

use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use bytes::Bytes;
use serde::Deserialize;
use serde_json::{Value, json};
use ss_core::Id;

use super::{
    attachments::{TransferGate, etag_matches, hex},
    member::{HttpError, caller},
};
use crate::{
    apps::file::{AppFile, MAX_FILE},
    connection::Server,
    handlers::{Error, Refusal},
};

/// Files one member sends or gets at once.
const TRANSFERS: usize = 4;

#[derive(Clone)]
struct AppsState {
    server: Arc<Server>,
    transfers: Arc<TransferGate>,
}

/// Mount on the public HTTPS listener.
pub(crate) fn router(server: Arc<Server>) -> Router {
    Router::new()
        .route("/api/v1/apps", post(install))
        .route("/api/v1/apps/check", post(check_new))
        .route("/api/v1/apps/{app_id}/check", post(check_update))
        .route("/api/v1/apps/{app_id}/file", get(file))
        .route("/api/v1/apps/{app_id}/file", put(update))
        // `body` has the limit.
        .layer(DefaultBodyLimit::disable())
        .with_state(AppsState {
            server,
            transfers: Arc::new(TransferGate::new(TRANSFERS)),
        })
}

struct Failure(Refusal);

impl From<Refusal> for Failure {
    fn from(refusal: Refusal) -> Self {
        Self(refusal)
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        match self.0 {
            Refusal::Problem(problem) => {
                let answer = json!({
                    "error": problem.text,
                    "code": problem.code,
                    "app": problem.app.map(|app| app.to_string()),
                });
                (StatusCode::BAD_REQUEST, Json(answer)).into_response()
            }
            Refusal::Other(error) => refused(&error).into_response(),
        }
    }
}

fn refused(error: &Error) -> HttpError {
    match *error {
        Error::NotFound(_) => HttpError::NotFound,
        Error::Forbidden(why) => HttpError::Denied(why),
        Error::Invalid(why) => HttpError::BadRequest(why),
        Error::Conflict(why) => HttpError::Conflict(why),
        Error::RateLimited(_, wait) => HttpError::RateLimited(wait),
        Error::Refused(_) | Error::Limit(..) | Error::Database(_) => HttpError::Internal,
    }
}

/// Someone who manages apps, checked before anything of the file is read.
async fn manager(state: &AppsState, headers: &HeaderMap) -> Result<Id, HttpError> {
    let user = caller(state.server.auth(), headers).await?.user.id;
    state
        .server
        .apps()
        .may_manage(user)
        .map_err(|error| refused(&error))?;
    Ok(user)
}

async fn body(body: Body) -> Result<Bytes, HttpError> {
    axum::body::to_bytes(body, MAX_FILE)
        .await
        .map_err(|_| HttpError::Payload("the file is larger than 4 MB"))
}

fn id(text: &str) -> Result<Id, HttpError> {
    text.parse().map_err(|_| HttpError::NotFound)
}

fn found(file: &AppFile) -> Json<Value> {
    Json(json!({ "name": file.rules.name, "version": file.version, "author": file.author }))
}

async fn check_new(
    State(state): State<AppsState>,
    headers: HeaderMap,
    sent: Body,
) -> Result<Response, Response> {
    let user = manager(&state, &headers).await.map_err(answer)?;
    let _open = state.transfers.enter(user).map_err(answer)?;
    let bytes = body(sent).await.map_err(answer)?;
    let file = state.server.apps().check(user, None, bytes).await;
    Ok(found(&file.map_err(|error| answer(Failure(error)))?).into_response())
}

async fn check_update(
    State(state): State<AppsState>,
    Path(app_id): Path<String>,
    headers: HeaderMap,
    sent: Body,
) -> Result<Response, Response> {
    let user = manager(&state, &headers).await.map_err(answer)?;
    let app = id(&app_id).map_err(answer)?;
    let _open = state.transfers.enter(user).map_err(answer)?;
    let bytes = body(sent).await.map_err(answer)?;
    let file = state.server.apps().check(user, Some(app), bytes).await;
    Ok(found(&file.map_err(|error| answer(Failure(error)))?).into_response())
}

#[derive(Deserialize)]
struct InstallQuery {
    /// Role ids with commas between them. Absent is everyone.
    roles: Option<String>,
    /// The channel that gets its posts. Absent is nowhere.
    channel: Option<String>,
}

async fn install(
    State(state): State<AppsState>,
    Query(query): Query<InstallQuery>,
    headers: HeaderMap,
    sent: Body,
) -> Result<Response, Response> {
    let user = manager(&state, &headers).await.map_err(answer)?;
    let only_for = query
        .roles
        .map(|roles| roles.split(',').map(str::parse).collect::<Result<_, _>>())
        .transpose()
        .map_err(|_| answer(HttpError::BadRequest("roles must be ULIDs")))?;
    let posts_in = query
        .channel
        .map(|channel| channel.parse())
        .transpose()
        .map_err(|_| answer(HttpError::BadRequest("channel must be a ULID")))?;
    let _open = state.transfers.enter(user).map_err(answer)?;
    let bytes = body(sent).await.map_err(answer)?;
    let app = state
        .server
        .apps()
        .install(user, bytes, only_for, posts_in)
        .await;
    let app = app.map_err(|error| answer(Failure(error)))?;
    Ok((StatusCode::CREATED, Json(json!({ "id": app.to_string() }))).into_response())
}

#[derive(Deserialize)]
struct UpdateQuery {
    /// `AppSettings.revision` of the version it replaces.
    revision: u32,
}

async fn update(
    State(state): State<AppsState>,
    Path(app_id): Path<String>,
    Query(query): Query<UpdateQuery>,
    headers: HeaderMap,
    sent: Body,
) -> Result<Response, Response> {
    let user = manager(&state, &headers).await.map_err(answer)?;
    let app = id(&app_id).map_err(answer)?;
    let _open = state.transfers.enter(user).map_err(answer)?;
    let bytes = body(sent).await.map_err(answer)?;
    let apps = state.server.apps();
    let updated = apps.update(user, app, query.revision, bytes).await;
    updated.map_err(|error| answer(Failure(error)))?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn file(
    State(state): State<AppsState>,
    Path(app_id): Path<String>,
    headers: HeaderMap,
) -> Result<Response, HttpError> {
    let user = caller(state.server.auth(), &headers).await?.user.id;
    let app = id(&app_id)?;
    let _open = state.transfers.enter(user)?;
    let file = state.server.apps().file(user, app).await;
    let (hash, file) = file.map_err(|error| refused(&error))?;
    let etag = format!("\"{}\"", hex(&hash));
    let mut answer = if headers
        .get(header::IF_NONE_MATCH)
        .and_then(|known| known.to_str().ok())
        .is_some_and(|known| etag_matches(known, &etag))
    {
        StatusCode::NOT_MODIFIED.into_response()
    } else {
        file.into_response()
    };
    let set = answer.headers_mut();
    if let Ok(etag) = HeaderValue::from_str(&etag) {
        set.insert(header::ETAG, etag);
    }
    // Who can use the app may change, so ask each time.
    set.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-cache"),
    );
    Ok(answer)
}

fn answer(failure: impl IntoResponse) -> Response {
    failure.into_response()
}
