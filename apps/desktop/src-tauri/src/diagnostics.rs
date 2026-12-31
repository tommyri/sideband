//! Export-safe measurements. Private display text never enters the exportable
//! snapshot or the history on disk.
mod history;
mod storage;

use crate::{
    state::{AppState, lock},
    stream::Sharing,
    types::ApiError,
    viewer::Viewers,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ss_client_core::{
    Client, ClientEvent, ConnectionState, DeviceDirection, DeviceRoute, VoiceDeviceState,
    VoiceStats,
};
use std::{
    borrow::Cow,
    path::Path,
    sync::{Arc, Mutex},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder, Window};
use tauri_plugin_opener::OpenerExt;

// Messages that `notable` recognizes again.
const RESTORED: &str = "Connection restored";
const INTERRUPTED: &str = "Connection interrupted";
const CONNECTION_FAILED: &str = "Connection failed";
const PERMISSION_DENIED: &str = "Microphone permission denied";
const SILENT: &str = "Silent microphone input";
const REMOVED: &str = "Session removed";
pub(crate) const SETTINGS_DAMAGED: &str = "Audio and shortcut settings damaged, defaults in use";
pub(crate) const SETTINGS_NOT_SET_ASIDE: &str = "Damaged settings could not be set aside";
pub(crate) const SETTINGS_UNREADABLE: &str = "Audio and shortcut settings could not be read";
pub(crate) const VOICE_LEFT: &str = "Voice disconnected";
const STARTED: &str = "App started, ";
const FAILED: &str = " failed: ";
const MISSING: &str = "not open, retrying";
const ROUTES: &str = "; audio output ";

/// Which events a short report lists: problems, and the recovery from one.
/// The same recovery messages also follow a normal join or connection.
fn notable(events: &[Event]) -> Vec<bool> {
    let (mut offline, mut silent) = (false, false);
    let check = |event: &Event| match &*event.message {
        INTERRUPTED | CONNECTION_FAILED => {
            offline = true;
            true
        }
        RESTORED => std::mem::take(&mut offline),
        PERMISSION_DENIED => {
            silent = true;
            true
        }
        SILENT | REMOVED | SETTINGS_DAMAGED | SETTINGS_NOT_SET_ASIDE | SETTINGS_UNREADABLE => true,
        VOICE_LEFT => {
            silent = false;
            false
        }
        message if message.starts_with(STARTED) => {
            (offline, silent) = (false, false);
            false
        }
        message if message.contains(FAILED) => {
            silent = true;
            true
        }
        // A failed stream was already listed when it failed.
        message if message.contains(ROUTES) => {
            !message.contains(MISSING) && std::mem::take(&mut silent)
        }
        _ => false,
    };
    events.iter().map(check).collect()
}

/// Events the live window lists. The history keeps more.
const LOG_LIMIT: usize = 64;

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Event {
    at_ms: u64,
    at_seconds: u64,
    message: Cow<'static, str>,
}

fn now_ms() -> u64 {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH);
    u64::try_from(elapsed.unwrap_or_default().as_millis()).unwrap_or(u64::MAX)
}

pub(crate) struct Diagnostics {
    started: Instant,
    started_ms: u64,
    history: history::History,
    storage: Mutex<storage::Cache>,
    selected: Mutex<Option<String>>,
    opening: tokio::sync::Mutex<ReportWindow>,
}

#[derive(Default)]
struct ReportWindow {
    opened_for_help: bool,
    pending: bool,
}

impl Diagnostics {
    pub(crate) fn new() -> Self {
        let log = Self {
            started: Instant::now(),
            started_ms: now_ms(),
            history: history::History::default(),
            storage: Mutex::default(),
            selected: Mutex::default(),
            opening: tokio::sync::Mutex::default(),
        };
        // The history can span an update.
        log.log(format!("{STARTED}{}", crate::build_identity::short()).into());
        log
    }

    /// Only fixed strings belong in the support log. Never log user-provided
    /// values, raw events, error details, keys, messages or device names.
    pub(crate) fn record(&self, message: &'static str) {
        self.log(message.into());
    }

