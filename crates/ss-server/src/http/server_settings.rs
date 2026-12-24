//! Manager-only server profile with optimistic concurrency and audited updates.
use super::audit::{AuditState, caller};
use crate::{
    auth::{Auth, server_password},
    db::{self, settings},
    events::EventBus,
    image_header::ImageHeader,
    perms::PermissionService,
    storage::Store,
};
use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::Connection;
use ss_core::{Id, Permissions};
use ss_proto::v1;
use std::sync::Arc;
mod uploads;
mod welcome;

const MAX_ICON: usize = 2 * 1024 * 1024;
#[derive(Clone)]
struct SettingsState {
    access: AuditState,
    files: Store,
    bus: EventBus,
}
/// Settings are distinct from operator configuration and never expose arbitrary DB keys.
pub fn router(
    auth: Arc<Auth>,
    perms: Arc<PermissionService>,
    files: Store,
    bus: EventBus,
) -> Router {
    Router::new()
        .merge(welcome::routes())
        .merge(uploads::routes())
        .route("/api/v1/server/settings", get(read))
        .route("/api/v1/server/settings", put(update))
        .route("/api/v1/server/icon", get(public_icon))
        .route("/api/v1/server/icon", post(upload_icon))
        .layer(DefaultBodyLimit::max(MAX_ICON))
        .with_state(SettingsState {
            access: AuditState { auth, perms },
            files,
            bus,
        })
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ServerProfile {
    name: String,
    description: String,
    icon_id: Option<String>,
    public_icon: bool,
    profile_sync: bool,
    registration_mode: String,
    server_password_required: bool,
    #[serde(skip_serializing)]
    server_password: Option<String>,
    revision: String,
}
impl ServerProfile {
    fn fields(&self) -> [(&'static str, &str); 7] {
        let flag = |value| if value { "true" } else { "false" };
        [
            ("name", &self.name),
            ("description", &self.description),
            ("iconId", self.icon_id.as_deref().unwrap_or("")),
            ("registrationMode", &self.registration_mode),
            (
                "serverPasswordRequired",
                flag(self.server_password_required),
            ),
            ("publicIcon", flag(self.public_icon)),
            ("profileSync", flag(self.profile_sync)),
        ]
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    #[serde(flatten)]
    profile: ServerProfile,
    icon_filename: Option<String>,
    icon_mime: Option<String>,
    change: Option<v1::SettingsChange>,
    field_changes: Vec<v1::SettingsFieldChange>,
}
struct Failure(StatusCode, &'static str);
impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"error":self.1}))).into_response()
    }
}
fn internal(_: impl std::fmt::Display) -> Failure {
    Failure(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Could not access server settings",
    )
}
fn invalid(message: &'static str) -> Failure {
    Failure(StatusCode::BAD_REQUEST, message)
}
async fn manager(state: &SettingsState, headers: &HeaderMap) -> Result<Id, Failure> {
    let user = caller(&state.access, headers)
        .await
        .map_err(|_| Failure(StatusCode::UNAUTHORIZED, "Sign in again"))?;
    require_manager(state, user)?;
    Ok(user)
}
fn require_manager(state: &SettingsState, user: Id) -> Result<(), Failure> {
    let perms = &state.access.perms;
    if perms.is_bot(user) || perms.check(user, None, Permissions::MANAGE_SERVER).is_err() {
        return Err(Failure(
            StatusCode::FORBIDDEN,
            "Manage server permission is required",
        ));
    }
    Ok(())
}
async fn value(
    conn: &mut sqlx::SqliteConnection,
    key: &str,
    default: &str,
) -> Result<String, Failure> {
    Ok(settings::get(conn, key)
        .await
        .map_err(internal)?
        .map_or_else(|| default.into(), |s| s.value))
}
async fn profile(conn: &mut sqlx::SqliteConnection) -> Result<ServerProfile, Failure> {
    let icon = value(conn, settings::ICON, "").await?;
    Ok(ServerProfile {
        name: value(conn, settings::NAME, "Sideband").await?,
        description: value(conn, settings::DESCRIPTION, "").await?,
        icon_id: (!icon.is_empty()).then_some(icon),
        profile_sync: settings::offers_profile_sync(conn)
            .await
            .map_err(internal)?,
        public_icon: value(conn, settings::PUBLIC_ICON, "false").await? == "true",
        registration_mode: value(conn, settings::REGISTRATION_MODE, "invite").await?,
        server_password_required: settings::get(conn, settings::SERVER_PASSWORD)
            .await
            .map_err(internal)?
            .is_some(),
        server_password: None,
        revision: value(conn, settings::PROFILE_REVISION, "0").await?,
    })
}
async fn snapshot(conn: &mut sqlx::SqliteConnection) -> Result<Snapshot, Failure> {
    let profile = profile(conn).await?;
    let file = if let Some(icon) = &profile.icon_id {
        let id = icon.parse::<Id>().map_err(internal)?;
        db::attachments::get(conn, id).await.map_err(internal)?
    } else {
        None
    };
    Ok(Snapshot {
        change: settings::change(conn, &profile.revision)
            .await
            .map_err(internal)?,
        field_changes: settings::field_changes(conn, profile.fields())
            .await
            .map_err(internal)?,
        profile,
        icon_filename: file.as_ref().map(|f| f.filename.clone()),
        icon_mime: file.as_ref().map(|f| f.mime.clone()),
    })
}
async fn read(
    State(state): State<SettingsState>,
    headers: HeaderMap,
) -> Result<Json<Snapshot>, Failure> {
    let user = manager(&state, &headers).await?;
    let mut conn = state.access.perms.pool().read().await.map_err(internal)?;
    let mut tx = conn.begin().await.map_err(internal)?;
    let result = snapshot(&mut tx).await?;
    tx.commit().await.map_err(internal)?;
    require_manager(&state, user)?;
    Ok(Json(result))
}
async fn validate_icon(
    conn: &mut sqlx::SqliteConnection,
    user: Id,
    icon: &str,
    current: Option<&str>,
) -> Result<(), Failure> {
    let id = icon
        .parse::<Id>()
        .map_err(|_| invalid("Invalid icon identifier"))?;
    let file = db::attachments::get(conn, id)
        .await
        .map_err(internal)?
        .ok_or_else(|| invalid("Icon no longer exists"))?;
    if current != Some(icon) && file.uploader_id != user {
        return Err(Failure(
            StatusCode::FORBIDDEN,
            "Upload your own server icon",
        ));
    }
    // A custom emoji's image goes with its emoji; it is never the icon.
    let emoji = db::custom_emoji::is_image(conn, id).await;
    if emoji.map_err(internal)?
        || db::attachments::is_photo(conn, id)
            .await
            .map_err(internal)?
        || !settings::valid_icon(&file)
    {
        return Err(invalid("Choose a PNG, JPEG or WebP icon up to 2 MiB"));
    }
    Ok(())
}
async fn update(
    State(state): State<SettingsState>,
    headers: HeaderMap,
    Json(mut input): Json<ServerProfile>,
) -> Result<Json<Snapshot>, Failure> {
    let password = input.server_password.take().map(zeroize::Zeroizing::new);
    let user = manager(&state, &headers).await?;
    let replacement = validate_profile(&mut input, password).await?;
    let mut guard = state.access.perms.pool().write().await;
    let mut tx = guard.begin().await.map_err(internal)?;
    require_manager(&state, user)?;
    let mut current = profile(&mut tx).await?;
    if current.revision != input.revision {
        return Err(Failure(
            StatusCode::CONFLICT,
            "Settings changed. Reload before saving.",
        ));
    }
    if let Some(hash) = &replacement {
        settings::set(&mut tx, settings::SERVER_PASSWORD, hash)
            .await
            .map_err(internal)?;
    } else if input.server_password_required && !current.server_password_required {
        return Err(invalid("Set a server password before requiring it"));
    } else if current.server_password_required && !input.server_password_required {
        settings::delete(&mut tx, settings::SERVER_PASSWORD)
            .await
            .map_err(internal)?;
    }
    if let Some(icon) = &input.icon_id {
        validate_icon(&mut tx, user, icon, current.icon_id.as_deref()).await?;
    }
    let audit_id = Id::generate();
    let revision = audit_id.to_string();
    for (key, val) in [
        (settings::NAME, input.name.as_str()),
        (settings::DESCRIPTION, input.description.as_str()),
        (settings::ICON, input.icon_id.as_deref().unwrap_or("")),
        (
            settings::PUBLIC_ICON,
            if input.public_icon { "true" } else { "false" },
        ),
        (
            settings::REGISTRATION_MODE,
            input.registration_mode.as_str(),
        ),
        (
            settings::PROFILE_SYNC,
            if input.profile_sync { "true" } else { "false" },
        ),
        (settings::PROFILE_REVISION, revision.as_str()),
    ] {
        settings::set(&mut tx, key, val).await.map_err(internal)?;
    }
    db::audit_log::insert(
        &mut tx,
        db::NewAuditEntry {
            id: audit_id,
            actor_id: Some(user),
            action: "server.update".into(),
            target_kind: "server".into(),
            target_id: None,
            details: json!({
                "registrationMode": input.registration_mode,
                "serverPasswordRequired": input.server_password_required,
                "serverPasswordChanged": replacement.is_some() || input.server_password_required != current.server_password_required,
                "iconChanged": input.icon_id != current.icon_id,
                "publicIcon": input.public_icon,
                "profileSync": input.profile_sync,
            })
            .to_string(),
        },
    )
    .await
    .map_err(internal)?;
    // Replacing an existing verifier changes the editor even though the public
    // boolean remains true. Do not put secrets or hashes in field history.
    if replacement.is_some() {
        current.server_password_required = false;
    }
    settings::record_edits(&mut tx, &revision, current.fields(), input.fields())
        .await
        .map_err(internal)?;
    let result = snapshot(&mut tx).await?;
    // A sign-in must see this change either in Welcome or on its stream.
    let _hold = state.bus.hold().await;
    tx.commit().await.map_err(internal)?;
    // Remain under the writer so changes reach each client in commit order.
    state.bus.publish(
        None,
        v1::server_envelope::Msg::ServerSettingsChanged(v1::ServerSettingsChanged {
            name: result.profile.name.clone(),
            has_public_icon: result.profile.public_icon && result.profile.icon_id.is_some(),
            profile_sync: result.profile.profile_sync,
            change: result.change.clone(),
        }),
    );
    Ok(Json(result))
}
async fn public_icon(State(state): State<SettingsState>) -> Result<Response, Failure> {
    use tokio::io::AsyncReadExt;
    let file = {
        let mut conn = state.access.perms.pool().read().await.map_err(internal)?;
        let mut tx = conn.begin().await.map_err(internal)?;
        let file = settings::public_icon(&mut tx).await.map_err(internal)?;
        tx.commit().await.map_err(internal)?;
        file
    };
    let missing = || Failure(StatusCode::NOT_FOUND, "No public server icon");
    let file = file.ok_or_else(missing)?;
    let (blob, len) = state
        .files
        .open_blob(&file.storage_path)
        .await
        .map_err(|_| missing())?;
    if Some(len) != u64::try_from(file.size).ok() {
        return Err(missing());
    }
    let mut bytes = Vec::new();
    blob.take(len)
        .read_to_end(&mut bytes)
        .await
        .map_err(internal)?;
    if bytes.len() as u64 != len {
        return Err(missing());
    }
    Ok((
        [
            (header::CONTENT_TYPE, file.mime.as_str()),
            (header::CACHE_CONTROL, "no-store"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        bytes,
    )
        .into_response())
}

fn check_icon(image: &[u8]) -> Result<(), Failure> {
    let mime = infer::get(image).map(|t| t.mime_type());
    if !matches!(mime, Some("image/png" | "image/jpeg" | "image/webp")) {
        return Err(invalid("Choose a PNG, JPEG or WebP image"));
    }
    let header =
        ImageHeader::read(std::io::Cursor::new(image)).ok_or_else(|| invalid("Invalid image"))?;
    if header.width > 4096 || header.height > 4096 {
        return Err(invalid("Icon dimensions must be at most 4096 by 4096"));
    }
    Ok(())
}

async fn upload_icon(
    State(state): State<SettingsState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<serde_json::Value>, Failure> {
    let user = manager(&state, &headers).await?;
    // Reading the header can take a while; this thread also relays voice.
    let image = body.clone();
    tokio::task::spawn_blocking(move || check_icon(&image))
        .await
        .map_err(internal)??;
    let file = state
        .files
        .save(user, "server-icon", &body)
        .await
        .map_err(|_| invalid("Icon upload failed; check the file and upload quota"))?;
    Ok(Json(json!({"iconId":file.id.to_string()})))
}

/// Hash outside the database writer. Changes to settings or permissions
/// during validation are checked again in the save transaction.
async fn validate_profile(
    input: &mut ServerProfile,
    password: Option<zeroize::Zeroizing<String>>,
) -> Result<Option<String>, Failure> {
    input.name = crate::text::name(&input.name, 100)
        .map_err(|_| invalid("Name must be 1 to 100 visible characters"))?;
    if input.description.chars().count() > 2048 {
        return Err(invalid("Description must be at most 2048 characters"));
    }
    if !matches!(
        input.registration_mode.as_str(),
        "invite" | "open" | "closed"
    ) {
        return Err(invalid("Choose invite-only, open or closed registration"));
    }
    if input.server_password_required && input.registration_mode != "open" {
        return Err(invalid("Only Open registration supports a server password"));
    }
    let Some(password) = password else {
        return Ok(None);
    };
    if !input.server_password_required || !server_password::valid(&password) {
        return Err(invalid(
            "Choose a nonblank server password of at most 256 bytes",
        ));
    }
    server_password::hash(password)
        .await
        .map(Some)
        .map_err(|error| match error {
            crate::auth::Error::RateLimited { .. } => {
                Failure(StatusCode::TOO_MANY_REQUESTS, "Try again later")
            }
            other => internal(other),
        })
}

#[cfg(test)]
mod icon_tests {
    use super::check_icon;
    use crate::image_header::fixtures;

    #[test]
    fn an_icon_is_checked_within_a_few_mib() {
        for image in [
            fixtures::png(2, 2, vec![0; 64 * 1024 * 1024]),
            fixtures::webp_declaring_exif(256 * 1024 * 1024),
            fixtures::png(4096, 1, fixtures::display_p3()),
        ] {
            assert!(image.len() < super::MAX_ICON);
            let mut accepted = false;
            let used = allocation_counter::measure(|| accepted = check_icon(&image).is_ok());
            assert!(used.bytes_max < 10 * 1024 * 1024, "peak {}", used.bytes_max);
            assert!(accepted);
        }
        let wide = fixtures::png(4097, 1, fixtures::display_p3());
        assert!(check_icon(&wide).is_err());
    }
}
