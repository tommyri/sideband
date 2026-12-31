//! The encode stage: one captured frame in, the full rendition and, while a
//! viewer is on it, the low rendition out.
//!
//! The low rendition is 640×360 at 15 fps, about 300 kb/s, scaled from the
//! same captured frame and encoded by a second hardware session. When that
//! session cannot open, the stage publishes the full rendition alone and says
//! so once in the log and in [`EncoderStats::low`].

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use bytes::Bytes;
use moq_video::{
    Color,
    encode::{Backend, Config, Encoded, Sink},
};

use crate::{Error, Preset, h264, shape};

/// Low rendition size, frame rate and bitrate.
pub const LOW_WIDTH: u32 = 640;
/// Low rendition height.
pub const LOW_HEIGHT: u32 = 360;
/// Low rendition frames per second.
pub const LOW_FPS: u32 = 15;
/// Low rendition target bitrate.
pub const LOW_BITRATE: u64 = 300_000;
/// Low rendition keyframe interval. With a 2 s GOP aligned to the full
/// rendition, keyframes took 21 % of the low rendition's bitrate on a
/// screen-like pattern and 59 % on a mostly static desktop; with 10 s and a
/// keyframe whenever a viewer switches to it, 7.5 % (T-074 measurements).
pub const LOW_GOP: Duration = Duration::from_secs(10);

/// Whether to offer a second, low rendition.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LowRendition {
    /// Open a second hardware session if the machine has one.
    #[default]
    Auto,
    /// Publish one rendition, as if the second session were refused.
    Off,
}

/// Encode-stage settings.
#[derive(Clone, Debug)]
pub struct EncoderConfig {
    /// Full rendition: resolution, frame rate and bitrate ceiling.
    pub preset: Preset,
    /// Require hardware for the full rendition rather than allowing OpenH264.
    pub hardware_only: bool,
    /// Whether to offer the low rendition.
    pub low: LowRendition,
    /// The low rendition's own keyframe interval, [`LOW_GOP`] by default; it
    /// relies on a keyframe whenever a viewer switches to it. `None` cuts it
    /// on the same frames as the full rendition's keyframes (a 2 s GOP).
    pub low_gop: Option<Duration>,
    /// Color space of the pictures to expect. Another one reopens the encoder.
    pub(crate) color: Color,
    /// Size of the pictures to expect. Another shape reopens the encoder.
    pub(crate) source: Option<moq_video::Size>,
}

/// One encoder attempt, without driver messages or source metadata.
#[derive(Clone, Copy, Debug)]
pub struct EncoderProbe {
    /// Resolution and frame rate checked.
    pub preset: Preset,
    /// True for a native hardware attempt, false for OpenH264.
    pub hardware: bool,
    /// Time spent probing this backend.
    pub elapsed: Duration,
    /// Whether the backend produced usable codec metadata.
    pub result: ProbeResult,
}

/// Reason categories available without parsing vendor-specific error text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProbeResult {
    /// The synthetic picture encoded successfully.
    Supported,
    /// The requested encoder could not open. It may be busy or missing.
    Unavailable,
    /// Startup exceeded the deadline.
    Timeout,
    /// The probe failed for another reason, e.g. unusable H.264 parameter sets.
    Failed,
}

async fn startup<T: Send + 'static>(
    isolate: bool,
    work: impl Future<Output = Result<T, Error>> + Send + 'static,
) -> Result<T, Error> {
    let attempt = async move {
        if isolate {
            // A Media Foundation worker can block in GetEvent. Cancelling a
            // moq-video Sink joins that worker, so keep even teardown off the
            // caller's thread. Limit outstanding checks across picker refreshes.
            static SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
            let slot = SLOTS.acquire().await.expect("static semaphore stays open");
            let runtime = tokio::runtime::Handle::current();
            let (mut tx, rx) = tokio::sync::oneshot::channel();
            std::thread::Builder::new()
                .name("encoder-check".into())
                .spawn(move || {
                    let _slot = slot;
                    runtime.block_on(async {
                        tokio::select! {
                            result = work => { let _ = tx.send(result); }
                            () = tx.closed() => {}
                        }
                    });
                })
                .map_err(|_| moq_video::Error::CodecGone("encoder check unavailable".into()))?;
            rx.await
                .map_err(|_| moq_video::Error::CodecGone("encoder check stopped".into()))?
        } else {
            work.await
        }
    };
    tokio::time::timeout(Duration::from_secs(2), attempt)
        .await
        .unwrap_or(Err(Error::EncoderTimeout))
}

impl EncoderConfig {
    /// The full rendition of `preset`, with the low rendition when available.
    #[must_use]
    pub fn new(preset: Preset) -> Self {
        Self {
            preset,
            hardware_only: false,
            low: LowRendition::Auto,
            low_gop: Some(LOW_GOP),
            color: Color::BT709,
            source: None,
        }
    }

    fn size(&self, bounds: moq_video::Size) -> moq_video::Size {
        self.source
            .map_or(bounds, |source| shape::encoded(source, bounds))
    }

    fn full_config(&self) -> Result<Config, Error> {
        let preset = self.preset;
        let rate = moq_video::FrameRate::new(preset.fps(), 1)?;
        let size = self.size(moq_video::Size::new(preset.width(), preset.height()));
        let mut config = Config::new(size.width, size.height, rate);
        config.bitrate = Some(moq_net::bandwidth::Rate::from_bps(preset.bitrate()));
        config.backend = Backend::Hardware;
        config.color = Some(self.color);
        Ok(config)
    }

    // Auto only falls back when opening an encoder fails. Some drivers open
    // successfully but fail to encode the test picture. Retry the *whole*
    // operation, so the codec metadata and actual sink always use one tier.
    async fn select<T: Send + 'static, F: Future<Output = Result<T, Error>> + Send + 'static>(
        &self,
        mut report: impl FnMut(EncoderProbe),
        attempt: impl Fn(Config) -> F,
    ) -> Result<T, Error> {
        let mut config = self.full_config()?;
        loop {
            let hardware = config.backend == Backend::Hardware;
            let start = Instant::now();
            let outcome = startup(cfg!(windows) && hardware, attempt(config.clone())).await;
            report(EncoderProbe {
                preset: self.preset,
                hardware,
                elapsed: start.elapsed(),
                result: match &outcome {
                    Ok(_) => ProbeResult::Supported,
                    Err(Error::EncoderTimeout) => ProbeResult::Timeout,
                    Err(Error::Video(moq_video::Error::NoEncoder(_))) => ProbeResult::Unavailable,
                    Err(_) => ProbeResult::Failed,
                },
            });
            // Never trade away voice or game performance for 1440p in software.
            if outcome.is_ok()
                || !hardware
                || !cfg!(feature = "software")
                || self.hardware_only
                || self.preset.height() > 1080
            {
                return outcome;
            }
            config.backend = Backend::Software;
        }
    }

