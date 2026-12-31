//! Dedicated audio worker. Device callbacks remain inside `ss-audio`.

use std::{
    collections::VecDeque,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU16, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use parking_lot::{Mutex, RwLock};
use rtrb::{Consumer, Producer};
use ss_audio::{
    device::{self, Attempt, DeviceEvent, Direction, GraphConfig, Recovery, Route},
    mixer::StereoFrame,
    processing::{Chain, EchoPath, MAX_RENDER_BATCH},
    vad::Vad,
};
use ss_core::VoiceProfile;
use tokio::sync::watch;

use crate::{
    ClientEvent,
    connection::{IncomingMedia, MediaLink},
    sound_pack::SoundPack,
};

use super::{
    AudioConfig, AudioSource, Clip, Cue, DeviceBackend, TalkGate, VoiceDeviceState,
    graph::{GraphSnapshot, TrackSpec, VoiceGraph},
    host::{Duplex, DuplexConfig, Host, Hosts, Input, Output},
    playback::Playback,
};

pub(super) enum Update {
    Configure {
        config: AudioConfig,
        reply: tokio::sync::oneshot::Sender<Result<(), String>>,
    },
    Tracks {
        own: u32,
        remote: Vec<TrackSpec>,
    },
    Cue(Cue),
    Preview(Clip),
    StopPreview,
    Bitrate(u32),
    DeviceBackend {
        backend: DeviceBackend,
        reply: tokio::sync::oneshot::Sender<Result<(), String>>,
    },
}

#[derive(Debug, Clone, Default)]
pub(super) struct WorkerStats {
    pub graph: GraphSnapshot,
    pub gate: TalkGate,
    pub device_backend: DeviceBackend,
    pub processing: ss_audio::processing::ProcessingConfig,
    pub input_dbfs: f32,
    pub activation_dbfs: Option<f32>,
    pub underruns: u64,
    pub overruns: u64,
    pub processing_latency: Duration,
    pub processing_monitor: Option<ss_audio::processing::Monitor>,
    pub input_rate: Option<u32>,
    pub output_rate: Option<u32>,
    pub backend: Option<&'static str>,
    pub processing_over_budget: u64,
    /// Playback queue level and the pacer's adjustments.
    pub playback: PacingStats,
    /// The worker thread runs in the OS real-time audio class.
    pub realtime: bool,
    /// Why it does not, when the OS refused (on Linux: rtkit).
    pub realtime_error: Option<Arc<str>>,
}

#[derive(Debug, Default)]
enum PttState {
    #[default]
    Idle,
    Held,
    Released(Instant),
}

impl PttState {
    fn open(&self, now: Instant, delay: Duration) -> bool {
        match self {
            Self::Idle => false,
            Self::Held => true,
            Self::Released(at) => now.saturating_duration_since(*at) < delay,
        }
    }
}

pub(super) struct Shared {
    pub playback: Playback,
    pub stats: RwLock<WorkerStats>,
    ptt: Mutex<PttState>,
    may_speak: AtomicBool,
    pub muted: AtomicBool,
    pub deaf: Arc<AtomicBool>,
    pub cue_mask: AtomicU16,
    /// Replaced as a whole. Nobody holds this lock for longer than a clone.
    pub sounds: Mutex<SoundPack>,
    /// The settings in use, for the session that follows this one. A device
    /// that is unplugged keeps its place here.
    pub config: Mutex<AudioConfig>,
}

/// Which devices a new worker may start on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Opening {
    /// Exactly the chosen devices, or fail: someone is waiting for the answer.
    Chosen,
    /// What is there. The default stands in for a chosen device that is
    /// missing, until it is back. For settings that were in use already.
    Available,
}

impl Shared {
    fn blocked(&self) -> bool {
        self.muted.load(Ordering::Relaxed)
            || self.deaf.load(Ordering::Relaxed)
            || !self.may_speak.load(Ordering::Relaxed)
    }

    pub(super) fn set_speaking_allowed(&self, allowed: bool) {
        self.may_speak.store(allowed, Ordering::Relaxed);
        if !allowed {
            self.release_ptt();
        }
    }

    // A forced release (e.g. listener suspension) must bypass the normal key-up delay.
    fn release_ptt(&self) {
        *self.ptt.lock() = PttState::Idle;
    }

    fn set_ptt(&self, pressed: bool, now: Instant) {
        let mut state = self.ptt.lock();
        if !self.may_speak.load(Ordering::Relaxed) {
            return;
        }
        if pressed {
            *state = PttState::Held;
        } else if matches!(*state, PttState::Held) {
            *state = if self.blocked() {
                PttState::Idle
            } else {
                PttState::Released(now)
            };
        }
    }

    /// Unmuting may restore a held key, never the tail of a released key.
    pub(super) fn cancel_ptt_tail(&self) {
        let mut state = self.ptt.lock();
        if matches!(*state, PttState::Released(_)) {
            *state = PttState::Idle;
        }
    }
}

/// Workers that were told to stop, each until its thread has ended and closed
/// its devices. For the whole process, as the devices are: the next session
/// can be on another server.
static STOPPING: Mutex<Vec<watch::Receiver<()>>> = Mutex::new(Vec::new());

/// Wait until every voice session that was stopped or given up has closed its
/// devices. Call this before opening devices again.
///
/// Dropping a [`super::VoiceSession`], or one that is starting, does not wait
/// for them, because opening a device can take a while.
pub async fn released() {
    loop {
        let next = {
            let mut stopping = STOPPING.lock();
            stopping.retain(running);
            stopping.first().cloned()
        };
        let Some(mut worker) = next else { return };
        // Nothing is ever sent. The error is the thread's end.
        while worker.changed().await.is_ok() {}
    }
}

fn running(worker: &watch::Receiver<()>) -> bool {
    worker.has_changed().is_ok()
}

pub(super) struct WorkerHandle {
    pub updates: SyncSender<Update>,
    pub incoming: SyncSender<IncomingMedia>,
    pub shared: Arc<Shared>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    /// Closed when the thread ends.
    ended: watch::Receiver<()>,
}

impl WorkerHandle {
    pub fn release_ptt(&self) {
        self.shared.release_ptt();
    }

    pub fn set_ptt(&self, pressed: bool) {
        self.shared.set_ptt(pressed, Instant::now());
    }

    pub fn stop(&self) {
        if !self.stop.swap(true, Ordering::AcqRel) {
            let mut stopping = STOPPING.lock();
            stopping.retain(running);
            stopping.push(self.ended.clone());
        }
    }

    pub async fn shutdown(mut self) {
        self.stop();
        if let Some(thread) = self.thread.take() {
            let _ = tokio::task::spawn_blocking(move || thread.join()).await;
        }
    }
}

impl Drop for WorkerHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

pub(super) async fn start(
    profile: VoiceProfile,
    bitrate: u32,
    config: AudioConfig,
    opening: Opening,
    media: MediaLink,
    events: tokio::sync::broadcast::Sender<ClientEvent>,
    hosts: Hosts,
) -> Result<WorkerHandle, String> {
    let (updates, update_rx) = mpsc::sync_channel(256);
    let (incoming, incoming_rx) = mpsc::sync_channel(1024);
    let shared = Arc::new(Shared {
        playback: Playback::default(),
        stats: RwLock::new(WorkerStats::default()),
        ptt: Mutex::default(),
        may_speak: AtomicBool::new(false),
        muted: AtomicBool::new(config.start_muted),
        deaf: Arc::new(AtomicBool::new(config.start_deafened)),
        cue_mask: AtomicU16::new(u16::MAX),
        sounds: Mutex::default(),
        config: Mutex::new(config.clone()),
    });
    let stop = Arc::new(AtomicBool::new(false));
    let (running, ended) = watch::channel(());
    let (ready_tx, ready_rx) = tokio::sync::oneshot::channel();
    let thread_shared = Arc::clone(&shared);
    let thread_stop = Arc::clone(&stop);
    let thread = thread::Builder::new()
        .name("ss-client-voice".to_owned())
        .spawn(move || {
            // Dropped last, after the devices, also in a panic.
            let _running = running;
            let result = Runtime::new(
                profile,
                bitrate,
                config,
                opening,
                media,
                events,
                update_rx,
                incoming_rx,
                thread_shared,
                thread_stop,
                hosts,
            );
            match result {
                Ok(mut runtime) => {
                    let _ = ready_tx.send(Ok(()));
                    runtime.run();
                }
                Err(error) => {
                    let _ = ready_tx.send(Err(error));
                }
            }
        })
        .map_err(|error| error.to_string())?;
    // Before the wait: the caller can give up while the devices open, and
    // dropping the handle is what stops the thread then.
    let handle = WorkerHandle {
        updates,
        incoming,
        shared,
        stop,
        thread: Some(thread),
        ended,
    };
    match ready_rx.await {
        Ok(Ok(())) => Ok(handle),
        Ok(Err(error)) => {
            handle.shutdown().await;
            Err(error)
        }
        Err(_) => Err("voice worker stopped during startup".to_owned()),
    }
}

/// Shared with setup jobs, which open streams while the worker keeps
/// running. The worker only ever `try_lock`s it.
type SharedHost = Arc<Mutex<Box<dyn Host>>>;

/// An open, or one that failed, waiting to be applied on the worker.
type Opened<S> = Option<Result<S, device::Error>>;

struct Devices {
    host: SharedHost,
    capture_config: GraphConfig,
    capture: Option<Input>,
    playback: Option<Output>,
    voice_processing: Option<Duplex>,
    /// What is wanted but not open, and when to try again.
    recover: Recover,
    /// A failure was already reported for the stream that is closed now:
    /// capture (or Apple's unit), then playback. Retries stay quiet.
    notified: [bool; 2],
    /// The routes last sent to the UI.
    reported: Option<(Route, Route)>,
    voice_muted: bool,
    voice_mode: ss_audio::device::MicrophoneMode,
}

enum Recover {
    Portable {
        capture: Recovery,
        playback: Recovery,
    },
    /// Apple's unit follows the system defaults: it is open, or reopening is
    /// due at this time.
    Duplex { due: Option<Instant> },
}

/// The part of [`Devices`] that may leave the worker thread. Apple's
/// VoiceProcessingIO unit holds an Objective-C block and is not `Send`, so it
/// is opened and closed on the worker.
struct Portable {
    host: SharedHost,
    capture: Option<Input>,
    playback: Option<Output>,
}

impl Devices {
    /// Portable streams for `config`. A direction that did not open is
    /// retried.
    fn from_portable(
        portable: Portable,
        config: &AudioConfig,
        capture_config: GraphConfig,
    ) -> Self {
        let now = Instant::now();
        let mut capture = Recovery::new(Direction::Capture, config.input_device.clone(), now);
        if let Some((stream, _)) = &portable.capture {
            capture.opened(stream.device_id().clone(), now);
        }
        let mut playback = Recovery::new(Direction::Playback, config.output_device.clone(), now);
        if let Some((stream, _)) = &portable.playback {
            playback.opened(stream.device_id().clone(), now);
        }
        Self {
            host: portable.host,
            capture_config,
            capture: portable.capture,
            playback: portable.playback,
            voice_processing: None,
            recover: Recover::Portable { capture, playback },
            notified: [false; 2],
            reported: None,
            voice_muted: config.start_muted,
            voice_mode: ss_audio::device::MicrophoneMode::Unknown,
        }
    }

    /// Apple's unit, or `None` to retry opening it.
    fn from_duplex(
        host: SharedHost,
        unit: Option<Duplex>,
        config: &AudioConfig,
        capture_config: GraphConfig,
        voice_mode: ss_audio::device::MicrophoneMode,
    ) -> Self {
        Self {
            host,
            capture_config,
            capture: None,
            playback: None,
            recover: Recover::Duplex {
                due: unit.is_none().then(Instant::now),
            },
            voice_processing: unit,
            notified: [false; 2],
            reported: None,
            voice_muted: config.start_muted,
            voice_mode,
        }
    }

    /// Close Apple's unit here, on the worker, and keep what may move.
    fn into_portable(self) -> Portable {
        Portable {
            host: self.host,
            capture: self.capture,
            playback: self.playback,
        }
    }

