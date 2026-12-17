//! A screen publication's optional stereo companion. No microphone gate,
//! speech processing, room mixer, or speaking events on this path.

use super::AudioClock;
use crate::{Client, ConnectionState, Error, StateStore, v1};
use bytes::{Bytes, BytesMut};
use ss_audio::{codec, jitter::PacketHeader, mixer::StereoFrame, receive::TrackReceiver};
use ss_core::{Id, Permissions, VoiceProfile};
use ss_net::media::{self, DatagramHeader};
use std::time::{Duration, Instant};

/// One encoder per opted-in screen publication. Use on a capture worker, never
/// inside a device callback. Reconnecting requires a fresh publication.
pub struct AppAudioSender {
    frames: ss_audio::app_audio::Frames,
    encoder: codec::Encoder,
    connection: quinn::Connection,
    store: StateStore,
    generation: u64,
    track: u32,
    seq: u16,
}

impl Client {
    /// Bind audio after the server announces our opted-in screen track.
    /// Give the input to the native callback and the sender to its worker.
    pub fn app_audio_sender(
        &self,
        track: u32,
    ) -> Result<(ss_audio::app_audio::Input, AppAudioSender), Error> {
        let (input, frames) = ss_audio::app_audio::channel();
        let sender = AppAudioSender {
            frames,
            encoder: codec::Encoder::new(VoiceProfile::Music)
                .map_err(|e| Error::Voice(e.to_string()))?,
            connection: self.media.quic().ok_or(Error::Disconnected)?,
            store: self.store.clone(),
            generation: self.store.read().generation,
            track,
            seq: 0,
        };
        if !sender.allowed() {
            return Err(Error::Protocol(
                "app audio unavailable for this publication",
            ));
        }
        Ok((input, sender))
    }
}

impl AppAudioSender {
    /// Recheck local authority before encoding. The relay independently enforces
    /// the current seat, publication and permissions on every packet.
    #[must_use]
    pub fn allowed(&self) -> bool {
        let state = self.store.read();
        let Some(track) = state.tracks.get(&self.track) else {
            return false;
        };
        let Some(seat) = state.own_conn.and_then(|id| state.voice_states.get(&id)) else {
            return false;
        };
        state.connection == ConnectionState::Connected
            && state.generation == self.generation
            && track.kind == i32::from(v1::TrackKind::Screen)
            && track.app_audio
            && track.conn_id == seat.conn_id
            && seat.channel_id.as_ref() == Some(&track.channel_id)
            && !seat.server_mute
            && Id::try_from(track.channel_id.as_ref())
                .ok()
                .and_then(|channel| state.permissions(channel))
                .is_some_and(|p| {
                    p.contains(Permissions::VIEW_CHANNEL | Permissions::STREAM | Permissions::SPEAK)
                })
    }

    /// Drain the bounded callback queue on the worker. Supply the current
    /// position on the same 48 kHz clock as the first sample of each frame.
    /// Return the number submitted. Never retry stale or suppressed frames.
    pub fn send_pending(&mut self, now: u32) -> Result<usize, Error> {
        let allowed = self.allowed();
        let mut sent = 0;
        for frame in self.frames.ready(now) {
            if !allowed {
                continue;
            }
            let payload = self
                .encoder
                .encode(&frame.pcm)
                .map_err(|e| Error::Voice(e.to_string()))?;
            let header = DatagramHeader {
                version: 0,
                kind: media::APP_AUDIO,
                flags: 0,
                track_id: self.track,
                seq: self.seq,
                timestamp: frame.timestamp,
            };
            self.seq = self.seq.wrapping_add(1);
            let mut bytes = BytesMut::with_capacity(10 + payload.len());
            header
                .encode_into(&mut bytes)
                .map_err(|_| Error::Protocol("invalid app audio header"))?;
            bytes.extend_from_slice(payload);
            sent += usize::from(media::try_send_app_audio(&self.connection, bytes.freeze()));
        }
        Ok(sent)
    }
}

// Keep at most 120 ms between the datagram pump and the playout worker.
// The existing jitter buffer handles reordering, FEC and loss concealment.
const QUEUE: usize = 6;
const STALE: Duration = Duration::from_millis(120);

pub(super) struct Packet {
    pub header: DatagramHeader,
    pub payload: Bytes,
    pub at: Instant,
}

#[derive(Default)]
pub(super) struct Inbox {
    packets: [Option<Packet>; QUEUE],
    len: usize,
}

impl Inbox {
    pub fn push(&mut self, packet: Packet) {
        if self.len == QUEUE {
            self.packets.rotate_left(1);
        } else {
            self.len += 1;
        }
        self.packets[self.len - 1] = Some(packet);
    }

    pub fn drain(&mut self) -> [Option<Packet>; QUEUE] {
        std::mem::take(self).packets
    }
}

pub(super) struct Playout {
    epoch: Instant,
    last: Instant,
    receiver: TrackReceiver,
}

impl Playout {
    // Allocate on first use and reset prediction after a pause or a stalled worker.
    pub fn render(
        slot: &mut Option<Box<Self>>,
        packets: [Option<Packet>; QUEUE],
        now: Instant,
        output: &mut StereoFrame,
    ) -> Result<Option<AudioClock>, codec::Error> {
        if slot
            .as_ref()
            .is_some_and(|s| now.saturating_duration_since(s.last) > STALE)
        {
            *slot = None;
        }
        for packet in packets.into_iter().flatten() {
            if now.saturating_duration_since(packet.at) > STALE {
                continue;
            }
            let active = match slot {
                Some(active) => active,
                None => slot.insert(Box::new(Self {
                    receiver: TrackReceiver::new(VoiceProfile::Music)?,
                    epoch: packet.at,
                    last: now,
                })),
            };
            let _ = active.receiver.push(
                PacketHeader {
                    seq: packet.header.seq,
                    timestamp: packet.header.timestamp,
                    talk_start: false,
                    talk_end: false,
                },
                &packet.payload,
                packet.at.saturating_duration_since(active.epoch),
            );
        }
        let Some(active) = slot else { return Ok(None) };
        active.last = now;
        *output = *active
            .receiver
            .render(now.saturating_duration_since(active.epoch));
        Ok(active.receiver.playout_timestamp().map(|end| AudioClock {
            timestamp: end.wrapping_sub(480),
            at: now,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stalled_worker_keeps_only_recent_sound_and_discards_expired_audio() {
        let mut inbox = Inbox::default();
        let at = Instant::now();
        for seq in 0..10 {
            inbox.push(Packet {
                header: DatagramHeader {
                    version: 0,
                    kind: media::APP_AUDIO,
                    track_id: 42,
                    seq,
                    flags: 0,
                    timestamp: u32::from(seq) * 960,
                },
                payload: Bytes::from_static(b"expired"),
                at,
            });
        }
        let packets = inbox.drain();
        assert_eq!(
            packets.each_ref().map(|p| p.as_ref().unwrap().header.seq),
            [4, 5, 6, 7, 8, 9]
        );
        assert!(inbox.drain().iter().all(Option::is_none));
        let mut output = [0.0; 960];
        let mut playout = None;
        let late = at + STALE + Duration::from_millis(1);
        assert!(
            Playout::render(&mut playout, packets, late, &mut output)
                .unwrap()
                .is_none()
        );
        assert!(playout.is_none());
    }
}
