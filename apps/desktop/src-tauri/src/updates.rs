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
        let mut file = tempfile::NamedTempFile::new_in(parent).map_err(error)?;
        serde_json::to_writer(file.as_file_mut(), &self).map_err(error)?;
        file.as_file().sync_all().map_err(error)?;
        file.persist(path).map_err(error)?;
        Ok(())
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
    changes: watch::Sender<()>,
}

impl Feed {
    fn invalidate(&mut self) {
        self.offer = None;
        self.changes.send_replace(());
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
pub async fn install_update(
    app: AppHandle,
    pending: State<'_, Pending>,
    state: State<'_, AppState>,
) -> Result<(), ApiError> {
    let feed = pending.0.lock().await;
    let update = feed
        .offer
        .as_ref()
        .ok_or_else(|| error("Check for an update first."))?;
    // Keep joins and device checks out of the installation window.
    let _operation = state.operations.lock().await;
    let in_voice = state.voice.lock().await.is_some();
    require_idle_audio(in_voice, state.audio_test.lock().await.is_some())?;
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(error)?;
    app.restart();
}

fn require_idle_audio(in_voice: bool, testing: bool) -> Result<(), ApiError> {
    if in_voice || testing {
        return Err(error("Leave voice and stop audio tests before updating."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updates_require_leaving_voice_and_stopping_audio_tests() {
        require_idle_audio(false, false).unwrap();
        for (voice, test) in [(true, false), (false, true), (true, true)] {
            assert_eq!(
                require_idle_audio(voice, test).unwrap_err().message,
                "Leave voice and stop audio tests before updating."
            );
        }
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
        let first_check = feed.changes.subscribe();
        feed.invalidate();
        let next_check = feed.changes.subscribe();
        assert!(feed.offer.is_none());
        assert!(first_check.has_changed().unwrap());
        assert!(!next_check.has_changed().unwrap());
    }
}
