//! Local sound from watched screens. The voice worker is the only device
//! producer. Moving the picture does not move the decoder or start a new one.
use super::{AudioClock, app_audio};
use ss_audio::mixer::{Mixer, StereoFrame};
use std::time::Duration;

/// Local preferences for one subscription. These never travel to the server.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareMix {
    /// Linear gain in percent. Muting leaves this value unchanged.
    pub volume: u8,
    /// Silence this share alone.
    pub muted: bool,
    /// Gently lower app sound during conversation.
    pub lower_during_speech: bool,
}

impl ShareMix {
    pub(super) const fn new(first: bool) -> Self {
        Self {
            volume: 50,
            muted: !first,
            lower_during_speech: false,
        }
    }

    pub(super) const fn silent(self) -> bool {
        self.muted || self.volume == 0
    }
}

// Each step is one 10 ms worker quantum. Keep brief gaps between syllables
// quiet, and use a longer release than attack. Never alter the saved gain.
#[derive(Default)]
struct Attenuation {
    amount: f32,
    hold: u8,
}

impl Attenuation {
    fn gain(&mut self, speaking: bool) -> f32 {
        if speaking {
            self.hold = 20;
        }
        if self.hold > 0 {
            self.hold -= 1;
            self.amount = (self.amount + 0.1).min(0.5);
        } else {
            self.amount = (self.amount - 0.0125).max(0.0);
        }
        1.0 - self.amount
    }
}

#[derive(Default)]
pub(super) struct Sound {
    pub route: u32,
    pub decoder: Option<Box<app_audio::Playout>>,
    pub mix: Option<ShareMix>,
    pub focus: Option<bool>,
    pub manual_mute: bool,
    pub clock: Option<AudioClock>,
    attenuation: Attenuation,
}

impl Sound {
    pub fn clear(&mut self) {
        self.decoder = None;
        self.clock = None;
        self.attenuation = Attenuation::default();
    }

    pub fn add(
        &mut self,
        mixer: &mut Mixer,
        samples: &StereoFrame,
        speaking: bool,
        clock: AudioClock,
        ahead: Duration,
    ) {
        let Some(mix) = self.mix else { return };
        let gain = if mix.lower_during_speech {
            self.attenuation.gain(speaking)
        } else {
            self.attenuation = Attenuation::default();
            1.0
        };
        let _ = mixer.add_track(samples, gain * f32::from(mix.volume) / 100.0);
        // Video wants the sample being heard now. This quantum is still
        // behind the output ring, the resampler and the device buffer.
        let queued = clock.after(ahead).wrapping_sub(clock.timestamp);
        self.clock = Some(AudioClock {
            timestamp: clock.timestamp.wrapping_sub(queued),
            at: clock.at,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn optional_attenuation_holds_across_syllables_then_recovers() {
        let mut envelope = Attenuation::default();
        for _ in 0..5 {
            envelope.gain(true);
        }
        assert!((envelope.gain(false) - 0.5).abs() < 0.001);
        for _ in 0..14 {
            assert!((envelope.gain(false) - 0.5).abs() < 0.001);
        }
        for _ in 0..50 {
            envelope.gain(false);
        }
        assert!((envelope.gain(false) - 1.0).abs() < 0.001);
    }

    #[test]
    fn app_sound_preserves_stereo_applies_master_once_and_aligns_to_playback() {
        let mut mixer = Mixer::new();
        mixer.set_master_gain(0.5).unwrap();
        let mut sound = Sound {
            mix: Some(ShareMix::new(true)),
            ..Sound::default()
        };
        let samples = std::array::from_fn(|i| if i % 2 == 0 { 0.4 } else { -0.2 });
        let clock = AudioClock {
            timestamp: 20,
            at: Instant::now(),
        };
        let ahead = Duration::from_millis(25);
        sound.add(&mut mixer, &samples, true, clock, ahead);
        let output = mixer.finish();
        assert!((output[0] - 0.1).abs() < 0.001);
        assert!((output[1] + 0.05).abs() < 0.001);
        assert_eq!(sound.clock.unwrap().after(ahead), clock.timestamp);
        let mix = ShareMix {
            lower_during_speech: true,
            ..ShareMix::new(true)
        };
        sound.mix = Some(mix);
        for _ in 0..5 {
            sound.add(&mut mixer, &samples, true, clock, ahead);
            mixer.finish();
        }
        // Do not attenuate the voice already in the mixer.
        mixer.add_track(&[0.2; 960], 1.0).unwrap();
        sound.add(&mut mixer, &samples, true, clock, ahead);
        assert!((mixer.finish()[0] - 0.15).abs() < 0.001);
        sound.clear();
        assert_eq!(sound.mix, Some(mix));
        assert!(sound.clock.is_none());
    }
}