    /// `message` must be made of fixed strings alone; see [`Self::record`].
    fn log(&self, message: Cow<'static, str>) {
        self.history.event(Event {
            at_ms: now_ms(),
            at_seconds: self.started.elapsed().as_secs(),
            message,
        });
    }

    /// Continue the history of earlier runs, kept in `folder`.
    pub(crate) fn restore(&self, folder: &Path) {
        self.history.restore(folder);
    }

    /// Write what is not on disk yet. Blocks.
    pub(crate) fn save(&self) {
        self.history.save();
    }

    pub(crate) fn observe(&self, event: &ClientEvent) {
        let message = match event {
            ClientEvent::Connection(status) => match status {
                ConnectionState::Disconnected => "Server disconnected",
                ConnectionState::Connecting => "Connecting to server",
                ConnectionState::Connected => RESTORED,
                // One line per outage. Every retry of a long one would push
                // the hours before it out of the history.
                ConnectionState::Reconnecting { attempt, .. } if *attempt > 1 => return,
                ConnectionState::Reconnecting { .. } => INTERRUPTED,
                ConnectionState::Restoring => "Restoring session",
                ConnectionState::Failed(_) => CONNECTION_FAILED,
            },
            ClientEvent::VoiceDevice(device) => match device {
                VoiceDeviceState::PermissionDenied => PERMISSION_DENIED,
                VoiceDeviceState::SilentInput { .. } => SILENT,
                VoiceDeviceState::LowQualityInput { .. } => "Low input sample rate",
                VoiceDeviceState::AppleVoiceProcessing { .. } => "Apple voice processing active",
                VoiceDeviceState::Unavailable {
                    direction, cause, ..
                } => {
                    let device = match direction {
                        Some(DeviceDirection::Capture) => "Microphone",
                        Some(DeviceDirection::Playback) => "Audio output",
                        None => "Microphone and audio output",
                    };
                    return self.log(format!("{device}{FAILED}{cause}").into());
                }
                VoiceDeviceState::Routes { capture, playback } => {
                    let route = |route: &DeviceRoute| match route {
                        DeviceRoute::Wanted => "open",
                        DeviceRoute::Fallback => "on the system default instead",
                        DeviceRoute::Missing => MISSING,
                    };
                    let (capture, playback) = (route(capture), route(playback));
                    return self.log(format!("Microphone {capture}{ROUTES}{playback}").into());
                }
                VoiceDeviceState::MutedSpeech { .. } | VoiceDeviceState::InputHeard { .. } => {
                    return;
                }
            },
            ClientEvent::Removed { .. } => REMOVED,
            _ => return,
        };
        self.record(message);
    }
}

/// Record a reading every [`history::READING_EVERY`] while a server is known,
/// and write new events soon after they happen.
pub(crate) async fn watch(app: AppHandle) {
    let mut tick = tokio::time::interval(history::READING_EVERY);
    // After sleep, take one reading instead of every missed one.
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        let state = app.state::<AppState>();
        tokio::select! {
            _ = tick.tick() => {
                if let Some(reading) = read(&state).await {
                    state.diagnostics.history.reading(reading);
                }
            }
            () = state.diagnostics.history.changed.notified() => {}
        }
        let app = app.clone();
        let saved = tauri::async_runtime::spawn_blocking(move || {
            app.state::<AppState>().diagnostics.save();
        });
        let _ = saved.await;
    }
}

/// A reading of the voice server, or else the selected or first one. `None`
/// without a server. Makes no request, so it adds no traffic.
async fn read(state: &AppState) -> Option<history::Reading> {
    let (server, voice) = {
        let active = state.voice.lock().await;
        let voice = active
            .as_ref()
            .map(|v| voice_reading(&v.session.stats(), v.session.device_rates()));
        (active.as_ref().map(|v| v.server.as_str().to_owned()), voice)
    };
    let selected = lock(&state.diagnostics.selected).clone();
    let client =
        select(state, server.as_deref().or(selected.as_deref())).or_else(|| select(state, None))?;
    Some(history::Reading {
        at_ms: now_ms(),
        connection: client.connection_diagnostics().status.into(),
        link: client.link_counters(),
        voice,
    })
}