    fn backend(&self) -> Option<&'static str> {
        if self.voice_processing.is_some() {
            return Some("Apple VoiceProcessingIO");
        }
        (self.capture.is_some() || self.playback.is_some()).then_some("CPAL")
    }

    fn capture_consumer_mut(&mut self) -> Option<&mut Consumer<f32>> {
        if let Some((_, consumer, _)) = &mut self.voice_processing {
            return Some(consumer);
        }
        self.capture.as_mut().map(|(_, consumer)| consumer)
    }

    fn playback_producer_mut(&mut self) -> Option<&mut Producer<f32>> {
        if let Some((_, _, producer)) = &mut self.voice_processing {
            return Some(producer);
        }
        self.playback.as_mut().map(|(_, producer)| producer)
    }

    /// Playback audio queued beyond the producer's ring: a resampler.
    fn playback_downstream(&self) -> Duration {
        self.playback
            .as_ref()
            .map_or(Duration::ZERO, |(stream, _)| stream.downstream_queue())
    }

    fn delays(&self) -> (Duration, Duration) {
        if self.voice_processing.is_some() {
            // Apple's AEC owns its timing model; the software chain is off.
            return (Duration::ZERO, Duration::ZERO);
        }
        let capture = self
            .capture
            .as_ref()
            .and_then(|(stream, _)| stream.delay())
            .unwrap_or_default();
        let playback = self
            .playback
            .as_ref()
            .and_then(|(stream, _)| stream.delay())
            .unwrap_or_default();
        (capture, playback)
    }

    fn counter_values(&self) -> (u64, u64) {
        if let Some((stream, _, _)) = &self.voice_processing {
            return stream.counters();
        }
        let underruns = self
            .playback
            .as_ref()
            .map_or(0, |(stream, _)| stream.underruns());
        let overruns = self
            .capture
            .as_ref()
            .map_or(0, |(stream, _)| stream.overruns());
        (underruns, overruns)
    }

    fn sync_voice_processing(
        &mut self,
        muted: bool,
        events: &tokio::sync::broadcast::Sender<ClientEvent>,
    ) {
        let Some((stream, _, _)) = &mut self.voice_processing else {
            return;
        };
        if muted != self.voice_muted {
            match stream.set_muted(muted) {
                Ok(()) => self.voice_muted = muted,
                Err(error) => {
                    let _ = events.send(ClientEvent::VoiceDevice(VoiceDeviceState::Unavailable {
                        direction: None,
                        cause: "Apple voice processing",
                        message: error,
                    }));
                }
            }
        }
        if let Some(active) = stream.take_muted_speech() {
            let _ = events.send(ClientEvent::VoiceDevice(VoiceDeviceState::MutedSpeech {
                active,
            }));
        }
        let mode = device::microphone_mode_status().active;
        if mode != self.voice_mode {
            self.voice_mode = mode;
            let _ = events.send(ClientEvent::VoiceDevice(
                VoiceDeviceState::AppleVoiceProcessing {
                    microphone_mode: mode,
                },
            ));
        }
    }

    /// Where each direction is: capture (or Apple's unit), then playback.
    fn routes(&self) -> (Route, Route) {
        match &self.recover {
            Recover::Portable { capture, playback } => (capture.route(), playback.route()),
            Recover::Duplex { .. } => {
                let route = if self.voice_processing.is_some() {
                    Route::Wanted
                } else {
                    Route::Missing
                };
                (route, route)
            }
        }
    }

    /// Tell the UI when a stream went missing, moved to the fallback, or
    /// recovered.
    fn report_routes(&mut self, events: &tokio::sync::broadcast::Sender<ClientEvent>) {
        let routes = self.routes();
        if self.reported == Some(routes) {
            return;
        }
        self.reported = Some(routes);
        let _ = events.send(ClientEvent::VoiceDevice(VoiceDeviceState::Routes {
            capture: routes.0,
            playback: routes.1,
        }));
    }

    /// Report the first failure after a stream closed; retries stay quiet.
    fn failed(
        &mut self,
        slot: usize,
        error: &device::Error,
        events: &tokio::sync::broadcast::Sender<ClientEvent>,
    ) {
        if !std::mem::replace(&mut self.notified[slot], true) {
            let direction = match (&self.recover, slot) {
                (Recover::Duplex { .. }, _) => None,
                (Recover::Portable { .. }, 0) => Some(Direction::Capture),
                (Recover::Portable { .. }, _) => Some(Direction::Playback),
            };
            send_device_error(events, direction, error);
        }
    }

    /// Take a device event into account. A lost stream is dropped off the
    /// worker; Apple's unit is dropped here.
    fn observe(&mut self, event: &DeviceEvent, now: Instant, setup: &Setup) {
        match &mut self.recover {
            Recover::Portable { capture, playback } => {
                if capture.observe(event, now) {
                    setup.dispose(self.capture.take());
                }
                if playback.observe(event, now) {
                    setup.dispose(self.playback.take());
                }
            }
            Recover::Duplex { due } => match event {
                DeviceEvent::DefaultChanged { .. } => {
                    self.voice_processing = None;
                    *due = Some(now);
                }
                DeviceEvent::Added(_) if self.voice_processing.is_none() => *due = Some(now),
                _ => {}
            },
        }
    }

    /// Settings Apply: try a missing or fallback stream again now.
    fn retry_now(&mut self, now: Instant) {
        match &mut self.recover {
            Recover::Portable { capture, playback } => {
                capture.retry_now(now);
                playback.retry_now(now);
            }
            Recover::Duplex { due } => {
                if self.voice_processing.is_none() {
                    *due = Some(now);
                }
            }
        }
    }

    /// Reopen Apple's unit on the worker when it stopped or is due; see
    /// [`Portable`]. `true` when a new unit is in.
    fn recover_voice_processing(
        &mut self,
        now: Instant,
        config: &AudioConfig,
        events: &tokio::sync::broadcast::Sender<ClientEvent>,
    ) -> bool {
        let Recover::Duplex { due } = &mut self.recover else {
            return false;
        };
        if self
            .voice_processing
            .as_ref()
            .is_some_and(|(stream, _, _)| stream.stopped())
        {
            self.voice_processing = None;
            *due = Some(now);
        }
        if self.voice_processing.is_some() || due.is_none_or(|due| due > now) {
            return false;
        }
        let opened = open_voice_processing(
            &**self.host.lock(),
            config.device_backend,
            self.capture_config,
            self.voice_muted,
        );
        match opened {
            Ok(unit) => {
                self.voice_processing = Some(unit);
                *due = None;
                self.voice_mode = ss_audio::device::MicrophoneMode::Unknown;
                self.notified[0] = false;
                true
            }
            Err(error) => {
                *due = Some(Instant::now() + device::RETRY_INTERVAL);
                self.failed(0, &error, events);
                false
            }
        }
    }

    /// The portable opens that are due, as a job for the setup thread. The
    /// current streams keep running until their replacements are in.
    fn reopen_job(&self, now: Instant) -> Option<impl FnOnce() -> Apply + Send + 'static> {
        let Recover::Portable { capture, playback } = &self.recover else {
            return None;
        };
        let capture = capture.attempt(now);
        let playback = playback.attempt(now);
        if capture.is_none() && playback.is_none() {
            return None;
        }
        let host = Arc::clone(&self.host);
        let capture_config = self.capture_config;
        Some(move || -> Apply {
            let host = host.lock();
            let capture = capture
                .map(|attempt| open_with(&attempt, |id| host.open_capture(id, capture_config)));
            let playback = playback.map(|attempt| {
                open_with(&attempt, |id| host.open_playback(id, GraphConfig::STEREO))
            });
            drop(host);
            Box::new(move |runtime: &mut Runtime| {
                runtime.busy = false;
                runtime.install_reopened(capture, playback);
            })
        })
    }
}

/// Open the device `attempt` asks for, then the default if it allows that.
fn open_with<S>(
    attempt: &Attempt,
    open: impl Fn(Option<&device::DeviceId>) -> Result<S, device::Error>,
) -> Result<S, device::Error> {
    match open(attempt.device.as_ref()) {
        Err(_) if attempt.fallback => open(None),
        result => result,
    }
}

/// Devices for a settings change or backend switch, built on the setup thread.
enum Replacement {
    /// Portable streams for the new settings, or for the previous ones when
    /// the new ones failed (`result` holds that error).
    Opened {
        portable: Box<Portable>,
        result: Result<(), String>,
    },
    /// Apple's unit is involved; the worker opens it. `failed` is the error
    /// from the new settings when only the fallback is left to open.
    OnWorker { failed: Option<String> },
}

impl Replacement {
    /// Runs on the setup thread.
    fn open(
        hosts: &Hosts,
        config: &AudioConfig,
        previous: &AudioConfig,
        channels: usize,
        events: &tokio::sync::broadcast::Sender<ClientEvent>,
    ) -> Self {
        let capture_config = graph_config(channels, config);
        if config.device_backend != DeviceBackend::Portable {
            return Self::OnWorker { failed: None };
        }
        let error = match open_portable(hosts(), config, capture_config, events) {
            Ok(portable) => {
                return Self::Opened {
                    portable: Box::new(portable),
                    result: Ok(()),
                };
            }
            Err(error) => error,
        };
        if previous.device_backend != DeviceBackend::Portable {
            return Self::OnWorker {
                failed: Some(error),
            };
        }
        Self::Opened {
            portable: Box::new(open_available(hosts(), previous, capture_config)),
            result: Err(error),
        }
    }

    /// Runs on the worker.
    fn install(
        self,
        runtime: &mut Runtime,
        config: &AudioConfig,
        previous: &AudioConfig,
    ) -> Result<(), String> {
        let channels = runtime.graph.channels();
        runtime.pacer.reset();
        match self {
            Self::Opened { portable, result } => {
                let applied = if result.is_ok() { config } else { previous };
                let capture_config = graph_config(channels, applied);
                runtime.devices = Some(Devices::from_portable(*portable, applied, capture_config));
                result
            }
            Self::OnWorker { failed } => {
                let events = runtime.events.clone();
                let hosts = Arc::clone(&runtime.hosts);
                let result = match failed {
                    Some(error) => Err(error),
                    None => open_devices(hosts(), config, graph_config(channels, config), &events)
                        .map(|devices| runtime.devices = Some(devices)),
                };
                if result.is_err() {
                    let capture_config = graph_config(channels, previous);
                    runtime.devices =
                        Some(open_previous(hosts(), previous, capture_config, &events));
                }
                result
            }
        }
    }
}

fn open_voice_processing(
    host: &dyn Host,
    backend: DeviceBackend,
    capture_config: GraphConfig,
    muted: bool,
) -> Result<Duplex, device::Error> {
    let DeviceBackend::AppleVoiceProcessing {
        bypass,
        automatic_gain_control,
    } = backend
    else {
        return Err(device::Error::Unsupported);
    };
    host.open_duplex(
        capture_config,
        DuplexConfig {
            bypass,
            automatic_gain_control,
            muted,
        },
    )
}

/// Open exactly the configured devices, or fail.
fn open_portable(
    host: Box<dyn Host>,
    config: &AudioConfig,
    capture_config: GraphConfig,
    events: &tokio::sync::broadcast::Sender<ClientEvent>,
) -> Result<Portable, String> {
    let capture = match host.open_capture(config.input_device.as_ref(), capture_config) {
        Ok(capture) => capture,
        Err(error) => {
            send_device_error(events, Some(Direction::Capture), &error);
            return Err(error.to_string());
        }
    };
    let playback = match host.open_playback(config.output_device.as_ref(), GraphConfig::STEREO) {
        Ok(playback) => playback,
        Err(error) => {
            send_device_error(events, Some(Direction::Playback), &error);
            return Err(error.to_string());
        }
    };
    Ok(Portable {
        host: Arc::new(Mutex::new(host)),
        capture: Some(capture),
        playback: Some(playback),
    })
}

/// Open what can be opened for settings that worked before: the default
/// stands in for a missing selection, and a direction that does not open at
/// all is retried later.
fn open_available(
    host: Box<dyn Host>,
    config: &AudioConfig,
    capture_config: GraphConfig,
) -> Portable {
    let fallback = |device: &Option<device::DeviceId>| Attempt {
        device: device.clone(),
        fallback: device.is_some(),
    };
    let capture = open_with(&fallback(&config.input_device), |id| {
        host.open_capture(id, capture_config)
    })
    .ok();
    let playback = open_with(&fallback(&config.output_device), |id| {
        host.open_playback(id, GraphConfig::STEREO)
    })
    .ok();
    Portable {
        host: Arc::new(Mutex::new(host)),
        capture,
        playback,
    }
}

fn open_devices(
    host: Box<dyn Host>,
    config: &AudioConfig,
    capture_config: GraphConfig,
    events: &tokio::sync::broadcast::Sender<ClientEvent>,
) -> Result<Devices, String> {
    match config.device_backend {
        DeviceBackend::Portable => open_portable(host, config, capture_config, events)
            .map(|portable| Devices::from_portable(portable, config, capture_config)),
        DeviceBackend::AppleVoiceProcessing { .. } => {
            open_voice_processing_devices(host, config, capture_config, events)
        }
    }
}

/// Devices for settings that worked before. Whatever does not open now is
/// retried.
fn open_previous(
    host: Box<dyn Host>,
    previous: &AudioConfig,
    capture_config: GraphConfig,
    events: &tokio::sync::broadcast::Sender<ClientEvent>,
) -> Devices {
    match previous.device_backend {
        DeviceBackend::Portable => Devices::from_portable(
            open_available(host, previous, capture_config),
            previous,
            capture_config,
        ),
        DeviceBackend::AppleVoiceProcessing { .. } => {
            let host = Arc::new(Mutex::new(host));
            let unit = open_voice_processing(
                &**host.lock(),
                previous.device_backend,
                capture_config,
                previous.start_muted,
            )
            .inspect_err(|error| send_device_error(events, None, error))
            .ok();
            let missing = unit.is_none();
            let mut devices = Devices::from_duplex(
                host,
                unit,
                previous,
                capture_config,
                ss_audio::device::MicrophoneMode::Unknown,
            );
            // Its error was just sent; the retries stay quiet.
            devices.notified[0] = missing;
            devices
        }
    }
}

