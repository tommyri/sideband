//! Move WASAPI packets onto the 48 kHz wrapping video clock. The QPC
//! position is in 100 ns units, independent of the CPU counter frequency.
use crate::app_audio::Input;

pub(super) struct Pcm {
    pub input: Input,
    pub anchor: u64,
    pub timestamp: u32,
    pub next: Option<u32>,
}

impl Pcm {
    pub fn packet(
        &mut self,
        frames: u32,
        samples: Option<&[i16]>,
        qpc: Option<u64>,
        now: u64,
        gap: bool,
    ) {
        let ticks = |position: u64| {
            let delta = i128::from(position) - i128::from(self.anchor);
            let offset = (delta * 48_000 / 10_000_000).rem_euclid(1_i128 << 32);
            self.timestamp
                .wrapping_add(u32::try_from(offset).unwrap_or_default())
        };
        let measured = qpc.map_or_else(|| ticks(now).wrapping_sub(frames), ticks);
        let tolerance = if qpc.is_some() { 48 } else { 960 };
        let first = self
            .next
            .filter(|n| !gap && measured.wrapping_sub(*n).cast_signed().unsigned_abs() < tolerance)
            .unwrap_or(measured);
        let mut block = [0_f32; 960];
        let mut offset = 0;
        while offset < frames {
            let count = (frames - offset).min(480);
            let dst = &mut block[..count as usize * 2];
            if let Some(data) = samples {
                for (out, sample) in dst.iter_mut().zip(&data[offset as usize * 2..]) {
                    *out = f32::from(*sample) / 32768.0;
                }
            }
            let _ = self.input.push(first.wrapping_add(offset), dst);
            offset += count;
        }
        self.next = Some(first.wrapping_add(frames));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_audio::channel;

    #[test]
    fn windows_app_audio_stereo_and_silence_cross_clock_wrap_without_allocations() {
        let (input, mut frames) = channel();
        let mut pcm = Pcm {
            input,
            anchor: 100_000,
            timestamp: 0,
            next: None,
        };
        let stereo: [i16; 960] = std::array::from_fn(|i| if i % 2 == 0 { 8192 } else { -16384 });
        let counts = allocation_counter::measure(|| {
            pcm.packet(480, Some(&stereo), Some(0), 100_000, false);
            pcm.packet(480, None, None, 201_000, false);
        });
        assert_eq!(counts.count_total, 0);
        let frame = frames.ready(480).next().unwrap();
        assert_eq!(frame.timestamp, 0_u32.wrapping_sub(480));
        assert_eq!(&frame.pcm[..2], &[0.25, -0.5]);
        assert_eq!(&frame.pcm[960..], &[0.; 960]);
    }

    #[test]
    fn windows_app_audio_realigns_after_a_gap_and_keeps_large_packets_contiguous() {
        let (input, mut frames) = channel();
        let mut pcm = Pcm {
            input,
            anchor: 0,
            timestamp: 100,
            next: None,
        };
        pcm.packet(240, Some(&[i16::MIN; 480]), Some(0), 50_000, false);
        pcm.packet(1920, None, Some(100_000), 500_000, true);
        let mut ready = frames.ready(2500);
        for timestamp in [580, 1540] {
            let frame = ready.next().unwrap();
            assert_eq!(frame.timestamp, timestamp);
            assert_eq!(frame.pcm, [0.; 1920]);
        }
        assert!(ready.next().is_none());
    }
}
