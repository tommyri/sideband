//! Only the release-pinned feed/key can supply updates. Installation is explicit.
use crate::{state::AppState, types::ApiError};
use serde::{Deserialize, Serialize};
use std::{fs, io::ErrorKind, path::Path};
use tauri::{AppHandle, State};
use tauri_plugin_updater::{Update, UpdaterExt};
use tokio::sync::Mutex;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    Testing,
    Alpha,
}

impl Channel {
    fn tag(self) -> &'static str {
        match self {
            Self::Testing => "desktop-updates",
            Self::Alpha => "desktop-alpha-updates",
        }
    }
    fn packaged() -> Self {
        if crate::build_identity::alpha() {
            Self::Alpha
        } else {
            Self::Testing
        }
    }
    fn load(path: &Path) -> Result<Self, ApiError> {
        match fs::File::open(path.with_file_name("update-channel.json")) {
            Ok(file) => serde_json::from_reader(file).map_err(error),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Self::packaged()),
            Err(e) => Err(error(e)),
        }
    }
    fn endpoint(self, pinned: &str) -> Result<String, ApiError> {
        let (prefix, file) = pinned
            .rsplit_once('/')
            .ok_or_else(|| error("Missing update feed"))?;
        let (base, feed) = prefix
            .rsplit_once('/')
            .ok_or_else(|| error("Missing update channel"))?;
        if !pinned.starts_with("https://")
            || ![Self::Testing.tag(), Self::Alpha.tag()].contains(&feed)
            || file.is_empty()
        {
            return Err(error("This build does not have a selectable update feed."));
        }
        Ok(format!("{base}/{}/{file}", self.tag()))
    }
}

#[tauri::command]
pub async fn get_update_channel(state: State<'_, AppState>) -> Result<Channel, ApiError> {
    let path = state.profile_path.clone();
    tokio::task::spawn_blocking(move || Channel::load(&path))
        .await
        .map_err(error)?
}

#[tauri::command]
pub async fn set_update_channel(
    state: State<'_, AppState>,
    pending: State<'_, Pending>,
    channel: Channel,
) -> Result<(), ApiError> {
    let mut slot = pending.0.lock().await;
    let path = state.profile_path.with_file_name("update-channel.json");
    let parent = path
        .parent()
        .ok_or_else(|| error("Missing app directory"))?;
    fs::create_dir_all(parent).map_err(error)?;
    let mut file = tempfile::NamedTempFile::new_in(parent).map_err(error)?;
    serde_json::to_writer(file.as_file_mut(), &channel).map_err(error)?;
    file.as_file().sync_all().map_err(error)?;
    file.persist(path).map_err(error)?;
    *slot = None;
    Ok(())
}

#[derive(Default)]
pub struct Pending(Mutex<Option<Update>>);
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    enabled: bool,
    version: Option<String>,
    notes: Option<String>,
}
pub(super) fn enabled() -> bool {
    !env!("SS_UPDATE_PUBLIC_KEY").is_empty()
        && env!("SS_UPDATE_ENDPOINT").starts_with("https://")
        && (!cfg!(target_os = "linux") || std::env::var_os("APPIMAGE").is_some())
}
fn error(e: impl std::fmt::Display) -> ApiError {
    ApiError::new("update", e.to_string())
}
#[tauri::command]
pub async fn check_update(
    app: AppHandle,
    state: State<'_, AppState>,
    pending: State<'_, Pending>,
) -> Result<UpdateStatus, ApiError> {
    let mut slot = pending.0.lock().await;
    *slot = None;
    if !enabled() {
        return Ok(UpdateStatus {
            enabled: false,
            version: None,
            notes: None,
        });
    }
    let update = app
        .updater_builder()
        .pubkey(env!("SS_UPDATE_PUBLIC_KEY"))
        .endpoints(vec![
            Channel::load(&state.profile_path)?
                .endpoint(env!("SS_UPDATE_ENDPOINT"))?
                .parse()
                .map_err(error)?,
        ])
        .map_err(error)?
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .map_err(error)?
        .check()
        .await
        .map_err(error)?;
    let result = UpdateStatus {
        enabled: true,
        version: update.as_ref().map(|u| u.version.clone()),
        notes: update.as_ref().and_then(|u| u.body.clone()),
    };
    *slot = update;
    Ok(result)
}
#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    pending: State<'_, Pending>,
    state: State<'_, AppState>,
) -> Result<(), ApiError> {
    let slot = pending.0.lock().await;
    let update = slot
        .as_ref()
        .ok_or_else(|| error("Check for an update first."))?;
    // Prevent new calls/device tests while installing; don't interrupt an existing call.
    let _operation = state.operations.lock().await;
    if state.voice.lock().await.is_some() || state.audio_test.lock().await.is_some() {
        return Err(error(
            "Leave your voice call and stop audio tests before updating.",
        ));
    }
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(error)?;
    app.restart();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_changes_only_the_release_tag() {
        let endpoint = "https://github.com/tommyri/sideband/releases/download/desktop-updates/aarch64-apple-darwin.json";
        let alpha = Channel::Alpha.endpoint(endpoint).unwrap();
        assert_eq!(
            alpha,
            endpoint.replace("desktop-updates", "desktop-alpha-updates")
        );
        assert_eq!(Channel::Testing.endpoint(&alpha).unwrap(), endpoint);
        assert!(
            Channel::Alpha
                .endpoint("https://example.org/custom/file")
                .is_err()
        );
    }
}
