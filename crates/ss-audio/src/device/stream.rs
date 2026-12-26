//! Open `cpal` streams. The callback converts format. A worker resamples
//! only when the device rate is not 48 kHz.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use cpal::{
    FromSample, SampleFormat, SizedSample, StreamInstant,
    traits::{DeviceTrait, StreamTrait},
};
use rtrb::{Consumer, Producer, RingBuffer};

use super::{
    DeviceId, Error, SAMPLES_PER_CHANNEL,
    convert::{
        CaptureLayout, Framer, note_signal, pull_playback, push_capture, push_unframed, push_whole,
    },
    select::{GraphConfig, capture_channels, choose_format, playback_rate},
};
use crate::resample::{GRAPH_RATE, RateConverter};

/// Most audio a stream queues between the graph and the device. A playback
/// stream that resamples splits it between its two rings.
const RING: Duration = Duration::from_millis(250);
/// The 48 kHz side of a resampled playback stream. The resampler drains it
/// within a millisecond and leaves it alone while the device ring is full, so
/// it only has to absorb the worker's catch-up after a short stall.
const RESAMPLED_PLAYBACK_GRAPH_RING: Duration = Duration::from_millis(50);

/// Raise the calling thread to the operating system's real-time audio class
/// with `audio_thread_priority`, the crate behind `cpal`'s `realtime`
/// feature: a Mach time-constraint policy on macOS, MMCSS ("Pro Audio") on
/// Windows, and on Linux `SCHED_RR` granted by rtkit over the system D-Bus.
/// Call it once from a thread that services audio every `period`. The
/// promotion lasts for the thread's life.
///
/// # Errors
///
/// The operating system's refusal, as text; the thread keeps its priority.
/// On Linux that is rtkit missing or refusing (no system bus, a container,
/// limits too low), prefixed with `rtkit: `.
pub fn promote_audio_thread(period: Duration) -> Result<(), String> {
    guard_real_time_limit();
    let frames =
        u32::try_from(u128::from(GRAPH_RATE) * period.as_micros() / 1_000_000).unwrap_or(u32::MAX);
    audio_thread_priority::promote_current_thread_to_real_time(frames, GRAPH_RATE)
        .map(|_handle| ())
        .map_err(|error| {
            if cfg!(target_os = "linux") {
                format!("rtkit: {error}")
            } else {
                error.to_string()
            }
        })
}

/// rtkit grants real-time only to a process with `RLIMIT_RTTIME` set, and
/// `audio_thread_priority` sets its soft limit to one audio period. A
/// real-time thread that runs that long without blocking then gets
/// `SIGXCPU`, whose default action ends the process. The limit is
/// process-wide, and `cpal` sets it again for its own threads. So the signal
/// is caught here, once per process: the hard limit, rtkit's maximum (200 ms
/// by default), still stops a thread that really runs away. No-op outside
/// Linux.
pub(crate) fn guard_real_time_limit() {
    #[cfg(target_os = "linux")]
    {
        static GUARD: std::sync::Once = std::sync::Once::new();
        GUARD.call_once(|| {
            let caught = Arc::new(AtomicBool::new(false));
            if let Err(error) = signal_hook::flag::register(signal_hook::consts::SIGXCPU, caught) {
                tracing::warn!(%error, "SIGXCPU stays fatal for real-time audio threads");
            }
        });
    }
}

/// Underruns, overruns, callback count, and whether resampling is on.
#[derive(Debug, Default)]
pub struct Counters {
    pub(crate) underruns: AtomicU64,
    pub(crate) overruns: AtomicU64,
    pub(crate) callbacks: AtomicU64,
    pub(crate) resampler_active: AtomicBool,
    pub(crate) signal: AtomicBool,
    /// Playback only: samples left in the callback's ring after the last
    /// callback took its share.
    pub(crate) queued: AtomicUsize,
    /// Resampled playback only: converted samples the resampler holds
    /// because the device-rate ring has no room.
    pub(crate) staged: AtomicUsize,
}

