//! Capture, scale, and encode one selected source.

use std::{
    fmt,
    pin::Pin,
    sync::Arc,
    time::{Duration, Instant},
};

use crate::{
    Error, Source,
    renditions::{CodecInfo, EncodedFrame, EncoderConfig, EncoderStats, Encoders, LowRendition},
};

/// Publisher settings chosen by the host UI.
#[derive(Clone, Debug)]
pub struct PublisherConfig {
    /// Display or window to capture.
    pub source: Source,
    /// Output resolution, frame rate, and bitrate.
    pub preset: crate::Preset,
    /// Whether the captured picture includes the cursor.
    pub cursor: bool,
    /// Require hardware rather than allowing OpenH264 fallback.
    pub hardware_only: bool,
    /// Whether to offer a second, low rendition.
    pub low: LowRendition,
    /// Lets a capture that ended be opened again. Without it the share ends.
    pub same_source: Option<SameSource>,
}

/// The host's check that `source` still names what the user picked. Native ids
/// can be list positions, so another screen can take over an unplugged one's.
#[derive(Clone)]
pub struct SameSource(Arc<dyn Fn() -> bool + Send + Sync>);

impl SameSource {
    /// Wrap a quick check that compares native identities.
    pub fn new(check: impl Fn() -> bool + Send + Sync + 'static) -> Self {
        Self(Arc::new(check))
    }

    /// Run `open` only for the picked source. A source that changed meanwhile
    /// is refused too, before any of its pictures are read.
    async fn reopen<T>(self, open: impl Future<Output = Result<T, Error>>) -> Result<T, Error> {
        if !(self.0)() {
            return Err(Error::SourceEnded);
        }
        let opened = match open.await {
            Err(Error::Video(error)) => captured(Err(error))?,
            opened => opened?,
        };
        if !(self.0)() {
            return Err(Error::SourceEnded);
        }
        Ok(opened)
    }
}

impl fmt::Debug for SameSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SameSource")
    }
}

/// The longest viewers go without a picture. They drop the last one after a
/// second. The capture library repeats a still picture sooner, after 250 ms.
const QUIET: Duration = Duration::from_millis(300);

/// The least time the capture gets before a picture is repeated. A slow encoder
/// can use up all of [`QUIET`], and the new picture would then never get through.
const TURN: Duration = Duration::from_millis(50);

type Reading<'a> = Pin<Box<dyn Future<Output = Captured> + Send + 'a>>;
type Captured = Result<Option<crate::Frame>, moq_video::Error>;

/// An open capture. Its reads can be interrupted without losing a picture.
trait Capture: Send {
    fn read(&mut self) -> Reading<'_>;
}

impl Capture for moq_video::capture::Stream {
    fn read(&mut self) -> Reading<'_> {
        Box::pin(moq_video::capture::Stream::read(self))
    }
}

type Opening = Pin<Box<dyn Future<Output = Result<Box<dyn Capture>, Error>> + Send>>;
type Opener = Box<dyn Fn(moq_video::capture::Config) -> Opening + Send>;

enum Event {
    Opened(Result<Box<dyn Capture>, Error>),
    Read(Captured),
    Quiet,
}

/// Pull-driven screen capture feeding the [`Encoders`] stage.
pub struct Publisher {
    capture: Box<dyn Capture>,
    opener: Opener,
    capture_config: moq_video::capture::Config,
    #[cfg(target_os = "macos")]
    resized: Resized,
    /// Kept across reads, so interrupting one doesn't start the opening over.
    reopening: Option<Opening>,
    /// Allows a capture that ended to be opened again.
    same_source: Option<SameSource>,
    /// Allows `last` to be sent again. Only for a window, see [`showing`].
    showing: Option<SameSource>,
    /// Whether an open capture has no pictures while its window is resized.
    /// One on macOS still has them. It is only quiet when there is nothing to
    /// show, for example while the screen sleeps.
    settles: bool,
    last: Option<Last>,
    timeline: Timeline,
    encoders: Encoders,
    next_at: Option<u128>,
    hardware_only: bool,
}

