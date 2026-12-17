//! Persisted preferences and local-only device checks. No PCM crosses IPC.
use crate::{state::AppState, types::ApiError};
use serde::{Deserialize, Serialize};
use ss_audio::{
    device::{CaptureChannel, DeviceInfo, DeviceManager, GraphConfig},
    processing::{Backend, NoiseSuppression, ProcessingConfig, SuppressionLevel},
    vad,
};
use ss_client_core::{AudioConfig, TalkGate, voice::DeviceBackend};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tauri::{Emitter, Manager, State};
use tauri_plugin_store::StoreExt;
use ts_rs::TS;

fn error(e: impl std::fmt::Display) -> ApiError {
    ApiError::new("audio", e.to_string())
}
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct AudioPreferences {
    pub version: u8,
    pub input: Option<String>,
    /// The microphone's input on a multi-input device, from 1; 0 averages
    /// every input. Records without it take input 1.
    pub input_channel: u8,
    pub output: Option<String>,
    pub mode: String,
    pub binding: String,
    pub release_ms: u16,
    pub threshold: f32,
    pub hangover_ms: u16,
    pub echo: bool,
    pub noise: String,
    pub gain: bool,
    pub apple: bool,
    pub master: u16,
    pub cues: u16,
    pub attenuation: u16,
    pub jitter_min: u16,
    pub jitter_max: u16,
}
impl Default for AudioPreferences {
    fn default() -> Self {
        Self {
            version: 1,
            input: None,
            input_channel: 1,
            output: None,
            mode: "ptt".into(),
            binding: String::new(),
            release_ms: 150,
            threshold: -40.0,
            hangover_ms: 300,
            echo: false,
            noise: "off".into(),
            gain: false,
            apple: false,
            master: 100,
            cues: 100,
            attenuation: 0,
            jitter_min: 20,
            jitter_max: 200,
        }
    }
}
impl AudioPreferences {
    pub(crate) fn needs_global_ptt(&self) -> bool {
        self.mode == "ptt" && self.binding.trim().is_empty()
    }

    pub fn config(&self) -> Result<AudioConfig, ApiError> {
        if self.version != 1
            || self.input_channel > MAX_INPUT_CHANNEL
            || self.release_ms > 2000
            || self.hangover_ms > 5000
            || !(-96.0..=0.0).contains(&self.threshold)
            || self.master > 200
            || self.cues > 100
            || self.attenuation > 50
            || self.jitter_min < 20
            || self.jitter_min > self.jitter_max
            || self.jitter_max > 200
        {
            return Err(error("Audio preferences are out of range"));
        }
        let gate = match self.mode.as_str() {
            "ptt" => TalkGate::PushToTalk,
            "vad" => TalkGate::VoiceActivation(vad::Config {
                threshold_dbfs: self.threshold,
                hangover: Duration::from_millis(self.hangover_ms.into()),
                ..Default::default()
            }),
            _ => return Err(error("Unknown transmission mode")),
        };
        let noise_suppression = match self.noise.as_str() {
            "off" => NoiseSuppression::Off,
            "sonora" if Backend::Sonora.is_available() => {
                NoiseSuppression::Sonora(SuppressionLevel::default())
            }
            "rnnoise" if Backend::RnNoise.is_available() => NoiseSuppression::RnNoise,
            _ => return Err(error("Noise suppression model unavailable in this build")),
        };
        if (self.echo || self.gain) && !Backend::Sonora.is_available() {
            return Err(error("Software processing unavailable in this build"));
        }
        if self.apple && !cfg!(target_os = "macos") {
            return Err(error("Apple processing requires macOS"));
        }
        if self.apple
            && (self.input.is_some()
                || self.output.is_some()
                || self.echo
                || self.gain
                || self.noise != "off")
        {
            return Err(error(
                "Apple processing requires system defaults and software processing off",
            ));
        }
        let devices = DeviceManager::available_devices();
        let resolve = |id: &Option<String>, input: bool| -> Result<_, ApiError> {
            id.as_ref().map(|id| devices.iter().find(|d| d.id.as_str() == id && if input { d.input } else { d.output }).map(|d| d.id.clone()).ok_or_else(|| error("Selected device is unavailable; choose System default or reconnect it"))).transpose()
        };
        Ok(AudioConfig {
            input_device: resolve(&self.input, true)?,
            input_channel: match self.input_channel {
                0 => CaptureChannel::Average,
                n => CaptureChannel::Index(u16::from(n - 1)),
            },
            output_device: resolve(&self.output, false)?,
            gate,
            release_delay: Duration::from_millis(self.release_ms.into()),
            device_backend: if self.apple {
                DeviceBackend::AppleVoiceProcessing {
                    bypass: false,
                    automatic_gain_control: true,
                }
            } else {
                DeviceBackend::Portable
            },
            processing: ProcessingConfig {
                echo_cancellation: self.echo,
                noise_suppression,
                gain_control: self.gain,
            },
            master_gain: f32::from(self.master) / 100.0,
            cue_gain: f32::from(self.cues) / 100.0,
            attenuation: f32::from(self.attenuation) / 100.0,
            jitter_min: Duration::from_millis(self.jitter_min.into()),
            jitter_max: Duration::from_millis(self.jitter_max.into()),
            ..Default::default()
        })
    }
}
/// Highest input number the settings accept.
const MAX_INPUT_CHANNEL: u8 = 64;

