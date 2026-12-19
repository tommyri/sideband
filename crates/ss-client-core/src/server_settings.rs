//! Authenticated server profile editing through pinned HTTPS.
use crate::{Client, Error, http::read_bounded};
use serde::{Deserialize, Serialize};
/// Editable server profile. Revision is an opaque optimistic concurrency token.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerSettings {
    /// Display name.
    pub name: String,
    /// Public description.
    pub description: String,
    /// Icon attachment ULID, or no icon.
    pub icon_id: Option<String>,
    /// Public invitation logo opt-in.
    pub public_icon: bool,
    /// Member-only encrypted profile relay opt-in.
    pub profile_sync: bool,
    /// `invite`, `open` or `closed`.
    pub registration_mode: String,
    /// Optional and only available under Open registration.
    pub server_password_required: bool,
    /// Write-only replacement. Leave unset to retain the current password when enabled.
    #[serde(skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub server_password: Option<String>,
    /// Token returned by the last read.
    pub revision: String,
}
/// Profile and stored icon metadata.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerSettingsSnapshot {
    /// Editable values.
    #[serde(flatten)]
    pub settings: ServerSettings,
    /// Stored attachment filename.
    pub icon_filename: Option<String>,
    /// Sniffed image type.
    pub icon_mime: Option<String>,
    /// Author and time of the last change, when available.
    pub change: Option<ss_proto::v1::SettingsChange>,
    /// Latest known editor for each field with an audit record.
    pub field_changes: Vec<ss_proto::v1::SettingsFieldChange>,
}
async fn response(response: reqwest::Response, limit: usize) -> Result<Vec<u8>, Error> {
    match response.status().as_u16() {
        403 => return Err(Error::Protocol("Manage server permission is required")),
        409 => {
            return Err(Error::Server {
                code: ss_proto::v1::ErrorCode::Conflict.into(),
                message: "Settings changed on the server. Reload before saving.".into(),
                retry_after: None,
                min_version: None,
                max_version: None,
            });
        }
        400 | 413 => {
            return Err(Error::Protocol(
                "Check the submitted settings, links and image limits.",
            ));
        }
        _ => {}
    }
    read_bounded(response, limit).await
}
impl Client {
    /// Read manager-only settings over the authenticated connection.
    pub async fn server_settings(&self) -> Result<ServerSettingsSnapshot, Error> {
        self.http_session()?.server_settings().await
    }
    /// Save a revision-checked server profile.
    pub async fn save_server_settings(
        &self,
        settings: &ServerSettings,
    ) -> Result<ServerSettingsSnapshot, Error> {
        self.http_session()?.save_server_settings(settings).await
    }
    /// Upload an icon for a later settings save.
    pub async fn upload_server_icon(&self, bytes: Vec<u8>) -> Result<String, Error> {
        self.http_session()?.upload_server_icon(bytes).await
    }
}
impl crate::http::HttpSession {
    /// Read manager-only settings.
    pub async fn server_settings(&self) -> Result<ServerSettingsSnapshot, Error> {
        let session = self;
        let reply = session
            .http
            .get(
                session
                    .base
                    .join("api/v1/server/settings")
                    .expect("static URL"),
            )
            .bearer_auth(&session.token)
            .timeout(std::time::Duration::from_secs(10))
            .send()
            .await?;
        Ok(serde_json::from_slice(&response(reply, 32 * 1024).await?)?)
    }
    /// Save all fields atomically, only if the revision still matches.
    pub async fn save_server_settings(
        &self,
        settings: &ServerSettings,
    ) -> Result<ServerSettingsSnapshot, Error> {
        let session = self;
        let reply = session
            .http
            .put(
                session
                    .base
                    .join("api/v1/server/settings")
                    .expect("static URL"),
            )
            .bearer_auth(&session.token)
            .timeout(std::time::Duration::from_secs(10))
            .header("content-type", "application/json")
            .body(serde_json::to_vec(settings)?)
            .send()
            .await?;
        Ok(serde_json::from_slice(&response(reply, 32 * 1024).await?)?)
    }
    /// Upload a raster icon; it is not applied until settings are saved.
    pub async fn upload_server_icon(&self, bytes: Vec<u8>) -> Result<String, Error> {
        if bytes.is_empty() || bytes.len() > 2 * 1024 * 1024 {
            return Err(Error::Protocol("Choose an image up to 2 MiB"));
        }
        let session = self;
        let reply = session
            .http
            .post(session.base.join("api/v1/server/icon").expect("static URL"))
            .bearer_auth(&session.token)
            .header("content-type", "application/octet-stream")
            .body(bytes)
            .timeout(std::time::Duration::from_secs(30))
            .send()
            .await?;
        let uploaded: Uploaded = serde_json::from_slice(&response(reply, 32 * 1024).await?)?;
        let _ = uploaded
            .icon_id
            .parse::<ss_core::Id>()
            .map_err(|_| Error::Protocol("Invalid icon identifier"))?;
        Ok(uploaded.icon_id)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Uploaded {
    icon_id: String,
}
impl crate::http::HttpSession {
    /// Read the viewer's filtered Welcome page, or atomically publish/reset it.
    pub async fn welcome_page(
        &self,
        update: Option<&crate::welcome::Update>,
    ) -> Result<crate::welcome::Snapshot, Error> {
        let endpoint = self.base.join("api/v1/server/welcome").expect("static URL");
        let request = match update {
            None => self.http.get(endpoint),
            Some(input) => self
                .http
                .put(endpoint)
                .header("content-type", "application/json")
                .body(serde_json::to_vec(input)?),
        };
        let reply = request
            .bearer_auth(&self.token)
            .timeout(std::time::Duration::from_secs(10))
            .send()
            .await?;
        Ok(serde_json::from_slice(&response(reply, 128 * 1024).await?)?)
    }
}