impl Publisher {
    /// Open capture and the native encoders, then probe exact codec metadata.
    pub async fn open(config: PublisherConfig) -> Result<(Self, CodecInfo), Error> {
        // A portal grant belongs to this stream. Keep one capture and clock
        // throughout, including when going from 30 to 60 fps.
        let rate = moq_video::FrameRate::new(60, 1)?;
        let mut capture_config = moq_video::capture::Config::default();
        // Only macOS scales here. Elsewhere the encoder does, on the graphics
        // card if it can. Don't inflate a small source to 1440p on every tick.
        #[cfg(target_os = "macos")]
        let ceiling = match config.source.height {
            0 | 1081.. => crate::Preset::QuadHd60,
            721.. => crate::Preset::FullHd60,
            _ => crate::Preset::Hd30,
        };
        #[cfg(target_os = "macos")]
        let resized = {
            let bounds = moq_video::Size::new(ceiling.width(), ceiling.height());
            let resized = Resized::watch(config.source.clone(), bounds).await;
            resized.apply(&mut capture_config);
            resized
        };
        capture_config.framerate = Some(rate);
        capture_config.cursor = if config.cursor {
            moq_video::capture::Cursor::Drawn
        } else {
            moq_video::capture::Cursor::Hidden
        };
        let capture = config.source.open(&mut capture_config).await?;
        let mut encoder = EncoderConfig::new(config.preset);
        encoder.hardware_only = config.hardware_only;
        encoder.low = config.low;
        encoder.color = capture.color().unwrap_or(encoder.color);
        encoder.source = Some(moq_video::Size::new(capture.width(), capture.height()));
        let encoders = Encoders::open(&encoder).await?;
        let info = encoders.renditions()[0].codec.clone();
        let source = config.source.clone();
        let opener: Opener = Box::new(move |mut config| {
            let source = source.clone();
            Box::pin(
                async move { Ok(Box::new(source.open(&mut config).await?) as Box<dyn Capture>) },
            )
        });
        Ok((
            Self {
                capture: Box::new(capture),
                opener,
                capture_config,
                #[cfg(target_os = "macos")]
                resized,
                reopening: None,
                showing: showing(config.source.kind, config.same_source.as_ref()),
                settles: !cfg!(target_os = "macos"),
                last: None,
                // Reopening a portal can show its picker again.
                same_source: config
                    .same_source
                    .filter(|_| config.source.kind != crate::SourceKind::Portal),
                timeline: Timeline::default(),
                encoders,
                next_at: None,
                hardware_only: config.hardware_only,
            },
            info,
        ))
    }

    /// The encode stage: renditions, keyframes, bitrate, low on/off.
    pub fn encoders(&mut self) -> &mut Encoders {
        &mut self.encoders
    }

    /// Force the next picture of `rendition` to open a new IDR group.
    pub fn request_keyframe(&mut self) {
        self.encoders.request_keyframe(0);
    }

    /// Capture and encode the next picture. `None` means no access unit was ready yet.
    pub async fn next(&mut self) -> Result<Option<Vec<EncodedFrame>>, Error> {
        let frame = self.read().await?;
        let frames = self.encoders.encode(frame).await?;
        Ok((!frames.is_empty()).then_some(frames))
    }

    /// Wait for the next picture at the chosen cadence. Safe to interrupt
    /// with a control command, unlike an encode or a partially written group.
    ///
    /// While a window is being resized, the capture has no pictures until its
    /// size settles, and then has to open again. Until there is a new picture,
    /// this repeats the last one.
    pub async fn read(&mut self) -> Result<Arc<crate::Frame>, Error> {
        loop {
            let quiet = self.quiet();
            let event = tokio::select! {
                biased;
                event = self.event() => event,
                () = quiet => Event::Quiet,
            };
            let (frame, at) = match event {
                Event::Opened(opened) => {
                    self.reopening = None;
                    self.capture = opened?;
                    self.timeline.restart();
                    continue;
                }
                Event::Quiet => {
                    let Some(frame) = self.repeated() else {
                        self.last = None;
                        continue;
                    };
                    (frame, self.timeline.now(Instant::now()))
                }
                Event::Read(read) => {
                    // Capture ends without an error when the source changed size,
                    // but on X11 also when it closed or the monitors changed.
                    if let (Ok(None), Some(same)) = (&read, self.same_source.clone()) {
                        let opening = (self.opener)(self.capture_config.clone());
                        self.reopening = Some(Box::pin(same.reopen(opening)));
                        continue;
                    }
                    let frame = captured(read)?;
                    let at = crate::micros(frame.timestamp)?;
                    (frame, self.timeline.place(at, Instant::now()))
                }
            };
            let timestamp = moq_net::Timestamp::from_micros(u64::try_from(at).unwrap_or(u64::MAX))
                .map_err(moq_video::Error::from)?;
            let frame = Arc::new(crate::Frame::new(timestamp, frame.surface));
            self.last = Some(Last {
                frame: Arc::clone(&frame),
                read: Instant::now(),
            });
            let fps = self.encoders.renditions()[0].fps;
            if fps == 60 || accept_picture(&mut self.next_at, at) {
                return Ok(frame);
            }
        }
    }

