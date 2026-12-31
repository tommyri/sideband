use crate::notifications::Preferences;
use ss_audio::mixer::StereoFrame;
use std::{sync::Arc, time::Duration};

/// Explicit local previews bypass individual switches, but never Do not disturb.
pub(super) const PREVIEW: u16 = 1 << 15;

/// The worker reads this mask without locking. A message is already checked
/// against its own server, which can differ from the active voice server.
pub(super) fn mask(prefs: &Preferences, server: &str) -> u16 {
    if prefs.dnd {
        return 0;
    }
    let voice_enabled = prefs.sounds(server);
    let mut mask = PREVIEW;
    for cue in Cue::ALL {
        // Also a removal, which can come from another server.
        let checked = matches!(
            cue,
            Cue::DirectMessage | Cue::Mention | Cue::ChannelMessage | Cue::Kicked | Cue::Banned
        );
        if (checked || voice_enabled) && !prefs.disabled_sounds.contains(&cue) {
            mask |= cue.bit();
        }
    }
    mask
}

/// UI sound injected before master gain and limiting.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "camelCase")]
pub enum Cue {
    /// Joined voice.
    Join,
    /// Left voice.
    Leave,
    /// A channel message without a mention.
    ChannelMessage,
    /// A channel mention.
    Mention,
    /// A direct message.
    DirectMessage,
    /// Self-deafened.
    Deafen,
    /// Connection interrupted.
    Lost,
    /// Connection restored.
    Restored,
    /// Self-muted.
    Mute,
    /// Self-unmuted.
    Unmute,
    /// A moderator moved the user to another room.
    Moved,
    /// Kicked from a server.
    Kicked,
    /// Banned from a server.
    Banned,
}

impl Cue {
    /// Every sound, in the order of the settings page.
    pub const ALL: [Self; 13] = [
        Self::DirectMessage,
        Self::Mention,
        Self::ChannelMessage,
        Self::Join,
        Self::Leave,
        Self::Mute,
        Self::Unmute,
        Self::Deafen,
        Self::Moved,
        Self::Lost,
        Self::Restored,
        Self::Kicked,
        Self::Banned,
    ];

    // The mask is local to the worker. Only the names are persisted.
    pub(super) const fn bit(self) -> u16 {
        1 << (self as u8)
    }

    // Original Wood sounds. Mono 48 kHz signed 16-bit little-endian PCM.
    fn samples(self) -> &'static [u8] {
        match self {
            Self::DirectMessage => include_bytes!("wood/direct-message.pcm"),
            Self::Mention => include_bytes!("wood/mention.pcm"),
            Self::ChannelMessage => include_bytes!("wood/channel-message.pcm"),
            Self::Join => include_bytes!("wood/join.pcm"),
            Self::Leave => include_bytes!("wood/leave.pcm"),
            Self::Mute => include_bytes!("wood/mute.pcm"),
            Self::Unmute => include_bytes!("wood/unmute.pcm"),
            Self::Deafen => include_bytes!("wood/deafen.pcm"),
            Self::Lost => include_bytes!("wood/lost.pcm"),
            Self::Restored => include_bytes!("wood/restored.pcm"),
            Self::Moved => include_bytes!("wood/moved.pcm"),
            Self::Kicked => include_bytes!("wood/kicked.pcm"),
            Self::Banned => include_bytes!("wood/banned.pcm"),
        }
    }

    /// The Wood sound.
    pub fn clip(self) -> Clip {
        Clip(Samples::Wood(self.samples().as_chunks().0))
    }
}

/// 10 ms of mono 48 kHz signed 16-bit little-endian PCM.
pub(crate) type Chunk = [u8; 960];

#[derive(Clone)]
enum Samples {
    Wood(&'static [Chunk]),
    Pack(Arc<[Chunk]>),
}

/// One sound, ready to play. Clones share the samples.
#[derive(Clone)]
pub struct Clip(Samples);

impl Clip {
    /// A sound from mono 48 kHz signed 16-bit little-endian PCM. A part of a
    /// frame at the end is left out.
    pub fn from_pcm(pcm: &[u8]) -> Self {
        Self(Samples::Pack(pcm.as_chunks().0.into()))
    }

    fn chunks(&self) -> &[Chunk] {
        match &self.0 {
            Samples::Wood(chunks) => chunks,
            Samples::Pack(chunks) => chunks,
        }
    }

