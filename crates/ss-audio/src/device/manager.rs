//! Device inventory, default-device tracking, and stream ownership signals.
//!
//! Hot-plug is a poll. `cpal` does not expose one hook for every host. The
//! poll interval is [`POLL_INTERVAL`]. An open stream also sets a lost flag
//! from the host error callback, and the poll turns that into
//! [`DeviceEvent::Lost`] so the voice graph can open a new stream in-process.
//! The same poll reports a capture stream that has delivered only zeros.

use std::{
    str::FromStr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender, TrySendError},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use cpal::traits::{DeviceTrait, HostTrait};
use rtrb::{Consumer, Producer};

use super::{
    Error, GraphConfig, MicrophoneAccess, microphone_access,
    select::input_count,
    stream::{CaptureStream, Counters, PlaybackStream},
    watch::{
        Defaults, DeviceEvent, DeviceId, DeviceInfo, Direction, diff_devices, is_low_quality_input,
    },
};
#[cfg(all(target_os = "macos", feature = "macos-voiceio"))]
use super::{VoiceProcessingConfig, VoiceProcessingStream};

/// How often the inventory thread compares the host's device list.
pub const POLL_INTERVAL: Duration = Duration::from_millis(500);

/// How long a capture stream may deliver only zeros before
/// [`DeviceEvent::SilentInput`].
pub const SILENCE_GRACE: Duration = Duration::from_secs(1);

struct ActiveStream {
    id: DeviceId,
    lost: Arc<AtomicBool>,
    reported: bool,
    /// Capture only: the stream's counters, when it opened, and what was
    /// already reported about it.
    silence: Option<Silence>,
}

struct Silence {
    counters: Arc<Counters>,
    opened: Instant,
    reported: bool,
    heard: bool,
    low_quality: bool,
}

#[derive(Default)]
struct Active {
    capture: Option<ActiveStream>,
    playback: Option<ActiveStream>,
}

/// Enumerates devices and reports hot-plug, default changes, and lost streams.
pub struct DeviceManager {
    events: Receiver<DeviceEvent>,
    tx: SyncSender<DeviceEvent>,
    stop: Arc<AtomicBool>,
    active: Arc<Mutex<Active>>,
    thread: Option<JoinHandle<()>>,
}

impl DeviceManager {
    /// Start polling the default host and any other hosts `cpal` exposes.
    #[must_use]
    pub fn new() -> Self {
        // Before any stream: cpal promotes its own threads when they start.
        super::stream::guard_real_time_limit();
        let (tx, events) = mpsc::sync_channel(256);
        let stop = Arc::new(AtomicBool::new(false));
        let active = Arc::new(Mutex::new(Active::default()));
        let thread_stop = Arc::clone(&stop);
        let thread_active = Arc::clone(&active);
        let thread_tx = tx.clone();
        let thread = thread::Builder::new()
            .name("ss-audio-devices".to_owned())
            .spawn(move || poll_loop(&thread_stop, &thread_active, &thread_tx))
            .ok();
        Self {
            events,
            tx,
            stop,
            active,
            thread,
        }
    }

    /// Enumerate devices once without starting a hot-plug polling thread,
    /// with each capture device's [`DeviceInfo::input_channels`].
    #[must_use]
    pub fn available_devices() -> Vec<DeviceInfo> {
        snapshot(Listing::WithInputs).0
    }

    /// The device list and the default input and output from the same poll.
    #[must_use]
    pub fn available_devices_and_defaults() -> (Vec<DeviceInfo>, Option<DeviceId>, Option<DeviceId>)
    {
        let (devices, defaults) = snapshot(Listing::WithInputs);
        (devices, defaults.input, defaults.output)
    }

    /// Devices visible right now, with each capture device's
    /// [`DeviceInfo::input_channels`].
    #[must_use]
    pub fn devices(&self) -> Vec<DeviceInfo> {
        snapshot(Listing::WithInputs).0
    }

    /// Current default input, if the host has one.
    #[must_use]
    pub fn default_input(&self) -> Option<DeviceId> {
        Self::system_default_input()
    }

