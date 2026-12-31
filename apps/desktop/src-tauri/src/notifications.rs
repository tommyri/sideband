//! Desktop notifications, the badge and cue playback. What alerts, which
//! cue plays and what the badge counts is decided by
//! [`ss_client_core::notifications`]; this module shows the result. No
//! message contents or activation links are persisted.
use crate::{
    commands::{api_error, parse_server_id},
    state::{AppState, lock},
    types::ApiError,
};
use serde::Serialize;
use ss_audio::mixer::StereoFrame;
use ss_client_core::{
    ClientEvent, ConnectionState, StateStore,
    notifications::{self as policy, Preferences, Tracker},
    voice::{Clip, Cue, fade_out},
};
use ss_core::Id;
use std::{
    cell::RefCell,
    collections::BTreeMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_notification::NotificationExt;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Target {
    server: String,
    channel: String,
    message: String,
}
#[derive(Default)]
struct Runtime {
    idle_playing: Arc<AtomicBool>,
    /// Stops the latest preview.
    stop_preview: Arc<AtomicBool>,
    next: i32,
    targets: BTreeMap<i32, Target>,
    tracker: Tracker,
}

fn runtime<R: tauri::Runtime>(app: &AppHandle<R>) -> std::sync::MutexGuard<'_, Runtime> {
    lock(app.state::<Mutex<Runtime>>().inner())
}

pub fn init(app: &AppHandle) {
    app.manage(Mutex::new(Runtime::default()));
    let handle = app.clone();
    let _ = app.notification().on_action(move |action| {
        let target = action
            .notification()
            .and_then(|n| runtime(&handle).targets.get(&n.id()).cloned());
        let Some(target) = target else {
            return;
        };
        let app = handle.clone();
        tauri::async_runtime::spawn(async move {
            let state = app.state::<AppState>();
            let Ok(server) = parse_server_id(&target.server) else {
                return;
            };
            let Ok(channel) = target.channel.parse::<Id>() else {
                return;
            };
            let Some(store) = state.client(&server).map(|client| client.state()) else {
                return;
            };
            if !policy::can_open(&store.read(), channel) {
                return;
            }
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
            let _ = app.emit("ss://notification-activate", target);
        });
    });
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationSettings {
    preferences: Preferences,
    volume_off: bool,
}

#[tauri::command]
pub async fn notification_preferences(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<NotificationSettings, ApiError> {
    let audio = crate::audio::load(&app)?;
    Ok(NotificationSettings {
        preferences: state.storage.notifications(),
        volume_off: audio.master == 0 || audio.cues == 0,
    })
}
#[tauri::command]
pub async fn save_notification_preferences(
    app: AppHandle,
    state: State<'_, AppState>,
    preferences: Preferences,
) -> Result<(), ApiError> {
    let operation = state.operations.lock().await;
    if !preferences.within_limits() {
        return Err(ApiError::new(
            "invalid",
            "Too many notification preferences.",
        ));
    }
    let saved = preferences.clone();
    state
        .storage
        .write(move |storage| storage.save_notifications(saved))
        .await
        .map_err(api_error)?;
    let packs = Arc::clone(&state.sound_packs);
    let chosen = preferences.sound_pack.clone();
    let _ = tauri::async_runtime::spawn_blocking(move || packs.choose(chosen.as_deref())).await;
    if let Some(active) = state.voice.lock().await.as_ref() {
        active
            .session
            .set_sounds(&preferences, state.sound_packs.current());
    }
    if preferences.dnd {
        let _ = app.notification().remove_all_active();
        runtime(&app).targets.clear();
    }
    let clients: Vec<_> = state
        .clients()
        .iter()
        .map(|(_, client)| std::sync::Arc::clone(client))
        .collect();
    // Servers can take their time to answer.
    drop(operation);
    for client in clients {
        if client.state().read().connection == ConnectionState::Connected {
            crate::activity::send(&state, &client, true).await?;
        }
    }
    Ok(())
}
#[tauri::command]
#[allow(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command arguments by value"
)]
pub fn test_notification(app: AppHandle, state: State<'_, AppState>) -> Result<(), ApiError> {
    let prefs = state.storage.notifications();
    if !prefs.desktop_enabled() {
        return Err(ApiError::new(
            "disabled",
            "Enable desktop notifications and turn off Do not disturb first.",
        ));
    }
    // Deliberate user action only. Desktop OS settings remain authoritative.
    app.notification()
        .request_permission()
        .map_err(|e| ApiError::new("notification", e.to_string()))?;
    app.notification()
        .builder()
        .title("Sideband")
        .body("Test notification — your messages stay private by default.")
        .show()
        .map_err(|e| ApiError::new("notification", e.to_string()))
}
pub async fn observe(app: &AppHandle, server: &str, store: &StateStore, event: &ClientEvent) {
    let state = app.state::<AppState>();
    let prefs = state.storage.notifications();
    update_badge(app, server, store);
    // The server reset the presence when the connection dropped.
    if matches!(event, ClientEvent::Resynced)
        && let Ok(id) = parse_server_id(server)
        && let Some(client) = state.client(&id)
    {
        let _ = crate::activity::send(&state, &client, true).await;
    }
    if let Some(cue) = policy::removal_cue(event, &prefs, server) {
        play_later(app, server.to_owned(), cue);
    }
    voice_cues(app, &state, server, store, event, &prefs).await;
    let Some((channel, message_id)) = alert_candidate(event) else {
        return;
    };
    notify_message(app, &state, server, store, channel, message_id).await;
}

