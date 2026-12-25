//! Server settings bridge; credentials remain in the pinned native transport.
use crate::{
    commands::{api_error, parse_server_id},
    state::AppState,
    types::ApiError,
};
use base64::Engine;
use serde::{Deserialize, Serialize};
use ss_client_core::{
    attachments::AttachmentSession,
    server_settings::{ServerSettings, ServerSettingsSnapshot},
};
use ss_net::pins::PinStore;
use tauri::State;
use ts_rs::TS;

/// Attribution travels through authorized reads only, never the event log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct SettingsChangeView {
    actor_name: String,
    #[ts(type = "number")]
    changed_at_ms: i64,
}

impl From<ss_client_core::v1::SettingsChange> for SettingsChangeView {
    fn from(value: ss_client_core::v1::SettingsChange) -> Self {
        Self {
            actor_name: value.actor_name,
            changed_at_ms: value.changed_at_ms,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct SettingsFieldChangeView {
    field: String,
    actor_name: String,
    actor_username: String,
    #[ts(type = "number")]
    changed_at_ms: i64,
}

impl From<ss_client_core::v1::SettingsFieldChange> for SettingsFieldChangeView {
    fn from(value: ss_client_core::v1::SettingsFieldChange) -> Self {
        Self {
            field: value.field,
            actor_name: value.actor_name,
            actor_username: value.actor_username,
            changed_at_ms: value.changed_at_ms,
        }
    }
}

#[derive(Deserialize, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ServerSettingsFields {
    name: String,
    description: String,
    icon_id: Option<String>,
    public_icon: bool,
    profile_sync: bool,
    registration_mode: String,
    server_password_required: bool,
    revision: String,
}
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ServerSettingsView {
    fields: ServerSettingsFields,
    version: String,
    fingerprint: String,
    icon: Option<String>,
    icon_warning: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    change: Option<SettingsChangeView>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<SettingsFieldChangeView>>", optional)]
    field_changes: Vec<SettingsFieldChangeView>,
}
impl From<ServerSettingsFields> for ServerSettings {
    fn from(v: ServerSettingsFields) -> Self {
        Self {
            name: v.name,
            description: v.description,
            icon_id: v.icon_id,
            public_icon: v.public_icon,
            profile_sync: v.profile_sync,
            registration_mode: v.registration_mode,
            server_password_required: v.server_password_required,
            server_password: None,
            revision: v.revision,
        }
    }
}
async fn raster_preview(
    session: &AttachmentSession,
    id: &str,
    filename: &str,
    mime: &str,
) -> Option<String> {
    if !matches!(mime, "image/png" | "image/jpeg" | "image/webp") {
        return None;
    }
    let bytes = tokio::time::timeout(
        std::time::Duration::from_secs(10),
        session.download(id.parse().ok()?, filename),
    )
    .await
    .ok()?
    .ok()?;
    if bytes.len() > 2 * 1024 * 1024 {
        return None;
    }
    Some(format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

pub(super) fn settings_error(error: ss_client_core::Error) -> ApiError {
    match error {
        ss_client_core::Error::Server { code, message, .. }
            if code == ss_client_core::v1::ErrorCode::Conflict as i32 =>
        {
            ApiError::new("conflict", message)
        }
        ss_client_core::Error::Http(http) if unanswered(&http) => {
            ApiError::new("unanswered", http.to_string())
        }
        other => api_error(other),
    }
}

/// The request may have reached the server, but no answer came back. A change
/// may have been made. Not so when it was never sent, or was answered.
pub(crate) fn unanswered(error: &reqwest::Error) -> bool {
    !(error.is_builder() || error.is_connect() || error.is_redirect() || error.is_status())
}

async fn project(
    session: &AttachmentSession,
    version: String,
    fingerprint: String,
    snapshot: ServerSettingsSnapshot,
) -> Result<ServerSettingsView, ApiError> {
    let mut icon = None;
    let mut icon_warning = None;
    if let (Some(id), Some(filename), Some(mime)) = (
        &snapshot.settings.icon_id,
        &snapshot.icon_filename,
        &snapshot.icon_mime,
    ) {
        if matches!(mime.as_str(), "image/png" | "image/jpeg" | "image/webp") {
            icon = raster_preview(session, id, filename, mime).await;
            if icon.is_none() {
                icon_warning = Some("The saved icon preview could not be loaded.".into());
            }
        } else {
            icon_warning = Some("The saved icon uses an unsupported image format.".into());
        }
    }
    let settings = snapshot.settings;
    Ok(ServerSettingsView {
        fields: ServerSettingsFields {
            name: settings.name,
            description: settings.description,
            icon_id: settings.icon_id,
            public_icon: settings.public_icon,
            profile_sync: settings.profile_sync,
            registration_mode: settings.registration_mode,
            server_password_required: settings.server_password_required,
            revision: settings.revision,
        },
        version,
        fingerprint,
        icon,
        icon_warning,
        change: snapshot.change.map(Into::into),
        field_changes: snapshot.field_changes.into_iter().map(Into::into).collect(),
    })
}
async fn load(
    state: &AppState,
    server_id: &str,
    fields: Option<ServerSettings>,
) -> Result<ServerSettingsView, ApiError> {
    let server = parse_server_id(server_id)?;
    let fingerprint = state
        .pins
        .get(&server)
        .map_err(|e| ApiError::new("pin", e.to_string()))?
        .map_or_else(String::new, |p| p.to_string());
    let (session, version) = {
        let client = state
            .client(&server)
            .ok_or_else(|| ApiError::new("disconnected", "Server is disconnected"))?;
        let version = client
            .state()
            .read()
            .server
            .as_ref()
            .map_or_else(String::new, |s| s.version.clone());
        (
            client.attachment_session().await.map_err(api_error)?,
            version,
        )
    };
    let snapshot = match fields {
        Some(fields) => session.save_server_settings(&fields).await,
        None => session.server_settings().await,
    }
    .map_err(settings_error)?;
    project(&session, version, fingerprint, snapshot).await
}
#[tauri::command]
pub async fn get_server_settings(
    state: State<'_, AppState>,
    server_id: String,
) -> Result<ServerSettingsView, ApiError> {
    load(&state, &server_id, None).await
}
#[tauri::command]
pub async fn save_server_settings(
    state: State<'_, AppState>,
    server_id: String,
    fields: ServerSettingsFields,
    server_password: Option<String>,
) -> Result<ServerSettingsView, ApiError> {
    let settings = ServerSettings {
        server_password,
        ..fields.into()
    };
    load(&state, &server_id, Some(settings)).await
}
#[tauri::command]
pub async fn upload_server_icon(
    state: State<'_, AppState>,
    server_id: String,
    data: String,
) -> Result<String, ApiError> {
    if data.len() > (2 * 1024 * 1024_usize).div_ceil(3) * 4 {
        return Err(ApiError::new("icon", "Choose an image up to 2 MiB"));
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|_| ApiError::new("icon", "Invalid image data"))?;
    let server = parse_server_id(&server_id)?;
    let client = state
        .client(&server)
        .ok_or_else(|| ApiError::new("disconnected", "Server is disconnected"))?;
    let session = client.attachment_session().await.map_err(api_error)?;
    session
        .upload_server_icon(bytes)
        .await
        .map_err(settings_error)
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WelcomeView {
    revision: String,
    page: ss_client_core::welcome::Page,
    author: Option<String>,
    cover_image: Option<String>,
    change: Option<SettingsChangeView>,
    field_changes: Vec<SettingsFieldChangeView>,
}

#[tauri::command]
pub async fn welcome_page(
    state: State<'_, AppState>,
    server_id: String,
    update: Option<ss_client_core::welcome::Update>,
) -> Result<WelcomeView, ApiError> {
    let server = parse_server_id(&server_id)?;
    let client = state
        .client(&server)
        .ok_or_else(|| ApiError::new("disconnected", "Server is disconnected"))?;
    let session = client.attachment_session().await.map_err(api_error)?;
    let snapshot = session
        .welcome_page(update.as_ref())
        .await
        .map_err(settings_error)?;
    let cover_image = if let (Some(cover), Some(filename), Some(mime)) = (
        &snapshot.page.cover,
        &snapshot.cover_filename,
        &snapshot.cover_mime,
    ) {
        raster_preview(&session, &cover.id, filename, mime).await
    } else {
        None
    };
    Ok(WelcomeView {
        revision: snapshot.revision,
        page: snapshot.page,
        author: snapshot.author,
        cover_image,
        change: snapshot.change.map(Into::into),
        field_changes: snapshot.field_changes.into_iter().map(Into::into).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::settings_error;
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    async fn put(port: u16, client: reqwest::ClientBuilder) -> Result<(), ss_client_core::Error> {
        client
            .no_proxy()
            .build()?
            .put(format!("http://127.0.0.1:{port}/"))
            .body("{}")
            .send()
            .await?
            .error_for_status()?
            .bytes()
            .await?;
        Ok(())
    }

    /// Reads the request, sends `reply` and closes, or keeps the connection
    /// open without a word when there is none.
    async fn code(reply: Option<&'static str>) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = [0; 1024];
            assert!(stream.read(&mut request).await.unwrap() > 0);
            match reply {
                Some(reply) => stream.write_all(reply.as_bytes()).await.unwrap(),
                None => std::future::pending().await,
            }
        });
        let client = reqwest::Client::builder().timeout(Duration::from_millis(500));
        let error = put(port, client).await.unwrap_err();
        server.abort();
        settings_error(error).code
    }

    #[tokio::test]
    async fn only_a_request_without_an_answer_is_unanswered() {
        assert_eq!(code(None).await, "unanswered");
        assert_eq!(code(Some("")).await, "unanswered");
        assert_eq!(
            code(Some("HTTP/1.1 200 OK\r\ncontent-length: 9\r\n\r\n{")).await,
            "unanswered"
        );
        // Answered.
        assert_eq!(
            code(Some(
                "HTTP/1.1 500 Internal Server Error\r\ncontent-length: 0\r\n\r\n"
            ))
            .await,
            "client"
        );
    }

    #[tokio::test]
    async fn a_request_that_was_never_sent_is_a_plain_failure() {
        // Nothing listens on a port that was just given back.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let error = put(port, reqwest::Client::builder()).await.unwrap_err();
        assert_eq!(settings_error(error).code, "client");
        let refused = ss_client_core::Error::Protocol("Choose an image up to 2 MiB");
        assert_eq!(settings_error(refused).code, "client");
    }
}