    /// What [`Self::from_pcm`] reads.
    pub fn pcm(&self) -> &[u8] {
        self.chunks().as_flattened()
    }

    /// The mixer and output-only player both consume 10 ms stereo frames.
    pub fn frames(&self) -> impl ExactSizeIterator<Item = StereoFrame> + '_ {
        self.chunks().iter().map(stereo)
    }

    /// Length of the sound, excluding the output device's buffering.
    pub fn duration(&self) -> Duration {
        Duration::from_millis(self.chunks().len() as u64 * 10)
    }

    pub(super) fn playback(self, enabled_by: u16) -> Playback {
        Playback {
            enabled_by,
            clip: self,
            next: 0,
            ending: false,
        }
    }
}

impl std::fmt::Debug for Clip {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Clip({:?})", self.duration())
    }
}

/// A place in a sound. Never decode or synthesize on the worker.
pub(super) struct Playback {
    pub enabled_by: u16,
    clip: Clip,
    next: usize,
    ending: bool,
}

impl Playback {
    pub fn remaining(&self) -> usize {
        self.clip.chunks().len() - self.next
    }

    pub fn next_frame(&mut self) -> Option<StereoFrame> {
        let mut frame = self.clip.chunks().get(self.next).map(stereo)?;
        self.next += 1;
        if self.ending {
            fade_out(&mut frame);
            self.next = self.clip.chunks().len();
        }
        Some(frame)
    }

    /// End with the next frame.
    pub fn end(&mut self) {
        self.ending = true;
    }
}

/// End at zero, so that stopping doesn't click.
pub fn fade_out(frame: &mut StereoFrame) {
    let mut gain = 1.0_f32;
    for pair in frame.as_chunks_mut::<2>().0 {
        gain = (gain - 1.0 / 480.0).max(0.0);
        *pair = pair.map(|sample| sample * gain);
    }
}

pub(super) fn stereo(chunk: &[u8; 960]) -> StereoFrame {
    let mut frame = [0.0; 960];
    for (sample, pair) in chunk
        .as_chunks::<2>()
        .0
        .iter()
        .zip(frame.as_chunks_mut::<2>().0)
    {
        *pair = [f32::from(i16::from_le_bytes(*sample)) / 32768.0; 2];
    }
    frame
}

#[cfg(test)]
mod tests {
    use super::{Cue, PREVIEW, Preferences, mask};

    #[test]
    fn quiet_modes_and_switches_apply_independently() {
        let mut prefs = Preferences::default();
        let all = mask(&prefs, "voice");
        for cue in Cue::ALL {
            assert_ne!(all & cue.bit(), 0);
            prefs.disabled_sounds.insert(cue);
            assert_eq!(mask(&prefs, "voice"), all & !cue.bit());
            assert!(!prefs.plays("other", cue));
            prefs.disabled_sounds.clear();
        }
        prefs.muted_servers.insert("voice".into());
        assert_eq!(
            mask(&prefs, "voice"),
            PREVIEW
                | Cue::DirectMessage.bit()
                | Cue::Mention.bit()
                | Cue::ChannelMessage.bit()
                | Cue::Kicked.bit()
                | Cue::Banned.bit()
        );
        assert!(prefs.plays("other", Cue::DirectMessage));
        assert!(!prefs.plays("voice", Cue::DirectMessage));
        assert_eq!(mask(&prefs, "other"), all);
        prefs.dnd = true;
        assert_eq!(mask(&prefs, "other"), 0);
    }

    #[test]
    fn wood_has_one_distinct_click_free_clip_per_event() {
        let mut sounds = std::collections::BTreeSet::new();
        let mut flags = 0;
        for cue in Cue::ALL {
            assert!(sounds.insert(cue.samples()));
            assert_eq!(flags & cue.bit(), 0);
            flags |= cue.bit();
            assert!((1..=18).contains(&cue.clip().frames().len()));
            assert_eq!(cue.samples().len() % 960, 0);
            let mut peak = 0f32;
            let frames = cue.clip().frames().collect::<Vec<_>>();
            assert!(frames[0][0].abs() < f32::EPSILON);
            assert!(frames.last().unwrap()[959].abs() < f32::EPSILON);
            for frame in frames {
                for [l, r] in frame.as_chunks::<2>().0 {
                    assert_eq!(l.to_bits(), r.to_bits());
                    peak = peak.max(l.abs());
                }
            }
            assert!((0.05..0.15).contains(&peak), "{cue:?}: {peak}");
        }
    }
}
