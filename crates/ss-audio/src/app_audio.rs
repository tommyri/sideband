//! Bounded handoff from a window or display capture to its encoding worker.
//! The backend supplies 48 kHz stereo and the first sample's position on
//! the screen clock. This module never opens an output or microphone device.

use rtrb::{Consumer, Producer, RingBuffer};

const SAMPLES: usize = 960;
const CHANNELS: usize = 2;
const CAPACITY: usize = 3;
const MAX_AGE: u32 = 3 * 960;

/// One complete 20 ms Opus input. Never combine fragments across a clock gap.
pub struct Frame {
    /// First sample on the wrapping 48 kHz video timeline.
    pub timestamp: u32,
    /// Interleaved left/right samples.
    pub pcm: [f32; SAMPLES * CHANNELS],
}

/// Move into the native callback. Drop when the app exits or consent ends.
pub struct Input {
    queue: Producer<Frame>,
    partial: Frame,
    filled: usize,
}

/// Move into the worker for this publication. Dropping it closes the input.
pub struct Frames(Consumer<Frame>);

/// Preallocate one capture path off the device thread.
#[must_use]
pub fn channel() -> (Input, Frames) {
    let (queue, reader) = RingBuffer::new(CAPACITY);
    (
        Input {
            queue,
            partial: Frame {
                timestamp: 0,
                pcm: [0.0; SAMPLES * CHANNELS],
            },
            filled: 0,
        },
        Frames(reader),
    )
}

impl Input {
    /// Accept an arbitrary whole number of stereo sample pairs. No locks,
    /// allocations or retries. False means invalid data, overflow or a
    /// stopped worker. A dropped frame still advances the capture clock.
    pub fn push(&mut self, mut timestamp: u32, mut pcm: &[f32]) -> bool {
        if self.queue.is_abandoned()
            || !pcm.len().is_multiple_of(CHANNELS)
            || !pcm.iter().all(|s| s.is_finite())
        {
            self.filled = 0;
            return false;
        }
        if self.filled != 0 && self.partial.timestamp.wrapping_add(ticks(self.filled)) != timestamp
        {
            self.filled = 0;
        }
        let mut accepted = true;
        while !pcm.is_empty() {
            if self.filled == 0 {
                self.partial.timestamp = timestamp;
            }
            let take = pcm.len().min(self.partial.pcm.len() - self.filled);
            self.partial.pcm[self.filled..self.filled + take].copy_from_slice(&pcm[..take]);
            self.filled += take;
            timestamp = timestamp.wrapping_add(ticks(take));
            pcm = &pcm[take..];
            if self.filled == self.partial.pcm.len() {
                accepted &= self
                    .queue
                    .push(Frame {
                        timestamp: self.partial.timestamp,
                        pcm: self.partial.pcm,
                    })
                    .is_ok();
                self.filled = 0;
            }
        }
        accepted
    }
}

fn ticks(interleaved: usize) -> u32 {
    // At most one 20 ms frame, so this conversion always fits.
    u32::try_from(interleaved / CHANNELS).unwrap_or_default()
}

impl Frames {
    /// Consume only frames already waiting when the worker woke. Discard
    /// stale frames after a stall, and the entire tail if capture ended.
    pub fn ready(&mut self, now: u32) -> impl Iterator<Item = Frame> + '_ {
        (0..self.0.slots()).filter_map(move |_| {
            let frame = self.0.pop().ok()?;
            (!self.0.is_abandoned() && now.wrapping_sub(frame.timestamp) <= MAX_AGE)
                .then_some(frame)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arbitrary_chunks_keep_channel_order_and_timestamp_through_wrap_without_allocating() {
        let (mut input, mut frames) = channel();
        let first = u32::MAX - 511;
        let pcm: [f32; 3840] =
            std::array::from_fn(|i| if i.is_multiple_of(2) { 0.1 } else { -0.2 });
        let allocations = allocation_counter::measure(|| {
            assert!(input.push(first, &pcm[..1024]));
            assert!(input.push(0, &pcm[1024..3072]));
            assert!(input.push(1024, &pcm[3072..]));
        });
        assert_eq!(allocations.count_total, 0);
        let mut ready = frames.ready(1408);
        let a = ready.next().unwrap();
        let b = ready.next().unwrap();
        assert_eq!((a.timestamp, b.timestamp), (first, 448));
        assert_eq!(a.pcm, pcm[..1920]);
        assert_eq!(b.pcm, pcm[1920..]);
        assert!(ready.next().is_none());
    }

    #[test]
    fn gaps_overflow_stale_audio_and_source_exit_never_replay_an_old_fragment() {
        let (mut input, mut frames) = channel();
        assert!(input.push(0, &[1.0; 512]));
        assert!(input.push(400, &[0.5; 1920]));
        let only = frames.ready(1360).next().unwrap();
        assert_eq!(only.timestamp, 400);
        assert_eq!(only.pcm, [0.5; 1920]);
        assert!(!input.push(1360, &[0.0; 3]));
        assert!(!input.push(1360, &[f32::NAN, 0.0]));
        for i in 0..4 {
            assert_eq!(input.push(1360 + i * 960, &[0.0; 1920]), i < 3);
        }
        assert!(frames.ready(9600).next().is_none());
        assert!(input.push(9600, &[0.5; 1920]));
        drop(input);
        assert!(frames.ready(10560).next().is_none());
    }
}