impl Counters {
    /// Playback callbacks that ran out of samples, plus host xruns on playback.
    #[must_use]
    pub fn underruns(&self) -> u64 {
        self.underruns.load(Ordering::Relaxed)
    }

    /// Capture callbacks that could not push a full frame, plus host xruns on capture.
    #[must_use]
    pub fn overruns(&self) -> u64 {
        self.overruns.load(Ordering::Relaxed)
    }

    /// Data callbacks observed so far.
    #[must_use]
    pub fn callbacks(&self) -> u64 {
        self.callbacks.load(Ordering::Relaxed)
    }

    /// `true` when a worker is resampling this stream.
    #[must_use]
    pub fn resampler_active(&self) -> bool {
        self.resampler_active.load(Ordering::Relaxed)
    }

    /// `true` once a capture callback delivered a sample that is not digital
    /// zero. Always `false` for playback.
    #[must_use]
    pub fn has_signal(&self) -> bool {
        self.signal.load(Ordering::Acquire)
    }
}

#[derive(Debug, Default)]
struct Clock {
    valid: AtomicBool,
    endpoint: AtomicU64,
}

impl Clock {
    fn publish(&self, endpoint: StreamInstant) {
        let nanos = u64::try_from(endpoint.as_nanos()).unwrap_or(u64::MAX);
        self.endpoint.store(nanos, Ordering::Release);
        self.valid.store(true, Ordering::Release);
    }

    fn endpoint(&self) -> Option<StreamInstant> {
        if !self.valid.load(Ordering::Acquire) {
            return None;
        }
        Some(StreamInstant::from_nanos(
            self.endpoint.load(Ordering::Acquire),
        ))
    }
}

/// An open microphone. Dropping it stops the callback and the worker.
pub struct CaptureStream {
    stream: Option<cpal::Stream>,
    worker: Option<JoinHandle<()>>,
    stop: Arc<AtomicBool>,
    counters: Arc<Counters>,
    lost: Arc<AtomicBool>,
    clock: Arc<Clock>,
    device_id: DeviceId,
    device_rate: u32,
}

/// An open speaker. The paired producer accepts 48 kHz frames.
pub struct PlaybackStream {
    stream: Option<cpal::Stream>,
    worker: Option<JoinHandle<()>>,
    stop: Arc<AtomicBool>,
    counters: Arc<Counters>,
    lost: Arc<AtomicBool>,
    clock: Arc<Clock>,
    device_id: DeviceId,
    device_rate: u32,
    resampled_channels: Option<usize>,
}

impl CaptureStream {
    pub(crate) fn open(
        device: &cpal::Device,
        config: GraphConfig,
        device_id: DeviceId,
    ) -> Result<(Self, Consumer<f32>), Error> {
        let (chosen, layout) = choose_input(device, config)?;
        let direct = chosen.sample_rate == GRAPH_RATE;
        let graph_channels = usize::from(config.channels);
        let (graph_tx, graph_rx) = RingBuffer::new(ring_samples(GRAPH_RATE, graph_channels, RING));
        let counters = Arc::new(Counters::default());
        counters.resampler_active.store(!direct, Ordering::Relaxed);
        let lost = Arc::new(AtomicBool::new(false));
        let clock = Arc::new(Clock::default());
        let stop = Arc::new(AtomicBool::new(false));
        let endpoint = Endpoint {
            counters: Arc::clone(&counters),
            lost: Arc::clone(&lost),
            clock: Arc::clone(&clock),
        };
        let (stream, worker) = if direct {
            let stream = build_capture(CaptureBuild {
                device,
                chosen: &chosen,
                layout,
                whole_frames: true,
                output: graph_tx,
                endpoint: endpoint.clone_arcs(),
            })?;
            (stream, None)
        } else {
            let (device_tx, device_rx) =
                RingBuffer::new(ring_samples(chosen.sample_rate, graph_channels, RING));
            let stream = build_capture(CaptureBuild {
                device,
                chosen: &chosen,
                layout,
                whole_frames: false,
                output: device_tx,
                endpoint: endpoint.clone_arcs(),
            })?;
            let converter = RateConverter::new(chosen.sample_rate, GRAPH_RATE, graph_channels)
                .map_err(|_| Error::Resampler)?;
            let worker = spawn_resample_worker(
                "ss-audio-capture",
                Arc::clone(&stop),
                device_rx,
                graph_tx,
                converter,
                Arc::clone(&counters),
                Resampled::Capture,
            )?;
            (stream, Some(worker))
        };
        stream.play().map_err(Error::backend)?;
        tracing::info!(
            device = %device_id,
            rate = chosen.sample_rate,
            channels = chosen.channels,
            // 1-based like interface labels; 0 averages every input.
            input = layout.input.map_or(0, |input| input + 1),
            requested = ?config.input,
            resample = !direct,
            "opened capture"
        );
        Ok((
            Self {
                stream: Some(stream),
                worker,
                stop,
                counters,
                lost,
                clock,
                device_id,
                device_rate: chosen.sample_rate,
            },
            graph_rx,
        ))
    }

