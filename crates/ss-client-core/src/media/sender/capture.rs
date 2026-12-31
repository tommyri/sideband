//! Per-publication sound. Each backend only fills a bounded ring.
//! The worker can stop capture even while video awaits a frame.

use super::{ScreenShareError, ScreenShareHandle, ScreenShareSession};
use crate::media::{
    AppAudioError as Error, AppAudioSender, AudioClock, app_audio::publishing_seat,
};
use parking_lot::Mutex;
use ss_audio::{
    app_audio,
    platform::share::{self, Capture},
};
use ss_video::{Source, SourceKind};
use std::{
    sync::{Arc, OnceLock, mpsc},
    thread,
    time::{Duration, Instant},
};

pub(super) enum Sound {
    Off,
    Failed(Error),
    Active(Worker),
}

impl ScreenShareSession {
    /// Consume a fresh grant bound to this video source. A failed audio setup leaves a normal
    /// video publication. Check `app_audio_status` for the local reason.
    pub async fn start_owned_with_app_audio(
        client: ScreenShareHandle,
        config: ss_video::PublisherConfig,
        target: AppAudioTarget,
        resume: Option<u32>,
        permitted: impl Fn() -> bool,
    ) -> Result<(Self, ss_video::CodecInfo), ScreenShareError> {
        let preset = config.preset;
        let grant = target.bind(&config.source);
        let (publisher, codec) = ss_video::Publisher::open(config).await?;
        // Native activation may wait for Windows or a macOS permission
        // prompt. Keep cancellation and the video executor responsive.
        // A cancelled preparation drops a stopped device, never a live one.
        let handle = client.clone();
        let prepared = tokio::task::spawn_blocking(move || {
            grant.and_then(|grant| Prepared::open(&handle, grant))
        })
        .await
        .unwrap_or(Err(Error::Capture));
        let (mut session, codec) = Self::publish(
            client,
            publisher,
            codec,
            preset,
            prepared.is_ok(),
            resume,
            permitted,
        )
        .await?;
        let result = match prepared {
            Ok(prepared) => prepared.attach(&session),
            Err(e) => Err(e),
        };
        session.sound = match result {
            Ok(worker) => Sound::Active(worker),
            Err(e) => Sound::Failed(e),
        };
        Ok((session, codec))
    }

    /// None for video only, otherwise the state of this one consent grant.
    pub fn app_audio_status(&self) -> Option<Result<(), Error>> {
        match &self.sound {
            Sound::Off => None,
            Sound::Failed(e) => Some(Err(*e)),
            Sound::Active(worker) => worker.control.status(),
        }
    }

    /// A stop-only control that also works during a video encoder switch.
    #[must_use]
    pub fn app_audio_control(&self) -> Option<Arc<AppAudioControl>> {
        match &self.sound {
            Sound::Active(worker) => Some(Arc::clone(&worker.control)),
            _ => None,
        }
    }

    /// Stop capture independently of video. A new share requires a new target.
    pub fn stop_app_audio(&mut self) {
        self.sound = Sound::Off;
    }
}

/// Opaque grant owned by the native source registry. A missing window
/// identity never becomes a request for computer audio.
#[derive(Clone)]
pub struct AppAudioTarget {
    id: String,
    grant: Grant,
}

#[derive(Clone)]
enum Grant {
    Display,
    Window(share::Window),
}

// Native display IDs come from the selected video backend. Windows uses
// display:N, ScreenCaptureKit uses N. Zero is a valid first display.
fn display_id(id: &str) -> bool {
    #[cfg(target_os = "windows")]
    let Some(id) = id.strip_prefix("display:") else {
        return false;
    };
    id.parse::<u32>().is_ok_and(|index| index.to_string() == id)
}

impl AppAudioTarget {
    /// Resolve metadata only. This never opens or previews audio.
    pub fn resolve(source: &Source) -> Option<Self> {
        let grant = match source.kind {
            SourceKind::Display
                if display_id(&source.id) && source.app.is_none() && share::display_available() =>
            {
                Grant::Display
            }
            SourceKind::Window => {
                Grant::Window(share::Window::resolve(&source.id, source.app.as_deref()?)?)
            }
            _ => return None,
        };
        Some(Self {
            id: source.id.clone(),
            grant,
        })
    }

    /// Only two verified windows from the same process lifetime may share consent.
    #[must_use]
    pub fn same_app(&self, other: &Self) -> bool {
        matches!((&self.grant, &other.grant), (Grant::Window(a), Grant::Window(b)) if a.same_app(b))
    }

