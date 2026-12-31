//! Capture/encode integration with Sideband video groups.

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod capture;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub use capture::{AppAudioControl, AppAudioTarget};

mod output;
use crate::{
    ConnectionState, StateStore,
    connection::{Command, MediaLink},
};
use ss_proto::v1::{self, client_envelope::Msg};
use tokio::sync::{broadcast, mpsc, oneshot};

use super::{Frame, RenditionWriter, VideoTrackSender};
use crate::{Client, ClientEvent};
use ss_video::rate::{LinkSample, RATE_TICK, RateController, ViewerReport};
use std::{
    sync::{Arc, atomic::Ordering},
    time::{Duration, Instant},
};

/// Failures while publishing one screen-share track.
#[derive(Debug, thiserror::Error)]
pub enum ScreenShareError {
    /// Control-plane publication failed.
    #[error(transparent)]
    Client(#[from] crate::Error),
    /// Capture or encoding failed.
    #[error(transparent)]
    Video(#[from] ss_video::Error),
    /// The source did not produce a picture for the new preset in time.
    #[error("no picture available for the new quality")]
    ChangeTimeout,
    /// QUIC group framing or transmission failed.
    #[error(transparent)]
    Stream(#[from] ss_net::media::stream::Error),
    /// The transport reconnected; the server-assigned track is no longer valid.
    #[error("screen share ended because the connection changed")]
    Reconnected,
}

#[derive(Default)]
struct Demand {
    route: u32,
    revision: u64,
    wanted: [bool; 2],
}

impl Demand {
    fn accept(
        &mut self,
        route: u32,
        revision: u64,
        probes: u32,
        stats: &[v1::RenditionStats],
    ) -> bool {
        if route != self.route || route == 0 || revision <= self.revision || stats.is_empty() {
            return false;
        }
        self.revision = revision;
        self.wanted = [
            stats[0].subscribers > 0 || probes > 0,
            stats.get(1).is_some_and(|s| s.subscribers > 0),
        ];
        true
    }
}

/// One live screen share: capture, native encoders, and QUIC group writer.
///
/// The host repeatedly calls [`publish_next`](Self::publish_next). This is
/// pull-driven because native video frames are thread-confined; the desktop shell
/// owns capture and encoding together on a dedicated local executor.
pub struct ScreenShareSession {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    sound: capture::Sound,
    client: ScreenShareHandle,
    publisher: ss_video::Publisher,
    lanes: [output::Lane; 2],
    demand: Demand,
    listeners: Arc<std::sync::atomic::AtomicU64>,
    connection: quinn::Connection,
    events: broadcast::Receiver<ClientEvent>,
    track: u32,
    hint: ss_video::SubscriberHint,
    clock_offset: Option<u32>,
    rate: RateController,
    next_rate: Instant,
    low_viewers: u32,
    app_audio: bool,
}

impl ScreenShareSession {
    /// Open native capture/encoding and announce the screen track.
    pub async fn start(
        client: &Client,
        config: ss_video::PublisherConfig,
    ) -> Result<(Self, ss_video::CodecInfo), ScreenShareError> {
        Self::start_owned(client.screen_share_handle(), config, None, || true).await
    }

    /// Start on a thread-local executor without retaining the host's client lock.
    pub async fn start_owned(
        client: ScreenShareHandle,
        config: ss_video::PublisherConfig,
        resume: Option<u32>,
        permitted: impl Fn() -> bool,
    ) -> Result<(Self, ss_video::CodecInfo), ScreenShareError> {
        let preset = config.preset;
        let (publisher, codec) = ss_video::Publisher::open(config).await?;
        Self::publish(client, publisher, codec, preset, false, resume, permitted).await
    }

    async fn publish(
        client: ScreenShareHandle,
        mut publisher: ss_video::Publisher,
        codec: ss_video::CodecInfo,
        preset: ss_video::Preset,
        app_audio: bool,
        resume: Option<u32>,
        permitted: impl Fn() -> bool,
    ) -> Result<(Self, ss_video::CodecInfo), ScreenShareError> {
        if resume.is_some() {
            tokio::time::timeout(Duration::from_secs(5), async {
                let picture = publisher.read().await?;
                publisher.encoders().verified(picture).await
            })
            .await
            .map_err(|_| ScreenShareError::ChangeTimeout)??;
        }
        // A picker choice may have disappeared during the OS prompt or codec probe.
        if !permitted() {
            return Err(ss_video::Error::SourceEnded.into());
        }
        let mut request = start_stream(&codec, publisher.encoders().renditions());
        request.app_audio = app_audio;
        request.update_track_id = resume.unwrap_or_default();
        request.resume = resume.is_some();
        // Subscribe first so a fast viewer's keyframe request isn't lost
        // while we wait for our own track announcement.
        let events = client.events.subscribe();
        let track = client.start_stream(request).await?;
        if !client.wait_for_track(track, false).await {
            if resume.is_none() {
                let _ = client.stop_stream(ss_proto::v1::StopStream {}).await;
            }
            return Err(ScreenShareError::Reconnected);
        }
        let Some(connection) = client.media.quic() else {
            let _ = client.stop_stream(ss_proto::v1::StopStream {}).await;
            return Err(ScreenShareError::Reconnected);
        };
        let media_id = client
            .store
            .read()
            .tracks
            .get(&track)
            .ok_or(ScreenShareError::Reconnected)?
            .media_id;
        let sender = VideoTrackSender::from_quinn(connection.clone(), media_id)?;
        publisher.encoders().set_full_wanted(false);
        let mut session = Self {
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            sound: capture::Sound::Off,
            events,
            client,
            publisher,
            lanes: [
                output::Lane::new(sender, 0),
                output::Lane::new(
                    VideoTrackSender::from_quinn(connection.clone(), media_id)?,
                    1,
                ),
            ],
            listeners: Arc::default(),
            demand: Demand {
                route: media_id,
                ..Demand::default()
            },
            connection,
            track,
            hint: ss_video::SubscriberHint::default(),
            clock_offset: None,
            rate: RateController::new(preset.bitrate()),
            next_rate: Instant::now() + RATE_TICK,
            low_viewers: 0,
            app_audio,
        };
        // Check again after the handshake, before releasing picture or sound.
        if !permitted() {
            return Err(ss_video::Error::SourceEnded.into());
        }
        // Validation frames predate admission. Only send fresh pictures.
        session.drain_events()?;
        Ok((session, codec))
    }

    /// Capture, encode, and transmit the next available picture.
    pub async fn publish_next(&mut self) -> Result<(), ScreenShareError> {
        let picture = self.read_picture().await?;
        self.publish_picture(picture).await
    }

    /// Cancel-safe part of publishing. The host may service a command instead.
    pub async fn read_picture(&mut self) -> Result<Arc<ss_video::Frame>, ScreenShareError> {
        loop {
            tokio::select! {
                event = self.events.recv() => match event {
                    Ok(event) => self.event(event)?,
                    Err(broadcast::error::RecvError::Lagged(_)) => self.drain_events()?,
                    Err(broadcast::error::RecvError::Closed) => return Err(ScreenShareError::Reconnected),
                },
                picture = self.publisher.latest() => {
                    let picture = picture?;
                    if self.clock_offset.is_none() && let Some(clock) = self.screen_time()
                        && let Ok(micros) = picture.timestamp.as_micros() {
                        let ticks = (micros * 48 / 1000) % (1_u128 << 32);
                        self.clock_offset = Some(clock.wrapping_sub(u32::try_from(ticks).unwrap_or_default()));
                    }
                    return Ok(picture);
                }
            }
        }
    }

    /// Complete a picture before starting another command.
    pub async fn publish_picture(
        &mut self,
        picture: Arc<ss_video::Frame>,
    ) -> Result<(), ScreenShareError> {
        self.drain_events()?;
        if !self.demand.wanted.contains(&true) {
            return Ok(());
        }
        for index in [0u8, 1] {
            if self.lanes[usize::from(index)].needs_repair() {
                self.publisher.encoders().request_keyframe(index);
            }
        }
        self.adapt_rate().await?;
        let frames = self.publisher.encoders().encode(picture).await?;
        self.send_frames(frames)
    }

    /// Reason for the current bitrate, including recovery from a reduction.
    pub const fn rate_reason(&self) -> ss_video::rate::RateReason {
        self.rate.reason()
    }

    /// The running publication stays live until a second full encoder has
    /// decoded an IDR and the server accepts its metadata on this track.
    pub async fn change_quality(
        &mut self,
        preset: ss_video::Preset,
    ) -> Result<(), ScreenShareError> {
        let config = self.publisher.replacement(preset);
        // Bound only the staging work. Never time out mid-publication,
        // when the relay may already have committed the new metadata.
        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        let opening = ss_video::Encoders::open(&config);
        tokio::pin!(opening);
        let candidate = loop {
            tokio::select! {
                biased;
                () = tokio::time::sleep_until(deadline) => return Err(ScreenShareError::ChangeTimeout),
                result = &mut opening => break result?,
                picture = self.read_picture() => self.publish_picture(picture?).await?,
            }
        };
        let frame = tokio::time::timeout_at(deadline, self.read_picture())
            .await
            .map_err(|_| ScreenShareError::ChangeTimeout)??;
        self.drain_events()?;
        // A buffered encoder can stall while draining the first picture.
        // Only the uncommitted candidate is discarded on timeout.
        let replacement = tokio::time::timeout_at(deadline, candidate.validate(frame))
            .await
            .map_err(|_| ScreenShareError::ChangeTimeout)??;
        let info = replacement.renditions(self.publisher.encoders());
        let mut request = start_stream(&info[0].codec, &info);
        request.update_track_id = self.track;
        request.app_audio = self.app_audio;
        if self.client.start_stream(request).await? != self.track {
            return Err(ScreenShareError::Reconnected);
        }
        self.drain_events()?;
        let frames = self.publisher.install(replacement);
        self.rate = RateController::new(preset.bitrate());
        self.next_rate = Instant::now() + RATE_TICK;
        self.send_frames(frames)
    }

    fn send_frames(&mut self, frames: Vec<ss_video::EncodedFrame>) -> Result<(), ScreenShareError> {
        for frame in frames {
            // Capture backends have independent epochs. Anchor video to the voice
            // capture clock once, then retain capture cadence through wraps.
            if self.clock_offset.is_none() {
                self.clock_offset = self.screen_time().map(|t| t.wrapping_sub(frame.timestamp));
            }
            let timestamp = frame.timestamp.wrapping_add(self.clock_offset.unwrap_or(0));
            let lane = usize::from(frame.rendition);
            if self.demand.wanted[lane] {
                self.lanes[lane].push(Frame {
                    timestamp,
                    keyframe: frame.keyframe,
                    payload: frame.payload,
                })?;
            }
        }
        Ok(())
    }

    fn screen_time(&self) -> Option<u32> {
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        if let capture::Sound::Active(worker) = &self.sound {
            return Some(worker.now());
        }
        self.client
            .media
            .capture_clock
            .lock()
            .and_then(super::AudioClock::now)
    }

    /// Server-assigned track id for UI state and event filtering.
    #[must_use]
    pub const fn track(&self) -> u32 {
        self.track
    }

    /// Latest aggregate viewer hint.
    #[must_use]
    pub const fn subscriber_hint(&self) -> ss_video::SubscriberHint {
        self.hint
    }

    /// Viewers on the low rendition in the server's latest report.
    #[must_use]
    pub const fn low_viewers(&self) -> u32 {
        self.low_viewers
    }

    /// Current native encoder diagnostics, including the low rendition's state.
    #[must_use]
    pub fn stats(&self) -> ss_video::EncoderStats {
        self.publisher.stats()
    }

    /// Finish the active groups and remove the published track.
    pub async fn stop(mut self) -> Result<(), ScreenShareError> {
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        self.stop_app_audio();
        let [full, low] = &mut self.lanes;
        let (a, b) = tokio::join!(full.finish(), low.finish());
        let finish = a.and(b);
        let stop = self.client.stop_stream(ss_proto::v1::StopStream {}).await;
        finish?;
        stop?;
        Ok(())
    }

    /// Feed the sender-wide controller and retune the full rendition.
    async fn adapt_rate(&mut self) -> Result<(), ScreenShareError> {
        let now = Instant::now();
        if now < self.next_rate || !self.demand.wanted[0] {
            return Ok(());
        }
        self.next_rate = now + RATE_TICK;
        let stats = self.connection.stats();
        let sample = LinkSample {
            written: self.lanes.iter().map(output::Lane::written).sum(),
            delivered: stats.udp_tx.bytes.saturating_sub(stats.path.lost_bytes),
            rtt: self.connection.rtt(),
        };
        if let Some(target) = self.rate.update(now, sample) {
            tracing::debug!(target, reason = ?self.rate.reason(), "screen-share bitrate");
            self.publisher.encoders().set_bitrate(target).await?;
        }
        self.publisher
            .encoders()
            .set_cadence_divisor(self.rate.cadence_divisor());
        Ok(())
    }

    fn drain_events(&mut self) -> Result<(), ScreenShareError> {
        if !self.client.valid() || !self.client.store.read().tracks.contains_key(&self.track) {
            return Err(ScreenShareError::Reconnected);
        }
        loop {
            match self.events.try_recv() {
                Ok(event) => self.event(event)?,
                Err(broadcast::error::TryRecvError::Closed) => {
                    return Err(ScreenShareError::Reconnected);
                }
                Err(broadcast::error::TryRecvError::Lagged(_)) => {}
                Err(broadcast::error::TryRecvError::Empty) => return Ok(()),
            }
        }
    }
    fn event(&mut self, event: ClientEvent) -> Result<(), ScreenShareError> {
        match event {
            ClientEvent::KeyframeRequested { track, rendition } if track == self.track => {
                self.publisher
                    .encoders()
                    .request_keyframe(u8::try_from(rendition.min(1)).unwrap_or(0));
            }
            ClientEvent::SubscriberHint {
                track,
                max_height,
                max_fps,
                viewer_count,
            } if track == self.track => {
                self.hint = ss_video::SubscriberHint {
                    max_height,
                    max_fps,
                    viewer_count,
                };
            }
            ClientEvent::SubscriberStats {
                track,
                media_id,
                revision,
                full_probes,
                renditions,
            } if track == self.track => {
                let before = self.demand.wanted;
                if self
                    .demand
                    .accept(media_id, revision, full_probes, &renditions)
                {
                    if !before.contains(&true) && self.demand.wanted.contains(&true) {
                        self.publisher.validate_source()?;
                        self.clock_offset = None;
                    }
                    for (i, was) in before.into_iter().enumerate() {
                        if was && !self.demand.wanted[i] {
                            self.lanes[i].idle();
                        }
                    }
                    self.subscriber_stats(&renditions);
                }
            }
            ClientEvent::Resynced | ClientEvent::Connection(_) => {
                return Err(ScreenShareError::Reconnected);
            }
            _ => {}
        }
        Ok(())
    }

    fn subscriber_stats(&mut self, renditions: &[v1::RenditionStats]) {
        let report = viewer_report(renditions, self.publisher.encoders().renditions().len());
        self.rate.report(report);
        self.low_viewers = renditions.get(1).map_or(0, |low| low.subscribers);
        let [full, low] = self.demand.wanted;
        self.publisher.encoders().set_full_wanted(full);
        self.publisher.encoders().set_low_wanted(low);
        // Odd epochs mean active. Preserve a rapid idle/wake edge even if
        // it occurs entirely between two audio worker ticks.
        let epoch = self.listeners.load(Ordering::Relaxed);
        if (epoch % 2 == 1) != (full || low) {
            self.listeners
                .store(epoch.wrapping_add(1), Ordering::Release);
        }
    }
}

/// Announce actual dimensions even when there is only one rendition.
#[must_use]
pub fn start_stream(
    codec: &ss_video::CodecInfo,
    renditions: &[ss_video::RenditionInfo],
) -> v1::StartStream {
    v1::StartStream {
        kind: v1::TrackKind::Screen.into(),
        codec: Some(wire_codec(codec)),
        app_audio: false,
        update_track_id: 0,
        resume: false,
        renditions: renditions
            .iter()
            .map(|r| v1::Rendition {
                index: u32::from(r.index),
                width: r.width,
                height: r.height,
                fps: r.fps,
                bitrate: r.bitrate,
                codec: Some(wire_codec(&r.codec)),
            })
            .collect(),
    }
}

fn wire_codec(codec: &ss_video::CodecInfo) -> v1::Codec {
    v1::Codec {
        name: codec.name.clone(),
        sample_rate: 0,
        channels: 0,
        description: codec.description.clone(),
    }
}

/// Reduce a server `SubscriberStats` report to the rate controller's input.
#[must_use]
pub fn viewer_report(renditions: &[v1::RenditionStats], announced: usize) -> ViewerReport {
    let full = renditions.first().copied().unwrap_or_default();
    ViewerReport {
        full_subscribers: full.subscribers,
        full_congested: full.congested.max(u32::from(full.resets > 0)),
        low_available: announced >= 2,
    }
}

/// Generation-bound control handle. It does not keep the connection worker alive.
#[derive(Clone)]
pub struct ScreenShareHandle {
    commands: mpsc::Sender<Command>,
    store: StateStore,
    events: broadcast::Sender<ClientEvent>,
    media: MediaLink,
    generation: u64,
}
impl Client {
    /// Capture a control handle before moving capture onto its local executor.
    #[must_use]
    pub fn screen_share_handle(&self) -> ScreenShareHandle {
        ScreenShareHandle {
            commands: self.commands.clone(),
            store: self.store.clone(),
            events: self.events.clone(),
            media: self.media.clone(),
            generation: self.store.read().generation,
        }
    }
}
impl ScreenShareHandle {
    /// Estimate the current send window per round trip. Ignore idle and
    /// untrained paths. This is a scheduling hint, not a speed test.
    pub fn uplink_bps(&self) -> Option<u64> {
        let stats = self.media.quic()?.stats();
        let path = stats.path;
        if stats.udp_tx.bytes < 256 * 1024 || path.sent_packets < 100 || path.rtt.is_zero() {
            return None;
        }
        let micros = u64::try_from(path.rtt.as_micros()).ok()?;
        path.cwnd.saturating_mul(8_000_000).checked_div(micros)
    }

    /// Whether this handle still belongs to the live connection.
    #[must_use]
    pub fn valid(&self) -> bool {
        let state = self.store.read();
        state.generation == self.generation && state.connection == ConnectionState::Connected
    }
    async fn command(&self, message: Msg) -> Result<v1::Ack, crate::Error> {
        if !self.valid() {
            return Err(crate::Error::Disconnected);
        }
        let (reply, response) = oneshot::channel();
        self.commands
            .try_send(Command {
                message,
                generation: self.generation,
                replayable: false,
                leaves: None,
                reply,
            })
            .map_err(|_| crate::Error::Disconnected)?;
        response.await.map_err(|_| crate::Error::Disconnected)?
    }
    // The ack and TrackAdded can arrive in either order. Both sound and
    // video need the local track before they can safely publish.
    async fn wait_for_track(&self, track: u32, paused: bool) -> bool {
        let mut events = self.events.subscribe();
        tokio::time::timeout(Duration::from_secs(1), async {
            while self
                .store
                .read()
                .tracks
                .get(&track)
                .is_none_or(|t| (t.media_id == 0) != paused)
            {
                if !self.valid() {
                    return false;
                }
                // After a lag the missed events are in the state already.
                if let Err(broadcast::error::RecvError::Closed) = events.recv().await {
                    return false;
                }
            }
            self.valid()
        })
        .await
        .unwrap_or(false)
    }

    /// Revoke this publication’s media route and wait for the server's privacy slate.
    pub async fn pause_stream(&self, track_id: u32) -> Result<(), ScreenShareError> {
        self.command(Msg::PauseStream(v1::PauseStream { track_id }))
            .await?;
        if !self.wait_for_track(track_id, true).await {
            return Err(ScreenShareError::Reconnected);
        }
        Ok(())
    }

    async fn start_stream(&self, input: v1::StartStream) -> Result<u32, crate::Error> {
        match self.command(Msg::StartStream(input)).await?.result {
            Some(v1::ack::Result::TrackId(track)) if track != 0 => Ok(track),
            _ => Err(crate::Error::Protocol("expected video track id")),
        }
    }
    /// Stop only this generation's publication; safe after reconnect.
    pub async fn stop_stream(&self, input: v1::StopStream) -> Result<(), crate::Error> {
        self.command(Msg::StopStream(input)).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn welcome() -> v1::Welcome {
        v1::Welcome {
            user: Some(v1::User {
                id: ss_core::Id::generate().as_bytes().to_vec().into(),
                ..Default::default()
            }),
            snapshot: Some(v1::Snapshot::default()),
            ..Default::default()
        }
    }
    fn control() -> (ScreenShareHandle, mpsc::Receiver<Command>) {
        let store = StateStore::default();
        store.welcome(&welcome()).unwrap();
        let (commands, receive) = mpsc::channel(4);
        let (events, _) = broadcast::channel(4);
        (
            ScreenShareHandle {
                commands,
                generation: store.read().generation,
                store: store.clone(),
                events,
                media: MediaLink::new(),
            },
            receive,
        )
    }
    fn info(index: u8, height: u32) -> ss_video::RenditionInfo {
        ss_video::RenditionInfo {
            index,
            width: height * 16 / 9,
            height,
            fps: 30,
            bitrate: 1,
            codec: ss_video::CodecInfo {
                name: format!("avc3.{height}"),
                description: bytes::Bytes::new(),
            },
        }
    }

    #[test]
    fn announce_each_rendition_including_full_only() {
        let one = [info(0, 1080)];
        let start = start_stream(&one[0].codec, &one);
        assert!(!start.app_audio);
        assert_eq!(start.renditions.len(), 1);
        assert_eq!(start.renditions[0].height, 1080);
        assert_eq!(start.codec.unwrap().name, "avc3.1080");
        let two = [info(0, 1080), info(1, 360)];
        let start = start_stream(&two[0].codec, &two);
        let heights: Vec<_> = start
            .renditions
            .iter()
            .map(|r| (r.index, r.height))
            .collect();
        assert_eq!(heights, [(0, 1080), (1, 360)]);
        assert_eq!(start.renditions[1].codec.as_ref().unwrap().name, "avc3.360");
    }

    #[test]
    fn viewer_report_counts_resets_as_congestion() {
        let stats = |congested, resets| {
            vec![v1::RenditionStats {
                index: 0,
                subscribers: 2,
                congested,
                resets,
                ..Default::default()
            }]
        };
        let report = viewer_report(&stats(0, 3), 2);
        assert_eq!((report.full_subscribers, report.full_congested), (2, 1));
        assert!(report.low_available);
        let report = viewer_report(&stats(2, 0), 1);
        assert_eq!(report.full_congested, 2);
        assert!(!report.low_available);
        assert_eq!(viewer_report(&[], 2).full_subscribers, 0);
    }

    #[tokio::test]
    async fn owned_control_correlates_track_and_never_replays_publication() {
        let (handle, mut receive) = control();
        let request = handle.start_stream(v1::StartStream::default());
        let reply = async {
            let command = receive.recv().await.unwrap();
            assert!(!command.replayable);
            assert_eq!(command.generation, handle.generation);
            assert!(matches!(command.message, Msg::StartStream(_)));
            command
                .reply
                .send(Ok(v1::Ack {
                    result: Some(v1::ack::Result::TrackId(42)),
                    ..Default::default()
                }))
                .unwrap();
        };
        let (track, ()) = tokio::join!(request, reply);
        assert_eq!(track.unwrap(), 42);
    }
    #[tokio::test]
    async fn startup_handles_track_announcement_before_or_after_ack() {
        let (handle, _receive) = control();
        let announced = async {
            let event = handle
                .store
                .apply(v1::server_envelope::Msg::TrackAdded(v1::TrackAdded {
                    track_id: 42,
                    media_id: 42,
                    kind: v1::TrackKind::Screen.into(),
                    ..Default::default()
                }))
                .unwrap();
            handle.events.send(event).unwrap();
        };
        let (ready, ()) = tokio::join!(biased; handle.wait_for_track(42,false), announced);
        assert!(ready);
        assert!(handle.wait_for_track(42, false).await);
        handle.store.welcome(&welcome()).unwrap();
        assert!(!handle.wait_for_track(42, false).await);
    }

    #[tokio::test]
    async fn waiting_for_a_track_survives_a_lagged_receiver() {
        let (handle, _receive) = control();
        let announced = async {
            // More than the channel holds, before the track is there.
            for _ in 0..10 {
                handle.events.send(ClientEvent::VoiceChanged).unwrap();
            }
            tokio::task::yield_now().await;
            let event = handle
                .store
                .apply(v1::server_envelope::Msg::TrackAdded(v1::TrackAdded {
                    track_id: 42,
                    media_id: 42,
                    kind: v1::TrackKind::Screen.into(),
                    ..Default::default()
                }))
                .unwrap();
            let _ = handle.events.send(event);
        };
        let (ready, ()) = tokio::join!(biased; handle.wait_for_track(42, false), announced);
        assert!(ready);
    }

    #[tokio::test]
    async fn stale_capture_cannot_stop_a_new_generations_share() {
        let (handle, mut receive) = control();
        handle.store.welcome(&welcome()).unwrap();
        assert!(!handle.valid());
        assert!(matches!(
            handle.stop_stream(v1::StopStream {}).await,
            Err(crate::Error::Disconnected)
        ));
        assert!(receive.try_recv().is_err());
    }
}

#[cfg(test)]
mod demand_tests {
    use super::*;
    #[test]
    fn only_newer_demand_for_the_current_route_can_wake_either_lane() {
        let mut demand = Demand {
            route: 7,
            ..Demand::default()
        };
        let mut stats = [v1::RenditionStats::default(); 2];
        stats[1].subscribers = 1;
        assert!(demand.accept(7, 2, 0, &stats));
        assert_eq!(demand.wanted, [false, true]);
        assert!(!demand.accept(7, 1, 1, &stats));
        assert!(!demand.accept(6, 99, 1, &stats));
        assert_eq!(demand.wanted, [false, true]);
        assert!(demand.accept(7, 4, 1, &stats));
        assert_eq!(demand.wanted, [true, true]);
        stats[1].subscribers = 0;
        assert!(demand.accept(7, 5, 0, &stats));
        assert_eq!(demand.wanted, [false, false]);
        stats[0].subscribers = 1;
        assert!(demand.accept(7, 6, 0, &stats[..1]));
        assert_eq!(demand.wanted, [true, false]);
    }
}
