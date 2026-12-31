//! One native listener, bounded semantic diagnostics, and fail-closed PTT delivery.
use crate::{
    audio::settings::{PREFERENCES, SHORTCUTS},
    state::AppState,
    types::ApiError,
};
use serde::{Deserialize, Serialize};
use ss_client_core::ptt::{PttAction, PttArming};
use ss_input::{Backend, Binding, CapturedBinding, Handle, PttEvent, ShortcutAction};
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};
use tauri::{Emitter, Manager};

fn error(e: impl std::fmt::Display) -> ApiError {
    ApiError::new("input", e.to_string())
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Preferences {
    ptt: Option<Binding>,
    mute: Option<Binding>,
    deafen: Option<Binding>,
    sharing: Option<Binding>,
    portal: bool,
    allow_evdev: bool,
}
impl Preferences {
    fn with_ptt(&self, change: PttChange) -> Result<Self, ApiError> {
        if self.portal {
            return Err(error("Change your system shortcut in system settings."));
        }
        if let Some(binding) = change.binding
            && reserved(binding)
        {
            return Err(error(
                "That combination is reserved by Sideband. Choose a different shortcut.",
            ));
        }
        let updated = Self {
            ptt: change.binding,
            ..self.clone()
        };
        updated.validate()?;
        Ok(updated)
    }
    pub(crate) fn has_ptt(&self) -> bool {
        self.portal || self.ptt.is_some()
    }
    /// Mute and deafen may use the same shortcut. Deafening also closes the
    /// microphone, so that shortcut only deafens. Toggling both would unmute
    /// someone who was already muted.
    fn mute_shares_deafen(&self) -> bool {
        self.mute
            .zip(self.deafen)
            .is_some_and(|(m, d)| m.trigger == d.trigger && m.modifiers == d.modifiers)
    }
    fn bindings(&self) -> Vec<Binding> {
        let mute = self.mute.filter(|_| !self.mute_shares_deafen());
        [
            (self.ptt, ShortcutAction::PushToTalk),
            (mute, ShortcutAction::ToggleMute),
            (self.deafen, ShortcutAction::ToggleDeafen),
            (self.sharing, ShortcutAction::ToggleSharing),
        ]
        .into_iter()
        .filter_map(|(b, a)| b.map(|b| b.with_action(a)))
        .collect()
    }
    fn enabled(&self) -> bool {
        self.has_ptt() || self.mute.is_some() || self.deafen.is_some() || self.sharing.is_some()
    }
    fn validate(&self) -> Result<(), ApiError> {
        if let Some(binding) = self.sharing {
            let ss_input::Trigger::Key(key) = binding.trigger else {
                return Err(error("Choose a keyboard shortcut."));
            };
            if key.is_modifier() || reserved(binding) {
                return Err(error("Choose a different shortcut."));
            }
        }
        let bindings = self.bindings();
        for (i, a) in bindings.iter().enumerate() {
            if bindings[..i].iter().any(|b| b.trigger == a.trigger) {
                return Err(error(
                    "Shortcuts sharing a trigger can fire together. Choose different keys or mouse buttons.",
                ));
            }
        }
        Ok(())
    }
}
fn reserved(binding: Binding) -> bool {
    use ss_input::{Code, Trigger};
    let m = binding.modifiers;
    matches!(binding.trigger, Trigger::Key(Code::Escape))
        || ((m.ctrl || m.meta)
            && m.shift
            && matches!(
                binding.trigger,
                Trigger::Key(Code::KeyM | Code::KeyD | Code::ArrowUp | Code::ArrowDown)
            ))
}
#[derive(Clone, Copy, Deserialize)]
pub struct PttChange {
    binding: Option<Binding>,
}

#[derive(Clone, Serialize)]
struct LegacyPtt {
    binding: Binding,
    label: String,
}

fn legacy_ptt(preferences: &Preferences, code: &str) -> Option<LegacyPtt> {
    if preferences.has_ptt() || code.is_empty() {
        return None;
    }
    // The old DOM pointer button was zero-based with a different middle button.
    let binding = match code {
        "Mouse1" => Binding::mouse(ss_input::MouseButton::Middle),
        "Mouse2" => Binding::mouse(ss_input::MouseButton::Right),
        "Mouse3" => Binding::mouse(ss_input::MouseButton::Mouse4),
        "Mouse4" => Binding::mouse(ss_input::MouseButton::Mouse5),
        _ => {
            let key: ss_input::Code = serde_json::from_value(code.into()).ok()?;
            if key.is_modifier() || matches!(key, ss_input::Code::Escape | ss_input::Code::Tab) {
                return None;
            }
            Binding::key(key)
        }
    };
    Some(LegacyPtt {
        binding,
        label: binding.label(),
    })
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent flags serialized for the webview"
)]
pub struct Snapshot {
    legacy_ptt: Option<LegacyPtt>,
    backend: String,
    preferences: Preferences,
    labels: Vec<String>,
    running: bool,
    capturing: bool,
    suspended: bool,
    mouse: bool,
    capture_supported: bool,
    system_binding: bool,
    permission: Option<String>,
    limitations: Vec<String>,
    linux: bool,
    error: String,
    events: Vec<String>,
}
#[derive(Default)]
struct Runtime {
    // During Apply, snapshots still describe the committed key and no
    // events from the newly staged listener may reach voice.
    previous: Option<Preferences>,
    preferences: Preferences,
    backend: Option<Arc<Backend>>,
    handle: Option<Handle>,
    capturing: bool,
    password: bool,
    suspension_revision: u64,
    generation: u64,
    error: String,
    events: VecDeque<String>,
    /// The listener stopped for want of access: a start that found the
    /// permission missing, or a running tap the backend stopped. Regaining
    /// window focus then rechecks it (T-049, T-108).
    retry_on_focus: bool,
    #[cfg(target_os = "linux")]
    portal_settings: ss_input::linux::portal::Settings,
}
impl Runtime {
    /// Block listener restarts before awaiting the voice lock. A fast blur
    /// may supersede the pending stop and must still restart the listener,
    /// discarding key events queued while the password field was focused.
    fn request_suspension(&mut self, suspended: bool, revision: u64) -> bool {
        if revision <= self.suspension_revision {
            return false;
        }
        self.suspension_revision = revision;
        if suspended {
            self.password = true;
        }
        self.password
    }
}
pub struct InputManager {
    runtime: Mutex<Runtime>,
    tx: tokio::sync::mpsc::Sender<(u64, PttEvent)>,
    overflow: AtomicBool,
    inhibited: AtomicBool,
    capture_epoch: AtomicU64,
}
impl InputManager {
    pub(crate) fn with_ptt(&self, change: PttChange) -> Result<Preferences, ApiError> {
        self.lock().preferences.with_ptt(change)
    }
    pub(crate) fn has_global_ptt(&self) -> bool {
        let rt = self.lock();
        rt.handle.is_some() && rt.preferences.has_ptt()
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, Runtime> {
        crate::state::lock(&self.runtime)
    }
}
fn record(rt: &mut Runtime, text: impl Into<String>) {
    if rt.events.len() == 10 {
        rt.events.pop_front();
    }
    rt.events.push_back(text.into());
}
fn stop(rt: &mut Runtime) {
    rt.generation = rt.generation.wrapping_add(1);
    if let Some(handle) = rt.handle.take() {
        let _ = handle.stop();
    }
}
fn detect(app: &tauri::AppHandle<impl tauri::Runtime>, rt: &mut Runtime) -> Arc<Backend> {
    #[cfg(target_os = "linux")]
    {
        let tx = app.state::<InputManager>().tx.clone();
        let generation = rt.generation;
        let target = app.clone();
        Arc::new(Backend::detect_linux(ss_input::linux::Options {
            allow_evdev: rt.preferences.allow_evdev,
            portal: ss_input::linux::portal::Options {
                push_to_talk: rt.preferences.portal.then(|| "F13".into()),
                toggle_mute: rt.preferences.portal.then(|| "F14".into()),
                toggle_deafen: rt.preferences.portal.then(|| "F15".into()),
                settings: rt.portal_settings.clone(),
                on_action: Some(Arc::new(move |action| {
                    use ss_input::linux::portal::Action;
                    let event = match action {
                        Action::ToggleMute => PttEvent::ToggleMute,
                        Action::ToggleDeafen => PttEvent::ToggleDeafen,
                    };
                    if tx.try_send((generation, event)).is_err() {
                        target
                            .state::<InputManager>()
                            .overflow
                            .store(true, Ordering::Release);
                    }
                })),
            },
        }))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (app, rt);
        Arc::new(Backend::detect())
    }
}
fn start(app: &tauri::AppHandle, rt: &mut Runtime) -> Result<(), ApiError> {
    app.state::<InputManager>()
        .inhibited
        .store(true, Ordering::Release);
    stop(rt);
    rt.error.clear();
    rt.backend = None;
    if !rt.preferences.enabled() || rt.password || rt.capturing {
        return Ok(());
    }
    let backend = detect(app, rt);
    let caps = backend.capabilities();
    // This attempt prompts once; a grant is picked up on the next focus.
    rt.retry_on_focus = caps.needs_permission.is_some();
    if caps.binding_set_by_system && !rt.preferences.portal {
        rt.backend = Some(backend);
        return Err(error(
            "This compositor owns shortcuts. Enable system-managed shortcuts instead.",
        ));
    }
    if !caps.binding_set_by_system && rt.preferences.portal {
        rt.backend = Some(backend);
        return Err(error(
            "System-managed shortcuts are unavailable in this session.",
        ));
    }
    if !caps.mouse_buttons
        && rt
            .preferences
            .bindings()
            .iter()
            .any(|b| matches!(b.trigger, ss_input::Trigger::Mouse(_)))
    {
        return Err(error("This backend cannot bind mouse buttons"));
    }
    rt.backend = Some(Arc::clone(&backend));
    let tx = app.state::<InputManager>().tx.clone();
    let generation = rt.generation;
    let target = app.clone();
    let handle = backend
        .start(Box::new(move |event| {
            if tx.try_send((generation, event)).is_err() {
                target
                    .state::<InputManager>()
                    .overflow
                    .store(true, Ordering::Release);
            }
        }))
        .map_err(|e| start_failed(rt, &e))?;
    // The audio worker owns the configured tail. Native input only debounces.
    handle
        .set_release_delay(Duration::ZERO)
        .map_err(|e| start_failed(rt, &e))?;
    if !caps.binding_set_by_system {
        handle
            .update_bindings(&rt.preferences.bindings())
            .map_err(|e| start_failed(rt, &e))?;
    }
    rt.handle = Some(handle);
    rt.retry_on_focus = false;
    app.state::<InputManager>()
        .inhibited
        .store(false, Ordering::Release);
    rt.error.clear();
    record(rt, "Listener started");
    Ok(())
}
/// Keep the focus retry when macOS access went away during the start, after
/// the capability check. Secure input does not end up here: the listener
/// starts paused and resumes by itself.
fn start_failed(rt: &mut Runtime, e: &ss_input::Error) -> ApiError {
    rt.retry_on_focus |= matches!(
        e,
        ss_input::Error::PermissionRequired {
            permission: ss_input::Permission::InputMonitoring,
            ..
        }
    );
    error(e)
}
/// Whether regaining window focus should start the listener again: it
/// stopped for want of access, and the capability check, which never
/// prompts, now finds the access there. A start while access is still
/// missing would prompt again, so it waits for the next focus.
fn restarts_on_focus(rt: &Runtime, caps: &ss_input::Caps) -> bool {
    rt.retry_on_focus
        && rt.handle.is_none()
        && !rt.password
        && !rt.capturing
        && rt.preferences.enabled()
        && caps.needs_permission.is_none()
}
/// Recheck input access when the main window gains focus, so a grant made
/// in System Settings starts the listener without a restart (T-049).
pub fn recheck(app: &tauri::AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(manager) = app.try_state::<InputManager>() else {
            return;
        };
        let mut rt = manager.lock();
        if !rt.retry_on_focus || rt.handle.is_some() {
            return;
        }
        let backend = rt.backend.clone().unwrap_or_else(|| detect(&app, &mut rt));
        if restarts_on_focus(&rt, &backend.capabilities())
            && let Err(e) = start(&app, &mut rt)
        {
            rt.error = e.message;
        }
    });
}
fn snapshot(app: &tauri::AppHandle<impl tauri::Runtime>, rt: &mut Runtime) -> Snapshot {
    let backend = rt.backend.clone().unwrap_or_else(|| detect(app, rt));
    let caps = backend.capabilities();
    let saved = rt.previous.as_ref().unwrap_or(&rt.preferences);
    Snapshot {
        legacy_ptt: if saved.has_ptt() || caps.binding_set_by_system {
            None
        } else {
            crate::audio::load(app)
                .ok()
                .and_then(|audio| legacy_ptt(saved, &audio.binding))
        },
        backend: backend.name().to_owned(),
        preferences: saved.clone(),
        labels: [saved.ptt, saved.mute, saved.deafen]
            .into_iter()
            .map(|b| b.map_or_else(|| "Not bound".into(), |b| b.label()))
            .collect(),
        running: rt.handle.is_some() && rt.previous.is_none(),
        capturing: rt.capturing,
        suspended: rt.password || paused(rt),
        mouse: caps.mouse_buttons,
        capture_supported: !caps.binding_set_by_system && (caps.passthrough || caps.mouse_buttons),
        system_binding: caps.binding_set_by_system,
        permission: caps.needs_permission.map(|p| p.to_string()),
        limitations: caps.limitations,
        linux: cfg!(target_os = "linux"),
        error: rt.error.clone(),
        events: rt.events.iter().cloned().collect(),
    }
}
async fn release(app: &tauri::AppHandle<impl tauri::Runtime>) {
    if let Some(v) = app.state::<AppState>().voice.lock().await.as_mut() {
        v.release_ptt();
    }
}
pub fn init(app: &tauri::AppHandle) {
    let (tx, rx) = tokio::sync::mpsc::channel(64);
    // Load preferences before the first snapshot or save. Start the listener
    // separately so driver setup never blocks window creation.
    let mut runtime = Runtime::default();
    match load_shortcuts(app) {
        Ok(p) => runtime.preferences = p,
        Err(e) => runtime.error = e.message,
    }
    app.manage(InputManager {
        runtime: Mutex::new(runtime),
        tx,
        overflow: AtomicBool::new(false),
        inhibited: AtomicBool::new(true),
        capture_epoch: AtomicU64::new(0),
    });
    let target = app.clone();
    tauri::async_runtime::spawn(async move {
        let startup = target.clone();
        let _ = tauri::async_runtime::spawn_blocking(move || {
            let manager = startup.state::<InputManager>();
            let mut rt = manager.lock();
            if rt.generation == 0
                && rt.preferences.enabled()
                && let Err(e) = start(&startup, &mut rt)
            {
                rt.error = e.message;
            }
        })
        .await;
        drive(target, rx).await;
    });
}
/// Identifies one call for [`PttArming`].
pub(crate) fn session_identity(voice: &crate::voice::ActiveVoice) -> usize {
    Arc::as_ptr(&voice.session) as usize
}
/// Apply one global PTT key event. Waits only for the voice lock, which no
/// command holds across the network; connection state is read from the
/// call's own store, never through the client map.
pub(crate) async fn apply_ptt(
    state: &AppState,
    arming: &mut PttArming,
    pressed: bool,
    allowed: impl FnOnce() -> bool,
) {
    let mut voice = state.voice.lock().await;
    let Some(active) = voice.as_mut() else {
        return;
    };
    if !allowed() {
        return;
    }
    match arming.key(session_identity(active), active.connected(), pressed) {
        PttAction::Release => active.release_ptt(),
        PttAction::Set(open) => active.session.set_ptt(open),
    }
}
async fn drive(
    app: tauri::AppHandle<impl tauri::Runtime>,
    mut rx: tokio::sync::mpsc::Receiver<(u64, PttEvent)>,
) {
    let mut tick = tokio::time::interval(Duration::from_millis(50));
    let mut arming = PttArming::default();
    let mut tray_state = None;
    let mut was_paused = false;
    loop {
        tokio::select! {
            incoming = rx.recv() => {
                let Some((generation, event)) = incoming else { break };
                if !accept(&app, generation, event) {
                    continue;
                }
                let _ = app.emit("ss://test-shortcut", event.to_string());
                match event {
                    PttEvent::Pressed | PttEvent::Released => {
                        let state = app.state::<AppState>();
                        // Secure input started after this press was queued: count it as a release.
                        let paused = listener_paused(&app);
                        // A capture or save can retire this listener while the voice lock is busy.
                        apply_ptt(&state, &mut arming, event == PttEvent::Pressed && !paused, || {
                            let manager = app.state::<InputManager>();
                            let rt = manager.lock();
                            !manager.inhibited.load(Ordering::Acquire) && rt.previous.is_none() && rt.generation == generation
                        }).await;
                        if paused {
                            // Close at once, without the release delay.
                            release(&app).await;
                        }
                    }
                    PttEvent::ToggleSharing=>{
                        if let Some(id)=app.state::<crate::stream::Sharing>().shortcut_target(){
                            let _=app.emit("ss://toggle-sharing",id);
                        }
                    }
                    PttEvent::ToggleMute => toggle_guarded(&app, false, Some(generation)),
                    PttEvent::ToggleDeafen => toggle_guarded(&app, true, Some(generation)),
                }
            }
            _ = tick.tick() => {
                let condition = listener_condition(&app);
                let paused = condition == Condition::Paused;
                if paused != was_paused {
                    was_paused = paused;
                    // The window reads the new state with input_snapshot.
                    let _ = app.emit("ss://shortcuts", ());
                }
                match condition {
                    Condition::Listening => {}
                    // The listener itself asks for a fresh press afterwards.
                    Condition::Paused => release(&app).await,
                    Condition::Failed(_) => {
                        release(&app).await;
                        arming.disarm();
                    }
                }
                let state = app.state::<AppState>();
                let voice = state.voice.lock().await;
                arming.tick(voice.as_ref().map(session_identity));
                let current = voice.as_ref().map_or((false, false, false), |v| (true, v.muted, v.deafened));
                drop(voice);
                if tray_state != Some(current) {
                    tray_state = Some(current);
                    let (enabled, muted, deaf) = current;
                    if let Some(menu) = app.try_state::<TrayControls>() {
                        let _ = menu.mute.set_enabled(enabled);
                        let _ = menu.deafen.set_enabled(enabled);
                        let _ = menu.mute.set_checked(muted);
                        let _ = menu.deafen.set_checked(deaf);
                    }
                }
            }
        }
    }
}
/// Whether a queued event still belongs to the running, unsuspended listener.
fn accept(app: &tauri::AppHandle<impl tauri::Runtime>, generation: u64, event: PttEvent) -> bool {
    let manager = app.state::<InputManager>();
    let mut rt = manager.lock();
    let allowed = !manager.inhibited.load(Ordering::Acquire)
        && rt.generation == generation
        && rt.handle.is_some()
        && !rt.password
        && rt.previous.is_none()
        && !rt.capturing;
    if allowed {
        record(&mut rt, event.to_string());
    }
    allowed
}
#[derive(Debug, PartialEq, Eq)]
enum Condition {
    Listening,
    /// Secure input is on: a password field in any app, or a terminal with
    /// Secure Keyboard Entry. The listener resumes by itself.
    Paused,
    Failed(String),
}
fn condition(overflow: bool, status: Result<(), ss_input::Error>) -> Condition {
    if overflow {
        return Condition::Failed("Input queue overflow; shortcuts stopped".to_owned());
    }
    match status {
        Ok(()) => Condition::Listening,
        Err(ss_input::Error::SecureInput) => Condition::Paused,
        Err(e) => Condition::Failed(e.to_string()),
    }
}
fn listener_status(rt: &Runtime) -> Result<(), ss_input::Error> {
    rt.handle.as_ref().map_or(Ok(()), Handle::status)
}
fn paused(rt: &Runtime) -> bool {
    condition(false, listener_status(rt)) == Condition::Paused
}
fn listener_paused(app: &tauri::AppHandle<impl tauri::Runtime>) -> bool {
    paused(&app.state::<InputManager>().lock())
}
/// Check the listener, and stop it after a queue overflow or backend error.
fn listener_condition(app: &tauri::AppHandle<impl tauri::Runtime>) -> Condition {
    let manager = app.state::<InputManager>();
    let mut rt = manager.lock();
    let overflow = manager.overflow.swap(false, Ordering::AcqRel);
    let condition = condition(overflow, listener_status(&rt));
    if let Condition::Failed(e) = &condition {
        // The backend stops the tap when access is revoked; regaining focus
        // starts it again once access is back. A portal session is the
        // compositor's, and restarting one can prompt.
        rt.retry_on_focus = !overflow && !rt.preferences.portal;
        manager.inhibited.store(true, Ordering::Release);
        stop(&mut rt);
        rt.error.clone_from(e);
        record(&mut rt, "Listener stopped after backend error");
    }
    condition
}
pub struct TrayControls {
    pub mute: tauri::menu::CheckMenuItem<tauri::Wry>,
    pub deafen: tauri::menu::CheckMenuItem<tauri::Wry>,
}
pub fn toggle(app: &tauri::AppHandle, deafen: bool) {
    toggle_guarded(app, deafen, None);
}
/// Toggle mute or deafen from a global shortcut or the tray. It never waits
/// for `operations`, so a connect or join in flight cannot drop the toggle.
fn toggle_guarded(
    app: &tauri::AppHandle<impl tauri::Runtime>,
    deafen: bool,
    generation: Option<u64>,
) {
    let target = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Some(generation) = generation {
            let manager = target.state::<InputManager>();
            let rt = manager.lock();
            if manager.inhibited.load(Ordering::Acquire)
                || rt.previous.is_some()
                || rt.generation != generation
            {
                return;
            }
        }
        let state = target.state::<AppState>();
        if state.voice.lock().await.is_none() {
            return;
        }
        if let Err(e) = crate::voice::set_self_state(&state, deafen, None).await {
            target.state::<InputManager>().lock().error = e.message;
        }
        let _ = target.emit("ss://voice-session", ());
    });
}
#[tauri::command]
pub async fn input_snapshot(app: tauri::AppHandle) -> Result<Snapshot, ApiError> {
    tauri::async_runtime::spawn_blocking(move || {
        let manager = app.state::<InputManager>();
        Ok(snapshot(&app, &mut manager.lock()))
    })
    .await
    .map_err(error)?
}
fn load_shortcuts(app: &tauri::AppHandle) -> Result<Preferences, ApiError> {
    let settings = &app.state::<AppState>().audio_settings;
    let prefs: Preferences = settings
        .shortcuts()
        .map_err(error)?
        .map(serde_json::from_value)
        .transpose()
        .map_err(error)?
        .unwrap_or_default();
    prefs.validate()?;
    Ok(prefs)
}