// Joining voice can precede the webview's first read of Audio. Retire the old
// gate here, at the single entry point for persisted preferences.
fn decode(saved: Option<serde_json::Value>) -> Result<(AudioPreferences, bool), ApiError> {
    let mut prefs: AudioPreferences = saved
        .map(serde_json::from_value)
        .transpose()
        .map_err(error)?
        .unwrap_or_default();
    let migrated = prefs.version == 1 && prefs.mode == "open";
    if migrated {
        prefs.mode = "vad".into();
    }
    Ok((prefs, migrated))
}

fn read_preferences(app: &tauri::AppHandle) -> Result<(AudioPreferences, bool), ApiError> {
    let store = app
        .store_builder("audio.json")
        .disable_auto_save()
        .build()
        .map_err(error)?;
    decode(store.get("preferences"))
}

pub fn load(app: &tauri::AppHandle) -> Result<AudioPreferences, ApiError> {
    read_preferences(app).map(|(prefs, _)| prefs)
}

// Acknowledging the notice must neither apply other edits nor restart audio.
#[tauri::command]
pub async fn acknowledge_voice_activation(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<(), ApiError> {
    let _op = state.operations.lock().await;
    let store = app
        .store_builder("audio.json")
        .disable_auto_save()
        .build()
        .map_err(error)?;
    if let Some(previous) = store.get("preferences") {
        let (prefs, migrated) = decode(Some(previous.clone()))?;
        if migrated {
            let mut updated = previous.clone();
            updated["mode"] = prefs.mode.into();
            store.set("preferences", updated);
            if let Err(e) = store.save() {
                store.set("preferences", previous);
                return Err(error(e));
            }
        }
    }
    Ok(())
}
/// One device in the Audio settings pickers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct AudioDevice {
    pub id: String,
    pub name: String,
    pub input: bool,
    pub output: bool,
    /// Inputs the "Microphone input" select offers. `null` when the host
    /// did not say (the select then offers inputs 1–16).
    pub input_channels: Option<u16>,
}
impl From<DeviceInfo> for AudioDevice {
    fn from(device: DeviceInfo) -> Self {
        Self {
            id: device.id.as_str().to_owned(),
            name: device.name,
            input: device.input,
            output: device.output,
            input_channels: device.input_channels,
        }
    }
}
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent flags serialized for the webview"
)]
pub struct AudioEnvironment {
    preferences: AudioPreferences,
    devices: Vec<AudioDevice>,
    /// The system default input, whose inputs the select offers while the
    /// microphone is "System default".
    default_input: Option<String>,
    microphone: String,
    apple: bool,
    sonora: bool,
    rnnoise: bool,
    mouse: bool,
    system_binding: bool,
    permission: Option<String>,
    limitations: Vec<String>,
    open_microphone_removed: bool,
}
#[tauri::command]
pub async fn audio_environment(app: tauri::AppHandle) -> Result<AudioEnvironment, ApiError> {
    tauri::async_runtime::spawn_blocking(move || {
        let caps = ss_input::Backend::detect().capabilities();
        let (preferences, open_microphone_removed) = read_preferences(&app)?;
        Ok(AudioEnvironment {
            preferences,
            open_microphone_removed,
            devices: DeviceManager::available_devices()
                .into_iter()
                .map(AudioDevice::from)
                .collect(),
            default_input: DeviceManager::system_default_input().map(|id| id.as_str().to_owned()),
            microphone: format!("{:?}", ss_audio::device::microphone_access()),
            apple: cfg!(target_os = "macos"),
            sonora: Backend::Sonora.is_available(),
            rnnoise: Backend::RnNoise.is_available(),
            mouse: caps.mouse_buttons,
            system_binding: caps.binding_set_by_system,
            permission: caps.needs_permission.map(|p| p.to_string()),
            limitations: caps.limitations,
        })
    })
    .await
    .map_err(error)?
}
#[tauri::command]
pub async fn save_audio(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    preferences: AudioPreferences,
) -> Result<(), ApiError> {
    let _op = state.operations.lock().await;
    if state.audio_test.lock().await.is_some() {
        return Err(error("Stop the local audio test before applying settings"));
    }
    let config = preferences.config()?;
    if app
        .state::<crate::input::InputManager>()
        .conflicts_with_sharing(&preferences.binding)
    {
        return Err(error("That key is used to pause or resume sharing."));
    }
    if preferences.needs_global_ptt() && !app.state::<crate::input::InputManager>().has_global_ptt()
    {
        return Err(error("Push-to-talk needs a key."));
    }
    if let Some(active) = state.voice.lock().await.as_mut() {
        active.release_ptt();
    }
    let session = state
        .voice
        .lock()
        .await
        .as_ref()
        .map(|v| Arc::clone(&v.session));
    let store = app
        .store_builder("audio.json")
        .disable_auto_save()
        .build()
        .map_err(error)?;
    let previous = store.get("preferences");
    store.set(
        "preferences",
        serde_json::to_value(&preferences).map_err(error)?,
    );
    let restore = || {
        if let Some(previous) = &previous {
            store.set("preferences", previous.clone());
        } else {
            store.delete("preferences");
        }
    };
    if let Err(e) = store.save() {
        restore();
        return Err(error(format!(
            "Could not save audio preferences; nothing applied: {e}"
        )));
    }
    if let Some(session) = &session
        && let Err(e) = session.configure(config).await
    {
        restore();
        store.save().map_err(|save| {
            error(format!(
                "Audio update failed: {e}; restoring saved preferences also failed: {save}"
            ))
        })?;
        return Err(error(e));
    }
    let _ = app.emit("ss://audio-preferences", preferences);
    Ok(())
}
#[tauri::command]
pub async fn audio_level(state: State<'_, AppState>) -> Result<f32, ApiError> {
    Ok(state
        .voice
        .lock()
        .await
        .as_ref()
        .map_or(-96.0, |v| v.session.input_level()))
}
#[tauri::command]
pub async fn stop_audio_test(state: State<'_, AppState>) -> Result<(), ApiError> {
    if let Some(stop) = state.audio_test.lock().await.as_ref() {
        stop.store(true, Ordering::Release);
    }
    Ok(())
}
#[tauri::command]
pub async fn test_audio(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    preferences: AudioPreferences,
    kind: String,
) -> Result<f32, ApiError> {
    let stop = Arc::new(AtomicBool::new(false));
    {
        let _op = state.operations.lock().await;
        if state.voice.lock().await.is_some() {
            return Err(error("Leave voice before running a local device test"));
        }
        let mut test = state.audio_test.lock().await;
        if test.is_some() {
            return Err(error("An audio test is already running"));
        }
        *test = Some(Arc::clone(&stop));
    }
    let target = app.clone();
    let result =
        tauri::async_runtime::spawn_blocking(move || preview(&target, &preferences, &kind, &stop))
            .await
            .map_err(error);
    *state.audio_test.lock().await = None;
    result?
}
fn preview(
    app: &tauri::AppHandle,
    preferences: &AudioPreferences,
    kind: &str,
    stop: &AtomicBool,
) -> Result<f32, ApiError> {
    if !["mic", "output", "calibrate"].contains(&kind) {
        return Err(error("Unknown audio test"));
    }
    let config = preferences.config()?;
    let manager = DeviceManager::new();
    let mut capture = if kind == "output" {
        None
    } else {
        Some(
            manager
                .open_capture(
                    config.input_device.as_ref(),
                    GraphConfig::MONO.with_input(config.input_channel),
                )
                .map_err(error)?,
        )
    };
    let mut playback = if kind == "calibrate" {
        None
    } else {
        Some(
            manager
                .open_playback(config.output_device.as_ref(), GraphConfig::STEREO)
                .map_err(error)?,
        )
    };
    let start = Instant::now();
    let mut delay = std::collections::VecDeque::from(vec![0.0_f32; 48_000]);
    let mut levels = Vec::new();
    let mut frame = Vec::with_capacity(480);
    let mut phase = 0.0_f32;
    let duration = Duration::from_secs(if kind == "calibrate" {
        2
    } else if kind == "output" {
        1
    } else {
        10
    });
    while start.elapsed() < duration && !stop.load(Ordering::Acquire) {
        if let Some((_, consumer)) = &mut capture {
            while frame.len() < 480 {
                match consumer.pop() {
                    Ok(s) => frame.push(s),
                    Err(_) => break,
                }
            }
            if frame.len() == 480 {
                let db = (10.0
                    * (frame.iter().map(|s| s * s).sum::<f32>() / 480.0)
                        .max(1e-10)
                        .log10())
                .clamp(-96.0, 0.0);
                levels.push(db);
                let _ = app.emit("ss://audio-level", db);
                if let Some((_, producer)) = &mut playback {
                    for sample in &frame {
                        delay.push_back(*sample);
                        let sample = delay.pop_front().unwrap_or_default() * config.master_gain;
                        let _ = producer.push(sample.clamp(-1.0, 1.0));
                        let _ = producer.push(sample.clamp(-1.0, 1.0));
                    }
                }
                frame.clear();
            }
        } else if let Some((_, producer)) = &mut playback {
            for _ in 0..480 {
                let sample = phase.sin() * 0.15 * config.master_gain * config.cue_gain;
                phase += 440.0 * std::f32::consts::TAU / 48_000.0;
                let _ = producer.push(sample);
                let _ = producer.push(sample);
            }
        }
        std::thread::sleep(Duration::from_millis(if kind == "output" { 10 } else { 2 }));
    }
    if stop.load(Ordering::Acquire) {
        return Err(error("Audio test stopped"));
    }
    if kind == "calibrate" && levels.len() < 100 {
        return Err(error("Not enough microphone samples to calibrate"));
    }
    levels.sort_by(f32::total_cmp);
    Ok((levels.get(levels.len() / 2).copied().unwrap_or(-52.0) + 12.0).clamp(-96.0, 0.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stored_open_mic_becomes_voice_activation_before_join() {
        let (mut prefs, notice) = decode(Some(serde_json::json!({
            "mode":"open", "binding":"KeyV", "threshold":-31, "input":"usb", "master":85
        })))
        .unwrap();
        assert!(notice);
        assert_eq!(prefs.mode, "vad");
        assert_eq!(prefs.binding, "KeyV");
        assert_eq!(prefs.input.as_deref(), Some("usb"));
        assert_eq!(prefs.master, 85);
        assert!((prefs.threshold + 31.).abs() < f32::EPSILON);
        prefs.input = None;
        assert!(matches!(
            prefs.config().unwrap().gate,
            TalkGate::VoiceActivation(_)
        ));
        assert!(
            !decode(Some(serde_json::to_value(&prefs).unwrap()))
                .unwrap()
                .1
        );
        assert!(
            AudioPreferences {
                mode: "open".into(),
                ..prefs
            }
            .config()
            .is_err()
        );
    }
    #[test]
    fn removing_the_last_key_requires_another_binding_or_voice_activation() {
        let mut prefs = AudioPreferences::default();
        assert!(prefs.needs_global_ptt());
        prefs.binding = "Mouse4".into();
        assert!(!prefs.needs_global_ptt());
        prefs.binding.clear();
        assert!(prefs.needs_global_ptt());
        prefs.mode = "vad".into();
        assert!(!prefs.needs_global_ptt());
    }
    #[test]
    fn new_install_and_unknown_versions_do_not_enable_automatic_transmission() {
        let (prefs, notice) = decode(None).unwrap();
        assert!(!notice);
        assert_eq!(prefs.mode, "ptt");
        assert_eq!(prefs.binding, "");
        let (future, notice) =
            decode(Some(serde_json::json!({"version":2, "mode":"open"}))).unwrap();
        assert!(!notice);
        assert!(future.config().is_err());
    }
    #[test]
    fn defaults_and_old_records_leave_processing_off() {
        let old: AudioPreferences =
            serde_json::from_value(serde_json::json!({"master":75})).unwrap();
        assert_eq!(old.master, 75);
        assert_eq!(old.mode, "ptt");
        assert!(!old.echo && !old.gain && !old.apple);
        assert_eq!(old.noise, "off");
        assert_eq!(old.release_ms, 150);
        assert_eq!(old.input_channel, 1);
    }
    #[test]
    fn the_input_channel_reaches_the_device_layer() {
        let mut p = AudioPreferences::default();
        assert_eq!(p.config().unwrap().input_channel, CaptureChannel::Index(0));
        p.input_channel = 2;
        assert_eq!(p.config().unwrap().input_channel, CaptureChannel::Index(1));
        p.input_channel = 0;
        assert_eq!(p.config().unwrap().input_channel, CaptureChannel::Average);
        p.input_channel = 65;
        assert!(p.config().is_err());
    }
    #[test]
    fn the_device_list_carries_each_input_count() {
        let device = AudioDevice::from(DeviceInfo {
            id: ss_audio::device::DeviceId::new("coreaudio:interface"),
            name: "Interface".into(),
            input: true,
            output: true,
            input_channels: Some(8),
        });
        assert_eq!(
            serde_json::to_value(&device).unwrap(),
            serde_json::json!({
                "id": "coreaudio:interface",
                "name": "Interface",
                "input": true,
                "output": true,
                "inputChannels": 8,
            })
        );
    }
    #[test]
    fn invalid_ranges_and_unknown_versions_fail_before_devices_open() {
        let mut p = AudioPreferences {
            master: 201,
            ..Default::default()
        };
        assert!(p.config().is_err());
        p.master = 100;
        p.threshold = f32::NAN;
        assert!(p.config().is_err());
        p.threshold = -40.0;
        p.jitter_min = 190;
        p.jitter_max = 30;
        assert!(p.config().is_err());
        p.jitter_min = 20;
        p.version = 99;
        assert!(p.config().is_err());
    }
}