    /// Probe the same configuration that opening a share will use. The
    /// encoder processes one synthetic frame without accessing a screen.
    /// Run off the UI thread. This checks support, not sustained throughput.
    pub async fn probe(
        &self,
        report: impl FnMut(EncoderProbe),
    ) -> Result<crate::PresetSupport, Error> {
        self.select(report, |config| async move {
            config.probe().await?;
            Ok(())
        })
        .await?;
        Ok(crate::PresetSupport {
            preset: self.preset,
            sustained_fps: None,
        })
    }
}

/// Codec metadata sent in `StartStream`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodecInfo {
    /// WebCodecs-style codec string, such as `avc3.640028`.
    pub name: String,
    /// AVC decoder configuration, when the encoder supplies one.
    pub description: Bytes,
}

/// One rendition as announced with the track.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenditionInfo {
    /// 0 for the full rendition, 1 for the low one.
    pub index: u8,
    /// Most the picture can be wide. Another shape than 16:9 leaves some unused.
    pub width: u32,
    /// Most the picture can be high.
    pub height: u32,
    /// Encoded frame rate.
    pub fps: u32,
    /// Target (ceiling) bitrate.
    pub bitrate: u64,
    /// This rendition's codec string and configuration.
    pub codec: CodecInfo,
}

/// One H.264 Annex-B access unit ready for Sideband transport.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EncodedFrame {
    /// Rendition it belongs to: 0 full, 1 low.
    pub rendition: u8,
    /// Timestamp on the shared 48 kHz media clock.
    pub timestamp: u32,
    /// True for an IDR carrying in-band parameter sets.
    pub keyframe: bool,
    /// Complete Annex-B access unit.
    pub payload: Bytes,
}

/// State of the low rendition.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum LowState {
    /// Turned off by configuration.
    #[default]
    Off,
    /// The second encoder could not open; one rendition is published.
    Unavailable(String),
    /// Open, but no viewer is on it, so no frames are fed to it.
    Idle,
    /// Encoding for at least one viewer.
    Encoding,
}

/// Counters for one rendition since opening.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RenditionCounters {
    /// Access units emitted.
    pub frames: u64,
    /// Bytes emitted.
    pub bytes: u64,
    /// Keyframes emitted.
    pub keyframes: u64,
    /// Bytes of those keyframes.
    pub keyframe_bytes: u64,
}

impl RenditionCounters {
    fn add(&mut self, frame: &EncodedFrame) {
        let bytes = u64::try_from(frame.payload.len()).unwrap_or(u64::MAX);
        self.frames += 1;
        self.bytes = self.bytes.saturating_add(bytes);
        if frame.keyframe {
            self.keyframes += 1;
            self.keyframe_bytes = self.keyframe_bytes.saturating_add(bytes);
        }
    }
}

/// Rolling encoder diagnostics.
#[derive(Clone, Debug, Default)]
pub struct EncoderStats {
    /// Native backend selected by `moq-video` for the full rendition.
    pub backend: String,
    /// Tier used by this encoder, for device-local performance measurements.
    pub hardware: bool,
    /// Full-rendition frames emitted since opening.
    pub frames: u64,
    /// Full-rendition bytes emitted since opening.
    pub bytes: u64,
    /// Full-rendition frames per second over the session lifetime.
    pub fps: f64,
    /// Full-rendition bits per second over the session lifetime.
    pub bitrate: f64,
    /// Most recent encode duration, both renditions together.
    pub encode_time: Duration,
    /// Slowest encode duration seen.
    pub max_encode_time: Duration,
    /// Full rendition's current target bitrate.
    pub target_bitrate: u64,
    /// Per-rendition counters: full, low.
    pub renditions: [RenditionCounters; 2],
    /// Low rendition state.
    pub low: LowState,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Keyframes {
    AlignedWithFull,
    OwnInterval,
}

struct Low {
    encoder: Sink,
    config: Config,
    /// Fed only while a viewer is on the low rendition.
    wanted: bool,
    cut: bool,
    /// Cut on the full rendition's keyframes rather than on its own interval.
    keyframes: Keyframes,
    next_at: Option<u128>,
    output: OutputGate,
}

/// Full rendition plus the optional low one, fed with captured frames.
pub struct Encoders {
    full: Sink,
    config: Config,
    /// The preset's size. Pictures fill it in the shape of their source.
    bounds: moq_video::Size,
    /// The last captured picture's size.
    source: Option<moq_video::Size>,
    low: Option<Low>,
    full_wanted: bool,
    cadence: u8,
    next_full: Option<u128>,
    force_keyframe: bool,
    full_output: OutputGate,
    started: Instant,
    stats: EncoderStats,
    renditions: Vec<RenditionInfo>,
}

/// A new full encoder whose first real picture has decoded at the requested size.
/// Dropping it rolls back the attempt without touching the running encoders.
pub struct Replacement {
    candidate: Encoders,
    frames: Vec<EncodedFrame>,
}

impl Replacement {
    /// Use the replacement's codec and the untouched lower lane in the announcement.
    pub fn renditions(&self, running: &Encoders) -> Vec<RenditionInfo> {
        let mut info = running.renditions.clone();
        info[0] = self.candidate.renditions[0].clone();
        info
    }
}

// Media Foundation can retain its first access unit until another frame
// arrives. A stationary source may not deliver one. Drain just this boundary,
// keeping the encoder reusable and the IDR's original media timestamp.
async fn staged_keyframe(
    mut frames: Vec<EncodedFrame>,
    drain: impl Future<Output = Result<Vec<EncodedFrame>, Error>>,
) -> Result<Vec<EncodedFrame>, Error> {
    if frames.is_empty() {
        frames = drain.await?;
    }
    if frames.first().is_none_or(|f| !f.keyframe) {
        return Err(Error::MissingKeyframe);
    }
    Ok(frames)
}

impl Encoders {
    /// Stage a change with an actual captured picture before switching any viewer.
    pub async fn validate(
        mut self,
        frame: impl Into<Arc<crate::Frame>>,
    ) -> Result<Replacement, Error> {
        let frames = self.verified(frame).await?;
        Ok(Replacement {
            candidate: self,
            frames,
        })
    }