fn open_voice_processing_devices(
    host: Box<dyn Host>,
    config: &AudioConfig,
    capture_config: GraphConfig,
    events: &tokio::sync::broadcast::Sender<ClientEvent>,
) -> Result<Devices, String> {
    if !host.duplex_supported() {
        return Err("Apple VoiceProcessingIO is unavailable on this platform or build".to_owned());
    }
    if config.input_device.is_some() || config.output_device.is_some() {
        return Err("Apple VoiceProcessingIO requires the system-default devices".to_owned());
    }
    let unit = open_voice_processing(
        &*host,
        config.device_backend,
        capture_config,
        config.start_muted,
    )
    .map_err(|error| {
        send_device_error(events, None, &error);
        error.to_string()
    })?;
    let voice_mode = device::microphone_mode_status().active;
    let _ = events.send(ClientEvent::VoiceDevice(
        VoiceDeviceState::AppleVoiceProcessing {
            microphone_mode: voice_mode,
        },
    ));
    Ok(Devices::from_duplex(
        Arc::new(Mutex::new(host)),
        Some(unit),
        config,
        capture_config,
        voice_mode,
    ))
}

/// Builds the processing chain and voice activation for `config`.
fn build_processing(config: &AudioConfig, channels: usize) -> Result<(Chain, Option<Vad>), String> {
    let processing = match config.device_backend {
        DeviceBackend::Portable => config.processing,
        DeviceBackend::AppleVoiceProcessing { .. } => ss_audio::processing::ProcessingConfig::OFF,
    };
    let chain = Chain::new(
        processing,
        u16::try_from(channels).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    let vad = match config.gate {
        TalkGate::VoiceActivation(mut vad) => {
            vad.channels = u8::try_from(channels).map_err(|error| error.to_string())?;
            Some(Vad::new(vad).map_err(|error| error.to_string())?)
        }
        TalkGate::PushToTalk | TalkGate::OpenMic => None,
    };
    Ok((chain, vad))
}

/// Work applied on the worker thread once the setup thread has finished.
type Apply = Box<dyn FnOnce(&mut Runtime) + Send>;
type Job = Box<dyn FnOnce() -> Option<Apply> + Send>;
type Reply = tokio::sync::oneshot::Sender<Result<(), String>>;

/// A normal-priority thread that builds and drops what would stall the
/// audio worker: processing chains and VAD (settings Apply), device streams
/// (reopen, backend switch) and the device manager, whose drop joins a
/// thread that sleeps up to 500 ms. Jobs run in order.
struct Setup {
    jobs: Option<mpsc::Sender<Job>>,
    applies: Receiver<Apply>,
    thread: Option<JoinHandle<()>>,
}

impl Setup {
    fn new() -> Self {
        let (jobs, job_rx) = mpsc::channel::<Job>();
        let (apply_tx, applies) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("ss-client-voice-setup".to_owned())
            .spawn(move || {
                while let Ok(job) = job_rx.recv() {
                    if let Some(apply) = job()
                        && apply_tx.send(apply).is_err()
                    {
                        break;
                    }
                }
            })
            .inspect_err(|error| tracing::warn!(%error, "voice setup thread did not start"))
            .ok();
        Self {
            jobs: thread.is_some().then_some(jobs),
            applies,
            thread,
        }
    }

    /// Run `job` off the worker. Its result is applied by [`Runtime::poll_setup`].
    /// Without a setup thread the job is handed back to run inline.
    fn build(&self, job: impl FnOnce() -> Apply + Send + 'static) -> Result<(), Job> {
        let job: Job = Box::new(move || Some(job()));
        match &self.jobs {
            Some(jobs) => jobs.send(job).map_err(|error| error.0),
            None => Err(job),
        }
    }

    fn stopped(&self) -> bool {
        self.thread.as_ref().is_some_and(JoinHandle::is_finished)
    }

    /// Drop `value` off the worker.
    fn dispose<T: Send + 'static>(&self, value: T) {
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send(Box::new(move || {
                drop(value);
                None
            }));
        }
    }
}

impl Drop for Setup {
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Runtime {
    graph: VoiceGraph,
    config: AudioConfig,
    media: MediaLink,
    events: tokio::sync::broadcast::Sender<ClientEvent>,
    updates: Receiver<Update>,
    incoming: Receiver<IncomingMedia>,
    shared: Arc<Shared>,
    stop: Arc<AtomicBool>,
    hosts: Hosts,
    devices: Option<Devices>,
    chain: Chain,
    vad: Option<Vad>,
    epoch: Instant,
    capture: Vec<f32>,
    capture_queue: Duration,
    render_tap: Vec<StereoFrame>,
    test_sample: usize,
    input_dbfs: f32,
    activation_level: Option<(Instant, f32)>,
    pacer: Pacer,
    /// Asks the OS for the real-time audio class; tests refuse instead.
    promote: fn(Duration) -> Result<(), String>,
    realtime: bool,
    realtime_error: Option<Arc<str>>,
    setup: Setup,
    /// A setup job is in flight; device and settings changes wait for it.
    busy: bool,
    deferred: VecDeque<Update>,
}

impl Runtime {
    #[allow(clippy::too_many_arguments)]
    fn new(
        profile: VoiceProfile,
        bitrate: u32,
        config: AudioConfig,
        opening: Opening,
        media: MediaLink,
        events: tokio::sync::broadcast::Sender<ClientEvent>,
        updates: Receiver<Update>,
        incoming: Receiver<IncomingMedia>,
        shared: Arc<Shared>,
        stop: Arc<AtomicBool>,
        hosts: Hosts,
    ) -> Result<Self, String> {
        let mut graph = VoiceGraph::new(profile, bitrate).map_err(|error| error.to_string())?;
        graph.configure(&config);
        let (chain, vad) = build_processing(&config, graph.channels())?;
        let devices = if config.source == AudioSource::Device {
            let capture_config = graph_config(graph.channels(), &config);
            let host = hosts();
            // Finding the devices takes a while. Do not open the microphone
            // for someone who has left meanwhile.
            if stop.load(Ordering::Acquire) {
                return Err("the voice session was given up".to_owned());
            }
            Some(match opening {
                Opening::Chosen => open_devices(host, &config, capture_config, &events)?,
                Opening::Available => open_previous(host, &config, capture_config, &events),
            })
        } else {
            None
        };
        let quantum = graph.quantum();
        Ok(Self {
            graph,
            config,
            media,
            events,
            updates,
            incoming,
            shared,
            stop,
            hosts,
            devices,
            chain,
            vad,
            epoch: Instant::now(),
            capture: vec![0.0; quantum],
            capture_queue: Duration::ZERO,
            render_tap: Vec::with_capacity(MAX_RENDER_BATCH + 2),
            test_sample: 0,
            input_dbfs: -96.0,
            activation_level: None,
            pacer: Pacer::default(),
            promote: device::promote_audio_thread,
            realtime: false,
            realtime_error: None,
            setup: Setup::new(),
            busy: false,
            deferred: VecDeque::new(),
        })
    }

    fn run(&mut self) {
        self.promote_thread();
        let mut next = Instant::now();
        while !self.stop.load(Ordering::Acquire) {
            self.poll_setup();
            self.drain_updates();
            self.drain_incoming();
            self.device_events();
            let now = Instant::now();
            let captured = match self.config.source {
                AudioSource::Device => self.pull_capture(),
                AudioSource::Test if now >= next => {
                    self.test_tone();
                    true
                }
                AudioSource::Silent if now >= next => {
                    self.capture.fill(0.0);
                    true
                }
                AudioSource::Test | AudioSource::Silent => false,
            };
            if captured {
                self.capture_once(now);
            }
            if now >= next {
                self.render_once();
                next += QUANTUM;
                if next + Duration::from_millis(30) < now {
                    next = now;
                }
            } else if !captured {
                thread::sleep(Duration::from_millis(1));
            }
            for packet in self.graph.pop_outgoing() {
                self.media.send(packet);
            }
        }
    }

    /// Ask once for the OS real-time audio class. After setup, so opening
    /// devices does not count against the real-time budget. A refusal (on
    /// Linux: no rtkit, no system bus, limits too low) leaves the worker at
    /// normal priority: it is logged here, kept for diagnostics, and the
    /// call goes on.
    fn promote_thread(&mut self) {
        match (self.promote)(QUANTUM) {
            Ok(()) => self.realtime = true,
            Err(error) => {
                tracing::info!(%error, "voice worker keeps normal priority");
                self.realtime_error = Some(error.into());
            }
        }
    }

    /// Apply finished setup jobs, then any settings change that waited.
    fn poll_setup(&mut self) {
        while let Ok(apply) = self.setup.applies.try_recv() {
            apply(self);
        }
        if self.busy && self.setup.stopped() {
            // A job panicked. Its reply is dropped, which callers see as an
            // error; later changes run inline rather than wait forever.
            tracing::warn!("voice setup thread stopped");
            self.setup.jobs = None;
            self.busy = false;
        }
        while !self.busy
            && let Some(update) = self.deferred.pop_front()
        {
            self.update(update);
        }
    }

    /// Run `job` on the setup thread and mark the worker busy until it is
    /// applied.
    fn spawn_setup(&mut self, job: impl FnOnce() -> Apply + Send + 'static) {
        self.busy = true;
        if let Err(job) = self.setup.build(job)
            && let Some(apply) = job()
        {
            apply(self);
        }
    }

    fn drain_updates(&mut self) {
        while let Ok(update) = self.updates.try_recv() {
            self.update(update);
        }
    }

    fn update(&mut self, update: Update) {
        match update {
            Update::Configure { .. } | Update::DeviceBackend { .. } if self.busy => {
                self.deferred.push_back(update);
            }
            Update::Configure { config, reply } => self.configure(config, reply),
            Update::Tracks { own, remote } => {
                self.graph.set_track_id(own);
                self.graph.sync_tracks(&remote, self.epoch.elapsed());
                self.shared.playback.invalidate();
            }
            Update::Preview(clip) => self.graph.preview(clip),
            Update::StopPreview => self.graph.stop_preview(),
            Update::Cue(cue) => {
                if self.shared.cue_mask.load(Ordering::Relaxed) & cue.bit() != 0 {
                    let clip = self.shared.sounds.lock().clip(cue);
                    self.graph.play(cue, clip);
                }
            }
            Update::Bitrate(bitrate) => {
                if let Err(error) = self.graph.set_bitrate(bitrate) {
                    tracing::warn!(%error, bitrate, "encoder adaptation was rejected");
                }
            }
            Update::DeviceBackend { backend, reply } => self.switch_device_backend(backend, reply),
        }
    }

    /// Settings Apply. The chain, VAD and any device reopen are built on the
    /// setup thread; the worker keeps rendering and replies once they are in.
    fn configure(&mut self, mut config: AudioConfig, reply: Reply) {
        if !(0.0..=2.0).contains(&config.master_gain)
            || !(0.0..=1.0).contains(&config.cue_gain)
            || !(0.0..=0.5).contains(&config.attenuation)
            || config.release_delay > Duration::from_secs(2)
            || config.jitter_min < Duration::from_millis(20)
            || config.jitter_max > Duration::from_millis(200)
            || config.jitter_min > config.jitter_max
        {
            let _ = reply.send(Err("Invalid audio settings".into()));
            return;
        }
        config.source = self.config.source;
        config.start_muted = self.shared.muted.load(Ordering::Relaxed);
        config.start_deafened = self.shared.deaf.load(Ordering::Relaxed);
        let reopen = config.source == AudioSource::Device
            && (self.config.input_device != config.input_device
                || self.config.input_channel != config.input_channel
                || self.config.output_device != config.output_device
                || self.config.device_backend != config.device_backend);
        let channels = self.graph.channels();
        let previous = self.config.clone();
        let events = self.events.clone();
        let hosts = Arc::clone(&self.hosts);
        self.spawn_setup(move || -> Apply {
            let built = build_processing(&config, channels);
            Box::new(move |runtime: &mut Runtime| {
                runtime.busy = false;
                let (chain, vad) = match built {
                    Ok(built) => built,
                    Err(error) => {
                        let _ = reply.send(Err(error));
                        return;
                    }
                };
                if reopen {
                    // Only a valid configuration closes the current devices.
                    // They close and the new ones open on the setup thread;
                    // the next apply only swaps them in.
                    let old = runtime.devices.take().map(Devices::into_portable);
                    runtime.spawn_setup(move || -> Apply {
                        drop(old);
                        let replacement =
                            Replacement::open(&hosts, &config, &previous, channels, &events);
                        Box::new(move |runtime: &mut Runtime| {
                            runtime.busy = false;
                            let result = replacement.install(runtime, &config, &previous);
                            runtime.finish_configure(config, chain, vad, result, reply);
                        })
                    });
                    return;
                }
                runtime.retry_devices(Box::new(move |runtime: &mut Runtime| {
                    runtime.finish_configure(config, chain, vad, Ok(()), reply);
                }));
            })
        });
    }