fn restore_listener(app: &tauri::AppHandle, rt: &mut Runtime) {
    let Some(old) = rt.previous.take() else {
        return;
    };
    rt.preferences = old;
    if let Err(e) = start(app, rt) {
        rt.error = e.message;
    }
}

/// Called under AppState::operations. Keep events inhibited while a new
/// binding, its audio settings and the active call are being committed.
pub(crate) async fn apply(
    app: &tauri::AppHandle,
    shortcuts: Option<Preferences>,
    audio: Option<(&crate::audio::AudioPreferences, ss_client_core::AudioConfig)>,
) -> Result<Snapshot, ApiError> {
    let settings = Arc::clone(&app.state::<AppState>().audio_settings);
    let mut updates = Vec::new();
    if let Some(ref prefs) = shortcuts {
        let value = serde_json::to_value(prefs).map_err(error)?;
        updates.push((SHORTCUTS, Some(value)));
    }
    if let Some((prefs, _)) = &audio {
        let value = serde_json::to_value(prefs).map_err(error)?;
        updates.push((PREFERENCES, Some(value)));
    }
    let manager = app.state::<InputManager>();
    if shortcuts.is_some() {
        let mut rt = manager.lock();
        if rt.capturing || rt.password {
            return Err(error(
                "Finish capture or leave private input before saving.",
            ));
        }
        rt.previous = Some(rt.preferences.clone());
    }
    release(app).await;
    if let Some(prefs) = shortcuts {
        let target = app.clone();
        let staged = tauri::async_runtime::spawn_blocking(move || {
            let manager = target.state::<InputManager>();
            let mut rt = manager.lock();
            if rt.password {
                return Err(error("Leave private input before saving."));
            }
            rt.preferences = prefs;
            // Pause/resume also has a focused-window implementation. Preserve
            // that option on systems with no native listener. PTT has none.
            if let Err(e) = start(&target, &mut rt) {
                if rt.preferences.has_ptt()
                    || rt.preferences.mute.is_some()
                    || rt.preferences.deafen.is_some()
                {
                    return Err(e);
                }
                rt.error = e.message;
            }
            Ok(())
        })
        .await
        .map_err(error)
        .and_then(std::convert::identity);
        if let Err(e) = staged {
            restore_listener(app, &mut manager.lock());
            return Err(e);
        }
    }
    // A failed save changes nothing, so only the listener needs restoring.
    let previous = match settings.save(updates).await {
        Ok(previous) => previous,
        Err(e) => {
            restore_listener(app, &mut manager.lock());
            return Err(error(e));
        }
    };
    let result = async {
        if let Some((_, config)) = audio {
            let state = app.state::<AppState>();
            let session = state
                .voice
                .lock()
                .await
                .as_ref()
                .map(|v| Arc::clone(&v.session));
            if let Some(session) = session {
                session.configure(config).await.map_err(error)?;
            }
        }
        Ok::<_, ApiError>(())
    }
    .await;
    if let Err(e) = result {
        restore_listener(app, &mut manager.lock());
        settings.save(previous).await.map_err(|save| {
            error(format!(
                "Audio update failed: {}. Restoring preferences failed: {save}",
                e.message
            ))
        })?;
        return Err(e);
    }
    let mut rt = manager.lock();
    rt.previous = None;
    Ok(snapshot(app, &mut rt))
}

