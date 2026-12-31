//! Audio files that someone makes a pack from. They can be hours long, so a
//! file is read in pieces and only the chosen part is kept.

use std::io::{Read, Seek, SeekFrom};

use ss_audio::codec::FileDecoder;
use symphonia::core::{
    codecs::audio::{AudioDecoder, AudioDecoderOptions, well_known::CODEC_ID_OPUS},
    formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType, probe::Hint},
    io::{MediaSource, MediaSourceStream, MediaSourceStreamOptions},
    meta::MetadataOptions,
    packet::Packet,
    units::{Time, TimeBase},
};

use super::wav::{MAX_SECONDS, finish};
use crate::voice::Clip;

/// Longest file, in seconds. Six hours, and a little for one that is about that.
pub const LONGEST_FILE: f64 = 6.0 * 3600.0 + 60.0;
/// How many heights of the waveform a second has.
pub const PEAKS_PER_SECOND: u32 = 100;
/// A decoder needs what comes before a place to sound right there.
const RUN_UP: f64 = 0.2;

/// Why an audio file can't be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Unreadable {
    /// No kind of audio file that is known here, or a damaged one.
    #[error("Sideband can’t read this file. Try MP3 or WAV.")]
    Format,
    /// Longer than [`LONGEST_FILE`].
    #[error("This file is longer than 6 hours. Choose a shorter one.")]
    TooLong,
    /// Nothing to hear between the start and the end.
    #[error("There’s no sound in this part of the file.")]
    Empty,
}

/// An open file, at its start.
pub struct AudioFile {
    format: Box<dyn FormatReader>,
    decoder: Decoder,
    track: u32,
    base: TimeBase,
    length: Option<f64>,
}

enum Decoder {
    Known(Box<dyn AudioDecoder>),
    // Symphonia has none for Opus. Voice already brings one.
    Opus(Box<FileDecoder>),
}

/// The samples of one packet, mixed to mono.
struct Heard {
    /// Where it starts, in seconds.
    at: f64,
    rate: u32,
}

impl AudioFile {
    /// `name` helps to recognize the file. Reads its start, so call it off the
    /// async threads, as with all of this.
    pub fn open(
        source: impl Read + Seek + Send + Sync + 'static,
        bytes: u64,
        name: &str,
    ) -> Result<Self, Unreadable> {
        let mut hint = Hint::new();
        if let Some((_, extension)) = name.rsplit_once('.') {
            hint.with_extension(&extension.to_lowercase());
        }
        let source = MediaSourceStream::new(
            Box::new(Source(source, bytes)),
            MediaSourceStreamOptions::default(),
        );
        let format = symphonia::default::get_probe()
            .probe(
                &hint,
                source,
                FormatOptions::default(),
                MetadataOptions::default(),
            )
            .map_err(|_| Unreadable::Format)?;
        let track = format
            .default_track(TrackType::Audio)
            .ok_or(Unreadable::Format)?;
        let codec = track
            .codec_params
            .as_ref()
            .and_then(|codec| codec.audio())
            .ok_or(Unreadable::Format)?;
        let decoder = if codec.codec == CODEC_ID_OPUS {
            if codec.channels.as_ref().is_some_and(|c| c.count() > 2) {
                return Err(Unreadable::Format);
            }
            let decoder = FileDecoder::new().map_err(|_| Unreadable::Format)?;
            Decoder::Opus(Box::new(decoder))
        } else {
            let decoder = symphonia::default::get_codecs()
                .make_audio_decoder(codec, &AudioDecoderOptions::default())
                .map_err(|_| Unreadable::Format)?;
            Decoder::Known(decoder)
        };
        let base = track
            .time_base
            .or_else(|| TimeBase::try_from_recip(codec.sample_rate?))
            .ok_or(Unreadable::Format)?;
        #[allow(clippy::cast_precision_loss, reason = "hours, not ages")]
        let length = track
            .num_frames
            .zip(codec.sample_rate)
            .map(|(frames, rate)| frames as f64 / f64::from(rate));
        if length.is_some_and(|length| length > LONGEST_FILE) {
            return Err(Unreadable::TooLong);
        }
        let track = track.id;
        Ok(Self {
            format,
            decoder,
            track,
            base,
            length,
        })
    }

    /// Length in seconds, as the file has it. It can be missing or a guess.
    pub fn length(&self) -> Option<f64> {
        self.length
    }

