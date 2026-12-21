//! Export-safe live measurements. Private display text never enters the exportable snapshot.
mod storage;

use crate::{
    state::{AppState, lock},
    stream::Sharing,
    types::ApiError,
    viewer::Viewers,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ss_client_core::{Client, ClientEvent, ConnectionState, VoiceDeviceState, VoiceStats};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder, Window};
use tauri_plugin_opener::OpenerExt;

const LOG_LIMIT: usize = 64;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Event {
    at_ms: u128,
    at_seconds: u64,
    message: &'static str,
}

pub(crate) struct Diagnostics {
    started: Instant,
    events: Mutex<VecDeque<Event>>,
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
            events: Mutex::default(),
            storage: Mutex::default(),
            selected: Mutex::default(),
            opening: tokio::sync::Mutex::default(),
        };
        log.record("App started");
        log
    }

    /// Only fixed strings belong in the support log. Never log user-provided
    /// values, raw events, error details, keys, messages or device names.
    pub(crate) fn record(&self, message: &'static str) {
        let mut events = lock(&self.events);
        if events.len() == LOG_LIMIT {
            events.pop_front();
        }
        events.push_back(Event {
            at_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis(),
            at_seconds: self.started.elapsed().as_secs(),
            message,
        });
    }

    pub(crate) fn observe(&self, event: &ClientEvent) {
        let message = match event {
            ClientEvent::Connection(status) => match status {
                ConnectionState::Disconnected => "Server disconnected",
                ConnectionState::Connecting => "Connecting to server",
                ConnectionState::Connected => "Connection restored",
                ConnectionState::Reconnecting { .. } => "Connection interrupted",
                ConnectionState::Restoring => "Restoring session",
                ConnectionState::Failed(_) => "Connection failed",
            },
            ClientEvent::VoiceDevice(device) => match device {
                VoiceDeviceState::PermissionDenied => "Microphone permission denied",
                VoiceDeviceState::SilentInput { .. } => "Silent microphone input",
                VoiceDeviceState::LowQualityInput { .. } => "Low input sample rate",
                VoiceDeviceState::AppleVoiceProcessing { .. } => "Apple voice processing active",
                VoiceDeviceState::Unavailable(_) => "Voice device unavailable",
                VoiceDeviceState::Routes { .. } => "Voice routes updated",
                VoiceDeviceState::MutedSpeech { .. } => return,
            },
            ClientEvent::Removed { .. } => "Session removed",
            _ => return,
        };
        self.record(message);
    }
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
        "index.html#diagnostics/report"
    } else {
        "index.html#diagnostics"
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
    let events: Vec<_> = lock(&state.diagnostics.events)
        .iter()
        .rev()
        .cloned()
        .collect();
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
        d.observe(&ClientEvent::VoiceDevice(VoiceDeviceState::Unavailable(
            "/private/path".into(),
        )));
        d.observe(&ClientEvent::Notice("private message".into()));
        d.observe(&ClientEvent::Removed {
            banned: false,
            reason: "private reason".into(),
        });
        let events = lock(&d.events);
        assert_eq!(events.len(), LOG_LIMIT);
        let text = serde_json::to_string(&*events).unwrap();
        assert!(text.contains("Connection failed") && text.contains("Voice device unavailable"));
        assert!(
            !text.contains("App started") && !text.contains("secret") && !text.contains("private")
        );
    }

    #[test]
    fn folder_parameters_cannot_name_arbitrary_paths() {
        assert!(serde_json::from_str::<Folder>(r#""cache""#).is_ok());
        assert!(serde_json::from_str::<Folder>(r#""../Documents""#).is_err());
    }
}