    /// Stage an independently decodable first picture before resuming a private track.
    pub async fn verified(
        &mut self,
        frame: impl Into<Arc<crate::Frame>>,
    ) -> Result<Vec<EncodedFrame>, Error> {
        let frames = self.encode_frame(frame.into(), true, Sink::receive).await?;
        let codec = &self.renditions[0].codec;
        let first = &frames[0];
        let verify = |software| -> Result<(), Error> {
            let mut decoder = crate::decode::VideoDecoder::open(
                &codec.name,
                codec.description.clone(),
                software,
            )?;
            let pictures = decoder.decode_keyframe(&first.payload, first.timestamp)?;
            if !pictures
                .iter()
                .any(|picture| picture.size() == self.config.size())
            {
                return Err(Error::UndecodablePicture);
            }
            Ok(())
        };
        // Follow the viewer's native-first decoder selection. Software can
        // verify a keyframe when a local hardware decoder is unavailable.
        #[cfg(feature = "software")]
        verify(false).or_else(|_| verify(true))?;
        #[cfg(not(feature = "software"))]
        verify(false)?;
        Ok(frames)
    }

    pub(crate) fn install(&mut self, replacement: Replacement) -> Vec<EncodedFrame> {
        let info = replacement.renditions(self);
        let Replacement {
            mut candidate,
            frames,
        } = replacement;
        candidate.renditions = info;
        candidate.full_wanted = self.full_wanted;
        candidate.low = self.low.take();
        candidate.stats.low = self.stats.low.clone();
        candidate.stats.renditions[1] = self.stats.renditions[1];
        *self = candidate;
        frames
    }
    /// Open the full encoder, then probe a second hardware session for the
    /// low rendition. Returns the renditions to announce, full first.
    pub async fn open(config: &EncoderConfig) -> Result<Self, Error> {
        let preset = config.preset;
        let (codec, full, settings) = config
            .select(
                |_| {},
                |settings| async move {
                    let codec = settings.probe().await?;
                    let full = Sink::open(&settings).await?;
                    Ok((codec, full, settings))
                },
            )
            .await?;
        let mut renditions = vec![RenditionInfo {
            index: 0,
            width: preset.width(),
            height: preset.height(),
            fps: preset.fps(),
            bitrate: preset.bitrate(),
            codec: CodecInfo {
                name: codec.codec.to_string(),
                description: codec.description.unwrap_or_default(),
            },
        }];
        let (low, state) = match config.low {
            LowRendition::Off => (None, LowState::Off),
            LowRendition::Auto => match startup(cfg!(windows), open_low(config.clone())).await {
                Ok((low, info)) => {
                    renditions.push(info);
                    (Some(low), LowState::Idle)
                }
                Err(error) => {
                    tracing::warn!(%error, "second video encoder unavailable; publishing one rendition");
                    (None, LowState::Unavailable(error.to_string()))
                }
            },
        };
        Ok(Self {
            stats: EncoderStats {
                backend: full.name().to_owned(),
                hardware: settings.backend == Backend::Hardware,
                target_bitrate: preset.bitrate(),
                low: state,
                ..EncoderStats::default()
            },
            full,
            config: settings,
            bounds: moq_video::Size::new(preset.width(), preset.height()),
            source: config.source,
            low,
            full_wanted: true,
            cadence: 1,
            next_full: None,
            force_keyframe: false,
            full_output: OutputGate::default(),
            started: Instant::now(),
            renditions,
        })
    }

    /// Renditions to announce with the track, full first.
    #[must_use]
    pub fn renditions(&self) -> &[RenditionInfo] {
        &self.renditions
    }

    /// Color space the full rendition is encoded in.
    pub(crate) fn color(&self) -> Color {
        self.config.color.unwrap_or(Color::BT709)
    }

    /// Size of the pictures the source delivers.
    pub(crate) fn source(&self) -> Option<moq_video::Size> {
        self.source
    }

    /// Force a keyframe on one rendition's next frame.
    pub fn request_keyframe(&mut self, rendition: u8) {
        match (rendition, self.low.as_mut()) {
            (0, _) => self.force_keyframe = true,
            (_, Some(low)) => low.cut = true,
            (_, None) => {}
        }
    }

    /// Park the full lane independently. Preserve its session, but require
    /// a new independently decodable group before forwarding after idle.
    pub fn set_full_wanted(&mut self, wanted: bool) {
        if wanted && !self.full_wanted {
            self.force_keyframe = true;
            self.full_output.wake();
            self.next_full = None;
        }
        self.full_wanted = wanted;
    }

    /// Reduce only the full cadence during sustained upstream pressure.
    pub fn set_cadence_divisor(&mut self, divisor: u8) {
        let divisor = divisor.clamp(1, 4);
        if divisor != self.cadence {
            self.cadence = divisor;
            self.next_full = None;
        }
    }

    /// Feed the low rendition only while the server reports a viewer on it.
    /// Resuming starts with a keyframe.
    pub fn set_low_wanted(&mut self, wanted: bool) {
        if let Some(low) = self.low.as_mut() {
            if wanted && !low.wanted {
                low.cut = true;
                low.output.wake();
                low.next_at = None;
            }
            low.wanted = wanted;
            self.stats.low = if wanted {
                LowState::Encoding
            } else {
                LowState::Idle
            };
        }
    }

    /// Retune the full rendition's average bitrate. Never forces a keyframe.
    pub async fn set_bitrate(&mut self, bitrate: u64) -> Result<(), Error> {
        self.full
            .set_bitrate(moq_net::bandwidth::Rate::from_bps(bitrate))
            .await?;
        self.stats.target_bitrate = bitrate;
        Ok(())
    }

    /// Encode one captured picture into every active rendition.
    pub async fn encode(
        &mut self,
        frame: impl Into<Arc<crate::Frame>>,
    ) -> Result<Vec<EncodedFrame>, Error> {
        self.encode_frame(frame.into(), false, Sink::receive).await
    }

