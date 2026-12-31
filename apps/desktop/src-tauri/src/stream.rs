//! Desktop-owned capture workers. Native frames never cross a thread or webview.
use crate::{
    commands::parse_server_id,
    state::{AppState, lock},
    types::ApiError,
};
mod identity;
pub(crate) mod preview;
pub mod privacy;
pub mod quality;
mod sound;
mod sources;
use serde::Serialize;
use sources::SourceView;
use ss_client_core::{
    authority::can_publish,
    media::{ScreenShareError, ScreenShareHandle},
    stats::Shared,
    v1,
};
use ss_core::Id;
#[cfg(test)]
use ss_core::Permissions;
use std::{
    collections::BTreeMap,
    future::Future,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tauri::{Manager, State};
use tokio::sync::{oneshot, watch};

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareView {
    id: String,
    sound: sound::Live,
    reason: Option<&'static str>,
    pause_origin: Option<privacy::PauseOrigin>,
    resume_sound: bool,
    resume_preset: Option<&'static str>,
    preview_error: Option<&'static str>,
    #[serde(skip)]
    preview: Option<preview::Target>,
    #[serde(skip)]
    consent: sound::Scope,
    #[serde(skip)]
    transition: Option<watch::Sender<bool>>,
    #[serde(skip)]
    kind: Option<ss_video::SourceKind>,
    display: bool,
    server: String,
    channel: String,
    source: String,
    state: String,
    viewers: u32,
    preset: &'static str,
    cursor: bool,
    fps: f64,
    bitrate: f64,
    limit: Option<&'static str>,
    quality: quality::Advice,
    /// Rendition diagnostics: whether the low rendition exists and is used.
    renditions: String,
    error: Option<String>,
    #[serde(skip)]
    encoder: ss_video::EncoderStats,
}
struct Active {
    /// Unlike [`ShareView::id`], the same through pauses and new sources.
    session: Id,
    stop: watch::Sender<bool>,
    status: Arc<Mutex<ShareView>>,
    privacy: tokio::sync::mpsc::Sender<privacy::Command>,
    changes: tokio::sync::mpsc::Sender<quality::Change>,
}
#[derive(Clone)]
struct Choice {
    source: ss_video::Source,
    identity: identity::Identity,
    quality: quality::Advice,
    audio: sound::Scope,
}

#[derive(Default)]
struct Picker {
    revision: u64,
    choices: BTreeMap<String, Choice>,
    last_check: Option<(String, Instant, Vec<quality::Attempt>)>,
}

impl Picker {
    fn begin(&mut self) -> u64 {
        self.revision = self.revision.wrapping_add(1);
        self.choices.clear();
        self.revision
    }

    fn finish(&mut self, revision: u64, choices: BTreeMap<String, Choice>) -> Result<(), ApiError> {
        // A closed picker can still be probing encoders when the next one opens.
        // Never let it invalidate the source IDs now visible to the user.
        if self.revision != revision {
            return Err(error("Refresh the source list."));
        }
        self.choices = choices;
        Ok(())
    }
}

/// See [`Sharing::recorded`].
pub(crate) struct RecordedShare {
    pub(crate) session: String,
    pub(crate) server: String,
    pub(crate) room: String,
    pub(crate) live: bool,
    pub(crate) source: Shared,
    pub(crate) viewers: u32,
}

#[derive(Default)]
pub struct Sharing {
    sources: Mutex<Picker>,
    active: Mutex<Option<Active>>,
    performance: quality::Performance,
    capabilities: quality::Capabilities,
}

impl Sharing {
    /// An unsuccessful picker has no active stream. Keep only the latest
    /// bounded set of check results for the diagnostics window on this server.
    pub(crate) fn encoder_checks(&self, server: &str) -> Vec<quality::Attempt> {
        let picker = lock(&self.sources);
        match &picker.last_check {
            Some((owner, at, attempts))
                if owner == server && at.elapsed() < Duration::from_secs(60) =>
            {
                attempts.clone()
            }
            _ => Vec::new(),
        }
    }

    /// Keep automatic message previews hidden throughout capture, including
    /// the permission prompt, paused source changes and worker teardown.
    pub(crate) fn broadcasting(&self) -> bool {
        lock(&self.active)
            .as_ref()
            .is_some_and(|active| lock(&active.status).state != "stopped")
    }

    /// The share as the member's own stats see it. Never its title.
    pub(crate) fn recorded(&self) -> Option<RecordedShare> {
        let active = lock(&self.active);
        let active = active.as_ref()?;
        let status = lock(&active.status);
        (!matches!(status.state.as_str(), "starting" | "stopped")).then(|| RecordedShare {
            session: active.session.to_string(),
            server: status.server.clone(),
            room: status.channel.clone(),
            live: status.state == "sharing",
            source: match status.kind {
                Some(ss_video::SourceKind::Display) => Shared::Screen,
                Some(ss_video::SourceKind::Window) => Shared::Window,
                Some(ss_video::SourceKind::Portal) | None => Shared::Unknown,
            },
            viewers: status.viewers,
        })
    }

    pub(crate) fn shortcut_target(&self) -> Option<String> {
        let active = lock(&self.active);
        let status = lock(&active.as_ref()?.status);
        (status.transition.is_none() && matches!(status.state.as_str(), "paused" | "sharing"))
            .then(|| status.id.clone())
    }

    /// The source title and capture errors may contain private document names.
    pub(crate) fn diagnostics(&self, server: &str) -> Option<serde_json::Value> {
        let active = lock(&self.active);
        let active = active.as_ref()?;
        let status = lock(&active.status);
        if status.server != server || status.state != "sharing" {
            return None;
        }
        let source = match status.kind.unwrap_or(ss_video::SourceKind::Window) {
            ss_video::SourceKind::Display => "Screen",
            ss_video::SourceKind::Window => "Window",
            ss_video::SourceKind::Portal => "System picker",
        };
        let encoder = &status.encoder;
        let preset = quality::parse(status.preset).ok()?;
        Some(serde_json::json!({
            "state":status.state,"source":source,"width":preset.width(),
            "height":preset.height(),"encoder":encoder.backend,"fps":encoder.fps,
            "bitrate":encoder.bitrate,"targetBitrate":encoder.target_bitrate,
            "renditions":status.renditions,"viewers":status.viewers,
        }))
    }
}
fn error(e: impl std::fmt::Display) -> ApiError {
    ApiError::new("screen_share", e.to_string())
}
// Construct and poll the !Send capture future on the same thread.
async fn native<T, F, Fut>(work: F) -> Result<T, ApiError>
where
    T: Send + 'static,
    F: FnOnce() -> Fut + Send + 'static,
    Fut: Future<Output = Result<T, ApiError>>,
{
    let (send, receive) = oneshot::channel();
    std::thread::Builder::new()
        .name("screen-source".into())
        .spawn(move || {
            let result = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(error)
                .and_then(|runtime| runtime.block_on(work()));
            let _ = send.send(result);
        })
        .map_err(error)?;
    receive.await.map_err(error)?
}
#[tauri::command]
pub async fn screen_sources(
    app: tauri::AppHandle,
    state: State<'_, Sharing>,
    server_id: String,
    refresh: bool,
    retry: Option<String>,
    previous_share: Option<String>,
) -> Result<Vec<SourceView>, ApiError> {
    let server = parse_server_id(&server_id)?;
    if let Some(id) = &previous_share {
        let active = lock(&state.active);
        let active = active
            .as_ref()
            .ok_or_else(|| error("The share has ended."))?;
        lock(&active.status).begin_switch(&server_id, id)?;
    }
    let (revision, previous) = {
        let mut picker = lock(&state.sources);
        let previous = retry
            .as_ref()
            .filter(|_| picker.last_check.as_ref().is_some_and(|c| c.0 == server_id))
            .and_then(|id| picker.choices.get(id))
            .cloned();
        (picker.begin(), previous)
    };
    let items = native(|| async { ss_video::list_sources().await.map_err(error) }).await;
    #[cfg(target_os = "macos")]
    if items.as_ref().map_or(true, Vec::is_empty)
        && !objc2_core_graphics::CGPreflightScreenCaptureAccess()
    {
        return Err(ApiError::new(
            "screen_recording",
            "Screen Recording access needed",
        ));
    }
    let (mut registry, mut views) = sources::prepare(&app, items?).await?;
    let mut prepared = BTreeMap::new();
    let consent = lock(&state.active).as_ref().and_then(|active| {
        let s = lock(&active.status);
        (s.server == server_id
            && previous_share.as_ref() == Some(&s.id)
            && s.state == "paused"
            && s.resume_sound)
            .then(|| s.consent.clone())
    });
    for view in &mut views {
        if let Some(source) = registry.remove(&view.id) {
            let audio = sound::Scope::resolve(&source);
            view.sound = audio.available();
            view.keep_sound = consent.as_ref().is_some_and(|prior| prior.same_app(&audio));
            prepared.insert(
                view.id.clone(),
                Choice {
                    identity: identity::Identity::bind(&source),
                    source,
                    quality: quality::Advice::default(),
                    audio,
                },
            );
        }
    }
    // Bind identity before the slow probe. A monitor unplugged during the
    // wait must not authorize whichever display later takes its index.
    let (checked, mut probes) = state
        .capabilities
        .check(refresh || retry.is_some(), quality::probe)
        .await?;
    let uplink = app
        .state::<AppState>()
        .client(&server)
        .and_then(|client| client.screen_share_handle().uplink_bps());
    state
        .performance
        .apply(&mut probes.available, &probes.attempts);
    for view in &mut views {
        if let Some(choice) = prepared.get_mut(&view.id) {
            // A retry can restore the chosen source only by its native identity,
            // never by its order, display name or window title.
            view.reselected = previous.as_ref().is_some_and(|prior| {
                prior.source.id == choice.source.id
                    && prior.source.kind == choice.source.kind
                    && prior.identity.unavailable(&choice.source).is_none()
                    && choice.identity.unavailable(&choice.source).is_none()
            });
            view.quality = quality::Advice::for_source(&choice.source, &probes, uplink);
            choice.quality.clone_from(&view.quality);
        }
    }
    let mut picker = lock(&state.sources);
    picker.finish(revision, prepared)?;
    picker.last_check = Some((server_id, checked, probes.attempts));
    Ok(views)
}

#[tauri::command]
pub async fn screen_preview(state: State<'_, Sharing>, source: String) -> Result<String, ApiError> {
    static SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
    let permit = SLOTS.acquire().await.map_err(error)?;
    let choice = lock(&state.sources)
        .choices
        .get(&source)
        .cloned()
        .ok_or_else(|| error("Refresh the source list."))?;
    let source = choice.source;
    if source.kind == ss_video::SourceKind::Portal {
        return Err(error(
            "The system picker previews sources when sharing starts.",
        ));
    }
    native(move || async move {
        let _permit = permit;
        if choice.identity.unavailable(&source).is_some() {
            return Err(error("Refresh the source list."));
        }
        let preview = tokio::time::timeout(Duration::from_secs(8), ss_video::thumbnail(&source))
            .await
            .map_err(error)?
            .map_err(error)?;
        sources::preview_url(preview)
    })
    .await
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackView {
    paused: bool,
    track: u32,
    user: String,
    channel: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    can_share: bool,
    tracks: Vec<TrackView>,
    share: Option<ShareView>,
    watching: Vec<crate::viewer::Watching>,
}
#[tauri::command]
pub async fn screen_snapshot(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    server_id: String,
) -> Result<Snapshot, ApiError> {
    let server = parse_server_id(&server_id)?;
    let store = state
        .clients()
        .get(&server)
        .ok_or_else(|| error("Server disconnected"))?
        .state();
    let active = state.voice.lock().await;
    let channel = active
        .as_ref()
        .filter(|v| v.server == server)
        .map(|v| (v.session.channel(), v.connection()));
    drop(active);
    let snapshot = store.read();
    let can_share =
        channel.is_some_and(|(channel, connection)| can_publish(&snapshot, channel, connection));
    let tracks = snapshot
        .tracks
        .values()
        .filter(|t| t.kind == v1::TrackKind::Screen as i32)
        .filter_map(|t| {
            Some(TrackView {
                track: t.track_id,
                paused: t.media_id == 0,
                user: Id::try_from(t.user_id.as_ref()).ok()?.to_string(),
                channel: Id::try_from(t.channel_id.as_ref()).ok()?.to_string(),
            })
        })
        .collect();
    let share = lock(&app.state::<Sharing>().active)
        .as_ref()
        .map(|s| lock(&s.status).clone());
    drop(snapshot);
    let watching = app.state::<crate::viewer::Viewers>().watching(&server_id);
    Ok(Snapshot {
        can_share,
        tracks,
        share,
        watching,
    })
}
/// One screen share on its own thread: capture, encode and publish until
/// stopped, or until the user leaves the call or loses permission.
struct Publisher {
    app: tauri::AppHandle,
    handle: ScreenShareHandle,
    store: ss_client_core::StateStore,
    server: ss_net::pins::ServerId,
    channel: Id,
    connection: Id,
    initial: privacy::Selection,
    status: Arc<Mutex<ShareView>>,
}
impl Publisher {
    fn run(
        self,
        stopped: watch::Receiver<bool>,
        started: oneshot::Sender<Result<(), String>>,
        changes: tokio::sync::mpsc::Receiver<quality::Change>,
        privacy: tokio::sync::mpsc::Receiver<privacy::Command>,
    ) {
        let mut started = Some(started);
        let status = self.status.clone();
        let app = self.app.clone();
        let result = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())
            .and_then(|runtime| {
                runtime.block_on(self.share(stopped, &mut started, changes, privacy))
            });
        let mut status = lock(&status);
        app.state::<AppState>()
            .diagnostics
            .record(if result.is_ok() {
                "Screen sharing stopped"
            } else {
                "Screen sharing interrupted"
            });
        status.state = "stopped".into();
        status.viewers = 0;
        if let Some(pending) = started {
            let _ = pending.send(Err(result
                .err()
                .unwrap_or_else(|| "Screen sharing was cancelled.".into())));
        } else {
            status.error = result.err();
        }
    }

    async fn share(
        self,
        mut stopped: watch::Receiver<bool>,
        started: &mut Option<oneshot::Sender<Result<(), String>>>,
        changes: tokio::sync::mpsc::Receiver<quality::Change>,
        privacy: tokio::sync::mpsc::Receiver<privacy::Command>,
    ) -> Result<(), String> {
        let result = tokio::select! {
            biased;
            _ = stopped.changed() => Ok(()),
            () = self.invalidated() => Ok(()),
            result = self.publish(started, changes, privacy) => result,
        };
        // A canceled startup may already have queued StartStream.
        // This ordered, generation-bound stop also covers that race.
        let _ = tokio::time::timeout(
            Duration::from_secs(2),
            self.handle.stop_stream(v1::StopStream {}),
        )
        .await;
        result
    }

    /// Watch membership independently of frame delivery, including while a
    /// portal or permission dialog is still open.
    async fn invalidated(&self) {
        loop {
            tokio::time::sleep(Duration::from_millis(100)).await;
            let state = self.app.state::<AppState>();
            let voice = state.voice.lock().await;
            let permitted = can_publish(&self.store.read(), self.channel, self.connection);
            let joined = voice
                .as_ref()
                .is_some_and(|v| v.server == self.server && v.session.channel() == self.channel);
            if !self.handle.valid() || !permitted || !joined {
                break;
            }
        }
    }
}
/// One line for the share status: the low rendition's state, and the full
/// rendition's bitrate when sender-wide adaptation has lowered it.
fn renditions(stats: &ss_video::EncoderStats, low_viewers: u32) -> String {
    let low = match &stats.low {
        ss_video::LowState::Off => "one rendition".to_owned(),
        ss_video::LowState::Unavailable(_) => {
            "one rendition (no second hardware encoder)".to_owned()
        }
        ss_video::LowState::Idle => "low rendition ready".to_owned(),
        ss_video::LowState::Encoding => format!("{low_viewers} on low rendition"),
    };
    let tenths = stats.target_bitrate / 100_000;
    format!("{low} · {}.{} Mb/s", tenths / 10, tenths % 10)
}

#[tauri::command]
pub async fn start_screen_share(
    app: tauri::AppHandle,
    server_id: String,
    channel_id: String,
    source: String,
    preset: String,
    cursor: bool,
    sound: bool,
) -> Result<(), ApiError> {
    let state = app.state::<AppState>();
    let server = parse_server_id(&server_id)?;
    let channel: Id = channel_id.parse().map_err(error)?;
    let connection = {
        let voice = state.voice.lock().await;
        voice
            .as_ref()
            .filter(|v| v.server == server && v.session.channel() == channel)
            .map(crate::voice::ActiveVoice::connection)
            .ok_or_else(|| error("Join this voice channel before sharing."))?
    };
    let (handle, store) = {
        let client = state
            .client(&server)
            .ok_or_else(|| error("Server disconnected"))?;
        if !can_publish(&client.state().read(), channel, connection) {
            return Err(error(
                "Join this voice channel with STREAM permission before sharing.",
            ));
        }
        (client.screen_share_handle(), client.state())
    };
    let preset = quality::parse(&preset)?;
    let sharing = app.state::<Sharing>();
    let initial = privacy::Selection::from_picker(&sharing, &source, preset, cursor, sound)?;
    let source = &initial.config.source;
    let (started, ready) = oneshot::channel();
    {
        let mut active = lock(&sharing.active);
        if active.as_ref().is_some_and(|a| !a.stop.is_closed()) {
            return Err(error("Stop the current screen share first."));
        }
        let (stop, stopped) = watch::channel(false);
        let status = Arc::new(Mutex::new(ShareView {
            id: Id::generate().to_string(),
            display: source.kind == ss_video::SourceKind::Display,
            server: server_id,
            channel: channel_id,
            source: source.app.clone().unwrap_or_else(|| source.label.clone()),
            preset: quality::name(preset),
            cursor,
            quality: initial.quality.clone(),
            kind: Some(source.kind),
            state: "starting".into(),
            ..Default::default()
        }));
        let (privacy, actions) = tokio::sync::mpsc::channel(1);
        let (changes, receive) = tokio::sync::mpsc::channel(1);
        let worker = Publisher {
            app: app.clone(),
            handle,
            store,
            server,
            channel,
            connection,
            initial,
            status: status.clone(),
        };
        *active = Some(Active {
            session: Id::generate(),
            stop,
            status: status.clone(),
            privacy,
            changes,
        });
        drop(active);
        // Other notification paths must already see broadcasting() before
        // dismissing existing alerts. No capture starts until both gates hold.
        crate::notifications::hide_message_alerts(&app);
        std::thread::Builder::new()
            .name("screen-publisher".into())
            .spawn(move || worker.run(stopped, started, receive, actions))
            .map_err(|e| {
                lock(&status).state = "stopped".into();
                error(e)
            })?;
    }
    // First wait for native capture (including any portal consent) and
    // server acceptance. Only then should the picker remember preferences.
    ready.await.map_err(error)?.map_err(error)
}
#[tauri::command]
pub async fn stop_share_sound(state: State<'_, Sharing>, id: String) -> Result<(), ApiError> {
    // A delayed click from the previous share cannot silence its successor.
    let sound = lock(&state.active)
        .as_ref()
        .and_then(|active| {
            let mut status = lock(&active.status);
            (status.id == id && status.state == "sharing").then(|| {
                status.consent = sound::Scope::VideoOnly;
                status.sound.clone()
            })
        })
        .ok_or_else(|| error("The share has ended."))?;
    // Release native resources off the UI thread and outside both locks.
    tokio::task::spawn_blocking(move || sound.stop())
        .await
        .map_err(error)
}

#[tauri::command]
#[allow(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command arguments by value"
)]
pub fn stop_screen_share(state: State<'_, Sharing>) {
    if let Some(active) = lock(&state.active).as_ref() {
        let mut status = lock(&active.status);
        if status.state != "stopped" {
            status.state = "stopping".into();
            let _ = active.stop.send(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_encoder_checks_are_scoped_to_the_server_and_last_minute() {
        let sharing = Sharing::default();
        let attempt = quality::Attempt::from(ss_video::EncoderProbe {
            preset: ss_video::Preset::Hd30,
            hardware: true,
            result: ss_video::ProbeResult::Timeout,
            elapsed: Duration::from_secs(2),
        });
        lock(&sharing.sources).last_check = Some(("private".into(), Instant::now(), vec![attempt]));
        assert!(sharing.encoder_checks("other").is_empty());
        assert!(sharing.diagnostics("private").is_none());
        let exported = serde_json::to_value(sharing.encoder_checks("private")).unwrap();
        assert_eq!(
            exported,
            serde_json::json!([{
                "preset": "720p30", "backend": "hardware", "result": "timeout", "elapsedMs": 2000
            }])
        );
        lock(&sharing.sources).last_check.as_mut().unwrap().1 -= Duration::from_secs(61);
        assert!(sharing.encoder_checks("private").is_empty());
    }

    #[test]
    fn late_picker_results_cannot_invalidate_the_next_selection() {
        let mut picker = Picker::default();
        let stale = picker.begin();
        let fresh = picker.begin();
        let choice = Choice {
            source: ss_video::Source {
                id: "portal".into(),
                kind: ss_video::SourceKind::Portal,
                label: "System picker".into(),
                width: 0,
                height: 0,
                app: None,
            },
            identity: identity::Identity::Portal,
            audio: sound::Scope::VideoOnly,
            quality: quality::Advice::default(),
        };
        picker
            .finish(fresh, BTreeMap::from([("fresh".into(), choice)]))
            .unwrap();
        assert!(picker.finish(stale, BTreeMap::new()).is_err());
        assert!(picker.choices.contains_key("fresh"));
        picker.begin();
        assert!(picker.choices.is_empty());
    }

    #[test]
    fn notification_privacy_lasts_through_pause_and_worker_teardown() {
        let sharing = Sharing::default();
        assert!(!sharing.broadcasting());
        let status = Arc::new(Mutex::new(ShareView::default()));
        *lock(&sharing.active) = Some(Active {
            session: Id::generate(),
            stop: watch::channel(false).0,
            status: status.clone(),
            privacy: tokio::sync::mpsc::channel(1).0,
            changes: tokio::sync::mpsc::channel(1).0,
        });
        for state in ["starting", "sharing", "paused", "sharing", "stopping"] {
            lock(&status).state = state.into();
            assert!(sharing.broadcasting(), "{state}");
        }
        // Pausing gives the preview a new ID. For stats it is one share.
        lock(&status).state = "sharing".into();
        let before = sharing.recorded().unwrap();
        lock(&status).paused(None);
        let paused = sharing.recorded().unwrap();
        assert_eq!(before.session, paused.session);
        assert!(before.live && !paused.live);
        lock(&status).state = "stopped".into();
        assert!(!sharing.broadcasting());
        assert!(sharing.recorded().is_none());
    }

    #[test]
    fn sender_diagnostics_never_export_capture_names_or_errors() {
        let sharing = Sharing::default();
        let (stop, _rx) = watch::channel(false);
        let status = ShareView {
            server: "private host".into(),
            preset: "1080p30",
            channel: "private channel".into(),
            source: "private window title".into(),
            error: Some("private capture error".into()),
            state: "sharing".into(),
            encoder: ss_video::EncoderStats {
                low: ss_video::LowState::Unavailable("private driver error".into()),
                bitrate: 3_000_000.,
                ..Default::default()
            },
            ..Default::default()
        };
        *lock(&sharing.active) = Some(Active {
            session: Id::generate(),
            stop,
            status: Arc::new(Mutex::new(status)),
            privacy: tokio::sync::mpsc::channel(1).0,
            changes: tokio::sync::mpsc::channel(1).0,
        });
        assert!(sharing.diagnostics("other").is_none());
        let sender = sharing.diagnostics("private host").unwrap();
        assert!(!sender.to_string().contains("private"));
        assert_eq!(sender["width"], 1920);
        assert_eq!(sender["source"], "Window");
        assert_eq!(sender["bitrate"], 3_000_000.);
    }
    #[test]
    fn capture_requires_live_membership_and_permissions_for_the_exact_connection() {
        let channel = Id::generate();
        let connection = Id::generate();
        let mut state = ss_client_core::State {
            connection: ss_client_core::ConnectionState::Connected,
            ..Default::default()
        };
        state.channels.insert(
            channel,
            v1::Channel {
                effective_permissions: Some(
                    (Permissions::STREAM | Permissions::CONNECT | Permissions::VIEW_CHANNEL).bits(),
                ),
                ..Default::default()
            },
        );
        state.voice_states.insert(
            connection,
            v1::VoiceState {
                channel_id: Some(channel.as_bytes().to_vec().into()),
                ..Default::default()
            },
        );
        assert!(can_publish(&state, channel, connection));
        assert!(!can_publish(&state, channel, Id::generate()));
        state.voice_states.get_mut(&connection).unwrap().channel_id =
            Some(Id::generate().as_bytes().to_vec().into());
        assert!(!can_publish(&state, channel, connection));
        state.voice_states.get_mut(&connection).unwrap().channel_id =
            Some(channel.as_bytes().to_vec().into());
        state
            .channels
            .get_mut(&channel)
            .unwrap()
            .effective_permissions = Some(Permissions::CONNECT.bits());
        assert!(!can_publish(&state, channel, connection));
    }
}
