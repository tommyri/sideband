//! Desktop-owned capture workers. Native frames never cross a thread or webview.
use crate::{
    commands::parse_server_id,
    state::{AppState, lock},
    types::ApiError,
};
pub mod quality;
mod sound;
mod sources;
use serde::Serialize;
use sources::SourceView;
use ss_client_core::{
    authority::can_publish,
    media::{ScreenShareError, ScreenShareHandle},
    v1,
};
use ss_core::Id;
#[cfg(test)]
use ss_core::Permissions;
use std::{
    collections::BTreeMap,
    future::Future,
    sync::{Arc, Mutex},
    time::Duration,
};
use tauri::{Manager, State};
use tokio::sync::{oneshot, watch};

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareView {
    id: String,
    sound: sound::Live,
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
    stop: watch::Sender<bool>,
    status: Arc<Mutex<ShareView>>,
    source: ss_video::SourceKind,
    changes: tokio::sync::mpsc::Sender<quality::Change>,
}
#[derive(Clone)]
struct Choice {
    source: ss_video::Source,
    quality: quality::Advice,
    audio: sound::Scope,
}
#[derive(Default)]
pub struct Sharing {
    sources: Mutex<BTreeMap<String, Choice>>,
    active: Mutex<Option<Active>>,
    performance: quality::Performance,
}

impl Sharing {
    /// The source title and capture errors may contain private document names.
    pub(crate) fn diagnostics(&self, server: &str) -> Option<serde_json::Value> {
        let active = lock(&self.active);
        let active = active.as_ref()?;
        let status = lock(&active.status);
        if status.server != server || status.state != "sharing" {
            return None;
        }
        let source = match active.source {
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
) -> Result<Vec<SourceView>, ApiError> {
    let server = parse_server_id(&server_id)?;
    let uplink = app
        .state::<AppState>()
        .client(&server)
        .and_then(|client| client.screen_share_handle().uplink_bps());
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
    let mut available = quality::probe().await?;
    state.performance.apply(&mut available);
    let mut prepared = BTreeMap::new();
    for view in &mut views {
        if let Some(source) = registry.remove(&view.id) {
            view.quality = quality::Advice::for_source(&source, &available, uplink);
            let audio = sound::Scope::resolve(&source);
            view.sound = audio.available();
            prepared.insert(
                view.id.clone(),
                Choice {
                    source,
                    quality: view.quality.clone(),
                    audio,
                },
            );
        }
    }
    *lock(&state.sources) = prepared;
    Ok(views)
}

#[tauri::command]
pub async fn screen_preview(state: State<'_, Sharing>, source: String) -> Result<String, ApiError> {
    static SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
    let permit = SLOTS.acquire().await.map_err(error)?;
    let source = lock(&state.sources)
        .get(&source)
        .map(|choice| choice.source.clone())
        .ok_or_else(|| error("Refresh the source list."))?;
    if source.kind == ss_video::SourceKind::Portal {
        return Err(error(
            "The system picker previews sources when sharing starts.",
        ));
    }
    native(move || async move {
        let _permit = permit;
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
    config: ss_video::PublisherConfig,
    audio: sound::Scope,
    status: Arc<Mutex<ShareView>>,
}
impl Publisher {
    fn run(
        self,
        stopped: watch::Receiver<bool>,
        started: oneshot::Sender<Result<(), String>>,
        changes: tokio::sync::mpsc::Receiver<quality::Change>,
    ) {
        let mut started = Some(started);
        let status = self.status.clone();
        let app = self.app.clone();
        let result = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())
            .and_then(|runtime| runtime.block_on(self.share(stopped, &mut started, changes)));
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
    ) -> Result<(), String> {
        let result = tokio::select! {
            result = self.publish(started, changes) => result,
            _ = stopped.changed() => Ok(()),
            () = self.invalidated() => Ok(()),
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

    async fn publish(
        &self,
        started: &mut Option<oneshot::Sender<Result<(), String>>>,
        mut changes: tokio::sync::mpsc::Receiver<quality::Change>,
    ) -> Result<(), String> {
        let mut session = self
            .audio
            .start(self.handle.clone(), self.config.clone())
            .await
            .map_err(|e| e.to_string())?;
        // A working encoder and a successful announcement are both required
        // before the picker can remember this choice.
        while session.stats().frames == 0 {
            session.publish_next().await.map_err(|e| e.to_string())?;
        }
        {
            let mut status = lock(&self.status);
            status.sound = sound::Live::attach(&session);
            status.state = "sharing".into();
            status.encoder = session.stats();
            status.renditions = renditions(&status.encoder, session.low_viewers());
        }
        self.app
            .state::<AppState>()
            .diagnostics
            .record("Screen sharing started");
        if let Some(pending) = started.take() {
            let _ = pending.send(Ok(()));
        }
        let mut meter = quality::Meter::new();
        let sharing = self.app.state::<Sharing>();
        loop {
            tokio::select! {
                Some(change) = changes.recv() => {
                    let result = session.change_quality(change.preset).await;
                    if let Err(error @ (ScreenShareError::Stream(_)
                        | ScreenShareError::Reconnected
                        | ScreenShareError::Video(ss_video::Error::SourceEnded))) = &result
                    {
                        // There is no live share to fall back to.
                        return Err(error.to_string());
                    }
                    if result.is_ok() {
                        meter = quality::Meter::new();
                        let mut status = lock(&self.status);
                        status.preset = quality::name(change.preset);
                        status.fps = 0.;
                        status.bitrate = 0.;
                        status.limit = None;
                    }
                    let _ = change.done.send(result.map_err(|e|e.to_string()));
                }
                frame = session.read_picture() => {
                    session.publish_picture(frame.map_err(|e|e.to_string())?).await.map_err(|e|e.to_string())?;
                }
            }
            let mut status = lock(&self.status);
            status.viewers = session.subscriber_hint().viewer_count;
            status.encoder = session.stats();
            meter.sample(&mut status, session.rate_reason(), &sharing.performance);
            status.renditions = renditions(&status.encoder, session.low_viewers());
        }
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
    let Choice {
        source,
        quality,
        audio,
    } = lock(&sharing.sources)
        .get(&source)
        .cloned()
        .ok_or_else(|| error("Refresh the source list."))?;
    if !quality.available.contains(&quality::name(preset)) {
        return Err(error("That quality is unavailable."));
    }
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
            quality,
            state: "starting".into(),
            ..Default::default()
        }));
        let kind = source.kind;
        let (changes, receive) = tokio::sync::mpsc::channel(1);
        let worker = Publisher {
            app: app.clone(),
            handle,
            store,
            server,
            channel,
            connection,
            audio: if sound {
                audio
            } else {
                sound::Scope::default()
            },
            config: ss_video::PublisherConfig {
                source,
                preset,
                cursor,
                hardware_only: false,
                low: ss_video::LowRendition::Auto,
            },
            status: status.clone(),
        };
        std::thread::Builder::new()
            .name("screen-publisher".into())
            .spawn(move || worker.run(stopped, started, receive))
            .map_err(error)?;
        *active = Some(Active {
            stop,
            status,
            source: kind,
            changes,
        });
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
            let status = lock(&active.status);
            (status.id == id && status.state == "sharing").then(|| status.sound.clone())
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
            stop,
            status: Arc::new(Mutex::new(status)),
            source: ss_video::SourceKind::Window,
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