fn voice_reading(stats: &VoiceStats, rates: (Option<u32>, Option<u32>)) -> history::Voice {
    let speakers = &stats.speakers;
    let delay = speakers.iter().map(|s| s.jitter_delay).max();
    history::Voice {
        input_rate_hz: rates.0.map(u64::from),
        output_rate_hz: rates.1.map(u64::from),
        encoder_bitrate: stats.encoder_bitrate,
        underruns: stats.underruns,
        overruns: stats.overruns,
        processing_over_budget: stats.processing_over_budget,
        speakers: speakers.len(),
        jitter_delay_ms: u64::try_from(delay.unwrap_or_default().as_millis()).unwrap_or(u64::MAX),
        lost: speakers.iter().map(|s| s.lost).sum(),
        plc: speakers.iter().map(|s| s.plc).sum(),
    }
}

/// The events and readings kept, oldest first. `notable` marks the events
/// that a short report lists.
#[tauri::command]
#[allow(
    clippy::needless_pass_by_value,
    reason = "Tauri injects the window and state by value"
)]
pub fn diagnostics_history(window: Window, state: State<'_, AppState>) -> Result<Value, ApiError> {
    if window.label() != "diagnostics" {
        return Err(ApiError::new("diagnostics", "Expected Diagnostics window."));
    }
    let (events, readings) = state.diagnostics.history.kept();
    let notable = notable(&events);
    Ok(json!({ "events": events, "readings": readings, "notable": notable }))
}

// The main window owns navigation. The diagnostics webview has no directory
// subscription and never needs account, chat or authentication state.
#[tauri::command]
#[allow(
    clippy::needless_pass_by_value,
    reason = "Tauri injects the state handle by value"
)]
pub fn diagnostics_selection(state: State<'_, AppState>, server_id: Option<String>) {
    *lock(&state.diagnostics.selected) = server_id;
}

#[tauri::command]
pub async fn open_diagnostics(app: AppHandle) -> Result<(), ApiError> {
    open_window(app, false).await
}

#[tauri::command]
pub async fn open_problem_report(app: AppHandle) -> Result<(), ApiError> {
    open_window(app, true).await
}

async fn open_window(app: AppHandle, report: bool) -> Result<(), ApiError> {
    let state = app.state::<AppState>();
    let mut request = state.diagnostics.opening.lock().await;
    let failed = |_| ApiError::new("diagnostics", "Could not open Diagnostics.");
    if let Some(window) = app.get_webview_window("diagnostics") {
        if window.is_minimized().map_err(failed)? {
            window.unminimize().map_err(failed)?;
        }
        window.show().map_err(failed)?;
        if report {
            // Coalesce requests until the existing webview has subscribed.
            request.pending = true;
            app.emit_to("diagnostics", "report-problem", ())
                .map_err(failed)?;
        }
        return window.set_focus().map_err(failed);
    }
    let url = if report {
        "diagnostics.html#report"
    } else {
        "diagnostics.html"
    };
    WebviewWindowBuilder::new(&app, "diagnostics", WebviewUrl::App(url.into()))
        .title("Diagnostics — Sideband")
        .inner_size(960., 704.)
        .min_inner_size(600., 440.)
        .visible(false)
        .build()
        .map_err(failed)?;
    *request = ReportWindow {
        opened_for_help: report,
        pending: false,
    };
    Ok(())
}

#[tauri::command]
pub async fn take_problem_request(
    window: Window,
    state: State<'_, AppState>,
) -> Result<bool, ApiError> {
    if window.label() != "diagnostics" {
        return Err(ApiError::new("diagnostics", "Expected Diagnostics window."));
    }
    Ok(std::mem::take(
        &mut state.diagnostics.opening.lock().await.pending,
    ))
}