    fn bind(self, source: &Source) -> Result<Grant, Error> {
        if self.id != source.id {
            return Err(Error::SourceLost);
        }
        match (&self.grant, source.kind) {
            (Grant::Display, SourceKind::Display)
                if source.app.is_none() && display_id(&source.id) => {}
            (Grant::Window(window), SourceKind::Window)
                if source
                    .app
                    .as_deref()
                    .is_some_and(|name| window.matches(&source.id, name)) => {}
            _ => return Err(Error::SourceLost),
        }
        Ok(self.grant)
    }
}

struct Prepared {
    capture: Capture,
    frames: app_audio::Frames,
    clock: AudioClock,
}

impl Prepared {
    fn open(client: &ScreenShareHandle, grant: Grant) -> Result<Self, Error> {
        if publishing_seat(&client.store.read(), client.generation).is_none() {
            return Err(Error::Restricted);
        }
        // Share a monotonic origin between both tracks. A silent microphone
        // or an absent voice clock must not freeze sound or video.
        let clock = AudioClock {
            timestamp: client
                .media
                .capture_clock
                .lock()
                .and_then(AudioClock::now)
                .unwrap_or(0),
            at: Instant::now(),
        };
        let (input, frames) = app_audio::channel();
        let now = || clock.after(clock.at.elapsed());
        let capture = match grant {
            Grant::Display => Capture::display(input, now)?,
            Grant::Window(target) => target.prepare(input, now)?,
        };
        Ok(Self {
            capture,
            frames,
            clock,
        })
    }

    fn attach(mut self, session: &ScreenShareSession) -> Result<Worker, Error> {
        let client = &session.client;
        let mut sender = AppAudioSender::bind(
            self.frames,
            session.connection.clone(),
            client.store.clone(),
            client.generation,
            session.track,
        )
        .map_err(|error| match error {
            crate::Error::Protocol(_) => Error::Restricted,
            _ => Error::Capture,
        })?;
        let listeners = session.listeners.clone();
        let mut gate = AudioGate::default();
        self.capture.start()?;
        Worker::start(self.clock, move || {
            self.capture.check()?;
            let now = self.clock.after(self.clock.at.elapsed());
            // Keep capture validation live. Drop partial and queued samples
            // predating the first worker tick with active listeners.
            let epoch = listeners.load(std::sync::atomic::Ordering::Acquire);
            let since = gate.since(epoch, now);
            sender
                .drain(now, since)
                .map_err(|_| Error::Capture)?
                .ok_or(Error::Restricted)?;
            Ok(())
        })
    }
}

#[derive(Default)]
struct AudioGate {
    epoch: u64,
    start: u32,
}
impl AudioGate {
    fn since(&mut self, epoch: u64, now: u32) -> Option<u32> {
        if epoch.is_multiple_of(2) {
            return None;
        }
        if self.epoch != epoch {
            self.epoch = epoch;
            self.start = now;
        }
        if now.wrapping_sub(self.start) > 48_000 {
            self.start = now.wrapping_sub(48_000);
        }
        Some(self.start)
    }
}

pub(super) struct Worker {
    clock: AudioClock,
    control: Arc<AppAudioControl>,
}

/// One publication only. Holding the control never keeps a capture alive.
pub struct AppAudioControl {
    error: Arc<OnceLock<Error>>,
    stop: mpsc::Sender<()>,
    thread: Mutex<Option<thread::JoinHandle<()>>>,
}

impl Worker {
    fn start(
        clock: AudioClock,
        mut drain: impl FnMut() -> Result<(), Error> + Send + 'static,
    ) -> Result<Self, Error> {
        let (stop, cancel) = mpsc::channel();
        let error = Arc::new(OnceLock::new());
        let failed = Arc::clone(&error);
        let thread = thread::Builder::new()
            .name("share-audio".into())
            .spawn(move || {
                while matches!(
                    cancel.recv_timeout(Duration::from_millis(10)),
                    Err(mpsc::RecvTimeoutError::Timeout)
                ) {
                    if let Err(e) = drain() {
                        let _ = failed.set(e);
                        break;
                    }
                }
            })
            .map_err(|_| Error::Capture)?;
        Ok(Self {
            clock,
            control: Arc::new(AppAudioControl {
                error,
                stop,
                thread: Mutex::new(Some(thread)),
            }),
        })
    }

    pub(super) fn now(&self) -> u32 {
        self.clock.after(self.clock.at.elapsed())
    }
}

impl AppAudioControl {
    /// A stopped worker cannot be started again. A silent app is still live.
    pub fn status(&self) -> Option<Result<(), Error>> {
        let thread = self.thread.lock();
        let thread = thread.as_ref()?;
        if let Some(e) = self.error.get() {
            Some(Err(*e))
        } else if thread.is_finished() {
            Some(Err(Error::Capture))
        } else {
            Some(Ok(()))
        }
    }