    /// Reads the whole file and gives `each` the heights of its waveform, from
    /// 0 to 255, a few at a time. Returns the real length in seconds. A damaged
    /// end is left out.
    pub fn peaks(mut self, mut each: impl FnMut(&[u8])) -> Result<f64, Unreadable> {
        let mut mono = Vec::new();
        let mut heights = Vec::new();
        let (mut peak, mut filled, mut length) = (0.0_f32, 0, 0.0);
        while let Some(heard) = self.next(&mut mono) {
            let window = heard.rate.div_ceil(PEAKS_PER_SECOND).max(1);
            for sample in &mono {
                peak = peak.max(sample.abs());
                filled += 1;
                if filled >= window {
                    heights.push(height(peak));
                    (peak, filled) = (0.0, 0);
                }
            }
            #[allow(clippy::cast_precision_loss, reason = "one packet")]
            let seconds = mono.len() as f64 / f64::from(heard.rate);
            length += seconds;
            if length > LONGEST_FILE {
                return Err(Unreadable::TooLong);
            }
            each(&heights);
            heights.clear();
        }
        if filled > 0 {
            each(&[height(peak)]);
        }
        if length > 0.0 {
            Ok(length)
        } else {
            Err(Unreadable::Format)
        }
    }

    /// The sound from `start` to `end`, in seconds. At most five seconds.
    pub fn part(mut self, start: f64, end: f64) -> Result<Clip, Unreadable> {
        #[allow(clippy::cast_precision_loss, reason = "a few seconds")]
        let end = end.min(start + MAX_SECONDS as f64);
        let from = Time::try_from_secs_f64((start - RUN_UP).max(0.0)).ok_or(Unreadable::Empty)?;
        if start > RUN_UP {
            // Without a place to jump to, it reads on from the start.
            let _ = self.format.seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time: from,
                    track_id: Some(self.track),
                },
            );
            if let Decoder::Known(decoder) = &mut self.decoder {
                decoder.reset();
            }
        }
        let mut mono = Vec::new();
        let (mut samples, mut rate) = (Vec::new(), 0);
        while let Some(heard) = self.next(&mut mono) {
            if heard.at >= end {
                break;
            }
            // A stream that changes its rate halfway ends here.
            if rate != 0 && rate != heard.rate {
                break;
            }
            rate = heard.rate;
            let place = |time: f64| {
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "not negative, and within one packet"
                )]
                let index = ((time - heard.at).max(0.0) * f64::from(rate)).round() as usize;
                index.min(mono.len())
            };
            samples.extend(&mono[place(start)..place(end)]);
        }
        finish(samples, rate).ok_or(Unreadable::Empty)
    }

    /// Decodes one packet to `mono`. `None` at the end.
    fn next(&mut self, mono: &mut Vec<f32>) -> Option<Heard> {
        loop {
            // A file that was cut off ends with an error.
            let packet = self.format.next_packet().ok()??;
            if packet.track_id != self.track {
                continue;
            }
            if let Some(rate) = self.decoder.decode(&packet, mono) {
                let at = self
                    .base
                    .calc_time(packet.pts)
                    .map_or(0.0, |time| time.as_secs_f64());
                return Some(Heard { at, rate });
            }
        }
    }
}

impl Decoder {
    /// The rate of the samples. `None` for a damaged packet.
    fn decode(&mut self, packet: &Packet, mono: &mut Vec<f32>) -> Option<u32> {
        mono.clear();
        let (interleaved, channels, rate) = match self {
            Self::Opus(decoder) => (
                decoder.decode(&packet.data).ok()?.to_vec(),
                2,
                ss_audio::codec::SAMPLE_RATE,
            ),
            Self::Known(decoder) => {
                let sound = decoder.decode(packet).ok()?;
                let mut samples = vec![0.0; sound.samples_interleaved()];
                sound.copy_to_slice_interleaved(&mut samples);
                let spec = sound.spec();
                (samples, spec.channels().count(), spec.rate())
            }
        };
        if channels == 0 || rate == 0 || interleaved.is_empty() {
            return None;
        }
        #[allow(clippy::cast_precision_loss, reason = "a few channels")]
        let share = 1.0 / channels as f32;
        mono.extend(
            interleaved
                .chunks_exact(channels)
                .map(|frame| frame.iter().sum::<f32>() * share),
        );
        Some(rate)
    }
}

fn height(peak: f32) -> u8 {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "between 0 and 255, and not a number becomes 0"
    )]
    let height = (peak.min(1.0) * 255.0).round() as u8;
    height
}

struct Source<S>(S, u64);

impl<S: Read> Read for Source<S> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        self.0.read(buffer)
    }
}

impl<S: Seek> Seek for Source<S> {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.0.seek(to)
    }
}

impl<S: Read + Seek + Send + Sync> MediaSource for Source<S> {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        Some(self.1)
    }
}