    /// The host's default input, without starting a hot-plug polling thread.
    #[must_use]
    pub fn system_default_input() -> Option<DeviceId> {
        cpal::default_host()
            .default_input_device()
            .and_then(|device| identity(&device).ok())
            .map(|(id, _)| id)
    }

    /// Current default output, if the host has one.
    #[must_use]
    pub fn default_output(&self) -> Option<DeviceId> {
        snapshot(Listing::Inventory).1.output
    }

    /// Events queued since the last call.
    #[must_use]
    pub fn poll(&self) -> Vec<DeviceEvent> {
        let mut events = Vec::new();
        while let Ok(event) = self.events.try_recv() {
            events.push(event);
        }
        events
    }

    /// Open an input. `id` of `None` uses the host default.
    ///
    /// The consumer receives 48 kHz frames of `config.channels`. After
    /// [`DeviceEvent::Lost`], drop the stream and call this again.
    ///
    /// # Errors
    ///
    /// [`Error::Channels`] when `config.channels` is not 1 or 2.
    /// [`Error::NoDevice`] when the id or the default input is missing.
    /// [`Error::PermissionDenied`] when the operating system has a stored
    /// refusal for the microphone, or the host rejects the stream for that
    /// reason.
    /// [`Error::Unsupported`] and [`Error::Backend`] when the device rejects the stream.
    pub fn open_capture(
        &self,
        id: Option<&DeviceId>,
        config: GraphConfig,
    ) -> Result<(CaptureStream, Consumer<f32>), Error> {
        check_channels(config)?;
        // CoreAudio opens a denied microphone and zeroes it. Refuse up front.
        if microphone_access() == MicrophoneAccess::Denied {
            return Err(Error::PermissionDenied);
        }
        let (device, device_id, name) = resolve_input(id)?;
        let (stream, consumer) = CaptureStream::open(&device, config, device_id.clone())?;
        // Opening may have shown the first-use prompt, and the user may have refused.
        if microphone_access() == MicrophoneAccess::Denied {
            return Err(Error::PermissionDenied);
        }
        let silence = Silence {
            counters: stream.shared_counters(),
            opened: Instant::now(),
            reported: false,
            heard: false,
            low_quality: self.note_quality(&name, &stream),
        };
        self.watch(
            Direction::Capture,
            device_id,
            stream.lost_flag(),
            Some(silence),
        );
        Ok((stream, consumer))
    }

    /// Open an output. `id` of `None` uses the host default.
    ///
    /// The producer accepts 48 kHz frames of `config.channels`.
    ///
    /// # Errors
    ///
    /// Same conditions as [`Self::open_capture`].
    pub fn open_playback(
        &self,
        id: Option<&DeviceId>,
        config: GraphConfig,
    ) -> Result<(PlaybackStream, Producer<f32>), Error> {
        check_channels(config)?;
        let (device, device_id, _) = resolve_output(id)?;
        let (stream, producer) = PlaybackStream::open(&device, config, device_id.clone())?;
        self.watch(Direction::Playback, device_id, stream.lost_flag(), None);
        Ok((stream, producer))
    }

    /// Open Apple's full-duplex VoiceProcessingIO backend on the system
    /// default input and output devices.
    ///
    /// The capture consumer and playback producer use the same 48 kHz ring
    /// contracts as [`Self::open_capture`] and [`Self::open_playback`]. A
    /// single Audio Unit owns both directions so echo cancellation receives
    /// the exact render reference. Custom device selection is intentionally
    /// unavailable: VoiceProcessingIO follows the system defaults.
    #[cfg(all(target_os = "macos", feature = "macos-voiceio"))]
    pub fn open_voice_processing(
        &self,
        capture: GraphConfig,
        playback: GraphConfig,
        config: VoiceProcessingConfig,
    ) -> Result<(VoiceProcessingStream, Consumer<f32>, Producer<f32>), Error> {
        if microphone_access() == MicrophoneAccess::Denied {
            return Err(Error::PermissionDenied);
        }
        let streams = VoiceProcessingStream::open(capture, playback, config)?;
        if microphone_access() == MicrophoneAccess::Denied {
            return Err(Error::PermissionDenied);
        }
        Ok(streams)
    }