    async fn encode_frame(
        &mut self,
        frame: Arc<crate::Frame>,
        staging: bool,
        mut read_full: impl FnMut(&mut Sink) -> Result<Option<Encoded>, moq_video::Error>,
    ) -> Result<Vec<EncodedFrame>, Error> {
        let began = Instant::now();
        let micros = crate::micros(frame.timestamp)?;
        self.source = Some(frame.size());
        let mut out = Vec::new();
        if staging
            || (self.full_wanted
                && (self.force_keyframe || self.next_full.is_none_or(|t| micros >= t)))
        {
            self.next_full = (self.cadence > 1).then(|| {
                micros
                    + (1_000_000 * u128::from(self.cadence) - 500_000)
                        / u128::from(self.renditions[0].fps)
            });
            let full_frame = if frame.size() == shape::encoded(frame.size(), self.bounds) {
                Arc::clone(&frame)
            } else {
                Arc::new(shape::scaled(&frame, self.bounds)?)
            };
            if refuses(&self.config, &full_frame) {
                self.config.bitrate = Some(moq_net::bandwidth::Rate::from_bps(
                    self.stats.target_bitrate,
                ));
                self.full = reopen(&mut self.config, &full_frame).await?;
                self.full_output = OutputGate::default();
            }
            if self.force_keyframe {
                self.full.cut().await?;
                self.force_keyframe = false;
            }
            self.full.encode(full_frame).await?;
            out = self
                .full_output
                .receive(0, micros, || read_full(&mut self.full))?;
            if staging {
                let full = &mut self.full;
                out = staged_keyframe(out, async {
                    full.flush().await?;
                    self.full_output.receive(0, micros, || read_full(full))
                })
                .await?;
            }
        }
        let full_keyframe = out.iter().any(|frame| frame.keyframe);
        if let Some(low) = self.low.as_mut().filter(|low| low.wanted) {
            if full_keyframe && low.keyframes == Keyframes::AlignedWithFull {
                low.cut = true;
            }
            // Decimate by capture time: one low frame per 1/15 s, tolerant of
            // a capture cadence that wanders by up to half a full frame.
            let period = 1_000_000 / u128::from(LOW_FPS);
            if low.next_at.is_none_or(|next| micros >= next) {
                let slack = 500_000 / u128::from(self.renditions[0].fps);
                low.next_at = Some(micros + period - slack.min(period / 2));
                let small = shape::scaled(&frame, moq_video::Size::new(LOW_WIDTH, LOW_HEIGHT))?;
                if refuses(&low.config, &small) {
                    low.encoder = reopen(&mut low.config, &small).await?;
                    low.output = OutputGate::default();
                }
                if low.cut {
                    low.encoder.cut().await?;
                    low.cut = false;
                }
                low.encoder.encode(small).await?;
                out.extend(low.output.receive(1, micros, || low.encoder.receive())?);
            }
        }
        self.record(&out, began.elapsed());
        Ok(out)
    }

    /// Current encoder diagnostics.
    #[must_use]
    pub fn stats(&self) -> EncoderStats {
        self.stats.clone()
    }

    #[allow(clippy::cast_precision_loss)]
    fn record(&mut self, frames: &[EncodedFrame], encode_time: Duration) {
        for frame in frames {
            self.stats.renditions[usize::from(frame.rendition.min(1))].add(frame);
        }
        let full = self.stats.renditions[0];
        self.stats.frames = full.frames;
        self.stats.bytes = full.bytes;
        self.stats.encode_time = encode_time;
        self.stats.max_encode_time = self.stats.max_encode_time.max(encode_time);
        let elapsed = self.started.elapsed().as_secs_f64().max(f64::EPSILON);
        self.stats.fps = full.frames as f64 / elapsed;
        self.stats.bitrate = full.bytes as f64 * 8.0 / elapsed;
    }
}

/// Whether an encoder opened with `config` refuses `frame`. A resized window
/// has another size, and can also change its color space.
fn refuses(config: &Config, frame: &moq_video::Frame) -> bool {
    let color = frame.surface.color();
    config.size() != frame.size() || (color.is_some() && config.color != color)
}

/// An encoder states its size and color space once, so other ones need a new
/// session. Its first picture is a keyframe carrying the new parameter sets.
async fn reopen(config: &mut Config, frame: &moq_video::Frame) -> Result<Sink, Error> {
    (config.width, config.height) = (frame.size().width, frame.size().height);
    config.color = frame.surface.color().or(config.color);
    let settings = config.clone();
    let hardware = config.backend == Backend::Hardware;
    startup(cfg!(windows) && hardware, async move {
        Ok(Sink::open(&settings).await?)
    })
    .await
}

// A cut is queued behind pictures already in the codec. On wake, even an
// IDR can belong to the previous audience. Compare capture times before
// rounding to the wrapping 48 kHz transport clock.
#[derive(Default)]
struct OutputGate {
    last_input: Option<u128>,
    resume_after: Option<u128>,
    started: bool,
}

impl OutputGate {
    fn wake(&mut self) {
        self.resume_after = self.last_input;
    }

