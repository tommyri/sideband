//! Bounded, local-only checks. A meter never opens an output or stores a
//! playback delay. Only the explicit Audio settings loopback uses both sides.
use super::{AudioPreferences, check_test, device_error, error};
use crate::types::ApiError;
use serde::Deserialize;
use ss_audio::device::{
    DeviceEvent, DeviceId, DeviceManager, Direction, Error as DeviceError, GraphConfig,
    MicrophoneAccess,
};
use ss_client_core::AudioConfig;
use std::time::{Duration, Instant};
use tauri::Emitter;
use tokio::sync::watch;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TestKind {
    Output,
    Meter,
    Mic,
    Calibrate,
}

impl TestKind {
    fn capture(self) -> bool {
        self != Self::Output
    }

    fn playback(self) -> bool {
        matches!(self, Self::Output | Self::Mic)
    }

    fn duration(self) -> Duration {
        Duration::from_secs(match self {
            Self::Output => 1,
            Self::Calibrate => 2,
            Self::Mic | Self::Meter => 10,
        })
    }

    // A missing microphone must not block an output cue, and a missing
    // speaker must not block the input-only meter.
    fn select_devices(self, prefs: &mut AudioPreferences) {
        if !self.capture() {
            prefs.input = None;
        }
        if !self.playback() {
            prefs.output = None;
        }
    }
}

/// Send one peak level per 50 ms at most. Only numeric levels leave the worker.
struct Meter {
    peak: f32,
    recent: f32,
    emitted: Duration,
}

impl Default for Meter {
    fn default() -> Self {
        Self {
            peak: -96.0,
            recent: -96.0,
            emitted: Duration::ZERO,
        }
    }
}

impl Meter {
    fn measure(&mut self, frame: &[f32; 480]) -> f32 {
        let db = (10.0
            * (frame.iter().map(|s| s * s).sum::<f32>() / 480.0)
                .max(1e-10)
                .log10())
        .clamp(-96.0, 0.0);
        self.peak = self.peak.max(db);
        self.recent = self.recent.max(db);
        db
    }

    fn tick(&mut self, elapsed: Duration) -> Option<f32> {
        if elapsed.saturating_sub(self.emitted) < Duration::from_millis(50) {
            return None;
        }
        self.emitted = elapsed;
        Some(std::mem::replace(&mut self.recent, -96.0))
    }
}

fn check_route(
    event: &DeviceEvent,
    input: Option<&DeviceId>,
    output: Option<&DeviceId>,
    config: &AudioConfig,
) -> Result<(), ApiError> {
    if let DeviceEvent::SilentInput {
        id,
        access: MicrophoneAccess::Denied,
    } = event
        && input == Some(id)
    {
        return Err(device_error(DeviceError::PermissionDenied));
    }
    // Voice can recover by reopening a device. A local check requires a
    // fresh user action before using another route.
    if input.is_some_and(|id| {
        event.requires_reopen(Direction::Capture, id, config.input_device.is_none())
    }) || output.is_some_and(|id| {
        event.requires_reopen(Direction::Playback, id, config.output_device.is_none())
    }) {
        return Err(device_error(DeviceError::NoDevice));
    }
    Ok(())
}

