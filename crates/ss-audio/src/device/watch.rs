//! Device inventory diffs. The poll thread turns these into events. Tests
//! cover unplug and replug without a hardware device.

use std::fmt;

/// Capture or playback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    /// Microphone, or another input device.
    Capture,
    /// Speaker, or another output device.
    Playback,
}

/// Stable id from `cpal`, serialized as `host:device`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DeviceId(String);

impl DeviceId {
    /// Wrap a `host:device` string, as stored in settings. Opening a device
    /// that no longer exists fails with [`super::Error::NoDevice`].
    #[must_use]
    pub fn new(raw: impl Into<String>) -> Self {
        Self(raw.into())
    }

    /// The `host:device` string `cpal` uses for this device.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for DeviceId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// One enumerated device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    /// Stable id.
    pub id: DeviceId,
    /// Name shown in a device picker.
    pub name: String,
    /// The device can capture.
    pub input: bool,
    /// The device can play.
    pub output: bool,
    /// How many inputs a capture stream on this device can take. The most
    /// channels any of its input configs offers, or two for a plug-in that
    /// converts any layout (ALSA `plug`, `default`).
    ///
    /// Only the device list ([`super::DeviceManager::devices`],
    /// [`super::DeviceManager::available_devices`]) reads it. `None` when the
    /// device cannot capture, the host lists no input config (an ALSA device
    /// another program holds), or the entry came from the hot-plug poll,
    /// which does not query configs every 500 ms.
    pub input_channels: Option<u16>,
}

/// Stored microphone permission for this process. See [`super::microphone_access`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MicrophoneAccess {
    /// The user allowed the microphone.
    Granted,
    /// The user, or a device-management policy, refused it.
    Denied,
    /// Nobody has been asked yet. Opening capture shows the system prompt
    /// when the app bundle declares a usage description.
    Undetermined,
    /// The platform has no readable decision.
    Unknown,
}

/// Something the settings screen or the voice session should react to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceEvent {
    /// A device appeared.
    Added(DeviceInfo),
    /// A device disappeared from the inventory.
    Removed(DeviceId),
    /// The host's default device changed.
    DefaultChanged {
        /// Which direction changed.
        direction: Direction,
        /// The new default, or `None` when that direction has no device.
        id: Option<DeviceId>,
    },
    /// The open stream's device is gone. Drop the stream and open another.
    Lost {
        /// Which open stream died.
        direction: Direction,
        /// The device that was open.
        id: DeviceId,
    },
    /// The open capture stream has delivered nothing but digital zeros for
    /// the first second after it opened. Reported once per stream.
    ///
    /// A real microphone always has a noise floor. On macOS this is how a
    /// denied permission, or an app bundle without
    /// `NSMicrophoneUsageDescription`, looks: CoreAudio runs the stream and
    /// zeroes it. A virtual device with nothing playing into it, or a
    /// hardware mute, looks the same; `access` tells them apart.
    SilentInput {
        /// The capture device.
        id: DeviceId,
        /// The stored permission when the silence was noticed.
        access: MicrophoneAccess,
    },
    /// The capture device is on an 8 or 16 kHz hands-free path.
    LowQualityInput {
        /// The device that was opened.
        id: DeviceId,
        /// The rate the stream actually opened at.
        sample_rate: u32,
    },
    /// The open capture stream delivers sound. Sent once per stream. It ends
    /// [`Self::SilentInput`], and [`Self::LowQualityInput`] about an earlier
    /// stream unless `low_quality` is set.
    InputHeard {
        /// The capture device.
        id: DeviceId,
        /// This stream is on a hands-free path itself.
        low_quality: bool,
    },
}