    fn receive(
        &mut self,
        rendition: u8,
        submitted: u128,
        mut next: impl FnMut() -> Result<Option<Encoded>, moq_video::Error>,
    ) -> Result<Vec<EncodedFrame>, Error> {
        self.last_input = Some(submitted);
        let mut frames = Vec::new();
        while let Some(unit) = next()? {
            let frame = encoded(rendition, &unit)?;
            if let Some(before) = self.resume_after {
                if !frame.keyframe || crate::micros(unit.timestamp)? <= before {
                    continue;
                }
                self.resume_after = None;
            } else if !self.started && !frame.keyframe {
                if rendition == 0 {
                    return Err(Error::MissingKeyframe);
                }
                continue;
            }
            self.started = true;
            frames.push(frame);
        }
        Ok(frames)
    }
}

async fn open_low(wanted: EncoderConfig) -> Result<(Low, RenditionInfo), Error> {
    let gop = wanted.low_gop;
    let rate = moq_video::FrameRate::new(LOW_FPS, 1)?;
    let size = wanted.size(moq_video::Size::new(LOW_WIDTH, LOW_HEIGHT));
    let mut config = Config::new(size.width, size.height, rate);
    config.bitrate = Some(moq_net::bandwidth::Rate::from_bps(LOW_BITRATE));
    // Only a second hardware session: a software one would cost the CPU the
    // full rendition's hardware encoder saves.
    config.backend = Backend::Hardware;
    // Aligned: the full rendition's keyframes cut this one, so its own
    // interval only has to be longer than theirs.
    config.join = gop.unwrap_or(Duration::from_secs(600));
    config.color = Some(wanted.color);
    let codec = config.probe().await?;
    let encoder = Sink::open(&config).await?;
    let info = RenditionInfo {
        index: 1,
        width: LOW_WIDTH,
        height: LOW_HEIGHT,
        fps: LOW_FPS,
        bitrate: LOW_BITRATE,
        codec: CodecInfo {
            name: codec.codec.to_string(),
            description: codec.description.unwrap_or_default(),
        },
    };
    Ok((
        Low {
            encoder,
            config,
            wanted: false,
            cut: true,
            keyframes: if gop.is_none() {
                Keyframes::AlignedWithFull
            } else {
                Keyframes::OwnInterval
            },
            next_at: None,
            output: OutputGate::default(),
        },
        info,
    ))
}

fn encoded(rendition: u8, unit: &Encoded) -> Result<EncodedFrame, Error> {
    Ok(EncodedFrame {
        rendition,
        timestamp: clock_48k(crate::micros(unit.timestamp)?),
        keyframe: h264::is_idr(&unit.payload),
        payload: unit.payload.clone(),
    })
}

/// Position on the wrapping 48 kHz clock shared with voice.
pub(crate) fn clock_48k(micros: u128) -> u32 {
    let ticks = micros.saturating_mul(48) / 1_000;
    let wrapped = ticks % (u128::from(u32::MAX) + 1);
    u32::try_from(wrapped).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn cancelling_a_windows_probe_keeps_driver_cleanup_off_the_callers_thread() {
        struct Cleanup(std::sync::mpsc::Sender<std::thread::ThreadId>);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = self.0.send(std::thread::current().id());
            }
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let (ready, started) = tokio::sync::oneshot::channel();
        let mut check = Box::pin(startup::<()>(true, async move {
            let _cleanup = Cleanup(tx);
            ready.send(()).unwrap();
            std::future::pending().await
        }));
        tokio::select! {
            result = &mut check => panic!("probe finished early: {result:?}"),
            ready = started => ready.unwrap(),
        }
        drop(check);
        let cleanup_thread = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_ne!(cleanup_thread, std::thread::current().id());
    }

    #[tokio::test]
    async fn failed_probes_retry_only_eligible_presets_and_never_report_support() {
        for preset in Preset::ALL {
            for hardware_only in [true, false] {
                let mut config = EncoderConfig::new(preset);
                config.hardware_only = hardware_only;
                let mut attempts = Vec::new();
                let outcome: Result<(), _> = config
                    .select(
                        |probe| attempts.push((probe.hardware, probe.result)),
                        |full| async move {
                            assert_eq!(
                                (full.width, full.height),
                                (preset.width(), preset.height())
                            );
                            Err(moq_video::Error::NoEncoder("private driver text".into()).into())
                        },
                    )
                    .await;
                assert!(outcome.is_err());
                let mut expected = vec![(true, ProbeResult::Unavailable)];
                if cfg!(feature = "software") && !hardware_only && preset.height() <= 1080 {
                    expected.push((false, ProbeResult::Unavailable));
                }
                assert_eq!(attempts, expected);
            }
        }
    }

    #[cfg(feature = "software")]
    #[tokio::test]
    async fn stalled_hardware_can_recover_with_a_real_software_keyframe() {
        let mut reports = Vec::new();
        let config = EncoderConfig::new(Preset::Hd30);
        let codec = config
            .select(
                |probe| reports.push(probe.result),
                |settings| async move {
                    if settings.backend == Backend::Hardware {
                        return std::future::pending().await;
                    }
                    assert_eq!(settings.backend, Backend::Software);
                    Ok(settings.probe().await?)
                },
            )
            .await
            .unwrap();
        assert_eq!(reports, [ProbeResult::Timeout, ProbeResult::Supported]);
        assert!(codec.codec.to_string().starts_with("avc"));
    }

    #[tokio::test]
    async fn retry_is_fresh_and_hardware_success_never_opens_software() {
        let config = EncoderConfig::new(Preset::Hd30);
        let mut reports = Vec::new();
        for healthy in [false, true] {
            let selected = config
                .select(
                    |probe| reports.push(probe.result),
                    |settings| async move {
                        if !healthy && settings.backend == Backend::Hardware {
                            return Err(Error::MissingKeyframe);
                        }
                        Ok(settings.backend)
                    },
                )
                .await;
            if healthy {
                assert_eq!(selected.unwrap(), Backend::Hardware);
            } else if cfg!(feature = "software") {
                assert_eq!(selected.unwrap(), Backend::Software);
            } else {
                assert!(selected.is_err());
            }
        }
        assert_eq!(reports[0], ProbeResult::Failed);
        assert_eq!(
            reports.len(),
            if cfg!(feature = "software") { 3 } else { 2 }
        );
    }

    #[tokio::test]
    #[ignore = "requires a hardware H.264 encoder capable of 1440p60"]
    async fn quad_hd_probes_and_encodes_a_decodable_first_picture() {
        for preset in [Preset::QuadHd30, Preset::QuadHd60] {
            let mut config = EncoderConfig::new(preset);
            config.low = LowRendition::Off;
            config.probe(|_| {}).await.unwrap();
            let mut encoders = Encoders::open(&config).await.unwrap();
            let mut first = Vec::new();
            for n in 0..3 {
                let mut frame = pattern(n, moq_video::Size::new(preset.width(), preset.height()));
                frame.timestamp = moq_net::Timestamp::from_micros(
                    u64::from(n) * 1_000_000 / u64::from(preset.fps()),
                )
                .unwrap();
                first.extend(encoders.encode(frame).await.unwrap());
            }
            assert!(first.first().is_some_and(|f| f.keyframe));
            let info = &encoders.renditions()[0];
            assert_eq!(
                (info.width, info.height, info.fps),
                (2560, 1440, preset.fps())
            );
            let mut decoder = crate::decode::VideoDecoder::open(
                &info.codec.name,
                info.codec.description.clone(),
                false,
            )
            .unwrap();
            let mut pictures = Vec::new();
            for frame in first {
                pictures.extend(
                    decoder
                        .decode(&frame.payload, frame.timestamp, frame.keyframe)
                        .unwrap(),
                );
            }
            assert_eq!(
                pictures.first().unwrap().size(),
                moq_video::Size::new(2560, 1440)
            );
            eprintln!(
                "{preset:?} via {} decoded with {}",
                encoders.stats().backend,
                decoder.backend()
            );
        }
    }