#[tauri::command]
pub async fn save_shortcuts(
    app: tauri::AppHandle,
    mut preferences: Preferences,
) -> Result<Snapshot, ApiError> {
    let state = app.state::<AppState>();
    let _op = state.operations.lock().await;
    let current = app.state::<InputManager>().lock().preferences.clone();
    // The Global shortcuts editor cannot overwrite a later Audio edit.
    preferences.ptt = current.ptt;
    preferences.validate()?;
    if !preferences.has_ptt() && current.has_ptt() && crate::audio::load(&app)?.needs_global_ptt() {
        return Err(error(
            "Choose Voice activation in Audio before removing your push-to-talk shortcut.",
        ));
    }
    apply(&app, Some(preferences), None).await
}
#[tauri::command]
pub async fn suspend_shortcuts(
    app: tauri::AppHandle,
    suspended: bool,
    revision: u64,
) -> Result<(), ApiError> {
    {
        let manager = app.state::<InputManager>();
        let mut rt = manager.lock();
        if !rt.request_suspension(suspended, revision) {
            return Ok(());
        }
        if suspended {
            manager.inhibited.store(true, Ordering::Release);
        }
    }
    if suspended {
        release(&app).await;
    }
    tauri::async_runtime::spawn_blocking(move || {
        let manager = app.state::<InputManager>();
        let mut rt = manager.lock();
        if revision != rt.suspension_revision {
            return Ok(());
        }
        rt.password = suspended;
        if suspended {
            stop(&mut rt);
            if rt.capturing
                && let Some(b) = &rt.backend
            {
                let _ = b.cancel_capture();
            }
            record(&mut rt, "Suspended for private input");
        } else if let Err(e) = start(&app, &mut rt) {
            rt.error = e.message;
        }
        Ok(())
    })
    .await
    .map_err(error)?
}
#[tauri::command]
pub async fn capture_shortcut(app: tauri::AppHandle) -> Result<serde_json::Value, ApiError> {
    let epoch = app
        .state::<InputManager>()
        .capture_epoch
        .fetch_add(1, Ordering::AcqRel)
        + 1;
    app.state::<InputManager>()
        .inhibited
        .store(true, Ordering::Release);
    release(&app).await;
    tauri::async_runtime::spawn_blocking(move || {
        let backend = {
            let manager = app.state::<InputManager>();
            let mut rt = manager.lock();
            if manager.capture_epoch.load(Ordering::Acquire) != epoch {
                manager.inhibited.store(rt.password||rt.capturing||rt.handle.is_none(),Ordering::Release);
                return Err(error("Capture cancelled"));
            }
            if rt.capturing || rt.password || rt.previous.is_some() {
                manager.inhibited.store(rt.password || rt.capturing || rt.handle.is_none(),Ordering::Release);
                return Err(error(
                    "Capture is unavailable while suspended or already capturing",
                ));
            }
            let b = detect(&app, &mut rt);
            let caps = b.capabilities();
            if caps.binding_set_by_system || !(caps.passthrough || caps.mouse_buttons) {
                manager.inhibited.store(rt.password||rt.handle.is_none(),Ordering::Release);
                return Err(error("Binding capture is unavailable on this backend; use system shortcut settings if supported"));
            }
            stop(&mut rt);
            rt.capturing = true;
            rt.backend = Some(Arc::clone(&b));
            b
        };
        let result = backend
            .capture_next(Duration::from_secs(15))
            .map_err(error)
            .and_then(|b| match b {
                CapturedBinding::Binding(b) => {
                    Ok(serde_json::json!({"binding":b,"label":b.label()}))
                }
                CapturedBinding::SetBySystem => {
                    Err(error("Configure shortcuts through the compositor"))
                }
                _ => Err(error("Unsupported capture result")),
            });
        let manager = app.state::<InputManager>();
        let mut rt = manager.lock();
        rt.capturing = false;
        if let Err(e) = start(&app, &mut rt) {
            rt.error = e.message;
        }
        result
    })
    .await
    .map_err(error)?
}
#[tauri::command]
pub async fn cancel_shortcut_capture(app: tauri::AppHandle) -> Result<(), ApiError> {
    app.state::<InputManager>()
        .capture_epoch
        .fetch_add(1, Ordering::AcqRel);
    tauri::async_runtime::spawn_blocking(move || {
        let manager = app.state::<InputManager>();
        let rt = manager.lock();
        if rt.capturing
            && let Some(b) = &rt.backend
        {
            b.cancel_capture().map_err(error)?;
        }
        Ok(())
    })
    .await
    .map_err(error)?
}
#[tauri::command]
pub async fn configure_system_shortcuts(app: tauri::AppHandle) -> Result<(), ApiError> {
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(target_os = "linux")]
        {
            app.state::<InputManager>()
                .lock()
                .portal_settings
                .configure()
                .map_err(error)
        }
        #[cfg(target_os = "macos")]
        {
            let _ = app;
            std::process::Command::new("/usr/bin/open")
                .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent")
                .spawn()
                .map_err(error)?;
            Ok(())
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            let _ = app;
            Err(error(
                "No shortcut permission settings are needed on this platform",
            ))
        }
    })
    .await
    .map_err(error)?
}