    /// Stream clock, the same base as [`Self::last_capture`].
    #[must_use]
    pub fn now(&self) -> StreamInstant {
        self.stream
            .as_ref()
            .map_or(StreamInstant::ZERO, StreamTrait::now)
    }

    /// Capture time of the most recent callback, if one has run.
    #[must_use]
    pub fn last_capture(&self) -> Option<StreamInstant> {
        self.clock.endpoint()
    }

    /// `now` minus the last capture timestamp.
    #[must_use]
    pub fn capture_delay(&self) -> Option<Duration> {
        Some(self.now().saturating_duration_since(self.last_capture()?))
    }

    /// Shared counters. Loading them does not allocate.
    #[must_use]
    pub fn counters(&self) -> &Counters {
        &self.counters
    }

    /// The host reported that this device is gone or the stream must be rebuilt.
    #[must_use]
    pub fn is_lost(&self) -> bool {
        self.lost.load(Ordering::Acquire)
    }

    /// Device this stream was opened on.
    #[must_use]
    pub fn device_id(&self) -> &DeviceId {
        &self.device_id
    }

    /// Rate the device was opened at, before resampling.
    #[must_use]
    pub const fn device_rate(&self) -> u32 {
        self.device_rate
    }

    pub(crate) fn lost_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.lost)
    }

    pub(crate) fn shared_counters(&self) -> Arc<Counters> {
        Arc::clone(&self.counters)
    }
}

impl PlaybackStream {
    pub(crate) fn open(
        device: &cpal::Device,
        config: GraphConfig,
        device_id: DeviceId,
    ) -> Result<(Self, Producer<f32>), Error> {
        let chosen = choose_output(device, config, playback_rate(output_rate(device)))?;
        let error = match Self::open_chosen(device, config, device_id.clone(), &chosen) {
            Ok(opened) => return Ok(opened),
            Err(error) => error,
        };
        // The device refused the rate, or changed mode since it was read. It
        // can still play at the rate it runs at now.
        let retry = output_rate(device)
            .and_then(|rate| choose_output(device, config, rate).ok())
            .filter(|retry| retry.sample_rate != chosen.sample_rate);
        let Some(retry) = retry else {
            return Err(error);
        };
        tracing::warn!(
            device = %device_id,
            %error,
            refused = chosen.sample_rate,
            rate = retry.sample_rate,
            "playback did not open; trying the device's current rate"
        );
        Self::open_chosen(device, config, device_id, &retry)
    }