    /// Drain an immediately available burst on the native owner thread.
    /// Keep one replaceable raw picture and yield after four reads so control
    /// changes cannot starve behind a busy capture.
    pub async fn latest(&mut self) -> Result<Arc<crate::Frame>, Error> {
        let mut frame = self.read().await?;
        for _ in 0..3 {
            let mut read = std::pin::pin!(self.read());
            let Some(next) = std::future::poll_fn(|cx| {
                std::task::Poll::Ready(match read.as_mut().poll(cx) {
                    std::task::Poll::Ready(result) => Some(result),
                    std::task::Poll::Pending => None,
                })
            })
            .await
            else {
                break;
            };
            frame = next?;
        }
        Ok(frame)
    }

    /// Recheck the platform identity before waking idle lanes. A portal
    /// capture without a reopen identity retains its original grant.
    pub fn validate_source(&self) -> Result<(), Error> {
        if self
            .same_source
            .as_ref()
            .is_some_and(|source| !(source.0)())
        {
            return Err(Error::SourceEnded);
        }
        Ok(())
    }

    /// What the capture does next. Safe to interrupt.
    async fn event(&mut self) -> Event {
        if let Some(opening) = &mut self.reopening {
            return Event::Opened(opening.await);
        }
        #[cfg(not(target_os = "macos"))]
        let read = self.capture.read().await;
        // End the capture here too, so that it opens again in the new shape.
        #[cfg(target_os = "macos")]
        let read = tokio::select! {
            read = self.capture.read() => read,
            () = self.resized.changed(), if self.same_source.is_some() => {
                self.resized.apply(&mut self.capture_config);
                Ok(None)
            }
        };
        Event::Read(read)
    }

    /// Wait until the last picture has to be repeated.
    fn quiet(&self) -> impl Future<Output = ()> + Send + use<> {
        let due = self
            .last
            .as_ref()
            .filter(|_| self.settles || self.reopening.is_some())
            .map(|last| (last.read + QUIET).max(Instant::now() + TURN));
        async move {
            match due {
                Some(due) => tokio::time::sleep_until(due.into()).await,
                None => std::future::pending().await,
            }
        }
    }

    /// A copy of the last picture, unless its window is now minimized or gone.
    fn repeated(&self) -> Option<crate::Frame> {
        let last = &self.last.as_ref()?.frame;
        if !self.showing.as_ref().is_some_and(|showing| (showing.0)()) {
            return None;
        }
        last.resize(last.size(), &moq_video::resize::Config::default())
            .inspect_err(|error| tracing::warn!(%error, "could not repeat the last picture"))
            .ok()
    }

    /// A replacement probes only the full lane. Keep the existing lower
    /// session running and avoid opening a fourth hardware encoder.
    pub fn replacement(&self, preset: crate::Preset) -> EncoderConfig {
        let mut config = EncoderConfig::new(preset);
        config.low = LowRendition::Off;
        config.hardware_only = self.hardware_only;
        config.color = self.encoders.color();
        config.source = self.encoders.source();
        config
    }

    /// Adopt a validated replacement without reopening the source.
    pub fn install(&mut self, replacement: crate::Replacement) -> Vec<EncodedFrame> {
        self.next_at = None;
        self.encoders.install(replacement)
    }

    /// Current encoder diagnostics.
    #[must_use]
    pub fn stats(&self) -> EncoderStats {
        self.encoders.stats()
    }
}

