//! WAV files, as the sound of an event: mono at 48 kHz, at most
//! [`MAX_SECONDS`] long and about as loud as Wood.

use std::time::Duration;

use ss_audio::resample::{GRAPH_RATE, RateConverter};

use crate::voice::Clip;

pub(super) const MAX_SECONDS: usize = 5;
/// Samples in 10 ms, the step that sounds play in.
const FRAME: usize = 480;
/// How loud the loudest [`WINDOW`] of a Wood sound is, on average.
const LOUDNESS: f32 = 0.034;
const WINDOW: usize = 5 * FRAME;
/// A short click can be louder than its average says.
const PEAK: f32 = 0.3;
/// Quieter than this is meant to be silent.
const SILENCE: f32 = 0.0005;

const PCM: u16 = 1;
const FLOAT: u16 = 3;
const EXTENSIBLE: u16 = 0xfffe;

#[derive(Clone, Copy)]
struct Format {
    float: bool,
    channels: usize,
    rate: u32,
    /// Bytes in one sample of one channel.
    width: usize,
}

/// `None` when this isn't a WAV file with plain samples.
pub(super) fn read(file: &[u8]) -> Option<Clip> {
    let (format, data) = parts(file)?;
    let rate = usize::try_from(format.rate).ok()?;
    let step = format.width * format.channels;
    let samples = data
        .chunks_exact(step)
        .take(MAX_SECONDS * rate)
        .map(|frame| {
            let sum: f32 = frame
                .chunks_exact(format.width)
                .map(|sample| value(format, sample))
                .sum();
            #[allow(clippy::cast_precision_loss, reason = "at most 32 channels")]
            let mixed = sum / format.channels as f32;
            mixed
        })
        .collect();
    finish(samples, format.rate)
}

/// The sound of an event from the mono samples of a file.
pub(super) fn finish(mut samples: Vec<f32>, rate: u32) -> Option<Clip> {
    let longest = MAX_SECONDS * usize::try_from(rate).ok()?;
    samples.truncate(longest);
    if samples.is_empty() || samples.iter().any(|sample| !sample.is_finite()) {
        return None;
    }
    samples = resample(samples, rate)?;
    level(&mut samples);
    soften(&mut samples);
    samples.resize(samples.len().next_multiple_of(FRAME), 0.0);
    #[allow(clippy::cast_possible_truncation, reason = "the peak is below one")]
    let pcm: Vec<u8> = samples
        .iter()
        .flat_map(|sample| ((sample * 32767.0).round() as i16).to_le_bytes())
        .collect();
    Some(Clip::from_pcm(&pcm))
}

/// How much of a sound is loud enough to notice next to its loudest moment.
pub(super) fn audible(clip: &Clip) -> Duration {
    let step = FRAME / 2;
    let peaks: Vec<u16> = clip
        .pcm()
        .chunks(step * 2)
        .map(|part| {
            let samples = part.as_chunks().0.iter();
            samples.fold(0, |peak, s| peak.max(i16::from_le_bytes(*s).unsigned_abs()))
        })
        .collect();
    let loudest = peaks.iter().copied().max().unwrap_or(0);
    let heard = peaks.iter().filter(|p| **p > loudest / 20).count();
    Duration::from_millis(5) * u32::try_from(heard).unwrap_or(u32::MAX)
}

fn parts(file: &[u8]) -> Option<(Format, &[u8])> {
    let mut rest = file
        .strip_prefix(b"RIFF")?
        .get(4..)?
        .strip_prefix(b"WAVE")?;
    let mut format = None;
    loop {
        let (name, after) = rest.split_first_chunk::<4>()?;
        let (size, after) = after.split_first_chunk::<4>()?;
        let size = usize::try_from(u32::from_le_bytes(*size)).ok()?;
        // Some programs write a length that is too large for the last part.
        let (part, after) = after.split_at(size.min(after.len()));
        match name {
            b"fmt " => format = Some(described(part)?),
            b"data" => return Some((format?, part)),
            _ => {}
        }
        rest = after.get(size % 2..).unwrap_or_default();
    }
}