    #[cfg(feature = "software")]
    #[tokio::test]
    async fn staged_quality_change_can_be_discarded_or_committed_at_a_decoded_idr() {
        let mut cfg = EncoderConfig::new(Preset::Hd30);
        cfg.low = LowRendition::Off;
        let mut running = Encoders::open(&cfg).await.unwrap();
        // A low-complexity moving patch avoids software rate control dropping
        // every frame after an oversized noisy IDR.
        let picture = |n: u64| {
            let size = moq_video::Size::new(1280, 720);
            let mut data = vec![128; moq_video::I420::len(size).unwrap()];
            let offset = usize::try_from(n).unwrap() * 1024;
            data[offset..offset + 1024].fill(30);
            moq_video::Frame::new(
                moq_net::Timestamp::from_millis(n * 33).unwrap(),
                moq_video::Surface::I420(moq_video::I420::new(size, data).unwrap()),
            )
        };
        running.encode(picture(0)).await.unwrap();
        cfg.preset = Preset::FullHd30;
        let candidate = Encoders::open(&cfg).await.unwrap();
        let change = candidate.validate(picture(1)).await.unwrap();
        assert_eq!(change.renditions(&running)[0].height, 1080);
        drop(change);
        assert_eq!(running.renditions()[0].height, 720);
        let previous = running.encode(picture(2)).await.unwrap();
        assert!(previous.iter().any(|frame| !frame.keyframe));
        let candidate = Encoders::open(&cfg).await.unwrap();
        let change = candidate.validate(picture(3)).await.unwrap();
        let first = running.install(change);
        assert!(first[0].keyframe && first[0].timestamp > previous[0].timestamp);
        assert_eq!(running.renditions()[0].height, 1080);
        let next = running.encode(picture(4)).await.unwrap();
        assert!(
            next.iter()
                .any(|frame| frame.rendition == 0 && !frame.keyframe)
        );
    }

    #[tokio::test]
    #[ignore = "requires simultaneous hardware encoders for both full sizes and the low lane"]
    async fn live_hardware_change_keeps_the_low_session_and_timestamp_epoch() {
        let mut config = EncoderConfig::new(Preset::FullHd60);
        config.hardware_only = true;
        let mut running = Encoders::open(&config).await.unwrap();
        assert_eq!(running.renditions().len(), 2);
        running.set_low_wanted(true);
        let size = moq_video::Size::new(2560, 1440);
        let before = running.encode(pattern(30, size)).await.unwrap();
        assert!(before.iter().any(|f| f.rendition == 1 && f.keyframe));
        let low = running.renditions()[1].clone();
        config.preset = Preset::QuadHd30;
        config.low = LowRendition::Off;
        let candidate = Encoders::open(&config).await.unwrap();
        let staged = candidate.validate(pattern(31, size)).await.unwrap();
        let first = running.install(staged);
        assert_eq!(running.renditions()[0].height, 1440);
        assert_eq!(running.renditions()[1], low);
        assert!(first[0].keyframe && first[0].timestamp > before[0].timestamp);
        let after = running.encode(pattern(33, size)).await.unwrap();
        assert!(
            after
                .iter()
                .any(|f| f.rendition == 1 && !f.keyframe && f.timestamp > first[0].timestamp)
        );
        assert_eq!(running.stats().renditions[1].frames, 2);
    }

    #[test]
    fn timestamp_uses_shared_audio_clock_and_wraps() {
        assert_eq!(clock_48k(1_000_000), 48_000);
        assert_eq!(clock_48k(20_000), 960);
        let wrapping = ((u128::from(u32::MAX) + 1) * 1_000).div_ceil(48);
        assert!(clock_48k(wrapping) < 48);
    }

    #[cfg(feature = "software")]
    #[tokio::test]
    async fn another_color_space_reopens_the_encoder_and_keeps_its_bitrate() {
        let mut config = EncoderConfig::new(Preset::Hd30);
        config.low = LowRendition::Off;
        let mut encoders = Encoders::open(&config).await.unwrap();
        encoders.set_bitrate(500_000).await.unwrap();
        let size = moq_video::Size::new(1280, 720);
        let picture = |n: u64, color| {
            let data = vec![0x80; moq_video::I420::len(size).unwrap()];
            let pixels = moq_video::I420::new(size, data).unwrap().with_color(color);
            moq_video::Frame::new(
                moq_net::Timestamp::from_millis(n * 33).unwrap(),
                moq_video::Surface::I420(pixels),
            )
        };
        let mut keyframes = Vec::new();
        for (n, color) in [
            (0, Color::BT709),
            (1, Color::BT709),
            (2, Color::BT601),
            (3, Color::BT601),
        ] {
            let frames = encoders.encode(picture(n, color)).await.unwrap();
            assert_eq!(encoders.color(), color);
            keyframes.extend(frames.iter().map(|frame| frame.keyframe));
        }
        assert_eq!(keyframes, [true, false, true, false]);
        assert_eq!(
            encoders.config.bitrate,
            Some(moq_net::bandwidth::Rate::from_bps(500_000))
        );
    }

    // The low rendition is smaller than the size where the color guess changes.
    #[cfg(target_os = "macos")]
    #[tokio::test]
    #[ignore = "requires two VideoToolbox sessions"]
    async fn both_renditions_take_a_labelled_capture_and_decode_without_delay() {
        let mut encoders = Encoders::open(&EncoderConfig::new(Preset::FullHd30))
            .await
            .unwrap();
        encoders.set_low_wanted(true);
        let size = moq_video::Size::new(1920, 1080);
        let mut decoders = encoders.renditions().to_vec().into_iter().map(|info| {
            crate::decode::VideoDecoder::open(&info.codec.name, info.codec.description, false)
                .unwrap()
        });
        let mut decoders = [decoders.next().unwrap(), decoders.next().unwrap()];
        for n in 0..20 {
            let color = if n < 10 { Color::BT709 } else { Color::BT601 };
            let picture = moq_video::Frame::new(
                moq_net::Timestamp::from_millis(u64::from(n) * 33).unwrap(),
                moq_video::Surface::I420(pixels(n, size).with_color(color)),
            );
            for frame in encoders.encode(picture).await.unwrap() {
                let pictures = decoders[usize::from(frame.rendition)]
                    .decode(&frame.payload, frame.timestamp, frame.keyframe)
                    .unwrap();
                assert_eq!(pictures.len(), 1, "picture {n} of {}", frame.rendition);
                assert_eq!(pictures[0].surface.color(), Some(color));
            }
        }
        assert_eq!(encoders.stats().renditions.map(|r| r.frames), [20, 10]);
    }

