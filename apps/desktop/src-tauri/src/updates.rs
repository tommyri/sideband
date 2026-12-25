//! Only the release-pinned feed/key can supply updates. Installation is explicit.
use crate::{state::AppState, types::ApiError};
use serde::{Deserialize, Serialize};
use std::{fs, io::ErrorKind, path::Path};
use tauri::{AppHandle, State};
use tauri_plugin_updater::{Update, UpdaterExt};
use tokio::sync::{Mutex, watch};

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
    fn save(self, profile_path: &Path) -> Result<(), ApiError> {
        let path = profile_path.with_file_name("update-channel.json");
        let parent = path
            .parent()
            .ok_or_else(|| error("Missing app directory"))?;
        fs::create_dir_all(parent).map_err(error)?;
        let json = serde_json::to_vec(&self).map_err(error)?;
        crate::safe_write::replace(&path, &json).map_err(error)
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
    let mut feed = pending.0.lock().await;
    channel.save(&state.profile_path)?;
    feed.invalidate();
    Ok(())
}

#[derive(Default)]
pub struct Pending(Mutex<Feed>);

#[derive(Default)]
struct Feed {
    offer: Option<Update>,
    // Only Update::download can populate this, after signature verification.
    verified: Option<Vec<u8>>,
    changes: watch::Sender<()>,
}

impl Feed {
    fn invalidate(&mut self) {
        self.offer = None;
        self.verified = None;
        self.changes.send_replace(());
    }