/// The check that a picture may be repeated. Only a window's check notices when
/// it is minimized or closed. A portal's always passes, so a picture of a window
/// that is no longer visible could stay up for good.
fn showing(kind: crate::SourceKind, same: Option<&SameSource>) -> Option<SameSource> {
    same.filter(|_| kind == crate::SourceKind::Window).cloned()
}

/// The last picture from the capture, and when it was read.
struct Last {
    frame: Arc<crate::Frame>,
    read: Instant,
}

/// The size to capture at on macOS. A capture there keeps the size it was opened
/// with, and puts a window of another shape in its top left corner.
#[cfg(target_os = "macos")]
struct Resized(tokio::sync::watch::Receiver<moq_video::Size>);

#[cfg(target_os = "macos")]
impl Resized {
    /// Follow the shape of `source` until this is dropped.
    async fn watch(source: Source, bounds: moq_video::Size) -> Self {
        let picked = moq_video::Size::new(source.width, source.height);
        let size = source.size().await.unwrap_or(picked);
        let (sender, receiver) = tokio::sync::watch::channel(crate::shape::fitted(size, bounds));
        if source.kind == crate::SourceKind::Window {
            tokio::spawn(async move {
                let mut before = *sender.borrow();
                loop {
                    tokio::select! {
                        () = sender.closed() => return,
                        () = tokio::time::sleep(Duration::from_secs(1)) => {}
                    }
                    let Some(size) = source.size().await else {
                        continue;
                    };
                    let size = crate::shape::fitted(size, bounds);
                    // Wait until the user has let go of the window's edge.
                    if std::mem::replace(&mut before, size) == size {
                        sender.send_if_modified(|sent| std::mem::replace(sent, size) != size);
                    }
                }
            });
        }
        Self(receiver)
    }

    fn apply(&self, config: &mut moq_video::capture::Config) {
        let size = *self.0.borrow();
        config.width = Some(size.width);
        config.height = Some(size.height);
    }