fn described(part: &[u8]) -> Option<Format> {
    let short = |at: usize| Some(u16::from_le_bytes(*part.get(at..)?.first_chunk()?));
    let kind = match short(0)? {
        // The real kind is the start of a longer identifier.
        EXTENSIBLE => short(24)?,
        kind => kind,
    };
    let (channels, bits) = (short(2)?, short(14)?);
    let rate = u32::from_le_bytes(*part.get(4..)?.first_chunk()?);
    let known = matches!((kind, bits), (PCM, 8 | 16 | 24 | 32) | (FLOAT, 32 | 64));
    (known && (1..=32).contains(&channels) && (4_000..=192_000).contains(&rate)).then(|| Format {
        float: kind == FLOAT,
        channels: channels.into(),
        rate,
        width: usize::from(bits / 8),
    })
}

/// One sample, from -1 to 1.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "far more exact than the 16 bits it becomes"
)]
fn value(format: Format, sample: &[u8]) -> f32 {
    match (format.float, sample) {
        (false, &[a]) => (f32::from(a) - 128.0) / 128.0,
        (false, &[a, b]) => f32::from(i16::from_le_bytes([a, b])) / 32_768.0,
        (false, &[a, b, c]) => i32::from_le_bytes([0, a, b, c]) as f32 / 2_147_483_648.0,
        (false, &[a, b, c, d]) => i32::from_le_bytes([a, b, c, d]) as f32 / 2_147_483_648.0,
        (true, &[a, b, c, d]) => f32::from_le_bytes([a, b, c, d]),
        (true, wide) => wide
            .first_chunk()
            .map_or(0.0, |wide| f64::from_le_bytes(*wide) as f32),
        _ => 0.0,
    }
}

fn resample(mut samples: Vec<f32>, rate: u32) -> Option<Vec<f32>> {
    if rate == GRAPH_RATE {
        return Some(samples);
    }
    let length = samples.len() * usize::try_from(GRAPH_RATE).ok()? / usize::try_from(rate).ok()?;
    let mut converter = RateConverter::new(rate, GRAPH_RATE, 1).ok()?;
    // Silence pushes out what the converter still holds.
    samples.resize(samples.len() + usize::try_from(rate).ok()? / 10, 0.0);
    converter.push(&samples).ok()?;
    let mut out = vec![0.0; converter.available()];
    converter.pull(&mut out);
    // The converter answers a little late.
    out.truncate(length + FRAME);
    Some(out)
}

/// A pack is as loud as its author made it, often as loud as possible. Wood
/// is quiet, and Cue volume should mean the same for both.
fn level(samples: &mut [f32]) {
    let power = |window: &[f32]| {
        #[allow(clippy::cast_precision_loss, reason = "a small window")]
        let mean = window.iter().map(|s| s * s).sum::<f32>() / WINDOW as f32;
        mean.sqrt()
    };
    let loudest = samples.chunks(WINDOW).map(power).fold(0.0, f32::max);
    let peak = samples.iter().fold(0.0_f32, |peak, s| peak.max(s.abs()));
    if peak < SILENCE || loudest <= 0.0 {
        samples.fill(0.0);
        return;
    }
    let gain = (LOUDNESS / loudest).min(PEAK / peak);
    for sample in samples {
        *sample *= gain;
    }
}

/// Start and end at zero, so that a sound that was cut doesn't click.
fn soften(samples: &mut [f32]) {
    let edge = (FRAME / 2).min(samples.len() / 2);
    #[allow(clippy::cast_precision_loss, reason = "at most 240")]
    let gain = |index: usize| index as f32 / edge as f32;
    for index in 0..edge {
        let end = samples.len() - 1 - index;
        samples[index] *= gain(index);
        samples[end] *= gain(index);
    }
}

/// A WAV file with this sound.
pub(super) fn write(clip: &Clip) -> Vec<u8> {
    let pcm = clip.pcm();
    #[allow(clippy::cast_possible_truncation, reason = "five seconds at most")]
    let size = pcm.len() as u32;
    let mut file = Vec::with_capacity(44 + pcm.len());
    file.extend(b"RIFF");
    file.extend((36 + size).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16_u32.to_le_bytes());
    file.extend(PCM.to_le_bytes());
    file.extend(1_u16.to_le_bytes());
    file.extend(GRAPH_RATE.to_le_bytes());
    file.extend((GRAPH_RATE * 2).to_le_bytes());
    file.extend(2_u16.to_le_bytes());
    file.extend(16_u16.to_le_bytes());
    file.extend(b"data");
    file.extend(size.to_le_bytes());
    file.extend(pcm);
    file
}