#[tauri::command]
pub async fn finish_problem_report(
    window: Window,
    state: State<'_, AppState>,
) -> Result<(), ApiError> {
    if window.label() != "diagnostics" {
        return Err(ApiError::new("diagnostics", "Expected Diagnostics window."));
    }
    let mut request = state.diagnostics.opening.lock().await;
    if request.opened_for_help {
        window
            .close()
            .map_err(|_| ApiError::new("diagnostics", "Could not close Diagnostics."))?;
        request.opened_for_help = false;
    }
    crate::show_main_window(window.app_handle());
    Ok(())
}

fn select(state: &AppState, selected: Option<&str>) -> Option<Arc<Client>> {
    let clients = state.clients();
    clients
        .iter()
        .find(|(id, _)| selected.is_none_or(|s| id.as_str() == s))
        .map(|(_, client)| client.clone())
}

// Explicit fields so future additions to the ordinary bridge do not become
// support data automatically. Speaker tracks deliberately omit user ids.
fn voice_stats(stats: &VoiceStats) -> Value {
    let speakers: Vec<_> = stats
        .speakers
        .iter()
        .map(|s| {
            json!({
                "track":s.track, "jitterDelayMs":s.jitter_delay.as_millis(),
                "lost":s.lost, "plc":s.plc, "speaking":s.speaking,
            })
        })
        .collect();
    json!({
        "speakers":speakers, "rttMs":stats.rtt.as_millis(),
        "encoderBitrate":stats.encoder_bitrate, "underruns":stats.underruns,
        "overruns":stats.overruns, "processingLatencyMs":stats.processing_latency.as_millis(),
        "processingOverBudget":stats.processing_over_budget, "outputRms":stats.output_rms,
    })
}