    fn open_chosen(
        device: &cpal::Device,
        config: GraphConfig,
        device_id: DeviceId,
        chosen: &Chosen,
    ) -> Result<(Self, Producer<f32>), Error> {
        let direct = chosen.sample_rate == GRAPH_RATE;
        let graph_channels = usize::from(config.channels);
        let device_channels = usize::from(chosen.channels);
        // Bound the combined queue: with a resampler the device-rate ring
        // takes most of the budget and the 48 kHz ring stays short.
        let graph_ring = if direct {
            RING
        } else {
            RESAMPLED_PLAYBACK_GRAPH_RING
        };
        let (graph_tx, graph_rx) =
            RingBuffer::new(ring_samples(GRAPH_RATE, graph_channels, graph_ring));
        let counters = Arc::new(Counters::default());
        counters.resampler_active.store(!direct, Ordering::Relaxed);
        let lost = Arc::new(AtomicBool::new(false));
        let clock = Arc::new(Clock::default());
        let stop = Arc::new(AtomicBool::new(false));
        let endpoint = Endpoint {
            counters: Arc::clone(&counters),
            lost: Arc::clone(&lost),
            clock: Arc::clone(&clock),
        };
        let (stream, worker) = if direct {
            let stream = build_playback(PlaybackBuild {
                device,
                chosen,
                device_channels,
                graph_channels,
                input: graph_rx,
                endpoint: endpoint.clone_arcs(),
            })?;
            (stream, None)
        } else {
            let (device_tx, device_rx) = RingBuffer::new(ring_samples(
                chosen.sample_rate,
                graph_channels,
                RING.saturating_sub(graph_ring),
            ));
            let stream = build_playback(PlaybackBuild {
                device,
                chosen,
                device_channels,
                graph_channels,
                input: device_rx,
                endpoint: endpoint.clone_arcs(),
            })?;
            let converter = RateConverter::new(GRAPH_RATE, chosen.sample_rate, graph_channels)
                .map_err(|_| Error::Resampler)?;
            let worker = spawn_resample_worker(
                "ss-audio-playback",
                Arc::clone(&stop),
                graph_rx,
                device_tx,
                converter,
                Arc::clone(&counters),
                Resampled::Playback,
            )?;
            (stream, Some(worker))
        };
        stream.play().map_err(Error::backend)?;
        tracing::info!(
            device = %device_id,
            rate = chosen.sample_rate,
            channels = chosen.channels,
            resample = !direct,
            "opened playback"
        );
        Ok((
            Self {
                stream: Some(stream),
                worker,
                stop,
                counters,
                lost,
                clock,
                device_id,
                device_rate: chosen.sample_rate,
                resampled_channels: (!direct).then_some(graph_channels),
            },
            graph_tx,
        ))
    }

    /// Stream clock, the same base as [`Self::last_playback`].
    #[must_use]
    pub fn now(&self) -> StreamInstant {
        self.stream
            .as_ref()
            .map_or(StreamInstant::ZERO, StreamTrait::now)
    }

    /// Predicted playback time of the most recent callback, if one has run.
    #[must_use]
    pub fn last_playback(&self) -> Option<StreamInstant> {
        self.clock.endpoint()
    }

    /// Last playback timestamp minus `now`. This is the output buffer delay.
    #[must_use]
    pub fn playback_delay(&self) -> Option<Duration> {
        Some(self.last_playback()?.saturating_duration_since(self.now()))
    }

    /// Audio that has left the 48 kHz ring the producer writes but has not
    /// reached the device: resampled output waiting in the device-rate ring
    /// after the last callback, plus output the resampler is holding back
    /// because that ring is full. Zero when no resampler runs, since the
    /// producer's own ring is then the whole queue. The resampler's input
    /// chunk (under 10 ms) and filter delay are not included.
    #[must_use]
    pub fn downstream_queue(&self) -> Duration {
        let Some(channels) = self.resampled_channels else {
            return Duration::ZERO;
        };
        let samples = self.counters.queued.load(Ordering::Relaxed)
            + self.counters.staged.load(Ordering::Relaxed);
        samples_duration(samples, channels, self.device_rate)
    }

    /// Shared counters. Loading them does not allocate.
    #[must_use]
    pub fn counters(&self) -> &Counters {
        &self.counters
    }

    /// The host reported that this device is gone or the stream must be rebuilt.
    #[must_use]
    pub fn is_lost(&self) -> bool {
        self.lost.load(Ordering::Acquire)
    }