    async fn changed(&mut self) {
        if self.0.changed().await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

// WGC reports a closed capture item and PipeWire a disconnected stream as
// SourceUnavailable. Only normalize a source that was already captured.
fn captured<T>(read: Result<Option<T>, moq_video::Error>) -> Result<T, Error> {
    match read {
        Ok(Some(value)) => Ok(value),
        Ok(None) | Err(moq_video::Error::SourceUnavailable(_)) => Err(Error::SourceEnded),
        Err(error) => Err(error.into()),
    }
}

/// One clock for the whole share. Each capture counts from its own opening, so
/// a reopened one is moved to follow the pictures before it.
#[derive(Default)]
struct Timeline {
    first: Option<(u128, Instant)>,
    offset: u128,
    last: u128,
    restarted: bool,
}

impl Timeline {
    fn restart(&mut self) {
        self.restarted = true;
    }

    /// Share time, in microseconds, of a picture the capture stamped `at`.
    fn place(&mut self, at: u128, now: Instant) -> u128 {
        self.first.get_or_insert((at, now));
        if std::mem::take(&mut self.restarted) {
            self.offset = self.due(now).max(self.last + 1).saturating_sub(at);
        }
        self.advance(at + self.offset)
    }

    /// Share time of a picture that is repeated `now`.
    fn now(&mut self, now: Instant) -> u128 {
        self.advance(self.due(now))
    }

    fn due(&self, now: Instant) -> u128 {
        self.first.map_or(0, |(first, began)| {
            first + now.saturating_duration_since(began).as_micros()
        })
    }

    /// The next picture can be captured just before a repeat, but read after it.
    fn advance(&mut self, at: u128) -> u128 {
        self.last = at.max(self.last + 1);
        self.last
    }
}

// Allow half a capture tick for timestamp jitter and displays at 59.94 Hz.
fn accept_picture(next: &mut Option<u128>, at: u128) -> bool {
    if next.is_some_and(|deadline| at + 8_333 < deadline) {
        return false;
    }
    let base = next
        .filter(|deadline| at.abs_diff(*deadline) <= 8_333)
        .unwrap_or(at);
    *next = Some(base + 33_333);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::h264;

    #[test]
    fn window_closure_from_native_capture_is_end_of_stream() {
        use crate::Error;
        use moq_video::Error::{PermissionDenied, SourceUnavailable};
        for read in [Ok(None), Err(SourceUnavailable("window closed".into()))] {
            assert!(matches!(
                super::captured::<crate::Frame>(read),
                Err(Error::SourceEnded)
            ));
        }
        assert!(matches!(
            super::captured::<crate::Frame>(Err(PermissionDenied("screen recording".into()))),
            Err(Error::Video(PermissionDenied(_)))
        ));
    }

    #[tokio::test]
    async fn only_the_picked_source_is_captured_again() {
        use crate::Error::SourceEnded;
        use std::sync::atomic::{AtomicBool, Ordering};
        static SAME: AtomicBool = AtomicBool::new(true);
        let same = super::SameSource::new(|| SAME.load(Ordering::Relaxed));
        assert!(matches!(same.clone().reopen(async { Ok(7) }).await, Ok(7)));
        // Another source took the id while the capture was opening.
        let replaced = same.clone().reopen(async {
            SAME.store(false, Ordering::Relaxed);
            Ok(7)
        });
        assert!(matches!(replaced.await, Err(SourceEnded)));
        // Or before that, and then it is never opened.
        let gone = same.reopen::<()>(async { panic!("opened another source") });
        assert!(matches!(gone.await, Err(SourceEnded)));
    }

    #[test]
    fn a_reopened_capture_continues_the_same_clock() {
        let mut timeline = super::Timeline::default();
        let start = Instant::now();
        let after = |ms| start + Duration::from_millis(ms);
        assert_eq!(timeline.place(5_000, start), 5_000);
        assert_eq!(timeline.place(1_005_000, after(1_000)), 1_005_000);
        // The new capture counts from zero again, 400 ms later.
        timeline.restart();
        assert_eq!(timeline.place(2_000, after(1_400)), 1_405_000);
        assert_eq!(timeline.place(35_000, after(1_433)), 1_438_000);
        // A picture stamped ahead of its arrival never makes the clock step back.
        assert_eq!(timeline.place(900_000, after(1_434)), 2_303_000);
        timeline.restart();
        assert_eq!(timeline.place(0, after(1_500)), 2_303_001);
    }

    #[test]
    fn capture_cadence_tracks_jitter_and_recovers_without_bursts() {
        let mut next = None;
        assert_eq!(
            (0..600_u128)
                .filter(|n| super::accept_picture(&mut next, n * 16_683))
                .count(),
            300
        );
        assert!(super::accept_picture(&mut next, 20_000_000));
        assert!(!super::accept_picture(&mut next, 20_016_666));
    }

    #[test]
    fn a_picture_after_a_repeated_one_never_steps_back() {
        let mut timeline = super::Timeline::default();
        let start = Instant::now();
        let after = |ms| start + Duration::from_millis(ms);
        assert_eq!(timeline.place(5_000, start), 5_000);
        assert_eq!(timeline.now(after(300)), 305_000);
        // Captured 1 ms before the repeat, but read after it.
        assert_eq!(timeline.place(304_000, after(301)), 305_001);
        assert_eq!(timeline.place(320_000, after(316)), 320_000);
    }

    /// A window whose edge is dragged for two seconds.
    #[derive(Clone, Copy)]
    struct Drag(Instant);

    impl Drag {
        const STARTS: Duration = Duration::from_millis(200);
        const ENDS: Duration = Duration::from_millis(2_200);

        /// The window's size now, and for how long it has had it.
        fn size(self) -> (moq_video::Size, Duration) {
            let at = self.0.elapsed();
            let dragged = at.min(Self::ENDS).saturating_sub(Self::STARTS);
            let steps = dragged.as_millis() / 40;
            let width = 640 + 4 * u32::try_from(steps).unwrap();
            let changed = Self::STARTS + Duration::from_millis(40) * u32::try_from(steps).unwrap();
            (moq_video::Size::new(width, 360), at.saturating_sub(changed))
        }
    }

    /// Captures a dragged window by the capture library's rules: no pictures
    /// while the size differs, and the end once it has held still for 250 ms.
    struct Settling {
        window: Drag,
        opened: moq_video::Size,
        since: Instant,
    }

    impl Settling {
        fn open(window: Drag) -> Box<dyn Capture> {
            Box::new(Self {
                window,
                opened: window.size().0,
                since: Instant::now(),
            })
        }
    }

    impl Capture for Settling {
        fn read(&mut self) -> Reading<'_> {
            Box::pin(async {
                loop {
                    tokio::time::sleep(Duration::from_millis(16)).await;
                    let (size, held) = self.window.size();
                    if size == self.opened {
                        let at = u64::try_from(self.since.elapsed().as_micros()).unwrap();
                        return Ok(Some(picture(size, at)));
                    }
                    if held >= Duration::from_millis(250) {
                        return Ok(None);
                    }
                }
            })
        }
    }

    /// Delivers one picture. Then the source is quiet until it closes.
    struct Closing(Option<crate::Frame>, Instant);

    impl Capture for Closing {
        fn read(&mut self) -> Reading<'_> {
            Box::pin(async {
                if let Some(frame) = self.0.take() {
                    return Ok(Some(frame));
                }
                tokio::time::sleep_until(self.1.into()).await;
                Err(moq_video::Error::SourceUnavailable("window closed".into()))
            })
        }
    }