#[tauri::command]
pub async fn diagnostics_snapshot(
    app: AppHandle,
    state: State<'_, AppState>,
    sharing: State<'_, Sharing>,
    viewers: State<'_, Viewers>,
) -> Result<Value, ApiError> {
    let (client, voice, details, room) = {
        let active = state.voice.lock().await;
        let voice = active.as_ref();
        let selected_server = lock(&state.diagnostics.selected);
        let selected = voice
            .map(|v| v.server.as_str())
            .or(selected_server.as_deref());
        (
            select(&state, selected),
            voice.map(|v| voice_stats(&v.session.stats())),
            voice.and_then(|v| v.session.diagnostics()),
            voice.and_then(|v| {
                v.store
                    .read()
                    .channels
                    .get(&v.session.channel())
                    .map(|c| c.name.clone())
            }),
        )
    };
    let connection = client.as_ref().map(|c| c.connection_diagnostics());
    let transport = client.as_ref().and_then(|c| {
        c.request_peer_stats();
        c.diagnostics()
    });
    let server = client.as_ref().and_then(|c| c.address().id().ok());
    let sending = server
        .as_ref()
        .and_then(|s| sharing.diagnostics(s.as_str()));
    let encoder_checks = server
        .as_ref()
        .map(|s| sharing.encoder_checks(s.as_str()))
        .unwrap_or_default();
    let watching = server
        .as_ref()
        .map(|s| viewers.diagnostics(s.as_str()))
        .unwrap_or_default();
    let events = state
        .diagnostics
        .history
        .latest_events(state.diagnostics.started_ms, LOG_LIMIT);
    let (storage, names) = storage::snapshot(&app, &state);
    let snapshot = json!({
        "app":{"os":std::env::consts::OS,"arch":std::env::consts::ARCH,
            "uptimeSeconds":state.diagnostics.started.elapsed().as_secs()},
        "connection":connection,"transport":transport,"voice":voice,"details":details,
        "encoderChecks":encoder_checks,
        "sending":sending,"watching":watching,"events":events,"storage":storage,
        "unavailable":{
            "migrations":"Migration count is not exposed by Quinn",
            "bufferSizes":"Negotiated hardware buffer sizes are not exposed",
            "acousticLatency":"Not measured. Use the calibrated guided test",
            "rates":"Waiting for two consecutive traffic samples",
            "peerLoss":"No recent counters from the server",
            "database":"Desktop data is stored in files without a separate database",
            "attachments":"Previews are held in memory",
            "logs":"No file logs on this device",
        }
    });
    let folders = storage::folders(&app);
    let name = client
        .as_ref()
        .and_then(|c| c.state().read().server.as_ref().map(|s| s.name.clone()));
    let host = client.as_ref().map(|c| &c.address().host);
    let session_key = client.as_ref().map(|c| {
        let store = c.state();
        let current = store.read();
        format!(
            "{}:{}:{}:{}",
            c.address().host,
            c.address().port,
            current
                .own_conn
                .map(|id| id.to_string())
                .unwrap_or_default(),
            current.generation
        )
    });
    let local = json!({"sessionKey":session_key,"serverName":name,"host":host,"room":room,
        "data":folders.data,"cache":folders.cache,"logs":folders.logs,"serverNames":names});
    Ok(json!({"snapshot":snapshot,"local":local}))
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Folder {
    Data,
    Cache,
    Logs,
}

#[tauri::command]
pub async fn open_diagnostics_folder(app: AppHandle, folder: Folder) -> Result<(), ApiError> {
    let folders = storage::folders(&app);
    let path = match folder {
        Folder::Data => folders.data,
        Folder::Cache => folders.cache,
        Folder::Logs => folders.logs,
    };
    let unavailable = || ApiError::new("diagnostics", "Folder is unavailable");
    let path = path.ok_or_else(unavailable)?;
    tauri::async_runtime::spawn_blocking(move || {
        if !path.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            return Err(unavailable());
        }
        app.opener()
            .open_path(path.to_string_lossy(), None::<&str>)
            .map_err(|_| unavailable())
    })
    .await
    .map_err(|_| unavailable())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn speaker_stats_keep_measurements_without_the_account() {
        let user = ss_core::Id::generate();
        let sample = VoiceStats {
            speakers: vec![ss_client_core::SpeakerStats {
                track: 7,
                user,
                jitter_delay: std::time::Duration::from_millis(43),
                lost: 2,
                plc: 1,
                speaking: true,
            }],
            ..Default::default()
        };
        let safe = voice_stats(&sample);
        assert_eq!(safe["speakers"][0]["track"], 7);
        assert_eq!(safe["speakers"][0]["jitterDelayMs"], 43);
        assert!(!safe.to_string().contains(&user.to_string()));
    }

    #[test]
    fn log_is_bounded_and_only_contains_safe_categories() {
        let d = Diagnostics::new();
        for _ in 0..LOG_LIMIT {
            d.observe(&ClientEvent::Connection(ConnectionState::Failed(
                "secret token".into(),
            )));
        }
        d.observe(&ClientEvent::VoiceDevice(VoiceDeviceState::Unavailable {
            direction: Some(DeviceDirection::Playback),
            cause: "device not available",
            message: "/private/path".into(),
        }));
        d.observe(&ClientEvent::Notice("private message".into()));
        d.observe(&ClientEvent::Removed {
            banned: false,
            signed_out: false,
            cause: ss_client_core::v1::SignOutCause::Unspecified,
            reason: "private reason".into(),
        });
        let events = d.history.latest_events(d.started_ms, LOG_LIMIT);
        assert_eq!(events.len(), LOG_LIMIT);
        let text = serde_json::to_string(&events).unwrap();
        assert!(
            text.contains("Connection failed")
                && text.contains("Audio output failed: device not available")
        );
        assert!(
            !text.contains("App started") && !text.contains("secret") && !text.contains("private")
        );
    }

    #[test]
    fn an_audio_failure_and_its_recovery_are_on_disk_for_the_next_run() {
        let folder = tempfile::tempdir().unwrap();
        let routes = |playback| {
            ClientEvent::VoiceDevice(VoiceDeviceState::Routes {
                capture: DeviceRoute::Wanted,
                playback,
            })
        };
        let d = Diagnostics::new();
        d.restore(folder.path());
        d.observe(&ClientEvent::VoiceDevice(VoiceDeviceState::Unavailable {
            direction: Some(DeviceDirection::Playback),
            cause: "stream no longer valid",
            message: "Pat's headphones".into(),
        }));
        d.observe(&routes(DeviceRoute::Missing));
        d.observe(&routes(DeviceRoute::Wanted));
        for attempt in 1..=50 {
            d.observe(&ClientEvent::Connection(ConnectionState::Reconnecting {
                attempt,
                delay: Duration::ZERO,
            }));
        }
        d.save();

        let next = Diagnostics::new();
        next.restore(folder.path());
        let events = next.history.kept().0;
        let messages: Vec<_> = events.iter().map(|e| &*e.message).collect();
        assert_eq!(
            messages[1..5],
            [
                "Audio output failed: stream no longer valid",
                "Microphone open; audio output not open, retrying",
                "Microphone open; audio output open",
                "Connection interrupted",
            ]
        );
        assert_eq!(messages.len(), 6, "and one start for each run");
    }

    #[test]
    fn damaged_audio_settings_are_a_problem_without_their_contents() {
        let folder = tempfile::tempdir().unwrap();
        let damaged = r#"{"preferences":{"input":"Pat's headset""#;
        std::fs::write(folder.path().join("audio.json"), damaged).unwrap();
        let state = AppState::open(folder.path()).unwrap();
        let events = state.diagnostics.history.kept().0;
        assert_eq!(events[1].message, SETTINGS_DAMAGED);
        assert_eq!(notable(&events), [false, true]);
        assert!(!serde_json::to_string(&events).unwrap().contains("Pat"));
    }

    #[test]
    fn a_short_report_lists_problems_and_their_recovery_only() {
        let d = Diagnostics::new();
        let voice = |state| d.observe(&ClientEvent::VoiceDevice(state));
        let connection = |state| d.observe(&ClientEvent::Connection(state));
        let routes = |playback| VoiceDeviceState::Routes {
            capture: DeviceRoute::Wanted,
            playback,
        };
        connection(ConnectionState::Connected);
        voice(routes(DeviceRoute::Wanted));
        voice(VoiceDeviceState::Unavailable {
            direction: Some(DeviceDirection::Playback),
            cause: "device busy",
            message: String::new(),
        });
        voice(routes(DeviceRoute::Missing));
        voice(routes(DeviceRoute::Fallback));
        voice(routes(DeviceRoute::Wanted));
        connection(ConnectionState::Reconnecting {
            attempt: 1,
            delay: Duration::ZERO,
        });
        connection(ConnectionState::Restoring);
        connection(ConnectionState::Connected);
        voice(VoiceDeviceState::PermissionDenied);
        d.record(VOICE_LEFT);
        voice(routes(DeviceRoute::Wanted));
        let events = d.history.kept().0;
        let listed: Vec<_> = notable(&events)
            .into_iter()
            .zip(&events)
            .filter_map(|(notable, event)| notable.then_some(&*event.message))
            .collect();
        assert_eq!(
            listed,
            [
                "Audio output failed: device busy",
                "Microphone open; audio output on the system default instead",
                "Connection interrupted",
                "Connection restored",
                "Microphone permission denied",
            ]
        );
    }

    #[test]
    fn a_voice_reading_has_totals_without_accounts() {
        let speaker = |delay, lost| ss_client_core::SpeakerStats {
            track: 7,
            user: ss_core::Id::generate(),
            jitter_delay: Duration::from_millis(delay),
            lost,
            plc: 1,
            speaking: true,
        };
        let stats = VoiceStats {
            speakers: vec![speaker(40, 2), speaker(60, 3)],
            ..Default::default()
        };
        let reading = voice_reading(&stats, (Some(48_000), None));
        assert_eq!((reading.speakers, reading.jitter_delay_ms), (2, 60));
        assert_eq!((reading.lost, reading.plc), (5, 2));
        let text = serde_json::to_string(&reading).unwrap();
        assert!(text.contains(r#""outputRateHz":null"#));
        for speaker in &stats.speakers {
            assert!(!text.contains(&speaker.user.to_string()));
        }
    }

    #[test]
    fn folder_parameters_cannot_name_arbitrary_paths() {
        assert!(serde_json::from_str::<Folder>(r#""cache""#).is_ok());
        assert!(serde_json::from_str::<Folder>(r#""../Documents""#).is_err());
    }
}