    /// Release the tap before reporting completion. Only the first caller
    /// joins the worker. Neither the callback nor the worker takes this lock.
    pub fn stop(&self) {
        let mut thread = self.thread.lock();
        if let Some(thread) = thread.take() {
            let _ = self.stop.send(());
            let _ = thread.join();
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.control.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_audio_display_grant_needs_the_same_native_display() {
        let id = if cfg!(target_os = "windows") {
            "display:0"
        } else {
            "0"
        };
        let grant = || AppAudioTarget {
            id: id.into(),
            grant: Grant::Display,
        };
        let mut source = Source {
            kind: SourceKind::Display,
            id: id.into(),
            label: "Display".into(),
            app: None,
            width: 800,
            height: 600,
        };
        assert!(matches!(grant().bind(&source), Ok(Grant::Display)));
        assert_eq!(
            AppAudioTarget::resolve(&source).is_some(),
            share::display_available()
        );
        for kind in [SourceKind::Window, SourceKind::Portal] {
            source.kind = kind;
            assert!(grant().bind(&source).is_err());
            assert!(AppAudioTarget::resolve(&source).is_none());
        }
        source.kind = SourceKind::Display;
        source.app = Some("Studio".into());
        assert!(grant().bind(&source).is_err());
        source.app = None;
        source.id = if cfg!(target_os = "windows") {
            "display:1"
        } else {
            "1"
        }
        .into();
        assert!(grant().bind(&source).is_err());
        for bad in [
            "",
            "window:1",
            "display:",
            "display:-1",
            "+1",
            "-1",
            "00",
            "4294967296",
        ] {
            source.id = bad.into();
            assert!(AppAudioTarget::resolve(&source).is_none());
        }
    }

    #[test]
    fn app_audio_window_with_an_app_label_never_grants_display_sound() {
        let mut source = Source {
            kind: SourceKind::Window,
            id: String::new(),
            label: "Match in progress".into(),
            app: Some("Studio".into()),
            width: 800,
            height: 600,
        };
        for bad in ["", "display:0", "window:0", "portal:1", "window:-1"] {
            source.id = bad.into();
            assert!(AppAudioTarget::resolve(&source).is_none());
            let display = AppAudioTarget {
                id: source.id.clone(),
                grant: Grant::Display,
            };
            assert!(matches!(display.bind(&source), Err(Error::SourceLost)));
        }
    }

    fn epoch() -> AudioClock {
        AudioClock {
            timestamp: u32::MAX - 479,
            at: Instant::now(),
        }
    }

    #[test]
    fn audio_gate_drops_idle_and_partial_audio_across_wrap_and_rapid_rewatch() {
        let mut gate = AudioGate::default();
        assert_eq!(gate.since(0, 50), None);
        assert_eq!(gate.since(1, u32::MAX), Some(u32::MAX));
        assert_eq!(gate.since(1, 10), Some(u32::MAX));
        assert_eq!(gate.since(3, 50), Some(50));
        assert_eq!(gate.since(3, 100_000), Some(52_000));
        assert_eq!(gate.since(4, 110_000), None);
    }

    #[test]
    fn app_audio_clock_survives_timestamp_wrap_and_long_shares() {
        let clock = epoch();
        assert_eq!(clock.after(Duration::from_millis(10)), 0);
        assert_eq!(clock.after(Duration::from_hours(25)), 25_032_224);
    }

    struct Release(mpsc::Sender<()>);
    impl Drop for Release {
        fn drop(&mut self) {
            self.0.send(()).unwrap();
        }
    }

    #[test]
    fn app_audio_stops_and_releases_capture_without_waiting_for_a_video_frame() {
        let (released, dropped) = mpsc::channel();
        let guard = Release(released);
        let (send, received) = mpsc::channel();
        let worker = Worker::start(epoch(), move || {
            let _keep_alive = &guard;
            send.send(()).unwrap();
            Ok(())
        })
        .unwrap();
        received.recv_timeout(Duration::from_secs(2)).unwrap();
        let control = worker.control.clone();
        assert_eq!(control.status(), Some(Ok(())));
        control.stop();
        dropped.try_recv().unwrap();
        assert_eq!(control.status(), None);
        control.stop();
        drop(worker);
    }

    #[test]
    fn app_audio_source_loss_is_terminal_and_does_not_retry() {
        let (released, dropped) = mpsc::channel();
        let guard = Release(released);
        let (send, received) = mpsc::channel();
        let worker = Worker::start(epoch(), move || {
            let _keep_alive = &guard;
            send.send(()).unwrap();
            Err(Error::SourceLost)
        })
        .unwrap();
        dropped.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(worker.control.status(), Some(Err(Error::SourceLost)));
        assert_eq!(received.into_iter().count(), 1);
    }
}