    /// Device this stream was opened on.
    #[must_use]
    pub fn device_id(&self) -> &DeviceId {
        &self.device_id
    }

    /// Rate the device was opened at, after resampling.
    #[must_use]
    pub const fn device_rate(&self) -> u32 {
        self.device_rate
    }

    pub(crate) fn lost_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.lost)
    }
}

impl Drop for CaptureStream {
    fn drop(&mut self) {
        self.shutdown();
    }
}

impl Drop for PlaybackStream {
    fn drop(&mut self) {
        self.shutdown();
    }
}

trait Shutdown {
    fn stop(&self) -> &AtomicBool;
    fn stream(&mut self) -> &mut Option<cpal::Stream>;
    fn worker(&mut self) -> &mut Option<JoinHandle<()>>;

    fn shutdown(&mut self) {
        self.stop().store(true, Ordering::Release);
        self.stream().take();
        if let Some(worker) = self.worker().take() {
            let _ = worker.join();
        }
    }
}

impl Shutdown for CaptureStream {
    fn stop(&self) -> &AtomicBool {
        &self.stop
    }
    fn stream(&mut self) -> &mut Option<cpal::Stream> {
        &mut self.stream
    }
    fn worker(&mut self) -> &mut Option<JoinHandle<()>> {
        &mut self.worker
    }
}

impl Shutdown for PlaybackStream {
    fn stop(&self) -> &AtomicBool {
        &self.stop
    }
    fn stream(&mut self) -> &mut Option<cpal::Stream> {
        &mut self.stream
    }
    fn worker(&mut self) -> &mut Option<JoinHandle<()>> {
        &mut self.worker
    }
}

struct Chosen {
    sample_rate: u32,
    channels: u16,
    format: SampleFormat,
    config: cpal::StreamConfig,
}

fn choose_input(
    device: &cpal::Device,
    config: GraphConfig,
) -> Result<(Chosen, CaptureLayout), Error> {
    let ranges = device
        .supported_input_configs()
        .map_err(Error::backend)?
        .collect::<Vec<_>>();
    choose_capture(&ranges, config)
}

/// The capture format for a device offering `ranges`, and how its channels
/// map onto the graph.
fn choose_capture(
    ranges: &[cpal::SupportedStreamConfigRange],
    config: GraphConfig,
) -> Result<(Chosen, CaptureLayout), Error> {
    let chosen = finish_choice(ranges, capture_channels(ranges, config), GRAPH_RATE)?;
    let device_channels = usize::from(chosen.channels);
    let layout = CaptureLayout {
        device: device_channels,
        graph: usize::from(config.channels),
        input: config.input.resolve(device_channels),
    };
    Ok((chosen, layout))
}

/// The rate the device plays at now, if its host says.
fn output_rate(device: &cpal::Device) -> Option<u32> {
    let current = device.default_output_config().ok()?;
    Some(current.sample_rate())
}

fn choose_output(device: &cpal::Device, config: GraphConfig, rate: u32) -> Result<Chosen, Error> {
    let ranges = device
        .supported_output_configs()
        .map_err(Error::backend)?
        .collect::<Vec<_>>();
    finish_choice(&ranges, config.channels, rate)
}

fn finish_choice(
    ranges: &[cpal::SupportedStreamConfigRange],
    channels: u16,
    rate: u32,
) -> Result<Chosen, Error> {
    let chosen = choose_format(ranges, channels, rate).ok_or(Error::Unsupported)?;
    Ok(Chosen {
        sample_rate: chosen.sample_rate,
        channels: chosen.channels,
        format: chosen.sample_format,
        config: cpal::StreamConfig {
            channels: chosen.channels,
            sample_rate: chosen.sample_rate,
            buffer_size: chosen.buffer_size,
        },
    })
}

struct Endpoint {
    counters: Arc<Counters>,
    lost: Arc<AtomicBool>,
    clock: Arc<Clock>,
}