    /// Reports a hands-free path, and says whether it is one.
    fn note_quality(&self, name: &str, stream: &CaptureStream) -> bool {
        if !is_low_quality_input(name, stream.device_rate()) {
            return false;
        }
        send(
            &self.tx,
            DeviceEvent::LowQualityInput {
                id: stream.device_id().clone(),
                sample_rate: stream.device_rate(),
            },
        );
        true
    }

    fn watch(
        &self,
        direction: Direction,
        id: DeviceId,
        lost: Arc<AtomicBool>,
        silence: Option<Silence>,
    ) {
        let mut active = self
            .active
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let slot = ActiveStream {
            id,
            lost,
            reported: false,
            silence,
        };
        match direction {
            Direction::Capture => active.capture = Some(slot),
            Direction::Playback => active.playback = Some(slot),
        }
    }
}

impl Default for DeviceManager {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for DeviceManager {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            // Don't hold up a voice join for the remainder of the poll interval.
            thread.thread().unpark();
            let _ = thread.join();
        }
    }
}

fn check_channels(config: GraphConfig) -> Result<(), Error> {
    if matches!(config.channels, 1 | 2) {
        Ok(())
    } else {
        Err(Error::Channels)
    }
}

fn resolve_input(id: Option<&DeviceId>) -> Result<(cpal::Device, DeviceId, String), Error> {
    let device = match id {
        Some(id) => find_device(id)?,
        None => cpal::default_host()
            .default_input_device()
            .ok_or(Error::NoDevice)?,
    };
    let (device_id, name) = identity(&device)?;
    Ok((device, device_id, name))
}

fn resolve_output(id: Option<&DeviceId>) -> Result<(cpal::Device, DeviceId, String), Error> {
    let device = match id {
        Some(id) => find_device(id)?,
        None => cpal::default_host()
            .default_output_device()
            .ok_or(Error::NoDevice)?,
    };
    let (device_id, name) = identity(&device)?;
    Ok((device, device_id, name))
}

fn find_device(id: &DeviceId) -> Result<cpal::Device, Error> {
    let parsed = cpal::DeviceId::from_str(id.as_str()).map_err(Error::Backend)?;
    let host = cpal::host_from_id(parsed.host()).map_err(Error::Backend)?;
    host.device_by_id(&parsed).ok_or(Error::NoDevice)
}

fn identity(device: &cpal::Device) -> Result<(DeviceId, String), Error> {
    let id = device.id().map_err(Error::Backend)?;
    let id = id.to_string();
    let name = device
        .description()
        .map_or_else(|_| id.clone(), |description| description.name().to_owned());
    Ok((DeviceId::new(id), name))
}

/// What a device snapshot reads.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Listing {
    /// Ids, names and directions: what the hot-plug diff compares.
    Inventory,
    /// Also each capture device's input configs. ALSA opens every device to
    /// list them, so the 500 ms poll does not.
    WithInputs,
}

fn snapshot(listing: Listing) -> (Vec<DeviceInfo>, Defaults) {
    let mut devices = Vec::new();
    for host_id in cpal::available_hosts() {
        let Ok(host) = cpal::host_from_id(host_id) else {
            continue;
        };
        let Ok(list) = host.devices() else {
            continue;
        };
        for device in list {
            let Ok((id, name)) = identity(&device) else {
                continue;
            };
            let input = device.supports_input();
            let input_channels = if input && listing == Listing::WithInputs {
                input_channels(&device)
            } else {
                None
            };
            devices.push(DeviceInfo {
                id,
                name,
                input,
                output: device.supports_output(),
                input_channels,
            });
        }
    }
    let host = cpal::default_host();
    let input = DeviceManager::system_default_input();
    let output = host
        .default_output_device()
        .and_then(|device| identity(&device).ok())
        .map(|(id, _)| id);
    (devices, Defaults { input, output })
}