    fn release(&self, version: &str) -> Result<&Update, ApiError> {
        self.offer
            .as_ref()
            .filter(|u| u.version == version)
            .ok_or_else(|| error("The update changed. Check for updates again."))
    }
}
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
    let (channel, mut changes) = {
        let mut feed = pending.0.lock().await;
        feed.invalidate();
        if !enabled() {
            return Ok(UpdateStatus {
                enabled: false,
                version: None,
                notes: None,
            });
        }
        (
            Channel::load(&state.profile_path)?,
            feed.changes.subscribe(),
        )
    };
    let updater = app
        .updater_builder()
        .pubkey(env!("SS_UPDATE_PUBLIC_KEY"))
        .endpoints(vec![
            channel
                .endpoint(env!("SS_UPDATE_ENDPOINT"))?
                .parse()
                .map_err(error)?,
        ])
        .map_err(error)?
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .map_err(error)?;
    let superseded = || error("A newer update check has started.");
    let update = tokio::select! {
        _ = changes.changed() => return Err(superseded()),
        result = updater.check() => result.map_err(error)?,
    };
    let mut feed = pending.0.lock().await;
    // A switch can finish between the HTTP response and this lock.
    if changes.has_changed().map_err(error)? {
        return Err(superseded());
    }
    let result = UpdateStatus {
        enabled: true,
        version: update.as_ref().map(|u| u.version.clone()),
        notes: update.as_ref().and_then(|u| u.body.clone()),
    };
    feed.offer = update;
    Ok(result)
}
#[tauri::command]
pub async fn download_update(pending: State<'_, Pending>, version: String) -> Result<(), ApiError> {
    // Never hold the audio/connection operation lock during network I/O.
    let mut feed = pending.0.lock().await;
    let update = feed.release(&version)?;
    if feed.verified.is_none() {
        feed.verified = Some(update.download(|_, _| {}, || {}).await.map_err(error)?);
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaveCall {
    server_id: String,
    channel_id: String,
}

/// The longest a restart waits for the voice server.
const LEAVE_LIMIT: std::time::Duration = std::time::Duration::from_secs(1);

// Called under operations. An idle install must never end a call that started
// during the download. A move to another room requires fresh consent too.
async fn prepare_restart(state: &AppState, leave: Option<&LeaveCall>) -> Result<(), ApiError> {
    if state.audio_test.in_progress().await {
        return Err(error("Stop the audio test before restarting."));
    }
    let client = {
        let voice = state.voice.lock().await;
        match (voice.as_ref(), leave) {
            (None, None) => return Ok(()),
            (Some(active), Some(call))
                if active.server.as_str() == call.server_id
                    && active.session.channel().to_string() == call.channel_id =>
            {
                state.client(&active.server)
            }
            _ => {
                return Err(error(
                    "Your voice room changed. Review the update and try again.",
                ));
            }
        }
    };
    crate::voice::stop(state, None).await;
    // The process can end without closing its connections, so give the server
    // a moment to hear about it. Its answer to a second leave, which changes
    // nothing, comes after the first.
    if let Some(client) = client {
        let told = client.leave_voice(ss_client_core::v1::LeaveVoice {});
        let _ = tokio::time::timeout(LEAVE_LIMIT, told).await;
    }
    Ok(())
}

#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    pending: State<'_, Pending>,
    state: State<'_, AppState>,
    version: String,
    leave: Option<LeaveCall>,
) -> Result<(), ApiError> {
    let feed = pending.0.lock().await;
    let update = feed.release(&version)?;
    let bytes = feed
        .verified
        .as_deref()
        .ok_or_else(|| error("Download the update first."))?;
    // A restart must not interrupt a profile that is being saved.
    let _write = state.profile_writes.lock().await;
    let _turn = state.joins.turn().await;
    let _operation = state.operations.lock().await;
    prepare_restart(&state, leave.as_ref()).await?;
    // The updater re-verifies the package. Windows can exit inside install().
    update.install(bytes).map_err(error)?;
    app.restart();
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) async fn confirm_voice_restart(state: &AppState, server: &str, channel_id: String) {
        let _operation = state.operations.lock().await;
        let mut call = LeaveCall {
            server_id: server.into(),
            channel_id: "another".into(),
        };
        assert!(prepare_restart(state, None).await.is_err());
        assert!(prepare_restart(state, Some(&call)).await.is_err());
        assert!(state.voice.lock().await.is_some());
        call.channel_id = channel_id;
        prepare_restart(state, Some(&call)).await.unwrap();
    }

    #[tokio::test]
    async fn restart_checks_the_current_call_and_preserves_device_tests() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::open(dir.path()).unwrap();
        prepare_restart(&state, None).await.unwrap();
        let previous_call = LeaveCall {
            server_id: "night".into(),
            channel_id: "room".into(),
        };
        assert!(prepare_restart(&state, Some(&previous_call)).await.is_err());
        let _test = state.audio_test.begin().await.unwrap();
        assert!(prepare_restart(&state, None).await.is_err());
        assert!(state.audio_test.in_progress().await);
    }

    #[test]
    fn channel_changes_only_the_release_tag() {
        for target in ["aarch64-apple-darwin", "x86_64-pc-windows-msvc"] {
            let endpoint = format!(
                "https://github.com/tommyri/sideband/releases/download/desktop-updates/{target}.json"
            );
            let alpha = Channel::Alpha.endpoint(&endpoint).unwrap();
            assert_eq!(
                alpha,
                endpoint.replace("desktop-updates", "desktop-alpha-updates")
            );
            assert_eq!(Channel::Testing.endpoint(&alpha).unwrap(), endpoint);
        }
        assert!(
            Channel::Alpha
                .endpoint("https://example.org/custom/file")
                .is_err()
        );
    }

    #[test]
    fn preferences_survive_reopening_and_belong_to_each_installation() {
        let root = tempfile::tempdir().unwrap();
        let mac = root.path().join("mac/profile.json");
        let pc = root.path().join("pc/profile.json");
        assert_eq!(Channel::load(&mac).unwrap(), Channel::packaged());
        Channel::Alpha.save(&mac).unwrap();
        assert_eq!(Channel::load(&pc).unwrap(), Channel::packaged());
        Channel::Testing.save(&pc).unwrap();
        assert_eq!(Channel::load(&mac).unwrap(), Channel::Alpha);
        assert_eq!(Channel::load(&pc).unwrap(), Channel::Testing);
        Channel::Testing.save(&mac).unwrap();
        assert_eq!(Channel::load(&mac).unwrap(), Channel::Testing);
    }

    #[test]
    fn older_and_equal_releases_are_skipped_and_switching_drops_the_offer() {
        use tauri::test::{mock_builder, mock_context, noop_assets};
        let mut context = mock_context(noop_assets());
        context.package_info_mut().version = "0.1.4-alpha.1".parse().unwrap();
        context
            .config_mut()
            .plugins
            .0
            .insert("updater".into(), serde_json::json!({"pubkey": ""}));
        let app = mock_builder()
            .plugin(tauri_plugin_updater::Builder::new().build())
            .build(context)
            .unwrap();
        let updater = app
            .updater_builder()
            .endpoints(vec!["https://example.test/feed.json".parse().unwrap()])
            .unwrap()
            .build()
            .unwrap();
        let offer = |version: &str| {
            updater.restore_update(serde_json::json!({
                "version": version, "url": "https://example.test/package", "signature": "fixture"
            })).unwrap()
        };
        assert!(offer("0.1.1").is_none());
        assert!(offer("0.1.4-alpha.1").is_none());
        assert!(offer("0.1.4").is_some());
        let mut feed = Feed {
            offer: offer("0.1.4-alpha.2"),
            ..Feed::default()
        };
        assert!(feed.offer.is_some());
        assert!(feed.release("0.1.4-alpha.3").is_err());
        feed.verified = Some(vec![1, 2, 3]);
        let first_check = feed.changes.subscribe();
        feed.invalidate();
        let next_check = feed.changes.subscribe();
        assert!(feed.offer.is_none());
        assert!(feed.verified.is_none());
        assert!(first_check.has_changed().unwrap());
        assert!(!next_check.has_changed().unwrap());
    }
}