impl Endpoint {
    fn clone_arcs(&self) -> Self {
        Self {
            counters: Arc::clone(&self.counters),
            lost: Arc::clone(&self.lost),
            clock: Arc::clone(&self.clock),
        }
    }
}

struct CaptureBuild<'a> {
    device: &'a cpal::Device,
    chosen: &'a Chosen,
    layout: CaptureLayout,
    whole_frames: bool,
    output: Producer<f32>,
    endpoint: Endpoint,
}

struct PlaybackBuild<'a> {
    device: &'a cpal::Device,
    chosen: &'a Chosen,
    device_channels: usize,
    graph_channels: usize,
    input: Consumer<f32>,
    endpoint: Endpoint,
}

fn build_capture(args: CaptureBuild<'_>) -> Result<cpal::Stream, Error> {
    match args.chosen.format {
        SampleFormat::F32 => build_capture_typed::<f32>(args),
        SampleFormat::I16 => build_capture_typed::<i16>(args),
        SampleFormat::U16 => build_capture_typed::<u16>(args),
        SampleFormat::I32 => build_capture_typed::<i32>(args),
        SampleFormat::U32 => build_capture_typed::<u32>(args),
        SampleFormat::F64 => build_capture_typed::<f64>(args),
        SampleFormat::I8 => build_capture_typed::<i8>(args),
        SampleFormat::U8 => build_capture_typed::<u8>(args),
        _ => Err(Error::SampleFormat),
    }
}

fn build_capture_typed<T>(args: CaptureBuild<'_>) -> Result<cpal::Stream, Error>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let CaptureBuild {
        device,
        chosen,
        layout,
        whole_frames,
        mut output,
        endpoint,
    } = args;
    let lost = Arc::clone(&endpoint.lost);
    let counters_err = Arc::clone(&endpoint.counters);
    let counters = endpoint.counters;
    let clock = endpoint.clock;
    let mut pending = Framer::new(layout.graph * SAMPLES_PER_CHANNEL);
    let mut signal = false;
    device
        .build_input_stream::<T, _, _>(
            chosen.config,
            move |data, info| {
                let timestamp = info.timestamp();
                clock.publish(timestamp.capture);
                if !signal {
                    signal = note_signal(data, &counters);
                }
                if whole_frames {
                    push_capture(data, layout, &mut output, &mut pending, &counters);
                } else {
                    push_unframed(data, layout, &mut output, &counters);
                }
            },
            move |error| on_stream_error(&error, &lost, &counters_err, true),
            None,
        )
        .map_err(Error::backend)
}

fn build_playback(args: PlaybackBuild<'_>) -> Result<cpal::Stream, Error> {
    match args.chosen.format {
        SampleFormat::F32 => build_playback_typed::<f32>(args),
        SampleFormat::I16 => build_playback_typed::<i16>(args),
        SampleFormat::U16 => build_playback_typed::<u16>(args),
        SampleFormat::I32 => build_playback_typed::<i32>(args),
        SampleFormat::U32 => build_playback_typed::<u32>(args),
        SampleFormat::F64 => build_playback_typed::<f64>(args),
        SampleFormat::I8 => build_playback_typed::<i8>(args),
        SampleFormat::U8 => build_playback_typed::<u8>(args),
        _ => Err(Error::SampleFormat),
    }
}