fn input_channels(device: &cpal::Device) -> Option<u16> {
    let ranges = device.supported_input_configs().ok()?.collect::<Vec<_>>();
    input_count(&ranges)
}

fn poll_loop(stop: &AtomicBool, active: &Mutex<Active>, tx: &SyncSender<DeviceEvent>) {
    let (mut previous, mut previous_defaults) = snapshot(Listing::Inventory);
    while !stop.load(Ordering::Acquire) {
        thread::park_timeout(POLL_INTERVAL);
        if stop.load(Ordering::Acquire) {
            break;
        }
        let (current, defaults) = snapshot(Listing::Inventory);
        let mut guard = active
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let capture_id = guard.capture.as_ref().map(|stream| stream.id.clone());
        let playback_id = guard.playback.as_ref().map(|stream| stream.id.clone());
        let mut events = diff_devices(
            &previous,
            &current,
            &previous_defaults,
            &defaults,
            capture_id.as_ref(),
            playback_id.as_ref(),
        );
        note_callback_loss(&mut guard.capture, Direction::Capture, &mut events);
        note_callback_loss(&mut guard.playback, Direction::Playback, &mut events);
        note_silence(
            &mut guard.capture,
            Instant::now(),
            microphone_access,
            &mut events,
        );
        note_sound(&mut guard.capture, &mut events);
        drop(guard);
        if !events.is_empty() {
            tracing::debug!(count = events.len(), "audio device inventory changed");
        }
        for event in events {
            send(tx, event);
        }
        previous = current;
        previous_defaults = defaults;
    }
}

fn note_callback_loss(
    slot: &mut Option<ActiveStream>,
    direction: Direction,
    events: &mut Vec<DeviceEvent>,
) {
    let Some(stream) = slot else {
        return;
    };
    if !stream.lost.load(Ordering::Acquire) || stream.reported {
        return;
    }
    stream.reported = true;
    let id = stream.id.clone();
    let already = events.iter().any(|event| {
        matches!(event, DeviceEvent::Lost { direction: lost_direction, id: lost_id }
            if *lost_direction == direction && lost_id == &id)
    });
    if !already {
        events.push(DeviceEvent::Lost { direction, id });
    }
}

/// Report a capture stream that has run for [`SILENCE_GRACE`] with callbacks
/// but without one non-zero sample. Once per stream.
fn note_silence(
    slot: &mut Option<ActiveStream>,
    now: Instant,
    access: impl FnOnce() -> MicrophoneAccess,
    events: &mut Vec<DeviceEvent>,
) {
    let Some(stream) = slot else {
        return;
    };
    let Some(silence) = stream.silence.as_mut() else {
        return;
    };
    if silence.reported
        || stream.lost.load(Ordering::Acquire)
        || silence.counters.callbacks() == 0
        || silence.counters.has_signal()
        || now.saturating_duration_since(silence.opened) < SILENCE_GRACE
    {
        return;
    }
    silence.reported = true;
    events.push(DeviceEvent::SilentInput {
        id: stream.id.clone(),
        access: access(),
    });
}

/// Report the first sound from a capture stream. Once per stream, so that it
/// ends a warning about this stream or about the one it replaced.
fn note_sound(slot: &mut Option<ActiveStream>, events: &mut Vec<DeviceEvent>) {
    let Some(stream) = slot else {
        return;
    };
    let Some(silence) = stream.silence.as_mut() else {
        return;
    };
    if silence.heard || stream.lost.load(Ordering::Acquire) || !silence.counters.has_signal() {
        return;
    }
    silence.heard = true;
    events.push(DeviceEvent::InputHeard {
        id: stream.id.clone(),
        low_quality: silence.low_quality,
    });
}