#[cfg(test)]
mod paused_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use ss_input::{Code, MouseButton};

    #[test]
    fn old_focused_keys_are_only_suggestions_until_confirmed() {
        let prefs = Preferences::default();
        for (code, expected) in [
            ("KeyV", Binding::key(Code::KeyV)),
            ("Space", Binding::key(Code::Space)),
            ("Mouse1", Binding::mouse(MouseButton::Middle)),
            ("Mouse2", Binding::mouse(MouseButton::Right)),
            ("Mouse3", Binding::mouse(MouseButton::Mouse4)),
            ("Mouse4", Binding::mouse(MouseButton::Mouse5)),
        ] {
            let suggestion = legacy_ptt(&prefs, code).unwrap();
            assert_eq!(suggestion.binding, expected);
            assert_eq!(suggestion.label, expected.label());
            assert!(!prefs.enabled());
            let confirmed = prefs
                .with_ptt(PttChange {
                    binding: Some(suggestion.binding),
                })
                .unwrap();
            assert_eq!(confirmed.bindings(), [expected]);
            assert!(legacy_ptt(&confirmed, "KeyZ").is_none());
        }
        for code in ["", "Unidentified", "Tab", "Escape", "ControlLeft", "Mouse0"] {
            assert!(legacy_ptt(&prefs, code).is_none());
        }
        let managed = Preferences {
            portal: true,
            ..prefs
        };
        assert!(legacy_ptt(&managed, "Space").is_none());
        assert!(managed.with_ptt(PttChange { binding: None }).is_err());
    }

    #[test]
    fn talk_key_edit_preserves_other_actions_and_rejects_conflicts() {
        let prefs = Preferences {
            ptt: Some(Binding::key(Code::KeyV)),
            mute: Some(Binding::key(Code::F1)),
            deafen: Some(Binding::key(Code::F2)),
            sharing: Some(Binding::key(Code::F3)),
            ..Preferences::default()
        };
        let change = |key| {
            prefs.with_ptt(PttChange {
                binding: Some(Binding::key(key)),
            })
        };
        for key in [Code::F1, Code::F2, Code::F3, Code::Escape] {
            assert!(change(key).is_err());
        }
        let reserved = serde_json::from_str(
            r#"{"binding":{"trigger":{"key":"KeyD"},"modifiers":{"ctrl":true,"shift":true}}}"#,
        )
        .unwrap();
        assert!(prefs.with_ptt(reserved).is_err());
        let updated = change(Code::KeyT).unwrap();
        assert_eq!(prefs.ptt, Some(Binding::key(Code::KeyV)));
        assert_eq!(updated.ptt, Some(Binding::key(Code::KeyT)));
        assert_eq!(updated.bindings()[1..], prefs.bindings()[1..]);
    }
    #[test]
    fn defaults_do_not_enable_a_listener_and_trigger_conflicts_are_rejected() {
        let mut p = Preferences::default();
        assert!(!p.enabled());
        assert_eq!(p.bindings().len(), 0);
        p.ptt = Some(Binding::key(ss_input::Code::KeyV));
        p.mute = p.ptt;
        assert!(p.validate().is_err());
        p.mute = Some(Binding::key(ss_input::Code::KeyM));
        assert!(p.validate().is_ok());
        assert_eq!(p.bindings()[1].action, ShortcutAction::ToggleMute);
    }
    #[test]
    fn one_shortcut_for_mute_and_deafen_only_deafens() {
        let key = Binding::key(Code::KeyM);
        let shared = Preferences {
            mute: Some(key),
            deafen: Some(key),
            ..Preferences::default()
        };
        assert!(shared.validate().is_ok());
        assert_eq!(
            shared.bindings(),
            [key.with_action(ShortcutAction::ToggleDeafen)]
        );
        for conflicting in [
            Preferences {
                ptt: Some(key),
                ..shared.clone()
            },
            Preferences {
                sharing: Some(key),
                ..shared.clone()
            },
            // Ctrl+M and M would both fire, so this isn't one shortcut.
            Preferences {
                mute: Some(
                    serde_json::from_str(r#"{"trigger":{"key":"KeyM"},"modifiers":{"ctrl":true}}"#)
                        .unwrap(),
                ),
                ..shared.clone()
            },
        ] {
            assert!(conflicting.validate().is_err());
        }
    }
    #[test]
    fn diagnostics_keep_only_ten_semantic_events() {
        let mut rt = Runtime::default();
        for i in 0..15 {
            record(&mut rt, format!("action {i}"));
        }
        assert_eq!(rt.events.len(), 10);
        assert_eq!(rt.events.front().unwrap(), "action 5");
        let generation = rt.generation;
        stop(&mut rt);
        assert_ne!(rt.generation, generation);
    }
    #[test]
    fn rapid_password_blur_still_requires_a_listener_restart() {
        let mut rt = Runtime::default();
        assert!(!rt.request_suspension(false, 1), "initial page load");
        assert!(rt.request_suspension(true, 2));
        assert!(rt.password, "private input must block competing starts");
        assert!(
            rt.request_suspension(false, 3),
            "blur before stop completes"
        );
        assert!(rt.password, "remain inhibited until the restart");
        assert!(!rt.request_suspension(true, 2), "stale focus");
        assert_eq!(rt.suspension_revision, 3);
    }
    #[test]
    fn regaining_focus_restarts_a_listener_that_waited_for_access_once_it_is_granted() {
        let granted = ss_input::Caps::mock();
        let mut missing = ss_input::Caps::mock();
        missing.needs_permission = Some(ss_input::Permission::InputMonitoring);
        let mut rt = Runtime {
            retry_on_focus: true,
            ..Runtime::default()
        };
        assert!(!restarts_on_focus(&rt, &granted), "nothing is bound");
        rt.preferences.ptt = Some(Binding::key(ss_input::Code::KeyV));
        assert!(
            !restarts_on_focus(&rt, &missing),
            "a start while access is missing would prompt again"
        );
        assert!(
            restarts_on_focus(&rt, &granted),
            "access granted in System Settings starts the listener"
        );
        rt.password = true;
        assert!(
            !restarts_on_focus(&rt, &granted),
            "suspended for a password"
        );
        rt.password = false;
        rt.capturing = true;
        assert!(
            !restarts_on_focus(&rt, &granted),
            "binding capture owns input"
        );
        rt.capturing = false;
        rt.retry_on_focus = false;
        assert!(
            !restarts_on_focus(&rt, &granted),
            "other start failures are not retried on every focus"
        );
    }
    #[test]
    fn secure_input_pauses_the_listener_and_other_errors_stop_it() {
        let missing = || ss_input::Error::PermissionRequired {
            permission: ss_input::Permission::InputMonitoring,
            settings_url: None,
        };
        assert_eq!(condition(false, Ok(())), Condition::Listening);
        assert_eq!(
            condition(false, Err(ss_input::Error::SecureInput)),
            Condition::Paused,
            "it resumes by itself"
        );
        assert_eq!(
            condition(false, Err(missing())),
            Condition::Failed(missing().to_string())
        );
        for status in [Ok(()), Err(ss_input::Error::SecureInput)] {
            assert!(
                matches!(condition(true, status), Condition::Failed(_)),
                "a lost event stops shortcuts, paused or not"
            );
        }
    }
    #[test]
    fn a_start_that_loses_access_midway_is_retried_on_focus() {
        // Access can be revoked after the capability check found it.
        let mut rt = Runtime {
            preferences: Preferences {
                ptt: Some(Binding::key(Code::KeyV)),
                ..Preferences::default()
            },
            ..Runtime::default()
        };
        let failed = start_failed(
            &mut rt,
            &ss_input::Error::PermissionRequired {
                permission: ss_input::Permission::InputMonitoring,
                settings_url: None,
            },
        );
        assert!(failed.message.contains("Input Monitoring"));
        assert!(restarts_on_focus(&rt, &ss_input::Caps::mock()));

        rt.retry_on_focus = false;
        start_failed(&mut rt, &ss_input::Error::Unavailable("no tap".into()));
        assert!(!restarts_on_focus(&rt, &ss_input::Caps::mock()));
    }
}