/// The message `event` may alert for, as `(channel, message)`: only a newly
/// received one. Reactions, edits and deletions arrive as changed messages
/// and never alert (#79).
fn alert_candidate(event: &ClientEvent) -> Option<(Id, Id)> {
    match event {
        ClientEvent::MessageReceived { channel, message } => Some((*channel, *message)),
        _ => None,
    }
}

/// Refresh this server's mention count, drop activation targets the user can
/// no longer open, and show the total on the dock or taskbar badge.
fn update_badge(app: &AppHandle, server: &str, store: &StateStore) {
    // Held across the badge call so concurrent servers set it in order.
    let mut runtime = runtime(app);
    let badge = {
        let view = store.read();
        runtime.targets.retain(|_, t| {
            t.server != server
                || t.channel
                    .parse()
                    .is_ok_and(|channel| policy::can_open(&view, channel))
        });
        runtime.tracker.badge(server, &view)
    };
    if let Some(window) = app.get_webview_window("main") {
        #[cfg(not(windows))]
        let _ = window.set_badge_count(badge);
        // Windows has no badge count, only a small picture on the taskbar icon.
        #[cfg(windows)]
        let _ = window.set_overlay_icon(taskbar_icon(badge));
    }
}

/// What the icon of `server` shows, with the member's muted channels quiet.
pub(crate) fn server_mark(
    state: &ss_client_core::State,
    server: &ss_net::pins::ServerId,
    prefs: &Preferences,
) -> ss_client_core::unread::ServerMark {
    ss_client_core::unread::server_mark(state, |channel| {
        prefs.muted(server.as_str(), &channel.to_string())
    })
}

/// The picture for a badge on the Windows taskbar: its number, or "9+".
#[cfg(any(windows, test))]
fn taskbar_icon(badge: Option<i64>) -> Option<tauri::image::Image<'static>> {
    use tauri::include_image;
    Some(match badge? {
        ..=0 => return None,
        1 => include_image!("icons/taskbar/1.png"),
        2 => include_image!("icons/taskbar/2.png"),
        3 => include_image!("icons/taskbar/3.png"),
        4 => include_image!("icons/taskbar/4.png"),
        5 => include_image!("icons/taskbar/5.png"),
        6 => include_image!("icons/taskbar/6.png"),
        7 => include_image!("icons/taskbar/7.png"),
        8 => include_image!("icons/taskbar/8.png"),
        9 => include_image!("icons/taskbar/9.png"),
        _ => include_image!("icons/taskbar/more.png"),
    })
}