fn build_playback_typed<T>(args: PlaybackBuild<'_>) -> Result<cpal::Stream, Error>
where
    T: SizedSample + FromSample<f32>,
{
    let PlaybackBuild {
        device,
        chosen,
        device_channels,
        graph_channels,
        mut input,
        endpoint,
    } = args;
    let lost = Arc::clone(&endpoint.lost);
    let counters_err = Arc::clone(&endpoint.counters);
    let counters = endpoint.counters;
    let clock = endpoint.clock;
    device
        .build_output_stream::<T, _, _>(
            chosen.config,
            move |data, info| {
                let timestamp = info.timestamp();
                clock.publish(timestamp.playback);
                pull_playback(data, device_channels, graph_channels, &mut input, &counters);
            },
            move |error| on_stream_error(&error, &lost, &counters_err, false),
            None,
        )
        .map_err(Error::backend)
}

fn on_stream_error(error: &cpal::Error, lost: &AtomicBool, counters: &Counters, capture: bool) {
    match error.kind() {
        cpal::ErrorKind::DeviceNotAvailable | cpal::ErrorKind::StreamInvalidated => {
            lost.store(true, Ordering::Release);
        }
        cpal::ErrorKind::Xrun => {
            if capture {
                counters.overruns.fetch_add(1, Ordering::Relaxed);
            } else {
                counters.underruns.fetch_add(1, Ordering::Relaxed);
            }
        }
        _ => {}
    }
}

/// Which side of a device a resampling worker serves.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Resampled {
    /// Device rate to 48 kHz, in whole 10 ms frames. A full graph ring drops
    /// the newest frame, as the direct path does.
    Capture,
    /// 48 kHz to device rate. A full device ring stops the worker reading the
    /// graph ring, so the producer sees the whole queue and its own push fails.
    Playback,
}

