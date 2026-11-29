//! A member's own profile devices: list them and remove a lost one.
use crate::{
    auth::{self, Auth, Authenticated, Error},
    db::Pool,
};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use ss_core::profile_devices::{DeviceRemoved, MemberDevice, MemberDevices, RemoveDevice};
use std::sync::Arc;

#[derive(Clone)]
struct Devices {
    auth: Arc<Auth>,
    pool: Arc<Pool>,
    sessions: Arc<auth::Sessions>,
}

/// Routes for the profile session's own membership. `sessions` closes the
/// removed device's live connections at once.
pub fn router(auth: Arc<Auth>, pool: Arc<Pool>, sessions: Arc<auth::Sessions>) -> Router {
    Router::new()
        .route("/api/v1/me/profile-devices", get(list))
        .route("/api/v1/me/profile-devices/remove", post(remove))
        .layer(DefaultBodyLimit::max(1024))
        .with_state(Devices {
            auth,
            pool,
            sessions,
        })
}

async fn caller(auth: &Auth, headers: &HeaderMap) -> Result<Authenticated, StatusCode> {
    let token = super::audit::bearer(headers).ok_or(StatusCode::UNAUTHORIZED)?;
    auth.authenticate_bearer(token)
        .await
        .map_err(|error| status(&error))
}

fn status(error: &Error) -> StatusCode {
    match error {
        Error::Unauthenticated => StatusCode::UNAUTHORIZED,
        Error::Disabled | Error::Banned { .. } => StatusCode::FORBIDDEN,
        Error::InvalidProfile => StatusCode::BAD_REQUEST,
        Error::NotFound => StatusCode::NOT_FOUND,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

async fn list(
    State(devices): State<Devices>,
    headers: HeaderMap,
) -> Result<Json<MemberDevices>, StatusCode> {
    let caller = caller(&devices.auth, &headers).await?;
    let listed = auth::member_devices(&devices.pool, &caller)
        .await
        .map_err(|error| status(&error))?;
    Ok(Json(MemberDevices {
        devices: listed
            .into_iter()
            .map(|d| MemberDevice {
                key: d.key,
                name: d.name,
                enrolled_at: d.enrolled_at,
                current: d.current,
            })
            .collect(),
    }))
}

async fn remove(
    State(devices): State<Devices>,
    headers: HeaderMap,
    Json(request): Json<RemoveDevice>,
) -> Result<Json<DeviceRemoved>, StatusCode> {
    let caller = caller(&devices.auth, &headers).await?;
    let removal = auth::remove_member_device(&devices.pool, &caller, request.key.as_deref())
        .await
        .map_err(|error| status(&error))?;
    for session in removal.ended {
        devices.sessions.end(session);
    }
    Ok(Json(DeviceRemoved {
        grant_generation: removal.grant_generation,
    }))
}
