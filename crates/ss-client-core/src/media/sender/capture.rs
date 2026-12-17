//! Per-publication macOS sound. The serial HAL callback only fills a ring.
//! This worker owns the tap and can stop even while video awaits a frame.

use super::{ScreenShareError, ScreenShareHandle, ScreenShareSession};
use crate::media::{
    AppAudioError as Error, AppAudioSender, AppAudioTarget, AudioClock, app_audio::publishing_seat,
};
use ss_audio::{app_audio, platform::macos_app_audio::Capture};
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
    /// Consume a fresh app selection. A failed audio setup leaves a normal
    /// video publication. Check `app_audio_status` for the local reason.
    pub async fn start_owned_with_app_audio(
        client: ScreenShareHandle,
        config: ss_video::PublisherConfig,
        target: AppAudioTarget,
    ) -> Result<(Self, ss_video::CodecInfo), ScreenShareError> {
        let preset = config.preset;
        let source = window_id(&config.source);
        let (publisher, codec) = ss_video::Publisher::open(config).await?;
        let prepared = source.and_then(|id| Prepared::open(&client, id, target));
        let (mut session, codec) =
            Self::publish(client, publisher, codec, preset, prepared.is_ok()).await?;
        let result = match prepared {
            Ok(prepared) => prepared.attach(&session).await,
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
            Sound::Active(worker) => Some(worker.status()),
        }
    }

    /// Stop capture independently of video. A new share requires a new target.
    pub fn stop_app_audio(&mut self) {
        self.sound = Sound::Off;
    }
}

// Only an actual display can use a separately selected application.
// Never reinterpret an invalid native window id as a display.
fn window_id(source: &Source) -> Result<Option<u32>, Error> {
    match source.kind {
        SourceKind::Window => source
            .id
            .parse()
            .ok()
            .filter(|id| *id != 0)
            .map(Some)
            .ok_or(Error::SourceLost),
        SourceKind::Display => Ok(None),
        SourceKind::Portal => Err(Error::Unavailable),
    }
}

struct Prepared {
    capture: Capture,
    frames: app_audio::Frames,
    clock: AudioClock,
}

impl Prepared {
    fn open(
        client: &ScreenShareHandle,
        window: Option<u32>,
        target: AppAudioTarget,
    ) -> Result<Self, Error> {
        if publishing_seat(&client.store.read(), client.generation).is_none() {
            return Err(Error::Unavailable);
        }
        if !target.matches(window) {
            return Err(Error::SourceLost);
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
        let capture = target.prepare(input, || clock.after(clock.at.elapsed()))?;
        Ok(Self {
            capture,
            frames,
            clock,
        })
    }

    async fn attach(mut self, session: &ScreenShareSession) -> Result<Worker, Error> {
        let client = &session.client;
        // The ack and TrackAdded can arrive in either order. Never send
        // until local state confirms the owner, track and permission.
        let mut events = client.events.subscribe();
        tokio::time::timeout(Duration::from_secs(1), async {
            while !client.store.read().tracks.contains_key(&session.track) {
                if !client.valid() {
                    return Err(Error::SourceLost);
                }
                events.recv().await.map_err(|_| Error::SourceLost)?;
            }
            Ok(())
        })
        .await
        .map_err(|_| Error::Unavailable)??;
        let mut sender = AppAudioSender::bind(
            self.frames,
            session.connection.clone(),
            client.store.clone(),
            client.generation,
            session.track,
        )
        .map_err(|_| Error::Unavailable)?;
        self.capture.start()?;
        Worker::start(self.clock, move || {
            self.capture.check()?;
            let now = self.clock.after(self.clock.at.elapsed());
            sender
                .drain(now)
                .map_err(|_| Error::Capture)?
                .ok_or(Error::SourceLost)?;
            Ok(())
        })
    }
}

pub(super) struct Worker {
    clock: AudioClock,
    error: Arc<OnceLock<Error>>,
    stop: mpsc::Sender<()>,
    thread: Option<thread::JoinHandle<()>>,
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
            .map_err(|_| Error::Unavailable)?;
        Ok(Self {
            clock,
            error,
            stop,
            thread: Some(thread),
        })
    }

    pub(super) fn now(&self) -> u32 {
        self.clock.after(self.clock.at.elapsed())
    }

    fn status(&self) -> Result<(), Error> {
        if let Some(e) = self.error.get() {
            Err(*e)
        } else if self
            .thread
            .as_ref()
            .is_none_or(thread::JoinHandle::is_finished)
        {
            Err(Error::Capture)
        } else {
            Ok(())
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // The video executor owns teardown. Wait for HAL release before a
        // successor can start, including when a pending video read is cancelled.
        let _ = self.stop.send(());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_audio_only_allows_an_independent_choice_for_displays() {
        let source = |kind, id: &str| Source {
            kind,
            id: id.into(),
            label: "Example".into(),
            app: None,
            width: 800,
            height: 600,
        };
        assert_eq!(window_id(&source(SourceKind::Display, "42")), Ok(None));
        assert_eq!(window_id(&source(SourceKind::Window, "42")), Ok(Some(42)));
        for id in ["", "0", "-1", "window", "4294967296"] {
            assert_eq!(
                window_id(&source(SourceKind::Window, id)),
                Err(Error::SourceLost)
            );
        }
        assert_eq!(
            window_id(&source(SourceKind::Portal, "42")),
            Err(Error::Unavailable)
        );
    }

    fn epoch() -> AudioClock {
        AudioClock {
            timestamp: u32::MAX - 479,
            at: Instant::now(),
        }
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
        assert_eq!(worker.status(), Ok(()));
        drop(worker);
        dropped.try_recv().unwrap();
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
        assert_eq!(worker.status(), Err(Error::SourceLost));
        assert_eq!(received.into_iter().count(), 1);
    }
}