fn spawn_resample_worker(
    name: &str,
    stop: Arc<AtomicBool>,
    mut input: Consumer<f32>,
    mut output: Producer<f32>,
    mut converter: RateConverter,
    counters: Arc<Counters>,
    side: Resampled,
) -> Result<JoinHandle<()>, Error> {
    let frame_samples = converter.frame_samples();
    let channels = frame_samples / SAMPLES_PER_CHANNEL;
    let thread_name = name.to_owned();
    thread::Builder::new()
        .name(name.to_owned())
        .spawn(move || {
            if let Err(error) = promote_audio_thread(Duration::from_millis(10)) {
                tracing::debug!(%error, thread = thread_name, "resampler keeps normal priority");
            }
            let mut batch = Vec::with_capacity(2_048);
            let mut frame = vec![0.0; frame_samples];
            let mut pulled = vec![0.0; 4_096];
            while !stop.load(Ordering::Acquire) {
                if side == Resampled::Playback {
                    // Whole frames only, and only what fits.
                    let room = output.slots() / channels * channels;
                    let limit = room.min(pulled.len() / channels * channels);
                    let count = converter.pull(&mut pulled[..limit]);
                    push_whole(&pulled[..count], &mut output);
                    counters
                        .staged
                        .store(converter.available(), Ordering::Relaxed);
                    if converter.available() > 0 {
                        if output.is_abandoned() {
                            break;
                        }
                        if output.slots() < channels {
                            thread::sleep(Duration::from_millis(1));
                        }
                        continue;
                    }
                }
                batch.clear();
                while batch.len() < batch.capacity() {
                    match input.pop() {
                        Ok(sample) => batch.push(sample),
                        Err(_) => break,
                    }
                }
                if batch.is_empty() {
                    if input.is_abandoned() {
                        break;
                    }
                    thread::sleep(Duration::from_millis(1));
                    continue;
                }
                if converter.push(&batch).is_err() {
                    tracing::debug!("resampler rejected a block");
                    break;
                }
                if side == Resampled::Capture {
                    while converter.pull_frame(&mut frame) {
                        if !push_whole(&frame, &mut output) {
                            counters.overruns.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                }
                if output.is_abandoned() {
                    break;
                }
            }
        })
        .map_err(|_| Error::Worker)
}

fn ring_samples(rate: u32, channels: usize, length: Duration) -> usize {
    let frames = u128::from(rate) * length.as_millis() / 1_000;
    usize::try_from((frames * channels as u128).max(1)).unwrap_or(usize::MAX)
}

fn samples_duration(samples: usize, channels: usize, rate: u32) -> Duration {
    let frames = u64::try_from(samples / channels.max(1)).unwrap_or(u64::MAX);
    Duration::from_micros(frames.saturating_mul(1_000_000) / u64::from(rate.max(1)))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use cpal::{SampleFormat, SupportedBufferSize, SupportedStreamConfigRange};
    use rtrb::RingBuffer;

    use super::{choose_capture, ring_samples, samples_duration};
    use crate::device::{
        CaptureChannel, Counters, GraphConfig,
        convert::{Framer, push_capture},
    };

    fn range(channels: u16) -> SupportedStreamConfigRange {
        SupportedStreamConfigRange::new(
            channels,
            48_000,
            48_000,
            SupportedBufferSize::Unknown,
            SampleFormat::F32,
        )
    }

    /// The mono graph's samples for one callback of interleaved `input`.
    fn capture(ranges: &[SupportedStreamConfigRange], input: CaptureChannel) -> (u16, Vec<f32>) {
        let (chosen, layout) = choose_capture(ranges, GraphConfig::MONO.with_input(input)).unwrap();
        // Two frames; input `n` carries `n` and then `-n`.
        let buffer: Vec<f32> = [1.0f32, -1.0]
            .iter()
            .flat_map(|sign| (1..=chosen.channels).map(move |n| sign * f32::from(n)))
            .collect();
        let (mut producer, mut consumer) = RingBuffer::new(16);
        let mut framer = Framer::new(2);
        push_capture(
            &buffer,
            layout,
            &mut producer,
            &mut framer,
            &Counters::default(),
        );
        let sent = std::iter::from_fn(|| consumer.pop().ok()).collect();
        (chosen.channels, sent)
    }

    #[test]
    fn input_three_opens_every_channel_and_sends_input_three() {
        // A host (some ALSA `plug` devices) offering mono beside the full count.
        let ranges = [range(1), range(4)];
        assert_eq!(
            capture(&ranges, CaptureChannel::Index(2)),
            (4, vec![3.0, -3.0])
        );
        assert_eq!(
            capture(&ranges, CaptureChannel::Average),
            (4, vec![2.5, -2.5])
        );
        // Input 1 needs one channel, so mono stays the first choice.
        assert_eq!(
            capture(&ranges, CaptureChannel::FIRST),
            (1, vec![1.0, -1.0])
        );
        // An input the device does not have is input 1.
        assert_eq!(
            capture(&ranges, CaptureChannel::Index(7)),
            (1, vec![1.0, -1.0])
        );
    }

    #[test]
    fn ring_budget_is_shared_when_playback_resamples() {
        assert_eq!(ring_samples(48_000, 2, Duration::from_millis(250)), 24_000);
        let graph = ring_samples(48_000, 2, Duration::from_millis(50));
        let device = ring_samples(44_100, 2, Duration::from_millis(200));
        let total = samples_duration(graph, 2, 48_000) + samples_duration(device, 2, 44_100);
        assert_eq!(total, Duration::from_millis(250));
    }

    #[test]
    fn this_platform_accepts_a_real_time_audio_thread() {
        // Recorded per OS in docs/design/voice.md.
        let result = std::thread::spawn(|| super::promote_audio_thread(Duration::from_millis(10)))
            .join()
            .unwrap();
        eprintln!("real-time promotion on this OS: {result:?}");
        if cfg!(target_os = "macos") {
            assert_eq!(result, Ok(()));
        } else if cfg!(target_os = "linux")
            && let Err(error) = &result
        {
            // Depends on rtkit on the machine; a refusal comes from D-Bus.
            assert!(error.starts_with("rtkit: "), "{error}");
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "needs a system bus and rtkit"]
    fn a_real_time_thread_may_run_past_its_period() {
        // rtkit's soft RLIMIT_RTTIME is one period (10 ms here). Running past
        // it without blocking raises SIGXCPU, which by default ends this
        // process; the hard limit, 200 ms by default, is not reached.
        let result = std::thread::spawn(|| {
            super::promote_audio_thread(Duration::from_millis(10))?;
            let start = std::time::Instant::now();
            while start.elapsed() < Duration::from_millis(60) {
                std::hint::spin_loop();
            }
            Ok::<_, String>(())
        })
        .join()
        .unwrap();
        assert_eq!(result, Ok(()));
    }
}