    /// Swap in a configuration whose devices are already in place.
    fn finish_configure(
        &mut self,
        config: AudioConfig,
        chain: Chain,
        vad: Option<Vad>,
        result: Result<(), String>,
        reply: Reply,
    ) {
        if let Err(error) = result {
            self.setup.dispose((chain, vad));
            let _ = reply.send(Err(error));
            return;
        }
        self.shared.release_ptt();
        self.graph.configure(&config);
        *self.shared.config.lock() = config.clone();
        self.config = config;
        let old_chain = std::mem::replace(&mut self.chain, chain);
        let old_vad = std::mem::replace(&mut self.vad, vad);
        self.activation_level = None;
        self.setup.dispose((old_chain, old_vad));
        self.render_tap.clear();
        let _ = reply.send(Ok(()));
    }

    fn switch_device_backend(&mut self, backend: DeviceBackend, reply: Reply) {
        if self.config.device_backend == backend {
            let _ = reply.send(Ok(()));
            return;
        }
        let mut config = self.config.clone();
        config.device_backend = backend;
        let channels = self.graph.channels();
        self.spawn_setup(move || -> Apply {
            let built = build_processing(&config, channels);
            Box::new(move |runtime: &mut Runtime| {
                runtime.busy = false;
                let chain = match built {
                    Ok((chain, vad)) => {
                        runtime.setup.dispose(vad);
                        chain
                    }
                    Err(error) => {
                        let _ = reply.send(Err(error));
                        return;
                    }
                };
                let previous = runtime.config.clone();
                if config.source != AudioSource::Device {
                    runtime.finish_backend(backend, chain, Ok(()), reply);
                    return;
                }
                let old = runtime.devices.take().map(Devices::into_portable);
                let events = runtime.events.clone();
                let hosts = Arc::clone(&runtime.hosts);
                runtime.spawn_setup(move || -> Apply {
                    drop(old);
                    let replacement =
                        Replacement::open(&hosts, &config, &previous, channels, &events);
                    Box::new(move |runtime: &mut Runtime| {
                        runtime.busy = false;
                        let result = replacement.install(runtime, &config, &previous);
                        runtime.finish_backend(backend, chain, result, reply);
                    })
                });
            })
        });
    }

    fn finish_backend(
        &mut self,
        backend: DeviceBackend,
        chain: Chain,
        result: Result<(), String>,
        reply: Reply,
    ) {
        if let Err(error) = result {
            self.setup.dispose(chain);
            let _ = reply.send(Err(error));
            return;
        }
        self.config.device_backend = backend;
        self.shared.config.lock().device_backend = backend;
        let old_chain = std::mem::replace(&mut self.chain, chain);
        self.setup.dispose(old_chain);
        self.render_tap.clear();
        let _ = reply.send(Ok(()));
    }

    fn drain_incoming(&mut self) {
        while let Ok(packet) = self.incoming.try_recv() {
            let arrival = packet
                .at
                .checked_duration_since(self.epoch)
                .unwrap_or_default();
            self.graph.push_datagram(&packet.bytes, arrival);
        }
    }

    fn capture_once(&mut self, now: Instant) {
        let energy = self.capture.iter().map(|s| s * s).sum::<f32>()
            / f32::from(u16::try_from(self.capture.len()).unwrap_or(960));
        self.input_dbfs = (10.0 * energy.max(1e-10).log10()).clamp(-96.0, 0.0);
        let path = self.echo_path();
        self.chain.set_echo_delay(path.delay());
        if let Err(error) = self.chain.process(&mut self.capture, &self.render_tap) {
            tracing::warn!(%error, "capture processing frame was rejected");
        }
        self.render_tap.clear();
        let blocked = self.shared.blocked();
        match self.config.gate {
            TalkGate::PushToTalk => {
                let gate = !blocked && self.shared.ptt.lock().open(now, self.config.release_delay);
                let _ = self.graph.push_capture(&self.capture, gate);
            }
            TalkGate::OpenMic => {
                let _ = self.graph.push_capture(&self.capture, !blocked);
            }
            TalkGate::VoiceActivation(_) => self.capture_vad(now, blocked),
        }
    }

    /// Every captured quantum reaches the graph once: as gated audio, or as a
    /// closed quantum that ends the burst and keeps the capture clock running.
    fn capture_vad(&mut self, now: Instant, blocked: bool) {
        if let Some(vad) = self.vad.as_mut() {
            if blocked {
                self.activation_level = None;
                let _ = vad.force_close();
            } else if let Ok(output) = vad.process(&self.capture) {
                // The detector meters processed audio every two quanta, even when closed.
                if let Some(meter) = output.meter {
                    self.activation_level = Some((now, meter.rms_dbfs.clamp(-96.0, 0.0)));
                }
                if output.event == Some(ss_audio::vad::GateEvent::Open) {
                    // Pre-roll replays quanta the graph already counted closed.
                    self.graph
                        .retract_closed(output.audio().len().saturating_sub(1));
                }
                let mut gated = false;
                for frame in output.audio() {
                    let _ = self.graph.push_capture(frame, true);
                    gated = true;
                }
                if gated {
                    return;
                }
            } else {
                self.activation_level = None;
            }
        }
        // Closed, muted, calibrating, or a rejected (non-finite) quantum.
        let _ = self.graph.push_capture(&self.capture, false);
    }

    fn render_once(&mut self) {
        self.shared.playback.refresh(&mut self.graph);
        let deaf = self.shared.deaf.load(Ordering::Relaxed);
        self.graph
            .restrict_cues(self.shared.cue_mask.load(Ordering::Relaxed));
        let listeners = self.media.video.lock().listeners();
        let now = Instant::now();
        let mixed =
            self.graph
                .render_with_shares(self.epoch.elapsed(), deaf, |mixer, conversation| {
                    if listeners[0].is_none() {
                        return;
                    }
                    let ahead = self.devices.as_mut().map_or(Duration::ZERO, |devices| {
                        let downstream = devices.playback_downstream() + devices.delays().1;
                        devices
                            .playback_producer_mut()
                            .map_or(Duration::ZERO, |ring| queued(ring) + downstream)
                    });
                    for sub in listeners.into_iter().flatten() {
                        sub.mix_into(mixer, conversation, deaf, ahead, now);
                    }
                });
        let (underruns, overruns) = self.counters();
        if let Some(devices) = &mut self.devices {
            let downstream = devices.playback_downstream();
            if let Some(producer) = devices.playback_producer_mut() {
                self.pacer.push(
                    producer,
                    downstream,
                    underruns,
                    &mixed,
                    &mut self.render_tap,
                );
            }
        }
        // Only capture drains the tap. Keep the newest frames the echo
        // canceller takes in one go, so a closed or stalled capture stream
        // does not grow it.
        let stale = self.render_tap.len().saturating_sub(MAX_RENDER_BATCH);
        self.render_tap.drain(..stale);
        let now = Instant::now();
        let graph = self.graph.snapshot();
        *self.media.audio_clocks.lock() = graph
            .tracks
            .iter()
            .filter_map(|(&id, t)| {
                t.timestamp
                    .map(|timestamp| (id, crate::media::AudioClock { timestamp, at: now }))
            })
            .collect();
        *self.media.capture_clock.lock() = Some(crate::media::AudioClock {
            timestamp: self.graph.capture_timestamp(),
            at: now,
        });
        *self.shared.stats.write() = WorkerStats {
            graph,
            gate: self.config.gate,
            device_backend: self.config.device_backend,
            processing: self.config.processing,
            input_dbfs: self.input_dbfs,
            // A stalled capture stream must not leave the last reading on screen.
            activation_dbfs: self.activation_level.and_then(|(at, level)| {
                (!self.shared.blocked()
                    && now.saturating_duration_since(at) < Duration::from_millis(200))
                .then_some(level)
            }),
            underruns,
            overruns,
            processing_latency: self.chain.monitor().latency(),
            processing_monitor: Some(self.chain.monitor()),
            input_rate: self
                .devices
                .as_ref()
                .and_then(|d| d.capture.as_ref().map(|(s, _)| s.device_rate())),
            output_rate: self
                .devices
                .as_ref()
                .and_then(|d| d.playback.as_ref().map(|(s, _)| s.device_rate())),
            backend: self.devices.as_ref().and_then(Devices::backend),
            processing_over_budget: self.chain.monitor().over_budget(),
            playback: self.pacer.stats(),
            realtime: self.realtime,
            realtime_error: self.realtime_error.clone(),
        };
    }

    fn pull_capture(&mut self) -> bool {
        let Some(devices) = &mut self.devices else {
            return false;
        };
        let Some(consumer) = devices.capture_consumer_mut() else {
            return false;
        };
        if consumer.slots() < self.capture.len() {
            return false;
        }
        let Ok(chunk) = consumer.read_chunk(self.capture.len()) else {
            return false;
        };
        let (first, second) = chunk.as_slices();
        self.capture[..first.len()].copy_from_slice(first);
        self.capture[first.len()..].copy_from_slice(second);
        chunk.commit_all();
        // Newer audio already waiting behind this quantum.
        let frames = consumer.slots() / self.graph.channels().max(1);
        self.capture_queue =
            Duration::from_micros(u64::try_from(frames).unwrap_or(u64::MAX) * 1_000_000 / 48_000);
        true
    }

    fn test_tone(&mut self) {
        let channels = self.graph.channels();
        for index in 0..self.capture.len() / channels {
            #[allow(clippy::cast_precision_loss)]
            let phase =
                (self.test_sample + index) as f32 * 440.0 * std::f32::consts::TAU / 48_000.0;
            for channel in 0..channels {
                self.capture[index * channels + channel] = phase.sin() * 0.25;
            }
        }
        self.test_sample += self.capture.len() / channels;
    }

    fn echo_path(&self) -> EchoPath {
        let (capture_device, playback_device) = self
            .devices
            .as_ref()
            .map_or((Duration::ZERO, Duration::ZERO), Devices::delays);
        EchoPath {
            playback_queue: self.pacer.stats().queue,
            playback_device,
            capture_device,
            capture_queue: self.capture_queue,
        }
    }

    fn counters(&self) -> (u64, u64) {
        let Some(devices) = &self.devices else {
            return (0, 0);
        };
        devices.counter_values()
    }

    /// Poll the host, follow lost and returning devices, and retry what is
    /// wanted but not open.
    fn device_events(&mut self) {
        let Some(devices) = &mut self.devices else {
            return;
        };
        devices.sync_voice_processing(self.shared.muted.load(Ordering::Relaxed), &self.events);
        if self.busy {
            return;
        }
        // A setup job may hold the host while it opens a stream.
        let Some(host) = devices.host.try_lock() else {
            return;
        };
        let events = host.poll();
        drop(host);
        let now = Instant::now();
        for event in &events {
            notify_device_event(&self.events, event);
            devices.observe(event, now, &self.setup);
        }
        if devices.recover_voice_processing(now, &self.config, &self.events) {
            self.pacer.reset();
        }
        // A reopen reports the routes once it is in, so a stream that is
        // replaced at once never shows as missing.
        match devices.reopen_job(now) {
            Some(job) => self.spawn_setup(job),
            None => devices.report_routes(&self.events),
        }
    }

    /// Swap in streams a reopen job opened, and schedule the next try for
    /// those that did not open.
    fn install_reopened(&mut self, capture: Opened<Input>, playback: Opened<Output>) {
        let portable = self
            .devices
            .as_mut()
            .filter(|devices| matches!(devices.recover, Recover::Portable { .. }));
        let Some(devices) = portable else {
            // The devices were replaced meanwhile; drop these off the worker.
            self.setup
                .dispose((capture.and_then(Result::ok), playback.and_then(Result::ok)));
            return;
        };
        let Recover::Portable {
            capture: capture_route,
            playback: playback_route,
        } = &mut devices.recover
        else {
            return;
        };
        let now = Instant::now();
        let mut errors = [None, None];
        match capture {
            Some(Ok(input)) => {
                capture_route.opened(input.0.device_id().clone(), now);
                self.setup.dispose(devices.capture.replace(input));
                devices.notified[0] = false;
                // Rendered audio from before the gap is not this stream's echo.
                self.render_tap.clear();
            }
            Some(Err(error)) => {
                capture_route.failed(now);
                errors[0] = devices.capture.is_none().then_some(error);
            }
            None => {}
        }
        match playback {
            Some(Ok(output)) => {
                playback_route.opened(output.0.device_id().clone(), now);
                self.setup.dispose(devices.playback.replace(output));
                devices.notified[1] = false;
                self.pacer.reset();
            }
            Some(Err(error)) => {
                playback_route.failed(now);
                errors[1] = devices.playback.is_none().then_some(error);
            }
            None => {}
        }
        for (slot, error) in errors.into_iter().enumerate() {
            if let Some(error) = error {
                devices.failed(slot, &error, &self.events);
            }
        }
        devices.report_routes(&self.events);
    }