pub(super) fn run(
    app: &tauri::AppHandle,
    mut preferences: AudioPreferences,
    kind: TestKind,
    stop: &watch::Receiver<bool>,
) -> Result<f32, ApiError> {
    kind.select_devices(&mut preferences);
    let config = preferences.config()?;
    let manager = DeviceManager::new();
    check_test(stop, false)?;
    let mut capture = kind
        .capture()
        .then(|| {
            manager.open_capture(
                config.input_device.as_ref(),
                GraphConfig::MONO.with_input(config.input_channel),
            )
        })
        .transpose()
        .map_err(device_error)?;
    check_test(
        stop,
        capture.as_ref().is_some_and(|(stream, _)| stream.is_lost()),
    )?;
    let mut playback = kind
        .playback()
        .then(|| manager.open_playback(config.output_device.as_ref(), GraphConfig::STEREO))
        .transpose()
        .map_err(device_error)?;
    let start = Instant::now();
    let mut delay =
        (kind == TestKind::Mic).then(|| std::collections::VecDeque::from(vec![0.0_f32; 48_000]));
    let mut levels = Vec::new();
    let mut meter = Meter::default();
    let mut frame = [0.0; 480];
    let mut filled = 0;
    let mut phase = 0.0_f32;
    loop {
        let lost = capture.as_ref().is_some_and(|(stream, _)| stream.is_lost())
            || playback
                .as_ref()
                .is_some_and(|(stream, _)| stream.is_lost());
        check_test(stop, lost)?;
        for event in manager.poll() {
            check_route(
                &event,
                capture.as_ref().map(|(stream, _)| stream.device_id()),
                playback.as_ref().map(|(stream, _)| stream.device_id()),
                &config,
            )?;
        }
        if start.elapsed() >= kind.duration() {
            break;
        }
        if let Some((_, consumer)) = &mut capture {
            while filled < frame.len() {
                let Ok(sample) = consumer.pop() else { break };
                frame[filled] = sample;
                filled += 1;
            }
            if filled == frame.len() {
                let db = meter.measure(&frame);
                if kind == TestKind::Calibrate {
                    levels.push(db);
                }
                if let (Some(delay), Some((_, producer))) = (&mut delay, &mut playback) {
                    for sample in frame {
                        delay.push_back(sample);
                        let sample = delay.pop_front().unwrap_or_default() * config.master_gain;
                        let _ = producer.push(sample.clamp(-1.0, 1.0));
                        let _ = producer.push(sample.clamp(-1.0, 1.0));
                    }
                }
                filled = 0;
            }
            if let Some(db) = meter.tick(start.elapsed()) {
                let _ = app.emit("ss://audio-level", db);
            }
        } else if let Some((_, producer)) = &mut playback {
            for _ in 0..480 {
                let sample = phase.sin() * 0.15 * config.master_gain * config.cue_gain;
                phase += 440.0 * std::f32::consts::TAU / 48_000.0;
                let _ = producer.push(sample);
                let _ = producer.push(sample);
            }
        }
        std::thread::sleep(Duration::from_millis(if kind == TestKind::Output {
            10
        } else {
            2
        }));
    }
    if kind != TestKind::Calibrate {
        return Ok(meter.peak);
    }
    if levels.len() < 100 {
        return Err(error("Not enough microphone samples to calibrate"));
    }
    levels.sort_by(f32::total_cmp);
    Ok((levels[levels.len() / 2] + 12.0).clamp(-96.0, 0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headset_tests_open_only_the_requested_side() {
        let devices = AudioPreferences {
            input: Some("usb-mic".into()),
            output: Some("speakers".into()),
            ..Default::default()
        };
        let meter: TestKind = serde_json::from_str(r#""meter""#).unwrap();
        let mut mic = devices.clone();
        meter.select_devices(&mut mic);
        assert_eq!(mic.input, devices.input);
        assert!(mic.output.is_none());
        assert!(meter.capture() && !meter.playback());
        assert_eq!(meter.duration(), Duration::from_secs(10));
        let mut cue = devices.clone();
        TestKind::Output.select_devices(&mut cue);
        assert!(cue.input.is_none());
        assert_eq!(cue.output, devices.output);
        assert!(!TestKind::Output.capture() && TestKind::Output.playback());
        assert_eq!(TestKind::Output.duration(), Duration::from_secs(1));
        assert!(TestKind::Mic.capture() && TestKind::Mic.playback());
    }

    #[test]
    fn meter_reports_short_peaks_and_returns_to_silence() {
        let mut meter = Meter::default();
        assert_eq!(meter.tick(Duration::from_millis(50)), Some(-96.0));
        meter.measure(&[0.5; 480]);
        meter.measure(&[0.0; 480]);
        assert!(meter.tick(Duration::from_millis(99)).is_none());
        let db = meter.tick(Duration::from_millis(100)).unwrap();
        assert!((db + 6.02).abs() < 0.01);
        assert_eq!(meter.tick(Duration::from_millis(150)), Some(-96.0));
        assert!((meter.peak - db).abs() < f32::EPSILON);
    }

    #[test]
    fn permission_refusal_and_route_changes_require_explicit_retry() {
        let mic = DeviceId::new("usb-mic");
        let denied = DeviceEvent::SilentInput {
            id: mic.clone(),
            access: MicrophoneAccess::Denied,
        };
        let changed = DeviceEvent::DefaultChanged {
            direction: Direction::Capture,
            id: Some(DeviceId::new("laptop")),
        };
        let mut config = AudioConfig::default();
        assert_eq!(
            check_route(&denied, Some(&mic), None, &config)
                .unwrap_err()
                .code,
            "microphone_denied"
        );
        assert_eq!(
            check_route(&changed, Some(&mic), None, &config)
                .unwrap_err()
                .code,
            "audio_device_unavailable"
        );
        assert!(check_route(&denied, None, Some(&mic), &config).is_ok());
        config.input_device = Some(mic.clone());
        assert!(check_route(&changed, Some(&mic), None, &config).is_ok());
        let lost = DeviceEvent::Lost {
            direction: Direction::Capture,
            id: mic.clone(),
        };
        assert_eq!(
            check_route(&lost, Some(&mic), None, &config)
                .unwrap_err()
                .code,
            "audio_device_unavailable"
        );
    }
}