fn send(tx: &SyncSender<DeviceEvent>, event: DeviceEvent) {
    match tx.try_send(event) {
        Ok(()) | Err(TrySendError::Disconnected(_)) => {}
        Err(TrySendError::Full(_)) => {
            tracing::debug!("dropping an audio device event because the queue is full");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        time::{Duration, Instant},
    };

    use super::{ActiveStream, MicrophoneAccess, SILENCE_GRACE, Silence, note_silence, note_sound};
    use crate::device::{Counters, DeviceEvent, DeviceId};

    fn capture(opened: Instant) -> (Option<ActiveStream>, Arc<Counters>) {
        let counters = Arc::new(Counters::default());
        let slot = ActiveStream {
            id: DeviceId::new("coreaudio:BuiltInMicrophoneDevice"),
            lost: Arc::new(AtomicBool::new(false)),
            reported: false,
            silence: Some(Silence {
                counters: Arc::clone(&counters),
                opened,
                reported: false,
                heard: false,
                low_quality: false,
            }),
        };
        (Some(slot), counters)
    }

    #[test]
    fn a_zeroed_capture_is_reported_once_after_the_grace_period() {
        let opened = Instant::now();
        let (mut slot, counters) = capture(opened);
        counters.callbacks.store(200, Ordering::Relaxed);
        let mut events = Vec::new();
        note_silence(
            &mut slot,
            opened + Duration::from_millis(500),
            || MicrophoneAccess::Undetermined,
            &mut events,
        );
        assert_eq!(events, Vec::new(), "inside the grace period");
        let later = opened + SILENCE_GRACE;
        note_silence(
            &mut slot,
            later,
            || MicrophoneAccess::Undetermined,
            &mut events,
        );
        assert_eq!(
            events,
            [DeviceEvent::SilentInput {
                id: DeviceId::new("coreaudio:BuiltInMicrophoneDevice"),
                access: MicrophoneAccess::Undetermined,
            }]
        );
        note_silence(
            &mut slot,
            later + SILENCE_GRACE,
            || MicrophoneAccess::Undetermined,
            &mut events,
        );
        assert_eq!(events.len(), 1, "reported once");
    }

    #[test]
    fn a_live_or_idle_capture_is_not_silent() {
        let opened = Instant::now();
        let later = opened + 2 * SILENCE_GRACE;
        let mut events = Vec::new();

        let (mut live, counters) = capture(opened);
        counters.callbacks.store(200, Ordering::Relaxed);
        counters.signal.store(true, Ordering::Relaxed);
        note_silence(&mut live, later, || MicrophoneAccess::Granted, &mut events);

        let (mut not_started, _) = capture(opened);
        note_silence(
            &mut not_started,
            later,
            || MicrophoneAccess::Granted,
            &mut events,
        );
        assert_eq!(events, Vec::new());
    }

    #[test]
    fn the_first_sound_after_a_silent_start_is_reported_once() {
        let opened = Instant::now();
        let later = opened + SILENCE_GRACE;
        let (mut stream, counters) = capture(opened);
        let mut poll = || {
            let mut events = Vec::new();
            note_silence(
                &mut stream,
                later,
                || MicrophoneAccess::Granted,
                &mut events,
            );
            note_sound(&mut stream, &mut events);
            events
        };
        counters.callbacks.store(200, Ordering::Relaxed);
        assert!(matches!(poll()[..], [DeviceEvent::SilentInput { .. }]));
        assert_eq!(poll(), []);
        counters.signal.store(true, Ordering::Relaxed);
        assert!(matches!(
            poll()[..],
            [DeviceEvent::InputHeard {
                low_quality: false,
                ..
            }]
        ));
        assert_eq!(poll(), [], "reported once");
    }

    #[test]
    fn a_hands_free_stream_says_so_with_its_first_sound() {
        let (mut stream, counters) = capture(Instant::now());
        stream
            .as_mut()
            .unwrap()
            .silence
            .as_mut()
            .unwrap()
            .low_quality = true;
        counters.signal.store(true, Ordering::Relaxed);
        let mut events = Vec::new();
        note_sound(&mut stream, &mut events);
        assert!(matches!(
            events[..],
            [DeviceEvent::InputHeard {
                low_quality: true,
                ..
            }]
        ));
    }
}
