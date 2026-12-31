//! Codec, jitter, and mixing graph owned by the voice worker.

use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    time::Duration,
};

use bytes::{Bytes, BytesMut};
use ss_audio::{
    codec::{self, Encoder, OpusPacket},
    jitter::{self, PacketHeader},
    mixer::{Mixer, StereoFrame},
    receive::{Stats as ReceiverStats, TrackReceiver},
};
use ss_core::{Id, VoiceProfile};
use ss_net::media::{self, DatagramHeader, TALK_END, TALK_START};

use super::{
    Clip, Cue,
    playback::Mix,
    speech::{SpeechMeter, SpeechTotals},
};

const UNKNOWN_TTL: Duration = Duration::from_millis(500);
/// Samples per channel in one 10 ms capture quantum.
const QUANTUM_SAMPLES: u32 = 480;

#[derive(Debug, thiserror::Error)]
pub(super) enum GraphError {
    #[error("capture quantum has the wrong length")]
    Frame,
    #[error(transparent)]
    Codec(#[from] codec::Error),
    #[error(transparent)]
    Media(#[from] media::MediaError),
}

#[derive(Debug, Clone, Copy)]
pub(super) struct TrackSpec {
    pub id: u32,
    pub user: Id,
    /// The sending connection. Track ids start again from 1 when the server
    /// restarts, so an id alone does not name one sender for long.
    pub conn: Id,
    pub gain: f32,
    pub muted: bool,
}

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct TrackSnapshot {
    pub user: Option<Id>,
    pub timestamp: Option<u32>,
    pub delay: Duration,
    pub stats: ReceiverStats,
    pub speaking: bool,
}

#[derive(Debug, Clone, Default)]
pub(super) struct GraphSnapshot {
    pub talking: bool,
    pub sent_bytes: u64,
    pub sent_packets: u64,
    pub bitrate: u32,
    pub output_rms: f32,
    pub tracks: HashMap<u32, TrackSnapshot>,
    pub speech: SpeechTotals,
}

struct Track {
    user: Id,
    conn: Id,
    /// Frame size and channels `receiver` was built for.
    profile: VoiceProfile,
    receiver: TrackReceiver,
    mix: Mix,
    gain: f32,
    muted: bool,
}

struct Pending {
    bytes: Bytes,
    arrival: Duration,
}

pub(super) struct VoiceGraph {
    channels: usize,
    quantum: usize,
    frame_samples: usize,
    samples_per_channel: u32,
    encoder: Encoder,
    pending: Vec<f32>,
    frame: Vec<f32>,
    seq: u16,
    timestamp: u32,
    track_id: u32,
    talking: bool,
    voiced: bool,
    retractable: usize,
    outgoing: Vec<Bytes>,
    tracks: HashMap<u32, Track>,
    unknown: HashMap<u32, VecDeque<Pending>>,
    mixer: Mixer,
    cue: Option<super::cue::Playback>,
    preferences: super::AudioConfig,
    profile: VoiceProfile,
    snapshot: GraphSnapshot,
    speech: SpeechMeter,
}

impl VoiceGraph {
    pub fn new(profile: VoiceProfile, bitrate: u32) -> Result<Self, GraphError> {
        let params = profile.encoder_params();
        let channels = usize::from(params.channels);
        let millis = u32::try_from(params.frame_size.as_millis()).unwrap_or(20);
        let samples_per_channel = millis.saturating_mul(48);
        let frame_samples = usize::try_from(samples_per_channel).unwrap_or(960) * channels;
        let mut encoder = Encoder::new(profile)?;
        encoder.set_bitrate(bitrate)?;
        Ok(Self {
            channels,
            quantum: 480 * channels,
            frame_samples,
            samples_per_channel,
            encoder,
            pending: Vec::with_capacity(frame_samples + 480 * channels),
            frame: vec![0.0; frame_samples],
            seq: 0,
            timestamp: 0,
            track_id: 0,
            talking: false,
            voiced: false,
            retractable: 0,
            outgoing: Vec::new(),
            tracks: HashMap::new(),
            unknown: HashMap::new(),
            mixer: Mixer::new(),
            cue: None,
            preferences: super::AudioConfig::default(),
            profile,
            snapshot: GraphSnapshot {
                bitrate,
                ..GraphSnapshot::default()
            },
            speech: SpeechMeter::default(),
        })
    }

    pub const fn channels(&self) -> usize {
        self.channels
    }

    pub const fn quantum(&self) -> usize {
        self.quantum
    }

    /// Send on `track_id`, or send nothing while it is 0. Every voice change
    /// repeats the current id, which must leave a running burst alone. On a
    /// new id the old burst is abandoned, because its track is gone, and
    /// speech that continues opens a burst of its own.
    pub fn set_track_id(&mut self, track_id: u32) {
        if track_id == self.track_id {
            return;
        }
        self.track_id = track_id;
        self.talking = false;
    }

    pub fn set_bitrate(&mut self, bitrate: u32) -> Result<(), GraphError> {
        self.encoder.set_bitrate(bitrate)?;
        self.snapshot.bitrate = bitrate;
        Ok(())
    }

    /// Match the receivers to the channel's tracks. A track id that now
    /// belongs to another connection (after a server restart) gets a new
    /// receiver: the old one would credit the old user and treat the new
    /// sender's packets as late until its sequence passed the old one.
    pub fn sync_tracks(&mut self, specs: &[TrackSpec], now: Duration) {
        self.tracks.retain(|id, track| {
            specs
                .iter()
                .any(|spec| spec.id == *id && spec.conn == track.conn && spec.user == track.user)
        });
        for spec in specs {
            if spec.id == 0 || spec.id == self.track_id {
                continue;
            }
            if let Some(track) = self.tracks.get_mut(&spec.id) {
                track.gain = spec.gain;
                track.muted = spec.muted;
                continue;
            }
            let Some(receiver) = self.receiver(self.profile) else {
                continue;
            };
            self.tracks.insert(
                spec.id,
                Track {
                    user: spec.user,
                    conn: spec.conn,
                    profile: self.profile,
                    receiver,
                    mix: Mix::default(),
                    gain: spec.gain,
                    muted: spec.muted,
                },
            );
            if let Some(mut packets) = self.unknown.remove(&spec.id) {
                while let Some(packet) = packets.pop_front() {
                    if now.saturating_sub(packet.arrival) <= UNKNOWN_TTL {
                        self.push_datagram(&packet.bytes, packet.arrival);
                    }
                }
            }
        }
    }

    fn receiver(&self, profile: VoiceProfile) -> Option<TrackReceiver> {
        let mut receiver = TrackReceiver::new(profile).ok()?;
        receiver.set_jitter_bounds(self.preferences.jitter_min, self.preferences.jitter_max);
        Some(receiver)
    }

    pub fn configure(&mut self, config: &super::AudioConfig) {
        self.preferences = config.clone();
        let _ = self.mixer.set_master_gain(config.master_gain);
        for track in self.tracks.values_mut() {
            track
                .receiver
                .set_jitter_bounds(config.jitter_min, config.jitter_max);
        }
    }

    #[cfg(test)]
    pub fn track_mix(&self, id: u32) -> (f32, bool) {
        let track = &self.tracks[&id];
        track.mix.effective(track.gain, track.muted)
    }

    pub fn apply_playback(&mut self, mixes: &BTreeMap<Id, Mix>) {
        for track in self.tracks.values_mut() {
            track.mix = mixes.get(&track.user).copied().unwrap_or_default();
        }
    }

    /// Push one 10 ms capture quantum. Call once per captured quantum whatever
    /// the gate says, so the capture clock keeps running while it is closed.
    ///
    /// A closed quantum is never transmitted: inside a burst it becomes
    /// silence that completes the `TALK_END` frame (which also flushes the
    /// encoder), and between bursts it only advances the timestamp, so the
    /// next burst starts on any quantum with a timestamp gap.
    pub fn push_capture(&mut self, input: &[f32], gate: bool) -> Result<(), GraphError> {
        if input.len() != self.quantum {
            return Err(GraphError::Frame);
        }
        // Without a track nothing reaches the room.
        self.speech.captured(input, gate && self.track_id != 0);
        if gate {
            self.pending.extend_from_slice(input);
            self.voiced = true;
            self.retractable = 0;
        } else if self.talking || !self.pending.is_empty() {
            self.pending.resize(self.pending.len() + self.quantum, 0.0);
            self.retractable += 1;
        } else {
            self.timestamp = self.timestamp.wrapping_add(QUANTUM_SAMPLES);
            self.retractable += 1;
        }
        while self.pending.len() >= self.frame_samples {
            self.finish_frame(gate)?;
        }
        Ok(())
    }

    /// Take back up to `quanta` of the most recent closed quanta that have not
    /// been sent. Voice activation replays them as pre-roll when it opens;
    /// without this the capture clock would count them twice per burst.
    pub fn retract_closed(&mut self, quanta: usize) {
        let count = quanta.min(self.retractable);
        self.retractable -= count;
        for _ in 0..count {
            // Unsent closed quanta are either the silent tail of `pending` or,
            // between bursts, timestamp advances with `pending` empty.
            if self.pending.len() >= self.quantum {
                self.pending.truncate(self.pending.len() - self.quantum);
            } else {
                self.timestamp = self.timestamp.wrapping_sub(QUANTUM_SAMPLES);
            }
        }
    }

    pub fn pop_outgoing(&mut self) -> Vec<Bytes> {
        std::mem::take(&mut self.outgoing)
    }

    pub fn push_datagram(&mut self, bytes: &[u8], arrival: Duration) {
        let Ok((header, payload)) = DatagramHeader::parse(bytes) else {
            return;
        };
        if header.track_id == self.track_id {
            return;
        }
        let Some(track) = self.tracks.get_mut(&header.track_id) else {
            let queue = self.unknown.entry(header.track_id).or_default();
            if queue.len() < 32 {
                queue.push_back(Pending {
                    bytes: Bytes::copy_from_slice(bytes),
                    arrival,
                });
            }
            return;
        };
        let header = PacketHeader {
            seq: header.seq,
            timestamp: header.timestamp,
            talk_start: header.flags & TALK_START != 0,
            talk_end: header.flags & TALK_END != 0,
        };
        if !matches!(
            track.receiver.push(header, payload, arrival),
            Err(jitter::Error::Duration)
        ) {
            return;
        }
        // The sender encodes with another profile than ours: the channel's
        // profile changed and one of us joined before the change. Follow the
        // sender's frame size, so old and new joiners still hear each other.
        let Some(profile) = profile_of(payload).filter(|profile| *profile != track.profile) else {
            return;
        };
        let Ok(mut receiver) = TrackReceiver::new(profile) else {
            return;
        };
        receiver.set_jitter_bounds(self.preferences.jitter_min, self.preferences.jitter_max);
        track.receiver = receiver;
        track.profile = profile;
        let _ = track.receiver.push(header, payload, arrival);
    }

    pub fn play(&mut self, cue: Cue, clip: Clip) {
        // Coalesce notification bursts. Direct feedback takes priority over
        // a message so that a mute or a departure is always heard promptly.
        // So does what happens to the user, since a sound of a pack can take
        // seconds.
        if self.cue.is_none()
            || matches!(
                cue,
                Cue::Mute
                    | Cue::Unmute
                    | Cue::Deafen
                    | Cue::Leave
                    | Cue::Moved
                    | Cue::Lost
                    | Cue::Kicked
                    | Cue::Banned
            )
        {
            self.cue = Some(clip.playback(cue.bit()));
        }
    }

    #[cfg(test)]
    fn play_cue(&mut self, cue: Cue) {
        self.play(cue, cue.clip());
    }

    pub fn preview(&mut self, clip: Clip) {
        self.cue = Some(clip.playback(super::cue::PREVIEW));
    }

    /// Stop a preview. Other sounds go on.
    pub fn stop_preview(&mut self) {
        if let Some(clip) = &mut self.cue
            && clip.enabled_by == super::cue::PREVIEW
        {
            clip.end();
        }
    }

    pub fn restrict_cues(&mut self, mask: u16) {
        if self
            .cue
            .as_ref()
            .is_some_and(|clip| clip.enabled_by & mask == 0)
        {
            self.cue = None;
        }
    }

    #[cfg(test)]
    pub fn render(&mut self, now: Duration, deaf: bool) -> StereoFrame {
        self.render_with_shares(now, deaf, |_, _| {})
    }

    pub fn render_with_shares(
        &mut self,
        now: Duration,
        deaf: bool,
        shares: impl FnOnce(&mut Mixer, bool),
    ) -> StereoFrame {
        let mut conversation = false;
        let mut snapshots = HashMap::with_capacity(self.tracks.len());
        for (&id, track) in &mut self.tracks {
            let frame = *track.receiver.render(now);
            let speaking = track.receiver.speaking(now);
            let (gain, muted) = track.mix.effective(track.gain, track.muted);
            self.speech
                .played(track.user, &frame, !deaf && !muted && gain > 0.0);
            if !deaf && !muted {
                // A held talk key or a silent open mic alone is not speech.
                conversation |= speaking && gain > 0.0 && frame.iter().any(|s| s.abs() > 0.003);
                let _ = self.mixer.add_track(
                    &frame,
                    gain * if self.talking {
                        1.0 - self.preferences.attenuation
                    } else {
                        1.0
                    },
                );
            }
            snapshots.insert(
                id,
                TrackSnapshot {
                    user: Some(track.user),
                    timestamp: track
                        .receiver
                        .playout_timestamp()
                        .map(|t| t.wrapping_sub(480)),
                    delay: track.receiver.applied_delay(),
                    stats: track.receiver.stats(),
                    speaking,
                },
            );
        }
        self.speech.rendered();
        // App audio bypasses per-user voice settings and speaking detection,
        // but shares the final master, limiter, output route and echo reference.
        shares(&mut self.mixer, conversation);
        if let Some(clip) = &mut self.cue {
            if let Some(frame) = clip.next_frame() {
                let _ = self.mixer.add_track(&frame, self.preferences.cue_gain);
            }
            if clip.remaining() == 0 {
                self.cue = None;
            }
        }
        let output = *self.mixer.finish();
        self.unknown.retain(|_, packets| {
            packets.retain(|packet| now.saturating_sub(packet.arrival) <= UNKNOWN_TTL);
            !packets.is_empty()
        });
        let mean = output
            .iter()
            .map(|sample| f64::from(*sample).powi(2))
            .sum::<f64>()
            / 960.0;
        #[allow(clippy::cast_possible_truncation)]
        let output_rms = mean.sqrt() as f32;
        self.snapshot.output_rms = output_rms;
        self.snapshot.tracks = snapshots;
        output
    }

    pub fn capture_timestamp(&self) -> u32 {
        self.timestamp
    }

    pub fn snapshot(&self) -> GraphSnapshot {
        let mut snapshot = self.snapshot.clone();
        snapshot.talking = self.talking;
        snapshot.speech = self.speech.totals();
        snapshot
    }

    fn finish_frame(&mut self, gate: bool) -> Result<(), GraphError> {
        self.frame
            .copy_from_slice(&self.pending[..self.frame_samples]);
        self.pending.drain(..self.frame_samples);
        let timestamp = self.timestamp;
        self.timestamp = self.timestamp.wrapping_add(self.samples_per_channel);
        self.retractable = 0;
        let voiced = std::mem::take(&mut self.voiced);
        if !gate && !self.talking && !voiced {
            return Ok(());
        }
        let mut flags = 0;
        if !self.talking {
            flags |= TALK_START;
        }
        if !gate {
            flags |= TALK_END;
        }
        self.talking = gate;
        if self.track_id == 0 {
            return Ok(());
        }
        let payload = self.encoder.encode(&self.frame)?.to_vec();
        let packet = audio_packet(self.track_id, self.seq, timestamp, flags, &payload)?;
        self.seq = self.seq.wrapping_add(1);
        self.snapshot.sent_bytes = self
            .snapshot
            .sent_bytes
            .saturating_add(u64::try_from(payload.len()).unwrap_or(0));
        self.snapshot.sent_packets = self.snapshot.sent_packets.saturating_add(1);
        self.outgoing.push(packet);
        Ok(())
    }
}

/// The profile that encodes frames like `payload`: same frame size and, when
/// one exists, the same channel count.
fn profile_of(payload: &[u8]) -> Option<VoiceProfile> {
    let packet = OpusPacket::toc(payload).ok()?;
    let profiles = [
        VoiceProfile::Voice,
        VoiceProfile::Music,
        VoiceProfile::LowLatency,
    ];
    let sized = |profile: &VoiceProfile| profile.encoder_params().frame_size == packet.duration();
    profiles
        .into_iter()
        .filter(sized)
        .find(|profile| profile.encoder_params().channels == packet.channels())
        .or_else(|| profiles.into_iter().find(sized))
}

fn audio_packet(
    track_id: u32,
    seq: u16,
    timestamp: u32,
    flags: u8,
    payload: &[u8],
) -> Result<Bytes, media::MediaError> {
    let mut bytes = BytesMut::with_capacity(16 + payload.len());
    DatagramHeader {
        version: 0,
        kind: 0,
        flags,
        track_id,
        seq,
        timestamp,
    }
    .encode_into(&mut bytes)?;
    bytes.extend_from_slice(payload);
    Ok(bytes.freeze())
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A burst's expected first-sample timestamp and the capture position just
    /// after its last gated quantum, both in 48 kHz samples.
    #[derive(Debug, Clone, Copy)]
    pub(in crate::voice) struct Expected {
        pub start: u32,
        pub gated_end: u32,
    }

    /// Every burst starts with `TALK_START` at the capture position of its
    /// first sample, is contiguous, and ends with exactly one `TALK_END` in
    /// the frame that holds the first closed quantum.
    pub(in crate::voice) fn assert_bursts(packets: &[Bytes], frame: u32, expected: &[Expected]) {
        let headers: Vec<_> = packets
            .iter()
            .map(|packet| DatagramHeader::parse(packet).unwrap().0)
            .collect();
        let mut bursts: Vec<Vec<DatagramHeader>> = Vec::new();
        for header in &headers {
            if header.flags & TALK_START != 0 {
                bursts.push(Vec::new());
            }
            bursts
                .last_mut()
                .expect("the first packet must carry TALK_START")
                .push(*header);
        }
        assert_eq!(bursts.len(), expected.len(), "bursts: {headers:?}");
        let mut seq = headers[0].seq;
        let mut previous_end: Option<u32> = None;
        for (burst, expected) in bursts.iter().zip(expected) {
            assert_eq!(burst[0].timestamp, expected.start, "burst start: {burst:?}");
            if let Some(end) = previous_end {
                assert!(
                    expected.start >= end,
                    "burst overlaps one ending at {end}: {burst:?}"
                );
            }
            let mut timestamp = expected.start;
            for (index, header) in burst.iter().enumerate() {
                assert_eq!(header.seq, seq);
                assert_eq!(header.timestamp, timestamp);
                assert_eq!(
                    header.flags & TALK_END != 0,
                    index + 1 == burst.len(),
                    "exactly one TALK_END, on the last packet: {burst:?}"
                );
                seq = seq.wrapping_add(1);
                timestamp = timestamp.wrapping_add(frame);
            }
            assert!(
                timestamp > expected.gated_end && timestamp <= expected.gated_end + frame,
                "TALK_END frame ends at {timestamp}, gated audio at {}",
                expected.gated_end
            );
            previous_end = Some(timestamp);
        }
    }

    /// Bursts of 1..=5 quanta (odd and even) separated by `gap` closed quanta.
    /// A 20 ms frame needs two closed quanta to end a burst.
    fn gate_script(gap: usize) -> (Vec<bool>, Vec<Expected>) {
        let mut gates = vec![false; gap];
        let mut expected = Vec::new();
        for length in 1..=5 {
            let start = u32::try_from(gates.len() * 480).unwrap();
            gates.extend(std::iter::repeat_n(true, length));
            expected.push(Expected {
                start,
                gated_end: u32::try_from(gates.len() * 480).unwrap(),
            });
            gates.extend(std::iter::repeat_n(false, gap));
        }
        (gates, expected)
    }

    #[test]
    fn every_burst_ends_with_talk_end_and_the_next_starts_after_a_gap() {
        for profile in [
            VoiceProfile::Voice,
            VoiceProfile::Music,
            VoiceProfile::LowLatency,
        ] {
            for gap in [2, 3, 7] {
                let mut graph =
                    VoiceGraph::new(profile, profile.encoder_params().default_bitrate_bps).unwrap();
                graph.set_track_id(1);
                let (gates, expected) = gate_script(gap);
                let speech = vec![0.1; graph.quantum()];
                let mut packets = Vec::new();
                for gate in gates {
                    graph.push_capture(&speech, gate).unwrap();
                    packets.extend(graph.pop_outgoing());
                }
                assert!(!graph.snapshot().talking, "{profile:?} gap {gap}");
                assert_bursts(&packets, graph.samples_per_channel, &expected);
            }
        }
    }

    #[test]
    fn closing_quantum_is_zeroed_even_when_the_microphone_still_hears_speech() {
        for profile in [VoiceProfile::Voice, VoiceProfile::LowLatency] {
            for open in [1, 2, 3] {
                let mut graph = VoiceGraph::new(profile, 64_000).unwrap();
                graph.set_track_id(1);
                let speech = vec![0.1; graph.quantum()];
                for _ in 0..open {
                    graph.push_capture(&speech, true).unwrap();
                }
                let mut closed = 0;
                while graph.snapshot().talking {
                    graph.push_capture(&speech, false).unwrap();
                    closed += 1;
                }
                let tail = (closed * graph.quantum()).min(graph.frame_samples);
                let frame = &graph.frame[graph.frame_samples - tail..];
                assert!(frame.iter().all(|s| *s == 0.0), "{profile:?} open {open}");
            }
        }
    }

    #[test]
    fn a_burst_plays_one_sound_and_dnd_clears_pending_samples() {
        let mut graph = VoiceGraph::new(VoiceProfile::Voice, 80_000).unwrap();
        for _ in 0..100 {
            graph.play_cue(Cue::Mention);
        }
        assert_eq!(
            graph.cue.as_ref().unwrap().remaining(),
            Cue::Mention.clip().frames().len()
        );
        graph.restrict_cues(0);
        assert!(
            graph
                .render(Duration::ZERO, false)
                .iter()
                .all(|s| *s == 0.0)
        );
        graph.play_cue(Cue::Deafen);
        assert!(graph.render(Duration::ZERO, true).iter().any(|s| *s != 0.0));
    }
    #[test]
    fn preview_bypasses_switches_but_silencing_cuts_it_short() {
        let mut graph = VoiceGraph::new(VoiceProfile::Voice, 80_000).unwrap();
        graph.play_cue(Cue::Mention);
        graph.play_cue(Cue::Mute);
        graph.restrict_cues(!Cue::Mute.bit());
        assert!(graph.cue.is_none());
        graph.preview(Cue::Mute.clip());
        graph.restrict_cues(!Cue::Mute.bit());
        assert!(
            graph
                .render(Duration::ZERO, false)
                .iter()
                .any(|s| *s != 0.0)
        );
        graph.restrict_cues(0);
        assert!(graph.cue.is_none());
    }
    #[test]
    fn stopping_a_preview_fades_it_out_and_leaves_other_sounds_alone() {
        let mut graph = VoiceGraph::new(VoiceProfile::Voice, 80_000).unwrap();
        let long = Clip::from_pcm(&[7; 960 * 5]);
        graph.preview(long.clone());
        graph.render(Duration::ZERO, false);
        graph.stop_preview();
        let last = graph.render(Duration::ZERO, false);
        assert!(last[0] != 0.0 && last[959] == 0.0);
        let after = graph.render(Duration::ZERO, false);
        assert!(after.iter().all(|s| *s == 0.0));

        graph.play(Cue::Join, long);
        graph.stop_preview();
        graph.render(Duration::ZERO, false);
        let after = graph.render(Duration::ZERO, false);
        assert!(after.iter().any(|s| *s != 0.0));
    }

    #[test]
    fn master_and_cue_volume_apply_before_playback() {
        let mut graph = VoiceGraph::new(VoiceProfile::Voice, 80_000).unwrap();
        graph.configure(&super::super::AudioConfig {
            cue_gain: 0.0,
            ..Default::default()
        });
        graph.play_cue(Cue::Join);
        assert!(
            graph
                .render(Duration::ZERO, false)
                .iter()
                .all(|s| *s == 0.0)
        );
        graph.configure(&super::super::AudioConfig::default());
        graph.play_cue(Cue::Join);
        assert!(
            graph
                .render(Duration::ZERO, false)
                .iter()
                .any(|s| s.abs() > 0.0)
        );
        graph.configure(&super::super::AudioConfig {
            master_gain: 0.0,
            ..Default::default()
        });
        graph.play_cue(Cue::Join);
        assert!(
            graph
                .render(Duration::ZERO, false)
                .iter()
                .all(|s| *s == 0.0)
        );
    }

    fn flags(graph: &mut VoiceGraph) -> Vec<(u8, u32)> {
        graph
            .pop_outgoing()
            .iter()
            .map(|packet| {
                let header = DatagramHeader::parse(packet).unwrap().0;
                (header.flags, header.timestamp)
            })
            .collect()
    }

    #[test]
    fn pre_roll_retraction_rewinds_only_unsent_closed_quanta() {
        let mut graph = VoiceGraph::new(VoiceProfile::Voice, 64_000).unwrap();
        graph.set_track_id(1);
        let speech = vec![0.1; graph.quantum()];
        for gate in [true, true, false, false, false] {
            graph.push_capture(&speech, gate).unwrap();
        }
        assert_eq!(flags(&mut graph), [(TALK_START, 0), (TALK_END, 960)]);
        // One closed quantum follows the TALK_END frame; only it is unsent.
        graph.retract_closed(2);
        assert_eq!(graph.capture_timestamp(), 1920);
        graph.push_capture(&speech, true).unwrap();
        graph.push_capture(&speech, true).unwrap();
        assert_eq!(flags(&mut graph), [(TALK_START, 1920)]);

        // Inside a burst, a closed quantum still waiting in `pending` is
        // replaced by the replayed audio and the burst simply continues.
        graph.push_capture(&speech, false).unwrap();
        graph.retract_closed(1);
        graph.push_capture(&speech, true).unwrap();
        graph.push_capture(&speech, true).unwrap();
        assert_eq!(flags(&mut graph), [(0, 2880)]);
        assert!(graph.snapshot().talking);
    }

    fn push(graph: &mut VoiceGraph, gate: bool, quanta: usize) {
        let speech = vec![0.1; graph.quantum()];
        for _ in 0..quanta {
            graph.push_capture(&speech, gate).unwrap();
        }
    }

    #[test]
    fn an_unchanged_track_id_leaves_the_burst_running() {
        let mut graph = VoiceGraph::new(VoiceProfile::Voice, 64_000).unwrap();
        graph.set_track_id(1);
        // Once between frames and once with half a frame pending.
        push(&mut graph, true, 4);
        graph.set_track_id(1);
        push(&mut graph, true, 3);
        graph.set_track_id(1);
        push(&mut graph, true, 1);
        assert!(graph.snapshot().talking);
        assert_eq!(
            flags(&mut graph),
            [(TALK_START, 0), (0, 960), (0, 1920), (0, 2880)]
        );
    }

    #[test]
    fn a_burst_still_ends_when_the_gate_closes_after_an_unchanged_track_id() {
        let mut graph = VoiceGraph::new(VoiceProfile::Voice, 64_000).unwrap();
        graph.set_track_id(1);
        push(&mut graph, true, 8);
        graph.set_track_id(1);
        push(&mut graph, false, 4);
        assert!(!graph.snapshot().talking);
        assert_eq!(
            flags(&mut graph),
            [
                (TALK_START, 0),
                (0, 960),
                (0, 1920),
                (0, 2880),
                (TALK_END, 3840)
            ]
        );
    }

    #[test]
    fn a_changed_track_id_starts_a_new_burst() {
        let mut graph = VoiceGraph::new(VoiceProfile::Voice, 64_000).unwrap();
        graph.set_track_id(1);
        push(&mut graph, true, 4);
        assert_eq!(flags(&mut graph), [(TALK_START, 0), (0, 960)]);

        graph.set_track_id(2);
        push(&mut graph, true, 4);
        let packets = graph.pop_outgoing();
        assert!(
            packets
                .iter()
                .all(|packet| DatagramHeader::parse(packet).unwrap().0.track_id == 2)
        );
        graph.outgoing = packets;
        assert_eq!(flags(&mut graph), [(TALK_START, 1920), (0, 2880)]);

        // Without a track nothing is sent, but the capture clock runs on. The
        // next track opens with its own start, even under the earlier id.
        graph.set_track_id(0);
        push(&mut graph, true, 4);
        assert_eq!(flags(&mut graph), []);
        graph.set_track_id(2);
        push(&mut graph, true, 2);
        assert_eq!(flags(&mut graph), [(TALK_START, 5760)]);

        // Nothing was sent on the new track, so there is no burst to end.
        graph.set_track_id(3);
        push(&mut graph, false, 4);
        assert_eq!(flags(&mut graph), []);
        assert!(!graph.snapshot().talking);
    }

    fn tone(frame: &mut [f32], channels: usize, start: usize) {
        for index in 0..frame.len() / channels {
            #[allow(clippy::cast_precision_loss)]
            let phase = (start + index) as f32 * 440.0 * std::f32::consts::TAU / 48_000.0;
            for channel in 0..channels {
                frame[index * channels + channel] = phase.sin() * 0.25;
            }
        }
    }

    #[test]
    fn a_silent_open_microphone_transmits_without_counting_as_speech() {
        let mut graph = VoiceGraph::new(VoiceProfile::Voice, 64_000).unwrap();
        graph.set_track_id(1);
        let silence = vec![0.0005; graph.quantum()];
        for _ in 0..500 {
            graph.push_capture(&silence, true).unwrap();
        }
        let snapshot = graph.snapshot();
        assert!(snapshot.talking);
        assert_eq!(snapshot.speech.own.turns, 0);
        push(&mut graph, true, 100);
        assert_eq!(graph.snapshot().speech.own.talked, Duration::from_secs(1));
        // Muted, or without a track, nobody hears it.
        push(&mut graph, false, 200);
        graph.set_track_id(0);
        push(&mut graph, true, 200);
        assert_eq!(graph.snapshot().speech.own.talked, Duration::from_secs(1));
    }

    #[test]
    fn tone_crosses_the_graph_and_deafen_silences_it() {
        let profile = VoiceProfile::Voice;
        let mut sender = VoiceGraph::new(profile, 80_000).unwrap();
        let mut receiver = VoiceGraph::new(profile, 80_000).unwrap();
        sender.set_track_id(1);
        receiver.set_track_id(2);
        receiver.sync_tracks(&[spec(1, Id::generate())], Duration::ZERO);
        let mut frame = vec![0.0; sender.quantum()];
        let mut arrival = Duration::from_millis(20);
        for index in 0..24 {
            tone(&mut frame, sender.channels(), index * 480);
            sender.push_capture(&frame, true).unwrap();
            for packet in sender.pop_outgoing() {
                receiver.push_datagram(&packet, arrival);
                arrival += Duration::from_millis(20);
            }
        }
        let mut peak = 0.0_f32;
        let mut conversation = false;
        for step in 0..60 {
            receiver.render_with_shares(Duration::from_millis(step * 10), false, |_, active| {
                conversation |= active;
            });
            peak = peak.max(receiver.snapshot().output_rms);
        }
        assert!(peak > 0.01 && conversation);
        assert_eq!(
            receiver.render(Duration::from_millis(610), true),
            [0.0; 960]
        );
    }

    fn spec(id: u32, user: Id) -> TrackSpec {
        TrackSpec {
            id,
            user,
            conn: Id::generate(),
            gain: 1.0,
            muted: false,
        }
    }

    /// Run `sender` into `receiver` in real time for `quanta` capture quanta,
    /// rendering every 10 ms. Returns the loudest rendered quantum.
    fn stream(
        sender: &mut VoiceGraph,
        receiver: &mut VoiceGraph,
        quanta: usize,
        clock: &mut Duration,
    ) -> f32 {
        let mut frame = vec![0.0; sender.quantum()];
        let mut peak = 0.0_f32;
        for index in 0..quanta {
            tone(&mut frame, sender.channels(), index * 480);
            sender.push_capture(&frame, true).unwrap();
            for packet in sender.pop_outgoing() {
                receiver.push_datagram(&packet, *clock);
            }
            receiver.render(*clock, false);
            peak = peak.max(receiver.snapshot().output_rms);
            *clock += Duration::from_millis(10);
        }
        peak
    }

    /// Joins, leaves and mutes in any voice channel repeat the speaker's own
    /// track id. Listeners must not hear them, even on a jittery network.
    #[test]
    fn repeated_track_updates_cause_no_dropouts_under_jitter() {
        for seed in 1..=3_u64 {
            let mut sender = VoiceGraph::new(VoiceProfile::Voice, 80_000).unwrap();
            let mut receiver = VoiceGraph::new(VoiceProfile::Voice, 80_000).unwrap();
            sender.set_track_id(1);
            receiver.set_track_id(2);
            receiver.sync_tracks(&[spec(1, Id::generate())], Duration::ZERO);
            let mut frame = vec![0.0; sender.quantum()];
            let mut in_flight: Vec<(Duration, Bytes)> = Vec::new();
            let mut random = seed;
            let mut silent = Vec::new();
            for index in 0..1000_usize {
                let now = Duration::from_millis(10) * u32::try_from(index).unwrap();
                if index % 50 == 49 {
                    sender.set_track_id(1);
                }
                tone(&mut frame, sender.channels(), index * 480);
                sender.push_capture(&frame, true).unwrap();
                for packet in sender.pop_outgoing() {
                    random = random
                        .wrapping_mul(6_364_136_223_846_793_005)
                        .wrapping_add(1);
                    let delay = Duration::from_millis((random >> 33) % 31);
                    in_flight.push((now + delay, packet));
                }
                in_flight.sort_by_key(|(arrival, _)| *arrival);
                let due = in_flight.partition_point(|(arrival, _)| *arrival <= now);
                for (arrival, packet) in in_flight.drain(..due) {
                    receiver.push_datagram(&packet, arrival);
                }
                receiver.render(now, false);
                // The first half second covers the start of playback.
                if index >= 50 && receiver.snapshot().output_rms < 0.01 {
                    silent.push(index);
                }
            }
            assert!(silent.is_empty(), "seed {seed}: silent blocks {silent:?}");
        }
    }

    #[test]
    fn live_slider_changes_decoded_voice_and_rollback_restores_it() {
        let profile = VoiceProfile::Voice;
        let user = Id::generate();
        let mut receiver = VoiceGraph::new(profile, 80_000).unwrap();
        receiver.set_track_id(9);
        receiver.sync_tracks(&[spec(1, user)], Duration::ZERO);
        let mut sender = VoiceGraph::new(profile, 80_000).unwrap();
        sender.set_track_id(1);
        let mut clock = Duration::ZERO;
        let playback = crate::voice::playback::Playback::default();
        let mut peak = |receiver: &mut VoiceGraph| {
            playback.refresh(receiver);
            stream(&mut sender, receiver, 40, &mut clock)
        };
        let normal = peak(&mut receiver);
        assert!(normal > 0.01);
        playback.preview(user, 50).unwrap();
        let half = peak(&mut receiver);
        assert!((0.4..0.6).contains(&(half / normal)));
        playback.preview(user, 0).unwrap();
        assert!(peak(&mut receiver) < f32::EPSILON);
        playback.clear_previews();
        assert!(peak(&mut receiver) > normal * 0.8);
    }

    #[test]
    fn a_reused_track_id_gets_a_fresh_receiver_for_its_new_sender() {
        let profile = VoiceProfile::Voice;
        let (old, new) = (Id::generate(), Id::generate());
        let mut receiver = VoiceGraph::new(profile, 80_000).unwrap();
        receiver.set_track_id(9);
        receiver.sync_tracks(&[spec(1, old)], Duration::ZERO);
        let mut clock = Duration::ZERO;
        let mut first = VoiceGraph::new(profile, 80_000).unwrap();
        first.set_track_id(1);
        assert!(stream(&mut first, &mut receiver, 400, &mut clock) > 0.01);

        // A restarted server hands track 1 to someone else, whose sequence
        // numbers start again from zero.
        receiver.sync_tracks(&[spec(1, new)], clock);
        let mut second = VoiceGraph::new(profile, 80_000).unwrap();
        second.set_track_id(1);
        let peak = stream(&mut second, &mut receiver, 30, &mut clock);
        let track = receiver.snapshot().tracks[&1];
        assert_eq!(track.user, Some(new), "speaker attributed to the old user");
        assert_eq!(track.stats.jitter.late, 0, "new sender's packets were late");
        assert!(peak > 0.01, "new sender not heard within 300 ms");
    }

    #[test]
    fn receivers_follow_the_senders_frame_size_after_a_profile_switch() {
        use VoiceProfile::{LowLatency, Music, Voice};
        for (listener, talker) in [
            (Voice, LowLatency),
            (LowLatency, Voice),
            (Music, LowLatency),
            (LowLatency, Music),
        ] {
            let bitrate = |p: VoiceProfile| p.encoder_params().default_bitrate_bps;
            let mut receiver = VoiceGraph::new(listener, bitrate(listener)).unwrap();
            receiver.set_track_id(9);
            receiver.sync_tracks(&[spec(1, Id::generate())], Duration::ZERO);
            let mut sender = VoiceGraph::new(talker, bitrate(talker)).unwrap();
            sender.set_track_id(1);
            let mut clock = Duration::ZERO;
            let peak = stream(&mut sender, &mut receiver, 40, &mut clock);
            assert!(peak > 0.01, "{listener:?} listener, {talker:?} talker");
        }
    }
}