    fn picture(size: moq_video::Size, at: u64) -> crate::Frame {
        let pixels = vec![0x80; moq_video::I420::len(size).unwrap()];
        crate::Frame::new(
            moq_net::Timestamp::from_micros(at).unwrap(),
            moq_video::Surface::I420(moq_video::I420::new(size, pixels).unwrap()),
        )
    }

    async fn publisher(capture: Box<dyn Capture>, opener: Opener, same: SameSource) -> Publisher {
        let mut config = EncoderConfig::new(crate::Preset::Hd30);
        config.low = LowRendition::Off;
        Publisher {
            capture,
            opener,
            capture_config: moq_video::capture::Config::default(),
            #[cfg(target_os = "macos")]
            resized: Resized(tokio::sync::watch::channel(moq_video::Size::new(640, 360)).1),
            reopening: None,
            same_source: Some(same.clone()),
            showing: Some(same),
            settles: true,
            last: None,
            timeline: Timeline::default(),
            encoders: Encoders::open(&config).await.unwrap(),
            next_at: None,
            hardware_only: false,
        }
    }

    #[tokio::test]
    async fn a_ready_burst_keeps_the_newest_picture_and_rechecks_wake_identity() {
        struct Burst(u64);
        impl Capture for Burst {
            fn read(&mut self) -> Reading<'_> {
                Box::pin(async {
                    self.0 += 1;
                    Ok(Some(picture(
                        moq_video::Size::new(640, 360),
                        self.0 * 40_000,
                    )))
                })
            }
        }
        let valid = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let copy = valid.clone();
        let same = SameSource::new(move || copy.load(std::sync::atomic::Ordering::Relaxed));
        let mut source =
            publisher(Box::new(Burst(0)), Box::new(|_| panic!("no reopen")), same).await;
        source.validate_source().unwrap();
        assert_eq!(
            source
                .latest()
                .await
                .unwrap()
                .timestamp
                .as_micros()
                .unwrap(),
            160_000
        );
        valid.store(false, std::sync::atomic::Ordering::Relaxed);
        assert!(matches!(
            source.validate_source(),
            Err(crate::Error::SourceEnded)
        ));
    }

    #[tokio::test]
    async fn viewers_get_pictures_during_a_long_resize() {
        let capture = Settling::open(Drag(Instant::now()));
        let opener: Opener = Box::new(|_| panic!("replaced below"));
        let mut publisher = publisher(capture, opener, SameSource::new(|| true)).await;
        // Opening the encoder took a while. The drag starts now.
        let window = Drag(Instant::now());
        publisher.capture = Settling::open(window);
        publisher.opener = Box::new(move |_| {
            Box::pin(async move {
                tokio::time::sleep(Duration::from_millis(400)).await;
                Ok(Settling::open(window))
            })
        });
        let (mut last, mut longest, mut repeats) = (Instant::now(), Duration::ZERO, 0);
        let mut stamps = Vec::new();
        let resized = moq_video::Size::new(840, 360);
        let mut after = 0;
        while after < 5 {
            let frame = publisher.read().await.unwrap();
            longest = longest.max(last.elapsed());
            last = Instant::now();
            stamps.push(frame.timestamp.as_micros().unwrap());
            if frame.size() == resized {
                after += 1;
            } else if window.0.elapsed() > Drag::STARTS + QUIET {
                repeats += 1;
            }
        }
        // Viewers lose the picture after a second.
        assert!(longest < Duration::from_secs(1), "{longest:?}");
        assert!(repeats >= 6, "{repeats}");
        assert!(stamps.is_sorted_by(|a, b| a < b), "{stamps:?}");
    }

    #[tokio::test]
    async fn a_slow_encoder_does_not_keep_the_resized_window_waiting() {
        let opener: Opener = Box::new(|_| panic!("the size didn't change"));
        let first = picture(moq_video::Size::new(640, 360), 0);
        let capture = Box::new(Closing(Some(first), Instant::now()));
        let mut publisher = publisher(capture, opener, SameSource::new(|| true)).await;
        publisher.read().await.unwrap();
        // Its first picture takes a moment, and each wait for it starts over.
        let window = Drag(Instant::now().checked_sub(Drag::ENDS).unwrap());
        publisher.capture = Settling::open(window);
        for _ in 0..3 {
            std::thread::sleep(QUIET);
            let frame = publisher.read().await.unwrap();
            assert_eq!(frame.size(), window.size().0);
        }
    }

    #[test]
    fn only_a_window_can_be_repeated() {
        use crate::SourceKind::{Display, Portal, Window};
        let same = SameSource::new(|| true);
        assert!(showing(Window, Some(&same)).is_some());
        assert!(showing(Window, None).is_none());
        for kind in [Display, Portal] {
            assert!(showing(kind, Some(&same)).is_none());
        }
    }

    #[tokio::test]
    async fn only_a_window_that_shows_is_repeated_until_it_closes() {
        for shows in [true, false] {
            let closes = Instant::now() + Duration::from_millis(1_500);
            let first = picture(moq_video::Size::new(640, 360), 0);
            let capture = Box::new(Closing(Some(first), closes));
            let opener: Opener = Box::new(|_| panic!("opened a closed window"));
            let mut publisher = publisher(capture, opener, SameSource::new(move || shows)).await;
            let mut pictures = 0;
            let ended = loop {
                match publisher.read().await {
                    Ok(_) => pictures += 1,
                    Err(error) => break error,
                }
            };
            assert!(matches!(ended, Error::SourceEnded));
            assert!(closes.elapsed() < Duration::from_millis(500));
            assert_eq!(pictures > 1, shows, "{pictures}");
        }
    }

    async fn forced_keyframe(backend: moq_video::encode::Backend) -> Duration {
        let rate = moq_video::FrameRate::new(30, 1).unwrap();
        let mut config = moq_video::encode::Config::new(320, 180, rate);
        config.backend = backend;
        let mut encoder = moq_video::encode::Sink::open(&config).await.unwrap();
        let size = config.size();
        let pixels = vec![0x80; moq_video::I420::len(size).unwrap()];
        let first = moq_video::Frame::new(
            moq_net::Timestamp::from_millis(0).unwrap(),
            moq_video::Surface::I420(moq_video::I420::new(size, pixels.clone()).unwrap()),
        );
        encoder.encode(first).await.unwrap();
        let initial = encoder.receive().unwrap();
        assert!(initial.iter().any(|frame| h264::is_idr(&frame.payload)));

        encoder.cut().await.unwrap();
        let next = moq_video::Frame::new(
            moq_net::Timestamp::from_millis(33).unwrap(),
            moq_video::Surface::I420(moq_video::I420::new(size, pixels).unwrap()),
        );
        let began = Instant::now();
        encoder.encode(next).await.unwrap();
        let output = encoder.receive().unwrap();
        let elapsed = began.elapsed();
        assert!(output.iter().any(|frame| h264::is_idr(&frame.payload)));
        elapsed
    }

    #[tokio::test]
    async fn software_encoder_forces_an_inline_idr() {
        let elapsed = forced_keyframe(moq_video::encode::Backend::Software).await;
        assert!(elapsed < Duration::from_millis(100));
    }

    #[cfg(target_os = "macos")]
    #[tokio::test]
    #[ignore = "requires a VideoToolbox hardware encoder"]
    async fn videotoolbox_forces_idr_within_acceptance_budget() {
        let elapsed = forced_keyframe(moq_video::encode::Backend::Hardware).await;
        assert!(elapsed < Duration::from_millis(100));
    }

    #[cfg(target_os = "macos")]
    #[tokio::test]
    #[ignore = "hardware performance acceptance test; run with --release"]
    async fn videotoolbox_two_sessions_hold_full_motion_1080p30() {
        let rate = moq_video::FrameRate::new(30, 1).unwrap();
        let mut config = moq_video::encode::Config::new(1920, 1080, rate);
        config.backend = moq_video::encode::Backend::Hardware;
        config.bitrate = Some(moq_net::bandwidth::Rate::from_bps(4_000_000));
        let mut full = moq_video::encode::Sink::open(&config).await.unwrap();
        let low_rate = moq_video::FrameRate::new(15, 1).unwrap();
        let mut low_config = moq_video::encode::Config::new(640, 360, low_rate);
        low_config.backend = moq_video::encode::Backend::Hardware;
        // Scaled pictures keep the full rendition's color space.
        low_config.color = Some(moq_video::Color::BT709);
        low_config.bitrate = Some(moq_net::bandwidth::Rate::from_bps(300_000));
        let mut low = moq_video::encode::Sink::open(&low_config).await.unwrap();
        eprintln!("backends: {} + {}", full.name(), low.name());
        let size = config.size();
        // Full-frame motion: every macroblock changes every frame.
        let frames: Vec<_> = (0..30_u32)
            .map(|n| {
                let mut pixels = vec![0x80; moq_video::I420::len(size).unwrap()];
                for (i, p) in pixels.iter_mut().enumerate() {
                    let i = u32::try_from(i).unwrap();
                    *p = u8::try_from(i.wrapping_mul(2_654_435_761).wrapping_add(n * 97) >> 24)
                        .unwrap();
                }
                moq_video::I420::new(size, pixels).unwrap()
            })
            .collect();
        let began = Instant::now();
        let (mut full_bytes, mut low_bytes) = (0, 0);
        for n in 0..300_usize {
            let frame = std::sync::Arc::new(moq_video::Frame::new(
                moq_net::Timestamp::from_millis(u64::try_from(n).unwrap() * 33).unwrap(),
                moq_video::Surface::I420(frames[n % frames.len()].clone()),
            ));
            full.encode(frame.clone()).await.unwrap();
            while let Some(unit) = full.receive().unwrap() {
                full_bytes += unit.payload.len();
            }
            if n % 2 == 0 {
                let small = frame
                    .resize(low_config.size(), &moq_video::resize::Config::default())
                    .unwrap();
                low.encode(small).await.unwrap();
                while let Some(unit) = low.receive().unwrap() {
                    low_bytes += unit.payload.len();
                }
            }
        }
        let elapsed = began.elapsed();
        let fps = 300.0 / elapsed.as_secs_f64();
        eprintln!(
            "two sessions: {fps:.1} fps unpaced, full {} kB, low {} kB",
            full_bytes / 1000,
            low_bytes / 1000
        );
        assert!(fps >= 30.0);
    }

    #[cfg(target_os = "macos")]
    #[tokio::test]
    #[ignore = "hardware performance acceptance test"]
    async fn videotoolbox_sustains_1080p30_under_encode_budget() {
        let rate = moq_video::FrameRate::new(30, 1).unwrap();
        let mut config = moq_video::encode::Config::new(1920, 1080, rate);
        config.backend = moq_video::encode::Backend::Hardware;
        config.bitrate = Some(moq_net::bandwidth::Rate::from_bps(4_000_000));
        let mut encoder = moq_video::encode::Sink::open(&config)
            .await
            .expect("VideoToolbox must sustain the 1080p30 acceptance preset");
        assert_eq!(encoder.name(), "videotoolbox");
        let size = config.size();
        let pixels = vec![0x80; moq_video::I420::len(size).unwrap()];
        let frame = std::sync::Arc::new(moq_video::Frame::new(
            moq_net::Timestamp::from_millis(0).unwrap(),
            moq_video::Surface::I420(moq_video::I420::new(size, pixels).unwrap()),
        ));
        let began = Instant::now();
        for _ in 0..90 {
            encoder.encode(frame.clone()).await.unwrap();
            assert!(encoder.receive().unwrap().is_some());
        }
        let average = began.elapsed() / 90;
        eprintln!("VideoToolbox 1080p30 average encode: {average:?}");
        assert!(average < Duration::from_millis(15));
    }
}