/// Play the join, leave, lost or restored cue for the call on this server.
async fn voice_cues(
    app: &AppHandle,
    state: &AppState,
    server: &str,
    store: &StateStore,
    event: &ClientEvent,
    prefs: &Preferences,
) {
    let voice = state.voice.lock().await;
    let active = voice.as_ref().filter(|v| v.server.as_str() == server);
    let call = active.map(|v| v.session.channel());
    let cue = runtime(app)
        .tracker
        .voice_cue(server, call, &store.read(), event, prefs);
    if let Some((active, cue)) = active.zip(cue) {
        active.session.play_cue(cue);
    }
}

/// Serialize clearing existing desktop alerts with message delivery. A desktop
/// alert already handed to the OS can remain visible when capture starts.
pub(crate) fn hide_message_alerts(app: &AppHandle) {
    let mut guard = runtime(app);
    let _ = app.notification().remove_all_active();
    guard.targets.clear();
}

#[derive(Clone, Serialize)]
struct RoomPreview<'a> {
    server: &'a str,
    channel: String,
    user: String,
    author: String,
    text: String,
}

/// Play the alert for, and possibly show a desktop notification of, one new
/// message.
async fn notify_message(
    app: &AppHandle,
    state: &AppState,
    server: &str,
    store: &StateStore,
    channel: Id,
    message_id: Id,
) {
    if !runtime(app)
        .tracker
        .first_sighting(&store.read(), server, channel, message_id)
    {
        return;
    }
    let focused = app
        .get_webview_window("main")
        .is_some_and(|w| w.is_focused().unwrap_or(true));
    let active = state.voice.lock().await;
    let prefs = state.storage.notifications();
    let sharing = app.state::<crate::stream::Sharing>();
    if focused
        && active
            .as_ref()
            .is_some_and(|a| a.server.as_str() == server && a.session.channel() == channel)
        && !sharing.broadcasting()
        && let Some((user, author, text)) =
            policy::room_preview(&store.read(), &prefs, server, channel, message_id)
    {
        let _ = app.emit_to(
            "main",
            "ss://room-preview",
            RoomPreview {
                server,
                channel: channel.to_string(),
                user: user.to_string(),
                author: author.to_string(),
                text,
            },
        );
    }
    let Some(alert) = policy::alert(&store.read(), &prefs, server, channel, message_id, focused)
    else {
        return;
    };
    if let Some(cue) = alert.cue {
        if let Some(active) = active.as_ref() {
            active.session.play_cue(cue);
        } else {
            play_later(app, server.to_owned(), cue);
        }
    }
    drop(active);
    let Some(body) = alert.desktop else {
        return;
    };
    // During capture, sounds and unread counts still work. Do not deliver
    // automatic message content to the operating system from any server.
    let mut runtime = runtime(app);
    if sharing.broadcasting() {
        return;
    }
    runtime.next = runtime.next.checked_add(1).unwrap_or(1);
    let id = runtime.next;
    if runtime.targets.len() >= 128
        && let Some(old) = runtime.targets.keys().next().copied()
    {
        runtime.targets.remove(&old);
    }
    runtime.targets.insert(
        id,
        Target {
            server: server.into(),
            channel: channel.to_string(),
            message: message_id.to_string(),
        },
    );
    let _ = app
        .notification()
        .builder()
        .id(id)
        .title("Sideband")
        .body(body)
        .show();
}