    #[test]
    fn a_fresh_full_encoder_must_start_with_an_idr() {
        let mut output = OutputGate::default();
        let mut units = [access_unit(1, false), access_unit(2, true)].into_iter();
        assert!(matches!(
            output.receive(0, 2, || Ok(units.next())),
            Err(Error::MissingKeyframe)
        ));
    }

    fn access_unit(micros: u64, idr: bool) -> Encoded {
        let nal = if idr { 0x65 } else { 0x41 };
        Encoded::new(
            moq_net::Timestamp::from_micros(micros).unwrap(),
            Bytes::from(vec![0, 0, 0, 1, nal, 1]),
            idr,
        )
    }

    #[test]
    fn wake_rejects_a_buffered_idr_even_in_the_same_clock_tick() {
        for rendition in [0, 1] {
            let mut output = OutputGate::default();
            let held = output.receive(rendition, 100, || Ok(None)).unwrap();
            assert_eq!(held.len(), 0);
            output.wake();
            let mut batch = [
                access_unit(100, true),
                access_unit(101, false),
                access_unit(102, true),
                access_unit(103, false),
            ]
            .into_iter();
            let ready = output.receive(rendition, 103, || Ok(batch.next())).unwrap();
            assert_eq!(ready.len(), 2);
            assert!(ready[0].keyframe && !ready[1].keyframe);
        }
    }

    #[tokio::test]
    async fn staging_drains_buffered_output_once_and_still_requires_an_idr() {
        let unit = |nal: u8| {
            let payload = Bytes::from(vec![0, 0, 0, 1, nal, 1]);
            let at = moq_net::Timestamp::from_millis(100).unwrap();
            encoded(0, &Encoded::new(at, payload, false)).unwrap()
        };
        for unusable in [vec![], vec![unit(0x41)]] {
            assert!(matches!(
                staged_keyframe(vec![], async { Ok(unusable) }).await,
                Err(Error::MissingKeyframe)
            ));
        }
        let delayed = staged_keyframe(vec![], async { Ok(vec![unit(0x65), unit(0x41)]) })
            .await
            .unwrap();
        assert_eq!(delayed.len(), 2);
        assert_eq!(delayed[0].timestamp, 4800);
        assert!(delayed[0].keyframe && !delayed[1].keyframe);
        let immediate = staged_keyframe(delayed.clone(), async { panic!("unexpected drain") })
            .await
            .unwrap();
        assert_eq!(immediate, delayed);
    }

    fn pixels(n: u32, size: moq_video::Size) -> moq_video::I420 {
        let mut pixels = vec![0x80; moq_video::I420::len(size).unwrap()];
        for (i, p) in pixels.iter_mut().enumerate().step_by(7) {
            *p = u8::try_from((u32::try_from(i).unwrap() / 640 + n * 5) % 251).unwrap();
        }
        moq_video::I420::new(size, pixels).unwrap()
    }

    fn pattern(n: u32, size: moq_video::Size) -> moq_video::Frame {
        moq_video::Frame::new(
            moq_net::Timestamp::from_millis(u64::from(n) * 1000 / 30).unwrap(),
            moq_video::Surface::I420(pixels(n, size)),
        )
    }

    #[tokio::test]
    #[ignore = "measure two hardware sessions with --release --nocapture"]
    async fn quad_hd_and_full_hd_encoder_headroom() {
        // Ten seconds of media per scene. Precompute the surfaces and drive
        // the actual full + low stage unpaced to measure encoder headroom.
        for (preset, motion, data_saver) in [
            (Preset::QuadHd60, true, false),
            (Preset::QuadHd60, true, true),
            (Preset::QuadHd60, false, true),
            (Preset::FullHd60, true, true),
        ] {
            let size = moq_video::Size::new(preset.width(), preset.height());
            let scenes: Vec<_> = (0..16).map(|n| pixels(n, size)).collect();
            let mut config = EncoderConfig::new(preset);
            config.hardware_only = true;
            let mut encoders = Encoders::open(&config).await.unwrap();
            assert_eq!(encoders.renditions().len(), 2);
            encoders.set_low_wanted(data_saver);
            let mut times = Vec::with_capacity(600);
            let start = Instant::now();
            for n in 0..600_u32 {
                let index = if motion { n as usize % scenes.len() } else { 0 };
                let frame = moq_video::Frame::new(
                    moq_net::Timestamp::from_micros(u64::from(n) * 1_000_000 / 60).unwrap(),
                    moq_video::Surface::I420(scenes[index].clone()),
                );
                encoders.encode(frame).await.unwrap();
                times.push(encoders.stats.encode_time);
            }
            let elapsed = start.elapsed();
            times.sort_unstable();
            let [full, low] = encoders.stats.renditions;
            let expected_low = if data_saver { 150 } else { 0 };
            eprintln!(
                "{} {preset:?} motion={motion} full={}/600 low={}/{expected_low} unpaced={:.1} fps p95={:?}",
                encoders.stats.backend,
                full.frames,
                low.frames,
                600.0 / elapsed.as_secs_f64(),
                times[569]
            );
            assert_eq!((full.frames, low.frames), (600, expected_low));
        }
    }

    async fn run(encoders: &mut Encoders, frames: std::ops::Range<u32>) -> Vec<EncodedFrame> {
        let size = moq_video::Size::new(1280, 720);
        let mut out = Vec::new();
        for n in frames {
            out.extend(encoders.encode(pattern(n, size)).await.unwrap());
        }
        out
    }