    /// Try missing or fallback streams again now, then run `then`. Settings
    /// Apply goes through here, so applying the same settings reopens a
    /// closed stream.
    fn retry_devices(&mut self, then: Apply) {
        let now = Instant::now();
        let Some(devices) = &mut self.devices else {
            then(self);
            return;
        };
        devices.retry_now(now);
        if devices.recover_voice_processing(now, &self.config, &self.events) {
            self.pacer.reset();
        }
        let Some(job) = devices.reopen_job(now) else {
            devices.report_routes(&self.events);
            then(self);
            return;
        };
        self.spawn_setup(move || -> Apply {
            let reopened = job();
            Box::new(move |runtime: &mut Runtime| {
                reopened(runtime);
                then(runtime);
            })
        });
    }
}

/// Pass input conditions the UI explains on to it.
fn notify_device_event(events: &tokio::sync::broadcast::Sender<ClientEvent>, event: &DeviceEvent) {
    let state = match event {
        DeviceEvent::SilentInput { access, .. } => VoiceDeviceState::SilentInput {
            permission_denied: *access == device::MicrophoneAccess::Denied,
        },
        DeviceEvent::LowQualityInput { sample_rate, .. } => VoiceDeviceState::LowQualityInput {
            sample_rate: *sample_rate,
        },
        DeviceEvent::InputHeard { low_quality, .. } => VoiceDeviceState::InputHeard {
            low_quality: *low_quality,
        },
        _ => return,
    };
    let _ = events.send(ClientEvent::VoiceDevice(state));
}

/// `direction` is `None` for Apple's unit, which carries both.
fn send_device_error(
    events: &tokio::sync::broadcast::Sender<ClientEvent>,
    direction: Option<Direction>,
    error: &device::Error,
) {
    let state = if matches!(error, device::Error::PermissionDenied) {
        VoiceDeviceState::PermissionDenied
    } else {
        VoiceDeviceState::Unavailable {
            direction,
            cause: error.category(),
            message: error.to_string(),
        }
    };
    let _ = events.send(ClientEvent::VoiceDevice(state));
}

fn graph_config(channels: usize, config: &AudioConfig) -> GraphConfig {
    let graph = if channels == 2 {
        GraphConfig::STEREO
    } else {
        GraphConfig::MONO
    };
    graph.with_input(config.input_channel)
}

/// Playback queue counters, published with the worker stats.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct PacingStats {
    /// Audio queued ahead of the latest quantum when it was handed over.
    pub queue: Duration,
    /// Quanta dropped because the queue was full.
    pub overflow: u64,
    /// Quanta dropped to shorten the queue.
    pub trimmed: u64,
    /// Silent quanta inserted to lengthen it.
    pub padded: u64,
    /// Trims and pads that had to cut into audible output.
    pub forced: u64,
}

/// Keeps the playback queue between [`LOW`] and [`HIGH`].
///
/// The worker renders a quantum every 10 ms of `Instant` time, which is also
/// the jitter buffers' clock. The device takes audio on its own clock, so the
/// queue between them drifts (100 ppm is 360 ms an hour), and every underrun
/// whose silence the worker later replays raises it for good. The pacer
/// watches the lowest queue ahead of a new quantum over a half-second window,
/// which is what is left when the device has just taken its share. Above
/// [`HIGH`] it drops quanta down to [`TARGET`]; below [`LOW`], or when the
/// device ran dry and the queue is still empty a quantum later, it inserts
/// one silent quantum. It waits up to a
/// three seconds for a quantum below −60 dBFS to drop or pad next to. If none
/// comes (music, open mic), it cuts with 2.5 ms fades on either side.
#[derive(Debug, Default)]
pub(super) struct Pacer {
    window_low: Option<Duration>,
    window_quanta: u32,
    underruns: u64,
    starved: bool,
    phase: Phase,
    stats: PacingStats,
}

#[derive(Debug, Default, Clone, Copy)]
enum Phase {
    #[default]
    Steady,
    /// Drop `remaining` quanta, quiet ones by preference.
    Trim { remaining: u32, waited: u32 },
    /// Forced trim: drop `remaining` quanta, then fade in.
    Cut { remaining: u32 },
    /// Insert one silent quantum next to a quiet one.
    Pad { waited: u32 },
    /// Fade in the next quantum after a forced cut or pad.
    FadeIn,
}

/// Quanta per measurement window (500 ms).
const WINDOW: u32 = 50;
/// Quanta to wait for a quiet one before cutting into audio (3 s). Drift is
/// slow (200 ppm is 0.6 ms in that time); a pause in speech is worth waiting for.
const PATIENCE: u32 = 300;
/// Pad when the queue left after a device callback falls below this.
const LOW: Duration = Duration::from_micros(2_500);
/// Where a trim brings the queue.
const TARGET: Duration = Duration::from_millis(10);
/// Peak at or below −60 dBFS counts as quiet, as in the jitter buffer.
const QUIET: f32 = 0.001;
/// Stereo samples in a forced cut's fade.
const FADE: usize = 240;

impl Pacer {
    pub(super) fn stats(&self) -> PacingStats {
        self.stats
    }

    /// Forget the measurement after the ring was replaced.
    pub(super) fn reset(&mut self) {
        *self = Self {
            stats: self.stats,
            ..Self::default()
        };
    }

    /// Hand one rendered quantum to the playback ring, adjusting the queue
    /// when it is out of band. `downstream` is audio queued beyond the ring
    /// (a resampler); `underruns` is the device's cumulative count. Whatever
    /// reaches the ring is appended to `tap`, the echo canceller's reference.
    pub(super) fn push(
        &mut self,
        producer: &mut Producer<f32>,
        downstream: Duration,
        underruns: u64,
        frame: &StereoFrame,
        tap: &mut Vec<StereoFrame>,
    ) {
        let queue = queued(producer) + downstream;
        self.stats.queue = queue;
        let starved = underruns > self.underruns;
        self.underruns = underruns;
        let quiet = frame.iter().all(|sample| sample.abs() <= QUIET);
        if let Phase::Steady = self.phase {
            if self.starved && queue < LOW {
                // The device ran dry and the queue stayed empty for another
                // quantum, so this was not a stall the worker is replaying.
                // Pad now rather than wait for a quiet quantum.
                self.emit(producer, &[0.0; 960], tap);
                self.stats.padded += 1;
                self.stats.forced += u64::from(!quiet);
                self.restart_window();
                self.starved = false;
            } else {
                self.starved = starved && queue < LOW;
                self.observe(queue);
            }
        }
        let mut frame = *frame;
        self.phase = match self.phase {
            Phase::Steady => {
                self.emit(producer, &frame, tap);
                Phase::Steady
            }
            Phase::Trim { remaining, .. } if quiet => {
                self.stats.trimmed += 1;
                self.settle(remaining - 1, Phase::Steady)
            }
            Phase::Trim { remaining, waited } if waited + 1 >= PATIENCE => {
                fade_out(&mut frame);
                self.emit(producer, &frame, tap);
                self.stats.forced += 1;
                Phase::Cut { remaining }
            }
            Phase::Trim { remaining, waited } => {
                self.emit(producer, &frame, tap);
                Phase::Trim {
                    remaining,
                    waited: waited + 1,
                }
            }
            Phase::Cut { remaining } => {
                self.stats.trimmed += 1;
                self.settle(remaining - 1, Phase::FadeIn)
            }
            Phase::Pad { waited } if quiet || waited + 1 >= PATIENCE => {
                let next = if quiet {
                    Phase::Steady
                } else {
                    fade_out(&mut frame);
                    self.stats.forced += 1;
                    Phase::FadeIn
                };
                self.emit(producer, &frame, tap);
                self.emit(producer, &[0.0; 960], tap);
                self.stats.padded += 1;
                self.restart_window();
                next
            }
            Phase::Pad { waited } => {
                self.emit(producer, &frame, tap);
                Phase::Pad { waited: waited + 1 }
            }
            Phase::FadeIn => {
                fade_in(&mut frame);
                self.emit(producer, &frame, tap);
                self.restart_window();
                Phase::Steady
            }
        };
    }

    fn observe(&mut self, queue: Duration) {
        let low = self.window_low.map_or(queue, |low| low.min(queue));
        self.window_low = Some(low);
        self.window_quanta += 1;
        if self.window_quanta < WINDOW {
            return;
        }
        self.restart_window();
        if low > HIGH {
            let excess = low.saturating_sub(TARGET).as_micros() / QUANTUM.as_micros();
            self.phase = Phase::Trim {
                remaining: u32::try_from(excess).unwrap_or(u32::MAX).max(1),
                waited: 0,
            };
        } else if low < LOW {
            self.phase = Phase::Pad { waited: 0 };
        }
    }

    /// Continue a trim with `remaining` quanta, or finish it with `done`.
    fn settle(&mut self, remaining: u32, done: Phase) -> Phase {
        match (remaining, self.phase) {
            (0, _) => {
                if matches!(done, Phase::Steady) {
                    self.restart_window();
                }
                done
            }
            (_, Phase::Cut { .. }) => Phase::Cut { remaining },
            (_, Phase::Trim { waited, .. }) => Phase::Trim { remaining, waited },
            (_, phase) => phase,
        }
    }

    fn restart_window(&mut self) {
        self.window_low = None;
        self.window_quanta = 0;
    }

    fn emit(
        &mut self,
        producer: &mut Producer<f32>,
        frame: &StereoFrame,
        tap: &mut Vec<StereoFrame>,
    ) {
        if push_playback(producer, frame) {
            tap.push(*frame);
        } else {
            self.stats.overflow += 1;
        }
    }
}

#[allow(clippy::cast_precision_loss)] // FADE is 240.
fn fade_out(frame: &mut StereoFrame) {
    let start = frame.len() - FADE;
    for (index, sample) in frame[start..].iter_mut().enumerate() {
        *sample *= 1.0 - (index / 2 + 1) as f32 / (FADE / 2) as f32;
    }
}

#[allow(clippy::cast_precision_loss)] // FADE is 240.
fn fade_in(frame: &mut StereoFrame) {
    for (index, sample) in frame[..FADE].iter_mut().enumerate() {
        *sample *= (index / 2) as f32 / (FADE / 2) as f32;
    }
}

fn queued(producer: &Producer<f32>) -> Duration {
    let samples = producer.buffer().capacity() - producer.slots();
    Duration::from_micros(u64::try_from(samples / 2).unwrap_or(u64::MAX) * 1_000_000 / 48_000)
}

/// One rendered quantum.
const QUANTUM: Duration = Duration::from_millis(10);
/// Trim when the queue never falls below this for a whole window.
const HIGH: Duration = Duration::from_millis(20);

fn push_playback(producer: &mut Producer<f32>, frame: &StereoFrame) -> bool {
    if producer.slots() < frame.len() {
        return false;
    }
    let Ok(mut chunk) = producer.write_chunk(frame.len()) else {
        return false;
    };
    let (first, second) = chunk.as_mut_slices();
    first.copy_from_slice(&frame[..first.len()]);
    second.copy_from_slice(&frame[first.len()..]);
    chunk.commit_all();
    true
}

#[cfg(test)]
mod tests {
    use bytes::Bytes;
    use ss_audio::vad;
    use ss_core::Id;

    use super::{
        super::{
            graph::tests::{Expected, assert_bursts},
            host::{self, mock},
        },
        *,
    };

    const HANGOVER: usize = 5;
    const PRE_ROLL: usize = ss_audio::vad::PRE_ROLL_FRAMES;