// Output-only playback uses the same self-made cue PCM as the voice graph.
// Device opening latency is platform-dependent and remains an installed-app check.
/// Clears the idle-cue flag when the playback task ends.
struct Reset(Arc<AtomicBool>);
impl Drop for Reset {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

fn playback_error() -> ApiError {
    ApiError::new(
        "playback",
        "Can’t play a preview. Check your output device in Audio settings.",
    )
}

/// Play only on the user's output. Never save edits, change presence, or ask
/// the OS for notification or microphone permission.
#[tauri::command]
pub async fn preview_notification_sound(
    app: AppHandle,
    state: State<'_, AppState>,
    cue: Cue,
    pack: Option<String>,
) -> Result<(), ApiError> {
    let stop = begin_preview(&app);
    let clip = state.sound_packs.preview(pack, cue).await;
    play_preview(&app, &state, cue, clip, stop).await
}

/// Call this before anything that takes time, so that a stop is never missed.
pub(crate) fn begin_preview<R: tauri::Runtime>(app: &AppHandle<R>) -> Arc<AtomicBool> {
    let stop = Arc::new(AtomicBool::new(false));
    runtime(app).stop_preview = Arc::clone(&stop);
    stop
}

/// The command that plays the preview then ends, without an error.
#[tauri::command]
#[allow(clippy::needless_pass_by_value, reason = "Tauri passes these by value")]
pub fn stop_sound_preview(app: AppHandle) {
    runtime(&app).stop_preview.store(true, Ordering::Release);
}

pub(crate) async fn play_preview(
    app: &AppHandle,
    state: &AppState,
    cue: Cue,
    clip: Clip,
    stop: Arc<AtomicBool>,
) -> Result<(), ApiError> {
    if stop.load(Ordering::Acquire) {
        return Ok(());
    }
    let active = state.voice.lock().await;
    let Some(voice) = active.as_ref() else {
        drop(active);
        return play_idle(app, None, cue, clip, stop).await;
    };
    let audio = crate::audio::load(app)?;
    if audio.master == 0 || audio.cues == 0 || !voice.session.preview_sound(clip.clone()) {
        return Err(playback_error());
    }
    drop(active);
    let end = Instant::now() + clip.duration();
    while Instant::now() < end {
        if stop.load(Ordering::Acquire) {
            if let Some(voice) = state.voice.lock().await.as_ref() {
                voice.session.stop_preview();
            }
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    Ok(())
}

// A preview has no originating server. Only explicitly requested previews
// bypass the per-server and per-event switches.
fn output_gain(
    audio: &crate::audio::AudioPreferences,
    prefs: &Preferences,
    server: Option<&str>,
    cue: Cue,
) -> Option<f32> {
    let allowed = server.map_or(!prefs.dnd, |s| prefs.plays(s, cue));
    (allowed && audio.master > 0 && audio.cues > 0)
        .then(|| f32::from(audio.master) * f32::from(audio.cues) / 10000.0)
}

/// How long voice on a server that is gone can take to end.
const VOICE_ENDS: Duration = Duration::from_secs(1);

/// Play a sound about `server` without waiting for it: with voice if that is
/// active on another server, else on the output alone.
pub(crate) fn play_later<R: tauri::Runtime>(app: &AppHandle<R>, server: String, cue: Cue) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let started = tokio::time::Instant::now();
        loop {
            let voice = state.voice.lock().await;
            match voice.as_ref() {
                None => break,
                // A removal arrives before voice there has ended.
                Some(active)
                    if active.server.as_str() != server || started.elapsed() > VOICE_ENDS =>
                {
                    active.session.play_cue(cue);
                    return;
                }
                Some(_) => {}
            }
            drop(voice);
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let clip = state.sound_packs.current().clip(cue);
        let _ = play_idle(&app, Some(server), cue, clip, Arc::default()).await;
    });
}

async fn play_idle<R: tauri::Runtime>(
    app: &AppHandle<R>,
    server: Option<String>,
    cue: Cue,
    clip: Clip,
    stop: Arc<AtomicBool>,
) -> Result<(), ApiError> {
    let playing = runtime(app).idle_playing.clone();
    if playing.swap(true, Ordering::AcqRel) {
        return Err(playback_error());
    }
    let _reset = Reset(playing);
    let state = app.state::<AppState>();
    // Serialize output-only cues with device tests and voice setup.
    let _turn = state.joins.turn().await;
    let operation = state.operations.lock().await;
    if state.voice.lock().await.is_some() || state.audio_test.in_progress().await {
        return Err(playback_error());
    }
    // Signing in must not wait for a long sound. Voice still does, for the turn.
    drop(operation);
    let audio = crate::audio::load(app)?;
    let gain = output_gain(
        &audio,
        &state.storage.notifications(),
        server.as_deref(),
        cue,
    )
    .ok_or_else(playback_error)?;
    let stopped = Arc::clone(&stop);
    let mut played =
        tauri::async_runtime::spawn_blocking(move || play_on_output(&audio, &clip, gain, &stopped));
    // A sound of a pack can take seconds. Voice and tests go first.
    let mut check = tokio::time::interval(Duration::from_millis(20));
    loop {
        tokio::select! {
            result = &mut played => return result.map_err(|_| playback_error())?,
            _ = check.tick() => {
                if state.joins.any() || state.audio_test.in_progress().await {
                    stop.store(true, Ordering::Release);
                }
            }
        }
    }
}

fn play_on_output(
    audio: &crate::audio::AudioPreferences,
    clip: &Clip,
    gain: f32,
    stop: &AtomicBool,
) -> Result<(), ApiError> {
    use ss_audio::device::{DeviceManager, GraphConfig};
    let output = match audio.output.as_deref() {
        Some(id) => Some(
            DeviceManager::available_devices()
                .into_iter()
                .find(|d| d.output && d.id.as_str() == id)
                .ok_or_else(playback_error)?
                .id,
        ),
        None => None,
    };
    let (stream, mut producer) = DeviceManager::new()
        .open_playback(output.as_ref(), GraphConfig::STEREO)
        .map_err(|_| playback_error())?;
    // A device that stopped taking sound must not keep this waiting.
    let give_up = Instant::now() + clip.duration() + Duration::from_secs(2);
    let producer = RefCell::new(&mut producer);
    feed(
        clip.frames(),
        || stop.load(Ordering::Acquire),
        || {
            let producer = producer.borrow();
            let waiting = producer.buffer().capacity() - producer.slots();
            // Smaller for a device with a sample rate of its own.
            if producer.slots() < FRAME {
                return AHEAD;
            }
            // Stereo, at 48 samples in a millisecond.
            Duration::from_micros(waiting as u64 * 1000 / 96) + stream.downstream_queue()
        },
        |frame| {
            let mut producer = producer.borrow_mut();
            frame.iter().try_for_each(|sample| {
                producer
                    .push((sample * gain).clamp(-1.0, 1.0))
                    .map_err(|_| playback_error())
            })
        },
        |time| {
            std::thread::sleep(time);
            (Instant::now() < give_up)
                .then_some(())
                .ok_or_else(playback_error)
        },
    )?;
    std::thread::sleep(Duration::from_millis(30));
    Ok(())
}

/// How much sound waits at the output. A sleep takes longer than asked, so
/// without this the output runs dry between frames and the sound stutters.
const AHEAD: Duration = Duration::from_millis(100);

/// Samples in one [`StereoFrame`].
const FRAME: usize = 960;

/// Keep the output supplied until all of the sound is played.
fn feed(
    frames: impl Iterator<Item = StereoFrame>,
    stop: impl Fn() -> bool,
    queued: impl Fn() -> Duration,
    mut push: impl FnMut(&StereoFrame) -> Result<(), ApiError>,
    mut wait: impl FnMut(Duration) -> Result<(), ApiError>,
) -> Result<(), ApiError> {
    for mut frame in frames {
        while queued() >= AHEAD {
            wait(Duration::from_millis(10))?;
        }
        let last = stop();
        if last {
            fade_out(&mut frame);
        }
        push(&frame)?;
        if last {
            break;
        }
    }
    // A rest that never leaves the queue is too short to hear.
    for _ in 0..40 {
        if queued().is_zero() {
            break;
        }
        wait(Duration::from_millis(5))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_client_core::notifications::Level;
    #[test]
    fn the_output_never_runs_dry_although_every_sleep_is_too_long() {
        use std::cell::Cell;
        let (now, supplied, dry) = (Cell::new(0_u64), Cell::new(0_u64), Cell::new(0));
        let clip = ss_client_core::voice::Clip::from_pcm(&vec![7; 960 * 200]);
        let play = |stop_at: u64| {
            now.set(0);
            supplied.set(0);
            feed(
                clip.frames(),
                || now.get() >= stop_at,
                || Duration::from_millis(supplied.get().saturating_sub(now.get())),
                |_| {
                    // The device has played all it had, in the middle of the sound.
                    if supplied.get() > 0 && now.get() >= supplied.get() {
                        dry.set(dry.get() + 1);
                    }
                    supplied.set(supplied.get() + 10);
                    Ok(())
                },
                |time| {
                    now.set(now.get() + u64::try_from(time.as_millis()).unwrap() + 6);
                    Ok(())
                },
            )
            .unwrap();
        };
        play(u64::MAX);
        assert_eq!((dry.get(), supplied.get()), (0, 2000));
        assert!(now.get() >= 2000);
        // Stopping takes no longer than what already waits.
        play(500);
        assert!(supplied.get() <= 650 && now.get() <= 700);
    }
    #[test]
    fn the_taskbar_shows_a_picture_only_for_a_count() {
        assert!(taskbar_icon(None).is_none());
        assert!(taskbar_icon(Some(0)).is_none());
        let pixels = |count| taskbar_icon(Some(count)).unwrap().rgba().to_vec();
        assert_ne!(pixels(1), pixels(2));
        assert_ne!(pixels(9), pixels(10));
        assert_eq!(pixels(10), pixels(500));
    }
    #[test]
    fn idle_preview_respects_gains_and_quiet_mode_without_muting_other_alerts() {
        let mut audio = crate::audio::AudioPreferences {
            master: 50,
            cues: 50,
            ..Default::default()
        };
        let mut prefs = Preferences::default();
        prefs.muted_servers.insert("quiet".into());
        prefs.disabled_sounds.insert(Cue::DirectMessage);
        assert_eq!(
            output_gain(&audio, &prefs, Some("quiet"), Cue::Mention),
            None
        );
        assert_eq!(
            output_gain(&audio, &prefs, Some("other"), Cue::Mention),
            Some(0.25)
        );
        assert_eq!(
            output_gain(&audio, &prefs, Some("other"), Cue::DirectMessage),
            None
        );
        assert_eq!(
            output_gain(&audio, &prefs, None, Cue::DirectMessage),
            Some(0.25)
        );
        prefs.dnd = true;
        assert_eq!(output_gain(&audio, &prefs, None, Cue::DirectMessage), None);
        prefs.dnd = false;
        audio.cues = 0;
        assert_eq!(output_gain(&audio, &prefs, None, Cue::DirectMessage), None);
        audio.cues = 50;
        audio.master = 0;
        assert_eq!(output_gain(&audio, &prefs, None, Cue::Mention), None);
    }

    /// A reaction reaches the shell as `MessagesChanged` (asserted against
    /// a real server in `ss-server`'s `client_core` tests), which never
    /// alerts; only a received message does.
    #[test]
    fn only_a_received_message_alerts_and_a_reaction_never_does() {
        let (channel, message) = (Id::generate(), Id::generate());
        assert_eq!(
            alert_candidate(&ClientEvent::MessagesChanged { channel }),
            None
        );
        assert_eq!(alert_candidate(&ClientEvent::ReadStatesChanged), None);
        assert_eq!(
            alert_candidate(&ClientEvent::MessageReceived { channel, message }),
            Some((channel, message))
        );
    }
    #[test]
    fn preferences_survive_restart_without_message_content() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sessions.json");
        let storage = crate::persistence::DesktopStorage::open(&path).unwrap();
        assert!(!storage.notifications().desktop && !storage.notifications().previews);
        let mut prefs = Preferences {
            dnd: true,
            ..Default::default()
        };
        prefs.channels.insert("s/c".into(), Level::None);
        prefs.disabled_sounds.insert(Cue::Leave);
        storage.save_notifications(prefs).unwrap();
        let restored = crate::persistence::DesktopStorage::open(&path)
            .unwrap()
            .notifications();
        assert!(restored.dnd);
        assert!(restored.disabled_sounds.contains(&Cue::Leave));
        assert_eq!(restored.channels["s/c"], Level::None);
    }
}