    #[cfg(feature = "software")]
    #[tokio::test]
    async fn idle_is_silent_and_every_wake_starts_at_an_idr() {
        let mut config = EncoderConfig::new(Preset::Hd30);
        config.low = LowRendition::Off;
        let mut encoders = Encoders::open(&config).await.unwrap();
        encoders.set_full_wanted(false);
        let idle = Arc::new(pattern(0, moq_video::Size::new(1280, 720)));
        for _ in 0..1800 {
            assert_eq!(encoders.encode(idle.clone()).await.unwrap().len(), 0);
        }
        assert_eq!(encoders.stats().bytes, 0);
        encoders.set_full_wanted(true);
        let first = run(&mut encoders, 1800..1810).await;
        assert!(first[0].keyframe);
        encoders.set_full_wanted(false);
        let bytes = encoders.stats().bytes;
        assert_eq!(run(&mut encoders, 1810..1830).await.len(), 0);
        assert_eq!(encoders.stats().bytes, bytes);
        encoders.set_cadence_divisor(2);
        encoders.set_full_wanted(true);
        let after = run(&mut encoders, 1830..1860).await;
        assert!(after[0].keyframe);
    }

    #[cfg(feature = "software")]
    async fn no_drop_encoder() -> Encoders {
        // Isolate the scheduling and buffering under test from independent
        // rate-control drops on the synthetic high-motion pattern.
        let mut config = EncoderConfig::new(Preset::Hd30);
        config.low = LowRendition::Off;
        let mut encoders = Encoders::open(&config).await.unwrap();
        encoders.config.backend = Backend::Software;
        encoders.config.frame_drops = moq_video::encode::FrameDrops::Never;
        encoders.full = Sink::open(&encoders.config).await.unwrap();
        encoders
    }

    #[cfg(feature = "software")]
    #[tokio::test]
    async fn a_one_picture_late_encoder_resumes_at_the_new_keyframe() {
        let mut encoders = no_drop_encoder().await;
        // Hold one real access unit until the next submission, as a pipelined
        // encoder can. The first receive after wake only sees picture 9.
        let size = moq_video::Size::new(1280, 720);
        let mut held = None;
        let mut delayed = |sink: &mut Sink| Ok(sink.receive()?.and_then(|unit| held.replace(unit)));
        for n in 0..23 {
            encoders.set_full_wanted(!(10..20).contains(&n));
            let out = encoders
                .encode_frame(Arc::new(pattern(n, size)), false, &mut delayed)
                .await
                .unwrap();
            match n {
                0 | 10..=20 => assert_eq!(out.len(), 0),
                21 => {
                    assert_eq!(out.len(), 1);
                    assert!(out[0].keyframe);
                    assert_eq!(out[0].timestamp, clock_48k(666_000));
                }
                _ => assert_eq!(out.len(), 1),
            }
        }
    }

    #[cfg(feature = "software")]
    #[tokio::test]
    async fn half_cadence_forwards_every_other_capture_and_resets_on_recovery() {
        let mut encoders = no_drop_encoder().await;
        encoders.set_full_wanted(false);
        encoders.set_cadence_divisor(2);
        encoders.set_full_wanted(true);
        let after = run(&mut encoders, 1830..1860).await;
        assert!(after[0].keyframe);
        let timestamps: Vec<_> = after.iter().map(|frame| frame.timestamp).collect();
        let expected: Vec<_> = (1830_u128..1860)
            .step_by(2)
            .map(|n| clock_48k(n * 1000 / 30 * 1000))
            .collect();
        assert_eq!(timestamps, expected);
        encoders.set_cadence_divisor(1);
        assert_eq!(run(&mut encoders, 1860..1870).await.len(), 10);
    }

    // The software encoder stands in for the full rendition; the low one is
    // hardware-only, so this machine may or may not offer it.
    #[cfg(feature = "software")]
    #[tokio::test]
    async fn refused_second_encoder_publishes_one_rendition() {
        let mut config = EncoderConfig::new(Preset::Hd30);
        config.low = LowRendition::Off;
        let mut encoders = Encoders::open(&config).await.unwrap();
        assert_eq!(encoders.renditions().len(), 1);
        assert_eq!(encoders.stats().low, LowState::Off);
        encoders.set_low_wanted(true);
        encoders.request_keyframe(1);
        let out = run(&mut encoders, 0..10).await;
        assert!(out.iter().all(|f| f.rendition == 0));
        assert!(out.first().is_some_and(|f| f.keyframe));
        // A bitrate change keeps the GOP: no keyframe beyond the first.
        encoders.set_bitrate(500_000).await.unwrap();
        let after = run(&mut encoders, 10..20).await;
        assert!(after.iter().all(|f| !f.keyframe));
        assert_eq!(encoders.stats().target_bitrate, 500_000);
    }

    #[cfg(target_os = "macos")]
    #[tokio::test]
    #[ignore = "requires two VideoToolbox sessions"]
    async fn low_rendition_runs_only_while_wanted_and_starts_with_a_keyframe() {
        let mut config = EncoderConfig::new(Preset::Hd30);
        config.low_gop = None;
        let mut encoders = Encoders::open(&config).await.unwrap();
        assert_eq!(encoders.renditions().len(), 2, "{:?}", encoders.stats().low);
        let idle = run(&mut encoders, 0..10).await;
        assert!(idle.iter().all(|f| f.rendition == 0));
        encoders.set_low_wanted(true);
        let low: Vec<_> = run(&mut encoders, 10..70)
            .await
            .into_iter()
            .filter(|f| f.rendition == 1)
            .collect();
        assert!(low[0].keyframe);
        // 15 of 30 frames per second, with the full rendition's keyframe at
        // frame 60 cutting the low one on the same capture time.
        assert!((28..=32).contains(&low.len()), "{}", low.len());
        let full_key = clock_48k(60 * 1_000_000 / 30);
        assert!(low.iter().any(|f| f.keyframe && f.timestamp == full_key));
        encoders.set_low_wanted(false);
        let off = run(&mut encoders, 70..80).await;
        assert!(off.iter().all(|f| f.rendition == 0));
        encoders.set_full_wanted(false);
        encoders.set_low_wanted(true);
        let only_low = run(&mut encoders, 80..110).await;
        assert!(only_low[0].keyframe);
        assert!(only_low.iter().all(|f| f.rendition == 1));
        encoders.set_full_wanted(true);
        let both = run(&mut encoders, 110..120).await;
        assert!(both.iter().find(|f| f.rendition == 0).unwrap().keyframe);
        assert!(both.iter().any(|f| f.rendition == 1));
    }
}
