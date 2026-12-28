//! Thread-confined native decoding and wrap-safe video scheduling.
use crate::{Error, Frame};
use bytes::Bytes;
use moq_video::decode::{Backend, Config, Decoder};
use std::time::{Duration, Instant};

/// One decoder owned, used and dropped on the viewer thread.
pub struct VideoDecoder {
    catalog: hang::catalog::VideoConfig,
    config: Config,
    decoder: Decoder,
}
impl VideoDecoder {
    /// Open H.264 with native output (hardware preferred, software fallback).
    pub fn open(name: &str, description: Bytes, software: bool) -> Result<Self, Error> {
        let codec: hang::catalog::VideoCodec = name
            .parse()
            .map_err(|_| moq_video::Error::UnsupportedCodec(name.into()))?;
        let mut catalog = hang::catalog::VideoConfig::new(codec);
        catalog.description = (!description.is_empty()).then_some(description);
        let mut config = Config::new();
        // Copy pictures the renderer can't use once, here, not on every redraw.
        #[cfg(feature = "render")]
        {
            config.output = moq_video::Output::Render;
        }
        if software {
            config.backend = Backend::Software;
        }
        let decoder = Decoder::new(&catalog, &config)?;
        Ok(Self {
            catalog,
            config,
            decoder,
        })
    }
    /// Selected backend for diagnostics.
    pub fn backend(&self) -> &str {
        self.decoder.name()
    }
    /// Reset reference pictures. The next accepted picture must be a keyframe.
    pub fn reset(&mut self) -> Result<(), Error> {
        self.decoder = Decoder::new(&self.catalog, &self.config)?;
        Ok(())
    }
    /// Recover from a hardware decode failure through the software backend.
    pub fn recover(&mut self) -> Result<(), Error> {
        self.config.backend = Backend::Software;
        self.reset()
    }
    /// Drain the disposable verification decoder if it buffers the only picture.
    #[cfg(feature = "capture")]
    pub(crate) fn decode_keyframe(
        &mut self,
        bytes: &Bytes,
        timestamp: u32,
    ) -> Result<Vec<Frame>, Error> {
        let pictures = self.decode(bytes, timestamp, true)?;
        if pictures.is_empty() {
            self.decoder.flush()?;
            return self.receive();
        }
        Ok(pictures)
    }
    /// Decode a complete access unit; no transport or extra queue is hidden here.
    pub fn decode(
        &mut self,
        bytes: &Bytes,
        timestamp: u32,
        keyframe: bool,
    ) -> Result<Vec<Frame>, Error> {
        let time = moq_net::Timestamp::from_micros(u64::from(timestamp) * 1_000_000 / 48_000)
            .expect("u32 timestamp fits");
        let bytes = if keyframe {
            crate::h264::in_decode_order(bytes)
        } else {
            bytes.clone()
        };
        self.decoder.decode(&bytes, time, keyframe)?;
        self.receive()
    }
    fn receive(&mut self) -> Result<Vec<Frame>, Error> {
        let mut pictures = Vec::new();
        while let Some(picture) = self.decoder.receive()? {
            pictures.push(picture);
        }
        Ok(pictures)
    }
}
/// Signed distance on the wrapping 48 kHz timestamp base (less than half a cycle).
#[must_use]
pub const fn delta(video: u32, audio: u32) -> i32 {
    video.wrapping_sub(audio).cast_signed()
}
/// Whether to present, wait briefly, or discard an obsolete picture.
#[derive(Debug, PartialEq, Eq)]
pub enum Timing {
    Present,
    Wait(Duration),
    Drop,
}
/// Schedule against an actual audio render sample when available. Without audio,
/// preserve sender cadence relative to the first arriving frame, never wall time.
#[derive(Default)]
pub struct Playout {
    anchor: Option<(u32, Instant)>,
    late_since: Option<Instant>,
}
impl Playout {
    /// Maximum time to wait for the other track to catch up.
    pub const SYNC_WINDOW: Duration = Duration::from_millis(60);