impl DeviceEvent {
    /// `true` when a stream open in `direction` on `open` should be dropped
    /// and opened again.
    ///
    /// That is the case when its device is lost, or when the host default
    /// moved to another device and the stream was opened on the default
    /// (`follows_default`, an `id` of `None` at open). CoreAudio's
    /// default-output unit follows a new default by itself, but capture stays
    /// on the device it opened, so an AirPods connect needs this reopen.
    #[must_use]
    pub fn requires_reopen(
        &self,
        direction: Direction,
        open: &DeviceId,
        follows_default: bool,
    ) -> bool {
        match self {
            Self::Lost {
                direction: lost,
                id,
            } => *lost == direction && id == open,
            Self::DefaultChanged {
                direction: changed,
                id: Some(id),
            } => follows_default && *changed == direction && id != open,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Defaults {
    pub(crate) input: Option<DeviceId>,
    pub(crate) output: Option<DeviceId>,
}

/// `true` when a capture rate, or a hands-free name at a narrow rate, cannot
/// carry fullband speech.
pub(crate) fn is_low_quality_input(name: &str, sample_rate: u32) -> bool {
    if matches!(sample_rate, 8_000 | 16_000) {
        return true;
    }
    if sample_rate > 16_000 {
        return false;
    }
    let lowered = name.to_ascii_lowercase();
    lowered.contains("hands-free") || lowered.contains("handsfree") || lowered.contains("hfp")
}

pub(crate) fn diff_devices(
    previous: &[DeviceInfo],
    current: &[DeviceInfo],
    previous_defaults: &Defaults,
    current_defaults: &Defaults,
    active_capture: Option<&DeviceId>,
    active_playback: Option<&DeviceId>,
) -> Vec<DeviceEvent> {
    let mut events = Vec::new();
    for device in current {
        if !previous.iter().any(|earlier| earlier.id == device.id) {
            events.push(DeviceEvent::Added(device.clone()));
        }
    }
    for device in previous {
        if current.iter().any(|later| later.id == device.id) {
            continue;
        }
        if active_capture == Some(&device.id) {
            events.push(DeviceEvent::Lost {
                direction: Direction::Capture,
                id: device.id.clone(),
            });
        }
        if active_playback == Some(&device.id) {
            events.push(DeviceEvent::Lost {
                direction: Direction::Playback,
                id: device.id.clone(),
            });
        }
        events.push(DeviceEvent::Removed(device.id.clone()));
    }
    if previous_defaults.input != current_defaults.input {
        events.push(DeviceEvent::DefaultChanged {
            direction: Direction::Capture,
            id: current_defaults.input.clone(),
        });
    }
    if previous_defaults.output != current_defaults.output {
        events.push(DeviceEvent::DefaultChanged {
            direction: Direction::Playback,
            id: current_defaults.output.clone(),
        });
    }
    events
}

#[cfg(test)]
mod tests {
    use super::{
        Defaults, DeviceEvent, DeviceId, DeviceInfo, Direction, diff_devices, is_low_quality_input,
    };

    fn device(id: &str) -> DeviceInfo {
        DeviceInfo {
            id: DeviceId::new(id),
            name: id.to_owned(),
            input: true,
            output: false,
            input_channels: Some(1),
        }
    }

    #[test]
    fn unplug_emits_lost_and_replug_emits_added() {
        let mic = device("coreaudio:mic");
        let active = mic.id.clone();
        let defaults = Defaults {
            input: Some(active.clone()),
            output: None,
        };
        let none = Defaults {
            input: None,
            output: None,
        };
        let removed = diff_devices(
            std::slice::from_ref(&mic),
            &[],
            &defaults,
            &none,
            Some(&active),
            None,
        );
        assert!(removed.iter().any(|event| matches!(
            event,
            DeviceEvent::Lost {
                direction: Direction::Capture,
                id,
            } if id == &active
        )));
        assert!(
            removed
                .iter()
                .any(|event| matches!(event, DeviceEvent::Removed(id) if id == &active))
        );
        let returned = diff_devices(&[], &[mic], &none, &defaults, None, None);
        assert!(
            returned
                .iter()
                .any(|event| matches!(event, DeviceEvent::Added(_)))
        );
        assert!(returned.iter().any(|event| matches!(
            event,
            DeviceEvent::DefaultChanged {
                direction: Direction::Capture,
                id: Some(_),
            }
        )));
    }

    #[test]
    fn a_new_default_reopens_only_streams_that_follow_the_default() {
        let builtin = DeviceId::new("coreaudio:BuiltInMicrophoneDevice");
        let airpods = DeviceId::new("coreaudio:airpods");
        let changed = DeviceEvent::DefaultChanged {
            direction: Direction::Capture,
            id: Some(airpods.clone()),
        };
        assert!(changed.requires_reopen(Direction::Capture, &builtin, true));
        assert!(!changed.requires_reopen(Direction::Capture, &builtin, false));
        assert!(!changed.requires_reopen(Direction::Playback, &builtin, true));
        assert!(!changed.requires_reopen(Direction::Capture, &airpods, true));
        let none = DeviceEvent::DefaultChanged {
            direction: Direction::Capture,
            id: None,
        };
        assert!(!none.requires_reopen(Direction::Capture, &builtin, true));
    }

    #[test]
    fn a_lost_device_reopens_its_own_stream() {
        let airpods = DeviceId::new("coreaudio:airpods");
        let builtin = DeviceId::new("coreaudio:BuiltInSpeakerDevice");
        let lost = DeviceEvent::Lost {
            direction: Direction::Playback,
            id: airpods.clone(),
        };
        assert!(lost.requires_reopen(Direction::Playback, &airpods, false));
        assert!(!lost.requires_reopen(Direction::Playback, &builtin, true));
        assert!(!lost.requires_reopen(Direction::Capture, &airpods, true));
        assert!(!DeviceEvent::Removed(airpods.clone()).requires_reopen(
            Direction::Playback,
            &airpods,
            true
        ));
    }

    #[test]
    fn airpods_connect_then_disconnect_reopens_capture_twice() {
        // Inventory snapshots as CoreAudio reports them: AirPods appear and
        // become the default input, then disappear and the default returns.
        let builtin = device("coreaudio:BuiltInMicrophoneDevice");
        let airpods = device("coreaudio:airpods");
        let on_builtin = Defaults {
            input: Some(builtin.id.clone()),
            output: None,
        };
        let on_airpods = Defaults {
            input: Some(airpods.id.clone()),
            output: None,
        };
        let before = [builtin.clone()];
        let both = [builtin.clone(), airpods.clone()];

        let connect = diff_devices(
            &before,
            &both,
            &on_builtin,
            &on_airpods,
            Some(&builtin.id),
            None,
        );
        assert!(connect.iter().any(|event| event.requires_reopen(
            Direction::Capture,
            &builtin.id,
            true
        )));

        let disconnect = diff_devices(
            &both,
            &before,
            &on_airpods,
            &on_builtin,
            Some(&airpods.id),
            None,
        );
        assert!(disconnect.iter().any(|event| matches!(
            event,
            DeviceEvent::Lost {
                direction: Direction::Capture,
                ..
            }
        )));
        assert!(disconnect.iter().any(|event| event.requires_reopen(
            Direction::Capture,
            &airpods.id,
            true
        )));
    }

    #[test]
    fn hands_free_rates_are_low_quality() {
        assert!(is_low_quality_input("Built-in Microphone", 16_000));
        assert!(is_low_quality_input("Headset Hands-Free", 8_000));
        assert!(!is_low_quality_input("Headset Hands-Free", 48_000));
        assert!(!is_low_quality_input("Built-in Microphone", 48_000));
    }
}