    /// Its devices would otherwise stay open with nobody left to close them.
    #[tokio::test]
    async fn a_start_that_is_given_up_stops_its_worker() {
        let media = MediaLink::new();
        let (events, _) = tokio::sync::broadcast::channel(8);
        let config = AudioConfig {
            source: AudioSource::Test,
            ..AudioConfig::default()
        };
        let starting = start(
            VoiceProfile::Voice,
            64_000,
            config,
            Opening::Chosen,
            media,
            events.clone(),
            host::system(),
        );
        // The first poll starts the thread, which holds the other sender.
        tokio::select! {
            biased;
            _ = starting => {}
            () = std::future::ready(()) => {}
        }
        tokio::time::timeout(Duration::from_secs(5), async {
            while events.strong_count() > 1 {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("the worker kept running");
    }

    /// Leaving does not wait for a start that it ends, so that start can still
    /// be looking for the devices. It must not open them any more, and whoever
    /// wants them next waits for it.
    #[tokio::test]
    async fn a_start_that_is_given_up_opens_no_microphone() {
        let world = mock::world(&["mic"], &["speaker"]);
        let (found, looking) = mpsc::channel::<()>();
        let looking = Mutex::new(looking);
        let hosts = mock::hosts(&world);
        let (events, mut errors) = tokio::sync::broadcast::channel(8);
        let starting = start(
            VoiceProfile::Voice,
            64_000,
            AudioConfig::default(),
            Opening::Chosen,
            MediaLink::new(),
            events,
            Arc::new(move || {
                let _ = looking.lock().recv();
                hosts()
            }),
        );
        tokio::select! {
            biased;
            _ = starting => panic!("no device was found yet"),
            () = std::future::ready(()) => {}
        }
        let mut released = std::pin::pin!(released());
        tokio::select! {
            biased;
            () = &mut released => panic!("the devices were not released yet"),
            () = std::future::ready(()) => {}
        }
        found.send(()).unwrap();
        tokio::time::timeout(Duration::from_secs(5), released)
            .await
            .expect("the devices were never released");
        assert_eq!(world.lock().opens, []);
        assert!(errors.try_recv().is_err(), "nobody waits for this error");
    }

    fn runtime(profile: VoiceProfile, gate: TalkGate) -> Runtime {
        let config = AudioConfig {
            source: AudioSource::Silent,
            gate,
            release_delay: Duration::ZERO,
            ..AudioConfig::default()
        };
        build(profile, config, host::system()).unwrap()
    }

    fn build(profile: VoiceProfile, config: AudioConfig, hosts: Hosts) -> Result<Runtime, String> {
        build_with(profile, config, Opening::Chosen, hosts)
    }

    fn build_with(
        profile: VoiceProfile,
        config: AudioConfig,
        opening: Opening,
        hosts: Hosts,
    ) -> Result<Runtime, String> {
        let (_, update_rx) = mpsc::sync_channel(1);
        let (_, incoming_rx) = mpsc::sync_channel(1);
        let shared = Arc::new(Shared {
            playback: Playback::default(),
            stats: RwLock::new(WorkerStats::default()),
            ptt: Mutex::default(),
            may_speak: AtomicBool::new(true),
            muted: AtomicBool::new(false),
            deaf: Arc::default(),
            cue_mask: AtomicU16::new(u16::MAX),
            sounds: Mutex::default(),
            config: Mutex::new(config.clone()),
        });
        let mut runtime = Runtime::new(
            profile,
            profile.encoder_params().default_bitrate_bps,
            config,
            opening,
            MediaLink::new(),
            tokio::sync::broadcast::channel(64).0,
            update_rx,
            incoming_rx,
            shared,
            Arc::new(AtomicBool::new(false)),
            hosts,
        )?;
        runtime.graph.set_track_id(1);
        Ok(runtime)
    }

    fn voice_activation() -> TalkGate {
        TalkGate::VoiceActivation(vad::Config {
            hangover: Duration::from_millis(10 * HANGOVER as u64),
            ..vad::Config::default()
        })
    }

    /// Feed one quantum per entry. `talk` is the user's intent: speech for
    /// voice activation, the key for push-to-talk, unmuted for open mic. The
    /// other gates always hear speech, so leaked audio would be audible.
    fn drive(runtime: &mut Runtime, talk: &[bool], level: f32) -> Vec<(usize, Bytes)> {
        let start = Instant::now();
        let mut packets = Vec::new();
        for (index, &on) in talk.iter().enumerate() {
            let now = start + QUANTUM * u32::try_from(index).unwrap();
            let speech = on || !matches!(runtime.config.gate, TalkGate::VoiceActivation(_));
            runtime.capture.fill(if speech { level } else { 0.0 });
            match runtime.config.gate {
                TalkGate::PushToTalk => runtime.shared.set_ptt(on, now),
                TalkGate::OpenMic => runtime.shared.muted.store(!on, Ordering::Relaxed),
                TalkGate::VoiceActivation(_) => {}
            }
            runtime.capture_once(now);
            packets.extend(runtime.graph.pop_outgoing().into_iter().map(|p| (index, p)));
        }
        packets
    }

    /// Bursts of 1..=6 talking quanta, so the gated count is odd and even for
    /// every gate, each preceded and followed by `gap` idle quanta.
    fn script(gate: TalkGate, gap: usize) -> (Vec<bool>, Vec<Expected>) {
        let (lead, tail) = match gate {
            TalkGate::VoiceActivation(_) => (PRE_ROLL, HANGOVER),
            TalkGate::PushToTalk | TalkGate::OpenMic => (0, 0),
        };
        let mut talk = vec![false; gap];
        let mut expected = Vec::new();
        for length in 1..=6 {
            let start = talk.len() - lead;
            talk.extend(std::iter::repeat_n(true, length));
            expected.push(Expected {
                start: u32::try_from(start * 480).unwrap(),
                gated_end: u32::try_from((talk.len() + tail) * 480).unwrap(),
            });
            talk.extend(std::iter::repeat_n(false, gap));
        }
        (talk, expected)
    }

    /// A device that takes `period` frames per callback on its own clock,
    /// `ppm` fast (negative: slow) against the worker's `Instant`.
    struct Device {
        consumer: Consumer<f32>,
        period: usize,
        interval_us: f64,
        next_us: f64,
        underruns: u64,
    }

    impl Device {
        fn pull(&mut self) {
            let wanted = self.period * 2;
            let available = self.consumer.slots().min(wanted);
            if let Ok(chunk) = self.consumer.read_chunk(available) {
                chunk.commit_all();
            }
            if available < wanted {
                self.underruns += 1;
            }
            self.next_us += self.interval_us;
        }
    }

    #[derive(Debug, Default)]
    struct RingReport {
        stats: PacingStats,
        /// Lowest and highest queue ahead of a new quantum after warm-up.
        low: Duration,
        high: Duration,
        /// Device underruns after warm-up.
        underruns: u64,
        /// When the queue last left the band, in seconds.
        last_excursion: Option<u64>,
        /// Lowest queue ahead of a new quantum in the last ten seconds.
        settled_low: Duration,
    }

    const WARM_UP_US: u64 = 5_000_000;

    /// Drive the real pacer the way `Worker::run` does: a quantum every 10 ms
    /// of `Instant` time, catching up at most 30 ms after a stall.
    fn simulate_ring(
        ppm: f64,
        period: usize,
        seconds: u64,
        stalls: &[(u64, u64)],
        loud: impl Fn(u64) -> bool,
    ) -> RingReport {
        let (mut producer, consumer) = rtrb::RingBuffer::new(24_000);
        let mut device = Device {
            consumer,
            period,
            #[allow(clippy::cast_precision_loss)]
            interval_us: period as f64 / (48_000.0 * (1.0 + ppm / 1e6)) * 1e6,
            next_us: 0.0,
            underruns: 0,
        };
        let mut tone = [0.0; 960];
        for (index, pair) in tone.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let value = 0.25 * (index as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin();
            *pair = [value; 2];
        }
        let silence = [0.0; 960];
        let mut pacer = Pacer::default();
        let mut tap = Vec::new();
        let mut report = RingReport {
            low: Duration::MAX,
            settled_low: Duration::MAX,
            ..RingReport::default()
        };
        let band = HIGH + Duration::from_micros(1_000_000 * period as u64 / 48_000) + QUANTUM;
        let end = seconds * 1_000_000;
        let mut now = 0;
        let mut next = 0;
        let mut warm_underruns = 0;
        while now < end {
            #[allow(clippy::cast_precision_loss)]
            while device.next_us <= now as f64 {
                device.pull();
            }
            if let Some(&(at, length)) = stalls
                .iter()
                .find(|(at, length)| (*at..at + length).contains(&now))
            {
                now = at + length;
                continue;
            }
            if now < next {
                now = next;
                continue;
            }
            let frame = if loud(now / 10_000) { &tone } else { &silence };
            pacer.push(
                &mut producer,
                Duration::ZERO,
                device.underruns,
                frame,
                &mut tap,
            );
            tap.clear();
            next += 10_000;
            if next + 30_000 < now {
                next = now;
            }
            if now == WARM_UP_US {
                warm_underruns = device.underruns;
            }
            if now >= WARM_UP_US {
                let queue = pacer.stats().queue;
                report.low = report.low.min(queue);
                report.high = report.high.max(queue);
                if queue > band {
                    report.last_excursion = Some(now / 1_000_000);
                }
                if now + 10_000_000 >= end {
                    report.settled_low = report.settled_low.min(queue);
                }
            }
        }
        report.stats = pacer.stats();
        report.underruns = device.underruns - warm_underruns;
        report
    }

    static PROMOTIONS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    fn refuse(_period: Duration) -> Result<(), String> {
        PROMOTIONS.fetch_add(1, Ordering::Relaxed);
        Err("rtkit: no system bus".to_owned())
    }

    #[test]
    fn a_refused_promotion_is_reported_once_and_the_call_goes_on() {
        let config = AudioConfig {
            source: AudioSource::Test,
            ..AudioConfig::default()
        };
        let mut runtime = build(VoiceProfile::Voice, config, host::system()).unwrap();
        runtime.promote = refuse;
        let stop = Arc::clone(&runtime.stop);
        let stopper = thread::spawn(move || {
            thread::sleep(Duration::from_millis(300));
            stop.store(true, Ordering::Release);
        });
        runtime.run();
        stopper.join().unwrap();

        assert_eq!(PROMOTIONS.load(Ordering::Relaxed), 1);
        // At normal priority the worker kept capturing: about 30 quanta.
        let captured = runtime.graph.capture_timestamp() / 480;
        assert!(captured >= 15, "{captured} quanta");
        let stats = runtime.shared.stats.read().clone();
        assert!(!stats.realtime);
        assert_eq!(
            stats.realtime_error.as_deref(),
            Some("rtkit: no system bus")
        );
    }

    #[test]
    fn a_slow_playback_clock_keeps_the_queue_in_band_for_an_hour() {
        for period in [256, 512, 1024] {
            let report = simulate_ring(-200.0, period, 3_600, &[], |_| true);
            eprintln!("200 ppm slow, {period}-frame periods, continuous tone: {report:?}");
            let band = HIGH + Duration::from_micros(1_000_000 * period as u64 / 48_000) + QUANTUM;
            assert!(report.high <= band, "{report:?}");
            assert_eq!(report.underruns, 0, "{report:?}");
            assert_eq!(report.stats.overflow, 0, "{report:?}");
            // 200 ppm of an hour is 720 ms, or 72 quanta.
            assert!((68..=80).contains(&report.stats.trimmed), "{report:?}");
        }
    }

    #[test]
    fn a_fast_playback_clock_is_padded_before_it_underruns() {
        let report = simulate_ring(200.0, 512, 3_600, &[], |_| true);
        eprintln!("200 ppm fast, continuous tone: {report:?}");
        assert_eq!(report.underruns, 0, "{report:?}");
        assert!(
            report.high <= HIGH + Duration::from_millis(21),
            "{report:?}"
        );
        assert!((68..=80).contains(&report.stats.padded), "{report:?}");
    }

    #[test]
    fn speech_pauses_take_every_adjustment_without_cutting_audio() {
        for ppm in [-200.0, 200.0] {
            // One second of silence, then two of tone.
            let report = simulate_ring(ppm, 480, 600, &[], |quantum| quantum % 300 >= 100);
            eprintln!("{ppm} ppm with pauses: {report:?}");
            assert_eq!(report.stats.forced, 0, "{report:?}");
            assert_eq!(report.underruns, 0, "{report:?}");
            assert!(
                report.high <= HIGH + Duration::from_millis(20),
                "{report:?}"
            );
        }
    }

    #[test]
    fn short_stalls_do_not_raise_the_queue_for_good() {
        // The worker replays up to 30 ms after a stall, but the device has
        // already played silence for it, so each replay stays queued. Longer
        // stalls are skipped instead.
        for stall in [25_000, 150_000] {
            let stalls: Vec<_> = (1..=3).map(|n| (n * 10_000_000, stall)).collect();
            let report = simulate_ring(0.0, 512, 60, &stalls, |_| true);
            eprintln!("three stalls of {stall} us: {report:?}");
            assert!(report.settled_low <= HIGH, "{report:?}");
            assert!(report.last_excursion.unwrap_or(0) <= 33, "{report:?}");
            assert_eq!(report.stats.overflow, 0, "{report:?}");
        }
    }

    #[test]
    fn a_full_queue_counts_every_dropped_quantum() {
        let (mut producer, _consumer) = rtrb::RingBuffer::new(24_000);
        let mut pacer = Pacer::default();
        let mut tap = Vec::new();
        for _ in 0..30 {
            pacer.push(&mut producer, Duration::ZERO, 0, &[0.1; 960], &mut tap);
        }
        // A device that never pulls: 25 quanta fit, the rest are counted.
        assert_eq!(
            tap.len() as u64 + pacer.stats().overflow + pacer.stats().trimmed,
            30
        );
        assert!(pacer.stats().overflow > 0);
    }

    /// Run the worker's setup loop until `reply` resolves.
    fn settle(
        runtime: &mut Runtime,
        mut reply: tokio::sync::oneshot::Receiver<Result<(), String>>,
    ) -> Result<(), String> {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            runtime.poll_setup();
            match reply.try_recv() {
                Ok(result) => return result,
                Err(tokio::sync::oneshot::error::TryRecvError::Empty) => {
                    assert!(Instant::now() < deadline, "settings never applied");
                    thread::sleep(Duration::from_millis(1));
                }
                Err(error) => panic!("{error}"),
            }
        }
    }

    #[test]
    fn settings_apply_off_the_worker_in_order_and_reject_invalid_values() {
        let mut runtime = runtime(VoiceProfile::Voice, TalkGate::OpenMic);
        let (first_tx, first) = tokio::sync::oneshot::channel();
        let (second_tx, second) = tokio::sync::oneshot::channel();
        runtime.update(Update::Configure {
            config: AudioConfig {
                gate: voice_activation(),
                master_gain: 1.5,
                ..runtime.config.clone()
            },
            reply: first_tx,
        });
        // The chain is built elsewhere: nothing changed yet, and a second
        // Apply waits behind the first instead of racing it.
        assert!(runtime.busy);
        assert!(runtime.vad.is_none());
        runtime.update(Update::Configure {
            config: AudioConfig {
                master_gain: 0.5,
                ..runtime.config.clone()
            },
            reply: second_tx,
        });
        assert_eq!(runtime.deferred.len(), 1);
        assert_eq!(settle(&mut runtime, first), Ok(()));
        assert_eq!(settle(&mut runtime, second), Ok(()));
        assert!(!runtime.busy);
        assert!((runtime.config.master_gain - 0.5).abs() < f32::EPSILON);
        assert!(matches!(runtime.config.gate, TalkGate::OpenMic));
        assert!(runtime.vad.is_none());

        let (tx, rx) = tokio::sync::oneshot::channel();
        runtime.update(Update::Configure {
            config: AudioConfig {
                master_gain: 3.0,
                ..runtime.config.clone()
            },
            reply: tx,
        });
        assert!(settle(&mut runtime, rx).is_err());
        assert!(!runtime.busy);
    }

    #[test]
    fn ptt_release_delay_applies_once_to_outgoing_packets() {
        // A 10 ms codec frame lets us check the last gated quantum exactly.
        for delay in [0, 150, 2000] {
            let mut sender = runtime(VoiceProfile::LowLatency, TalkGate::PushToTalk);
            sender.config.release_delay = Duration::from_millis(delay.into());
            let mut talk = vec![false; 210];
            talk[..3].fill(true);
            // A second press during the tail cancels its deadline. Repeated
            // up events in the script must not extend the second tail.
            if delay != 0 {
                talk[5..7].fill(true);
            }
            let packets: Vec<_> = drive(&mut sender, &talk, 0.1)
                .into_iter()
                .map(|(_, packet)| packet)
                .collect();
            let released_ms = if delay == 0 { 30 } else { 70 };
            assert_bursts(
                &packets,
                480,
                &[Expected {
                    start: 0,
                    gated_end: (released_ms + delay) * 48,
                }],
            );
        }
    }

    #[test]
    fn ptt_release_delay_cannot_reopen_after_mute_or_deafen() {
        use crate::voice::{SelfState, close_gate, open_gate};
        let (updates, _rx) = mpsc::sync_channel(16);
        for mute in [true, false] {
            for released_before_block in [true, false] {
                let mut sender = runtime(VoiceProfile::LowLatency, TalkGate::PushToTalk);
                sender.config.release_delay = Duration::from_millis(150);
                let now = Instant::now();
                sender.capture.fill(0.1);
                sender.shared.set_ptt(true, now);
                sender.capture_once(now);
                if released_before_block {
                    sender.shared.set_ptt(false, now + QUANTUM);
                }
                close_gate(&sender.shared, &updates, mute, !mute);
                if !released_before_block {
                    sender.shared.set_ptt(false, now + QUANTUM);
                }
                sender.capture_once(now + QUANTUM);
                open_gate(&sender.shared, &updates, SelfState::default());
                sender.capture_once(now + QUANTUM * 2);
                assert_bursts(
                    &sender.graph.pop_outgoing(),
                    480,
                    &[Expected {
                        start: 0,
                        gated_end: 480,
                    }],
                );
            }
        }
    }

    #[test]
    fn ptt_release_delay_ends_immediately_on_suspension_or_lost_speaking_rights() {
        for lost_rights in [false, true] {
            for still_held in [false, true] {
                let mut sender = runtime(VoiceProfile::LowLatency, TalkGate::PushToTalk);
                sender.config.release_delay = Duration::from_secs(2);
                let now = Instant::now();
                sender.capture.fill(0.1);
                sender.shared.set_ptt(true, now);
                sender.capture_once(now);
                if !still_held {
                    sender.shared.set_ptt(false, now + QUANTUM);
                }
                if lost_rights {
                    sender.shared.set_speaking_allowed(false);
                    sender.shared.set_ptt(true, now + QUANTUM);
                    sender.shared.set_speaking_allowed(true);
                } else {
                    sender.shared.release_ptt();
                }
                // A delayed key-up cannot start a new tail after access returns.
                sender.shared.set_ptt(false, now + QUANTUM);
                sender.capture_once(now + QUANTUM);
                sender.capture_once(now + QUANTUM * 2);
                assert_bursts(
                    &sender.graph.pop_outgoing(),
                    480,
                    &[Expected {
                        start: 0,
                        gated_end: 480,
                    }],
                );
            }
        }
    }

    #[test]
    fn every_gate_ends_each_burst_once_and_restarts_after_a_capture_gap() {
        for profile in [
            VoiceProfile::Voice,
            VoiceProfile::Music,
            VoiceProfile::LowLatency,
        ] {
            for gate in [TalkGate::PushToTalk, TalkGate::OpenMic, voice_activation()] {
                let mut runtime = runtime(profile, gate);
                let (talk, expected) = script(gate, 20);
                let packets: Vec<_> = drive(&mut runtime, &talk, 0.1)
                    .into_iter()
                    .map(|(_, packet)| packet)
                    .collect();
                assert!(!runtime.graph.snapshot().talking, "{profile:?} {gate:?}");
                let frame = u32::try_from(profile.encoder_params().frame_size.as_millis()).unwrap();
                assert_bursts(&packets, frame * 48, &expected);
            }
        }
    }

    #[test]
    fn activation_meter_follows_the_detector_and_clears_when_unavailable() {
        let mut voice = runtime(VoiceProfile::Voice, voice_activation());
        let now = Instant::now();
        // The detector averages two quanta. The device meter only sees the last one.
        voice.capture.fill(0.001);
        voice.capture_once(now);
        voice.capture.fill(0.0);
        voice.capture_once(now);
        voice.render_once();
        {
            let stats = voice.shared.stats.read();
            assert!((stats.activation_dbfs.unwrap() + 63.01).abs() < 0.1);
            assert!(stats.input_dbfs < -95.0);
            assert!(!stats.graph.talking);
        }
        drive(&mut voice, &[true, true], 0.1);
        voice.render_once();
        assert!((voice.shared.stats.read().activation_dbfs.unwrap() + 20.0).abs() < 0.1);
        voice.shared.muted.store(true, Ordering::Relaxed);
        voice.capture_once(now);
        voice.render_once();
        assert!(voice.shared.stats.read().activation_dbfs.is_none());
        voice.shared.muted.store(false, Ordering::Relaxed);
        let stale = now.checked_sub(Duration::from_secs(1)).unwrap();
        for _ in 0..2 {
            voice.capture_once(stale);
        }
        voice.render_once();
        assert!(voice.shared.stats.read().activation_dbfs.is_none());
    }

    #[test]
    fn voice_activation_transmits_samples_above_full_scale() {
        let mut runtime = runtime(VoiceProfile::Voice, voice_activation());
        let (talk, expected) = script(voice_activation(), 20);
        let packets: Vec<_> = drive(&mut runtime, &talk, 1.25)
            .into_iter()
            .map(|(_, packet)| packet)
            .collect();
        assert_bursts(&packets, 960, &expected);
    }

    #[test]
    fn receiver_loses_no_leading_packets_across_voice_activation_bursts() {
        for profile in [VoiceProfile::Voice, VoiceProfile::LowLatency] {
            let mut sender = runtime(profile, voice_activation());
            let (talk, _) = script(voice_activation(), 40);
            let packets = drive(&mut sender, &talk, 0.1);
            let mut receiver = VoiceGraph::new(profile, 64_000).unwrap();
            receiver.set_track_id(2);
            receiver.sync_tracks(
                &[TrackSpec {
                    id: 1,
                    user: Id::generate(),
                    conn: Id::generate(),
                    gain: 1.0,
                    muted: false,
                }],
                Duration::ZERO,
            );
            let mut pending = packets.iter().peekable();
            for step in 0..talk.len() + 40 {
                // A packet leaves after the quantum that completes it and
                // crosses a steady 5 ms network.
                let now = Duration::from_millis(10) * u32::try_from(step).unwrap();
                while let Some((index, packet)) = pending.next_if(|(index, _)| *index < step) {
                    let arrival = Duration::from_millis(10) * u32::try_from(*index + 1).unwrap()
                        + Duration::from_millis(5);
                    receiver.push_datagram(packet, arrival);
                }
                receiver.render(now, false);
            }
            let stats = receiver.snapshot().tracks[&1].stats.jitter;
            assert_eq!(
                stats.accepted,
                packets.len() as u64,
                "{profile:?} {stats:?}"
            );
            assert_eq!(stats.late, 0, "{profile:?} {stats:?}");
            assert_eq!(stats.lost, 0, "{profile:?} {stats:?}");
        }
    }

    /// Unplug and replug devices under a running worker, through the mock host.
    mod recovery {
        use ss_audio::{
            device::{CaptureChannel, DeviceId, Direction},
            processing::MAX_RENDER_BATCH,
        };

        use super::{
            mock::{self, Shared as World},
            *,
        };

        const SECOND: Duration = Duration::from_secs(1);

        fn device_runtime(world: &World, config: AudioConfig) -> Runtime {
            let config = AudioConfig {
                source: AudioSource::Device,
                gate: TalkGate::OpenMic,
                ..config
            };
            build(VoiceProfile::Voice, config, mock::hosts(world)).unwrap()
        }

        fn id(raw: &str) -> DeviceId {
            DeviceId::new(raw)
        }

        /// The device a direction's stream is open on.
        fn open_on(runtime: &Runtime, direction: Direction) -> Option<DeviceId> {
            let devices = runtime.devices.as_ref()?;
            match direction {
                Direction::Capture => devices
                    .capture
                    .as_ref()
                    .map(|(stream, _)| stream.device_id().clone()),
                Direction::Playback => devices
                    .playback
                    .as_ref()
                    .map(|(stream, _)| stream.device_id().clone()),
            }
        }

        fn duplex_open(runtime: &Runtime) -> bool {
            runtime
                .devices
                .as_ref()
                .is_some_and(|devices| devices.voice_processing.is_some())
        }

        /// Run the worker's device loop for `limit`, or until `done`. Returns
        /// the time taken and the largest render tap seen.
        fn pump(
            runtime: &mut Runtime,
            world: &World,
            limit: Duration,
            done: impl Fn(&Runtime) -> bool,
        ) -> (Duration, usize) {
            let start = Instant::now();
            let mut next = start;
            let mut tap = 0;
            while start.elapsed() < limit && !done(runtime) {
                runtime.poll_setup();
                runtime.device_events();
                if Instant::now() >= next {
                    runtime.render_once();
                    next += QUANTUM;
                }
                world.lock().drain_output();
                tap = tap.max(runtime.render_tap.len());
                thread::sleep(Duration::from_millis(1));
            }
            (start.elapsed(), tap)
        }

        /// One unplug/replug script, run on its own thread: the worker is
        /// not `Send`, so each case builds its runtime there.
        fn in_parallel(cases: Vec<Box<dyn FnOnce() + Send>>) {
            let handles: Vec<_> = cases.into_iter().map(thread::spawn).collect();
            for handle in handles {
                handle.join().unwrap();
            }
        }

        /// Route changes and stream errors the worker reported, in order.
        fn reported(
            events: &mut tokio::sync::broadcast::Receiver<ClientEvent>,
        ) -> (Vec<(Route, Route)>, Vec<Option<Direction>>) {
            let mut routes = Vec::new();
            let mut errors = Vec::new();
            while let Ok(event) = events.try_recv() {
                match event {
                    ClientEvent::VoiceDevice(VoiceDeviceState::Routes { capture, playback }) => {
                        routes.push((capture, playback));
                    }
                    ClientEvent::VoiceDevice(VoiceDeviceState::Unavailable {
                        direction,
                        cause,
                        ..
                    }) => {
                        assert_eq!(cause, "no device");
                        errors.push(direction);
                    }
                    _ => {}
                }
            }
            (routes, errors)
        }

        /// `route` in `direction`, the other one fine.
        fn only(direction: Direction, route: Route) -> (Route, Route) {
            match direction {
                Direction::Capture => (route, Route::Wanted),
                Direction::Playback => (Route::Wanted, route),
            }
        }

        fn selected(direction: Direction, id: Option<DeviceId>) -> AudioConfig {
            match direction {
                Direction::Capture => AudioConfig {
                    input_device: id,
                    ..AudioConfig::default()
                },
                Direction::Playback => AudioConfig {
                    output_device: id,
                    ..AudioConfig::default()
                },
            }
        }

        /// A headset that is the only device in `direction` disappears, the
        /// reopen fails, and it comes back.
        fn lost_and_returned(direction: Direction, select: bool, announce: bool) {
            let label = format!("{direction:?} selected={select} announce={announce}");
            let world = match direction {
                Direction::Capture => mock::world(&["headset"], &["speakers"]),
                Direction::Playback => mock::world(&["microphone"], &["headset"]),
            };
            let config = selected(direction, select.then(|| id("headset")));
            let mut runtime = device_runtime(&world, config);
            let mut events = runtime.events.subscribe();
            assert_eq!(open_on(&runtime, direction), Some(id("headset")), "{label}");
            pump(&mut runtime, &world, Duration::from_millis(50), |_| false);

            world.lock().unplug(direction, "headset");
            pump(&mut runtime, &world, Duration::from_millis(1_300), |_| {
                false
            });
            assert_eq!(open_on(&runtime, direction), None, "{label}");
            let wanted = select.then(|| id("headset"));
            let attempts = world.lock().attempts(Some(direction), wanted.as_ref());
            // The open at start, then a retry about every 500 ms.
            assert!(
                (3..=6).contains(&attempts),
                "{label}: {attempts} opens while the device was gone"
            );

            world.lock().plug(direction, "headset", true, announce);
            let (took, _) = pump(&mut runtime, &world, 2 * SECOND, |runtime| {
                open_on(runtime, direction).is_some()
            });
            assert_eq!(
                open_on(&runtime, direction),
                Some(id("headset")),
                "{label}: not reopened after {took:?}"
            );
            assert!(took < SECOND, "{label}: reopened after {took:?}");
            pump(&mut runtime, &world, Duration::from_millis(20), |_| false);
            let (routes, errors) = reported(&mut events);
            assert_eq!(
                routes,
                [
                    only(direction, Route::Wanted),
                    only(direction, Route::Missing),
                    only(direction, Route::Wanted),
                ],
                "{label}"
            );
            assert_eq!(
                errors,
                [Some(direction)],
                "{label}: one notice, not one per retry"
            );
        }

        #[test]
        fn a_lost_device_reopens_within_a_second_of_returning() {
            in_parallel(vec![
                Box::new(|| lost_and_returned(Direction::Capture, true, true)),
                Box::new(|| lost_and_returned(Direction::Capture, false, false)),
                Box::new(|| lost_and_returned(Direction::Playback, true, false)),
                Box::new(|| lost_and_returned(Direction::Playback, false, true)),
            ]);
        }

        #[test]
        fn a_closed_capture_keeps_the_render_tap_bounded() {
            let world = mock::world(&["headset"], &["speakers"]);
            let mut runtime =
                device_runtime(&world, selected(Direction::Capture, Some(id("headset"))));
            world.lock().unplug(Direction::Capture, "headset");
            let (_, tap) = pump(&mut runtime, &world, SECOND, |_| false);
            assert_eq!(open_on(&runtime, Direction::Capture), None);
            assert!(
                tap <= MAX_RENDER_BATCH,
                "{tap} rendered frames held for a capture that is closed"
            );
        }

        /// The selected device goes away while the default stays: the stream
        /// moves to the default, then back when the selected one returns.
        fn falls_back_and_returns(direction: Direction, announce: bool) {
            let label = format!("{direction:?} announce={announce}");
            let world = mock::world(&["builtin", "headset"], &["builtin", "headset"]);
            let mut runtime = device_runtime(&world, selected(direction, Some(id("headset"))));
            let mut events = runtime.events.subscribe();
            assert_eq!(open_on(&runtime, direction), Some(id("headset")), "{label}");
            pump(&mut runtime, &world, Duration::from_millis(50), |_| false);

            world.lock().unplug(direction, "headset");
            let (took, _) = pump(&mut runtime, &world, 2 * SECOND, |runtime| {
                open_on(runtime, direction) == Some(id("builtin"))
            });
            assert_eq!(
                open_on(&runtime, direction),
                Some(id("builtin")),
                "{label}: no fallback after {took:?}"
            );
            assert!(took < SECOND, "{label}: fell back after {took:?}");

            world.lock().plug(direction, "headset", false, announce);
            let (took, _) = pump(&mut runtime, &world, 2 * SECOND, |runtime| {
                open_on(runtime, direction) == Some(id("headset"))
            });
            assert_eq!(
                open_on(&runtime, direction),
                Some(id("headset")),
                "{label}: still on the fallback after {took:?}"
            );
            assert!(took < SECOND, "{label}: returned after {took:?}");
            pump(&mut runtime, &world, Duration::from_millis(20), |_| false);
            let (routes, errors) = reported(&mut events);
            assert_eq!(
                routes,
                [
                    only(direction, Route::Wanted),
                    only(direction, Route::Fallback),
                    only(direction, Route::Wanted),
                ],
                "{label}"
            );
            assert_eq!(errors, [], "{label}");
        }

        #[test]
        fn a_missing_selected_device_falls_back_to_the_default_and_returns() {
            in_parallel(vec![
                Box::new(|| falls_back_and_returns(Direction::Capture, true)),
                Box::new(|| falls_back_and_returns(Direction::Capture, false)),
                Box::new(|| falls_back_and_returns(Direction::Playback, true)),
                Box::new(|| falls_back_and_returns(Direction::Playback, false)),
            ]);
        }

        /// A moderator moves someone whose chosen devices in `missing` are
        /// unplugged. The next session starts from the settings the previous
        /// one left, as [`super::super::VoiceSession::follow`] does.
        fn follows_without(missing: &[Direction]) {
            let label = format!("{missing:?}");
            let both = [Direction::Capture, Direction::Playback];
            let world = mock::world(&["builtin", "headset"], &["builtin", "headset"]);
            let mut first = device_runtime(&world, AudioConfig::default());
            // Chosen in Settings while in voice, not when joining.
            let (tx, rx) = tokio::sync::oneshot::channel();
            first.update(Update::Configure {
                config: AudioConfig {
                    input_device: Some(id("headset")),
                    output_device: Some(id("headset")),
                    gate: voice_activation(),
                    release_delay: Duration::from_millis(350),
                    master_gain: 0.5,
                    attenuation: 0.25,
                    ..AudioConfig::default()
                },
                reply: tx,
            });
            assert_eq!(settle(&mut first, rx), Ok(()), "{label}");
            let config = first.shared.config.lock().clone();
            drop(first);
            for direction in missing {
                world.lock().unplug(*direction, "headset");
            }

            let mut runtime = build_with(
                VoiceProfile::Voice,
                config,
                Opening::Available,
                mock::hosts(&world),
            )
            .unwrap();
            let mut events = runtime.events.subscribe();
            let wanted = |direction| !missing.contains(&direction);
            for direction in both {
                let device = if wanted(direction) {
                    "headset"
                } else {
                    "builtin"
                };
                assert_eq!(open_on(&runtime, direction), Some(id(device)), "{label}");
            }
            for config in [&runtime.config, &*runtime.shared.config.lock()] {
                assert_eq!(config.input_device, Some(id("headset")), "{label}");
                assert_eq!(config.output_device, Some(id("headset")), "{label}");
                assert!(matches!(config.gate, TalkGate::VoiceActivation(_)));
                assert_eq!(config.release_delay, Duration::from_millis(350), "{label}");
                assert!((config.attenuation - 0.25).abs() < f32::EPSILON, "{label}");
                assert!((config.master_gain - 0.5).abs() < f32::EPSILON, "{label}");
            }
            pump(&mut runtime, &world, Duration::from_millis(50), |_| false);

            for direction in missing {
                world.lock().plug(*direction, "headset", false, true);
            }
            let (took, _) = pump(&mut runtime, &world, 2 * SECOND, |runtime| {
                both.iter()
                    .all(|direction| open_on(runtime, *direction) == Some(id("headset")))
            });
            assert!(took < SECOND, "{label}: returned after {took:?}");
            pump(&mut runtime, &world, Duration::from_millis(20), |_| false);
            let (routes, errors) = reported(&mut events);
            let route = |direction| {
                if wanted(direction) {
                    Route::Wanted
                } else {
                    Route::Fallback
                }
            };
            // The notice for the missing direction, and its end.
            assert_eq!(
                routes.first(),
                Some(&(route(Direction::Capture), route(Direction::Playback))),
                "{label}"
            );
            assert_eq!(
                routes.last(),
                Some(&(Route::Wanted, Route::Wanted)),
                "{label}"
            );
            assert_eq!(errors, [], "{label}");
        }

        #[test]
        fn a_follow_replaces_only_the_missing_device_and_keeps_every_setting() {
            in_parallel(vec![
                Box::new(|| follows_without(&[])),
                Box::new(|| follows_without(&[Direction::Capture])),
                Box::new(|| follows_without(&[Direction::Playback])),
                Box::new(|| follows_without(&[Direction::Capture, Direction::Playback])),
            ]);
        }

        fn voice_processing_returns(announce: bool) {
            let world = mock::world(&["headset"], &["headset"]);
            let mut runtime = device_runtime(
                &world,
                AudioConfig {
                    device_backend: DeviceBackend::AppleVoiceProcessing {
                        bypass: false,
                        automatic_gain_control: true,
                    },
                    ..AudioConfig::default()
                },
            );
            let mut events = runtime.events.subscribe();
            assert!(duplex_open(&runtime));
            pump(&mut runtime, &world, Duration::from_millis(50), |_| false);

            {
                let mut world = world.lock();
                world.unplug(Direction::Capture, "headset");
                world.unplug(Direction::Playback, "headset");
            }
            let (_, tap) = pump(&mut runtime, &world, Duration::from_millis(1_300), |_| {
                false
            });
            assert!(!duplex_open(&runtime), "announce={announce}");
            assert!(tap <= MAX_RENDER_BATCH, "announce={announce}: tap {tap}");
            let attempts = world.lock().attempts(None, None);
            assert!(
                (3..=6).contains(&attempts),
                "announce={announce}: {attempts} opens while the devices were gone"
            );

            {
                let mut world = world.lock();
                world.plug(Direction::Capture, "headset", true, announce);
                world.plug(Direction::Playback, "headset", true, announce);
            }
            let (took, _) = pump(&mut runtime, &world, 2 * SECOND, duplex_open);
            assert!(
                duplex_open(&runtime),
                "announce={announce}: not reopened after {took:?}"
            );
            assert!(
                took < SECOND,
                "announce={announce}: reopened after {took:?}"
            );
            pump(&mut runtime, &world, Duration::from_millis(20), |_| false);
            let (routes, errors) = reported(&mut events);
            let (wanted, missing) = (Route::Wanted, Route::Missing);
            assert_eq!(
                routes,
                [(wanted, wanted), (missing, missing), (wanted, wanted)],
                "announce={announce}"
            );
            assert_eq!(errors, [None], "announce={announce}");
        }

        #[test]
        fn voice_processing_reopens_within_a_second_of_its_devices_returning() {
            in_parallel(vec![
                Box::new(|| voice_processing_returns(true)),
                Box::new(|| voice_processing_returns(false)),
            ]);
        }

        #[test]
        fn apply_reopens_a_closed_stream_with_the_same_settings() {
            let world = mock::world(&["headset"], &["speakers"]);
            let mut runtime =
                device_runtime(&world, selected(Direction::Capture, Some(id("headset"))));
            world.lock().unplug(Direction::Capture, "headset");
            pump(&mut runtime, &world, Duration::from_millis(100), |_| false);
            assert_eq!(open_on(&runtime, Direction::Capture), None);
            // Back, but not announced, and before the next timed retry.
            world
                .lock()
                .plug(Direction::Capture, "headset", true, false);
            let (tx, rx) = tokio::sync::oneshot::channel();
            runtime.update(Update::Configure {
                config: runtime.config.clone(),
                reply: tx,
            });
            assert_eq!(settle(&mut runtime, rx), Ok(()));
            assert_eq!(
                open_on(&runtime, Direction::Capture),
                Some(id("headset")),
                "Apply left the capture stream closed"
            );
        }

        #[test]
        fn apply_reopens_capture_on_the_chosen_input_channel() {
            let world = mock::world(&["interface"], &["speakers"]);
            let mut runtime = device_runtime(&world, AudioConfig::default());
            let asked = || world.lock().capture_config.map(|config| config.input);
            assert_eq!(asked(), Some(CaptureChannel::FIRST));
            let (tx, rx) = tokio::sync::oneshot::channel();
            runtime.update(Update::Configure {
                config: AudioConfig {
                    input_channel: CaptureChannel::Index(1),
                    ..runtime.config.clone()
                },
                reply: tx,
            });
            assert_eq!(settle(&mut runtime, rx), Ok(()));
            assert_eq!(asked(), Some(CaptureChannel::Index(1)));
            assert!(open_on(&runtime, Direction::Capture).is_some());
        }

        #[test]
        fn a_failed_device_change_keeps_retrying_the_previous_devices() {
            let world = mock::world(&["headset"], &["speakers"]);
            let mut runtime =
                device_runtime(&world, selected(Direction::Capture, Some(id("headset"))));
            world.lock().unplug(Direction::Capture, "headset");
            pump(&mut runtime, &world, Duration::from_millis(100), |_| false);
            let (tx, rx) = tokio::sync::oneshot::channel();
            runtime.update(Update::Configure {
                config: AudioConfig {
                    input_device: Some(id("elsewhere")),
                    ..runtime.config.clone()
                },
                reply: tx,
            });
            assert!(settle(&mut runtime, rx).is_err());
            assert_eq!(runtime.config.input_device, Some(id("headset")));
            assert_eq!(open_on(&runtime, Direction::Playback), Some(id("speakers")));

            world.lock().plug(Direction::Capture, "headset", true, true);
            let (took, _) = pump(&mut runtime, &world, 2 * SECOND, |runtime| {
                open_on(runtime, Direction::Capture).is_some()
            });
            assert_eq!(
                open_on(&runtime, Direction::Capture),
                Some(id("headset")),
                "not reopened after {took:?}"
            );
        }
    }
}