    /// Forget a previous timeline after a stall or rendition change.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    /// Follow the audio clock while the viewer can still catch up.
    pub fn timing(&mut self, timestamp: u32, now: Instant, audio: Option<u32>) -> Timing {
        let reference = if let Some(position) = audio {
            // A subsequent mute or a stale audio clock needs a fresh video anchor.
            self.anchor = None;
            position
        } else {
            let (stamp, at) = *self.anchor.get_or_insert((timestamp, now));
            stamp.wrapping_add(
                u32::try_from(
                    (now.saturating_duration_since(at).as_micros() * 48 / 1000) % (1_u128 << 32),
                )
                .expect("modulo u32"),
            )
        };
        let skew = delta(timestamp, reference);
        if skew < -2880 {
            // 60 ms on the 48 kHz timeline
            // Drop isolated late pictures. When *all* pictures arrive late,
            // waiting can only increase their age. Let the viewer take the
            // newest fresh one until the clocks converge again.
            if audio.is_none() {
                self.anchor = None;
            }
            let since = *self.late_since.get_or_insert(now);
            return if now.duration_since(since) < Self::SYNC_WINDOW {
                Timing::Drop
            } else {
                Timing::Present
            };
        }
        self.late_since = None;
        if skew > 0 {
            Timing::Wait(
                Duration::from_micros(u64::from(skew.unsigned_abs()) * 1000 / 48)
                    .min(Self::SYNC_WINDOW),
            )
        } else {
            Timing::Present
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn late_recovery_ends_when_audio_catches_up_and_mute_reanchors_video() {
        let mut p = Playout::default();
        let start = Instant::now();
        let later = start + Duration::from_millis(80);
        assert_eq!(p.timing(0, start, None), Timing::Present);
        assert_eq!(p.timing(0, start, Some(4800)), Timing::Drop);
        assert_eq!(p.timing(3840, later, Some(8640)), Timing::Present);
        assert_eq!(p.timing(4800, later, Some(4800)), Timing::Present);
        // After recovery, reject an isolated obsolete picture again.
        assert_eq!(p.timing(4800, later, Some(9600)), Timing::Drop);
        assert_eq!(p.timing(48_000, later, None), Timing::Present);
        assert_eq!(
            p.timing(49_920, later, None),
            Timing::Wait(Duration::from_millis(40))
        );
    }
    #[test]
    fn scheduling_handles_wrap_lateness_audio_and_reset() {
        let now = Instant::now();
        let mut p = Playout::default();
        assert_eq!(delta(5, u32::MAX - 4), 10);
        assert_eq!(p.timing(0, now, None), Timing::Present);
        assert_eq!(
            p.timing(0, now + Duration::from_millis(100), None),
            Timing::Drop
        );
        assert_eq!(
            p.timing(4800, now, Some(0)),
            Timing::Wait(Duration::from_millis(60))
        );
        p.reset();
        assert_eq!(p.timing(99, now, None), Timing::Present);
    }
    // Needs the OpenH264 encoder; without `software` nothing can encode H.264 here.
    #[cfg(feature = "software")]
    #[test]
    fn software_roundtrip_recovers_after_decoder_reset() {
        use moq_video::{Size, Surface, encode};
        let mut cfg = encode::Config::new(64, 64, moq_video::FrameRate::new(30, 1).unwrap());
        cfg.backend = encode::Backend::Software;
        let mut encoder = encode::Encoder::new(&cfg).unwrap();
        let mut decoder = VideoDecoder::open("avc3.42001e", Bytes::new(), true).unwrap();
        for timestamp in [0, 4800] {
            encoder.cut().unwrap();
            decoder.reset().unwrap();
            assert!(
                decoder
                    .decode(&Bytes::from_static(&[0, 0, 1, 1]), timestamp, false)
                    .unwrap()
                    .is_empty()
            );
            let surface = Surface::rgba(&vec![128; 64 * 64 * 4], Size::new(64, 64)).unwrap();
            let frame = Frame::new(moq_net::Timestamp::ZERO, surface);
            encoder.encode(&frame).unwrap();
            let unit = encoder.receive().unwrap().unwrap();
            let pictures = decoder.decode(&unit.payload, timestamp, true).unwrap();
            assert!(!pictures.is_empty());
            assert_eq!(pictures[0].size(), Size::new(64, 64));
        }
    }
}
