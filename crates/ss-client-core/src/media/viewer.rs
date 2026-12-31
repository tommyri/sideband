//! One uni-stream demultiplexer per connection, with one pending GOP per
//! viewer and rendition.
use super::{GroupReader, ShareMix, app_audio, viewer_sound::Sound};
use crate::{
    Client, ConnectionState, Error, StateStore,
    connection::{Command, MediaLink},
};
use parking_lot::Mutex;
use ss_proto::v1::{self, client_envelope::Msg};
use std::{
    collections::BTreeMap,
    sync::{
        Arc, OnceLock, Weak,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::sync::{Notify, mpsc, oneshot};

const MAX_SUBSCRIPTIONS: usize = 8;

#[derive(Default)]
struct Slot {
    listener: OnceLock<Weak<VideoSubscription>>,
    pending: Mutex<Pending>,
    notify: Notify,
}

#[derive(Default)]
struct Pending {
    media_id: u32,
    app_audio: bool,
    paused: bool,
    // Reject slow header completions from a previous watch of the same route.
    watching_since: Option<Instant>,
    first_header: Option<Instant>,
    audio: app_audio::Inbox,
    /// Pending group per rendition (full, low).
    group: [Option<GroupReader>; 2],
    /// Newest group id seen per rendition; each rendition numbers its own.
    newest: [Option<u32>; 2],
}

impl Pending {
    fn accepts(&self, accepted: Instant, route: u32, lane: usize, group: u32) -> bool {
        route != 0
            && route == self.media_id
            && !self.paused
            && self.watching_since.is_some_and(|since| accepted >= since)
            && self.newest[lane].is_none_or(|old| group.wrapping_sub(old).cast_signed() > 0)
    }
}

impl Slot {
    fn offer(&self, accepted: Instant, group: GroupReader) {
        let lane = usize::from(group.header.rendition());
        let id = group.header.group_id;
        let mut pending = self.pending.lock();
        if pending.accepts(accepted, group.header.media.track_id, lane, id) {
            pending.first_header.get_or_insert_with(Instant::now);
            pending.newest[lane] = Some(id);
            pending.group[lane] = Some(group);
            self.notify.notify_one();
        }
    }
}
/// Shared by the clones of one media link; never creates competing accept loops.
#[derive(Default)]
pub(crate) struct Hub {
    generation: u64,
    link: usize,
    header_stats: Arc<Mutex<(usize, u64)>>,
    // A new voice worker replaces this reference. Retaining a viewer never
    // keeps the previous worker's gate alive.
    local_deaf: Weak<AtomicBool>,
    slots: Arc<Mutex<BTreeMap<u32, Arc<Slot>>>>,
}

impl Hub {
    // Keep the subscription but discard every queued packet on the old route.
    // Local visibility pause and publisher privacy are independent.
    pub(crate) fn update(&self, track: u32, media_id: u32, app_audio: bool) {
        if let Some(slot) = self.slots.lock().get(&track) {
            let mut pending = slot.pending.lock();
            if pending.media_id != media_id {
                *pending = Pending {
                    media_id,
                    app_audio,
                    paused: pending.paused,
                    watching_since: pending.watching_since,
                    ..Pending::default()
                };
                slot.notify.notify_one();
            }
        }
    }

    // Release both hub and slot locks before decoding or consulting the
    // state mirror. No heap allocation on the worker's regular 10 ms tick.
    pub(crate) fn listeners(&self) -> [Option<Arc<VideoSubscription>>; MAX_SUBSCRIPTIONS] {
        let slots = self.slots.lock();
        let mut active = slots
            .values()
            .filter_map(|slot| slot.listener.get()?.upgrade());
        std::array::from_fn(|_| active.next())
    }

    pub(crate) fn bind_deafen(&mut self, deaf: &Arc<AtomicBool>) {
        self.local_deaf = Arc::downgrade(deaf);
    }

    fn deafened(&self) -> bool {
        self.local_deaf
            .upgrade()
            .is_some_and(|flag| flag.load(Ordering::Relaxed))
    }

    /// The datagram pump only queues opaque payloads. Never decode on it or
    /// let packets from an old connection enter a new subscription.
    pub(crate) fn offer_audio(&self, link: usize, bytes: &bytes::Bytes, at: Instant) {
        if link != self.link || self.deafened() {
            return;
        }
        let Ok((header, opus)) = ss_net::media::DatagramHeader::parse_app_audio(bytes) else {
            return;
        };
        // At most eight slots. Match the packet route, never an old watch ID.
        for slot in self.slots.lock().values() {
            let mut pending = slot.pending.lock();
            if pending.media_id != 0
                && pending.media_id == header.track_id
                && pending.app_audio
                && !pending.paused
            {
                pending.audio.push(app_audio::Packet {
                    header,
                    payload: bytes.slice_ref(opus),
                    at,
                });
                break;
            }
        }
    }
}
/// Audio render timestamp paired with the local monotonic clock (not DAC latency).
#[derive(Clone, Copy, Debug)]
pub struct AudioClock {
    /// Wrapping 48 kHz position.
    pub timestamp: u32,
    /// Instant at which that position was mixed.
    pub at: Instant,
}
impl AudioClock {
    /// Extrapolate briefly; stale audio is not a synchronization reference.
    #[must_use]
    pub fn now(self) -> Option<u32> {
        let elapsed = self.at.elapsed();
        (elapsed < Duration::from_millis(250)).then(|| self.after(elapsed))
    }

    // A publication uses a single monotonic epoch even when the microphone
    // is idle or changes device. Wrap at the same point as the wire clock.
    pub(super) fn after(self, elapsed: Duration) -> u32 {
        let ticks = (elapsed.as_micros() * 48 / 1000) % (1_u128 << 32);
        self.timestamp
            .wrapping_add(u32::try_from(ticks).unwrap_or_default())
    }
}
/// The viewer's choice applies to one watched track, including after a pause.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlaybackQuality {
    /// Let the relay follow this viewer's link.
    #[default]
    Auto,
    /// Stay on the publisher's lower rendition.
    DataSaver,
    /// Favor the full stream until the link repeatedly falls behind.
    PreferFull,
}

/// Physical size is meaningful only for grid tiles and thumbnails. A focused
/// picture has no layout cap, even on a small display.
#[derive(Default, Clone, Copy)]
struct Preference {
    choice: PlaybackQuality,
    tile: Option<(u32, u32)>,
    sent: (u32, u32, bool),
}

enum Change {
    Choice(PlaybackQuality),
    Tile(Option<(u32, u32)>),
}

impl Preference {
    fn limits(self, low: Option<&v1::Rendition>) -> (u32, u32, bool) {
        if let Some(low) = low
            && (self.choice == PlaybackQuality::DataSaver
                || (self.choice == PlaybackQuality::Auto && fits_tile(self.tile, low)))
        {
            return (low.height, low.fps, false);
        }
        (0, 0, self.choice == PlaybackQuality::PreferFull)
    }
}

// A letterboxed image is limited by the first edge it reaches.
fn fits_tile(tile: Option<(u32, u32)>, low: &v1::Rendition) -> bool {
    tile.is_some_and(|(w, h)| w <= low.width || h <= low.height)
}

/// A generation-bound video subscription. Drop unsubscribes and frees queued media.
pub struct VideoSubscription {
    /// Initial announcement. Only the subscription identity stays fixed.
    pub track: v1::Track,
    slot: Arc<Slot>,
    slots: Arc<Mutex<BTreeMap<u32, Arc<Slot>>>>,
    commands: mpsc::Sender<Command>,
    store: StateStore,
    generation: u64,
    media: MediaLink,
    sound: Mutex<Sound>,
    // Serialize control changes only. Neither media pump takes this lock.
    quality: tokio::sync::Mutex<Preference>,
}
impl VideoSubscription {
    /// Connection-wide peak pending header reads and cumulative timeouts.
    pub fn header_stats(&self) -> (usize, u64) {
        *self.media.video.lock().header_stats.lock()
    }

    /// First header routed to this watch, including one received before
    /// its control acknowledgement.
    pub fn first_header(&self) -> Option<Instant> {
        self.slot.pending.lock().first_header
    }

    /// Current video packet route. A zero route means the publisher paused.
    pub fn media_id(&self) -> u32 {
        self.slot.pending.lock().media_id
    }

    fn audible(&self) -> bool {
        let p = self.slot.pending.lock();
        p.media_id != 0 && p.app_audio
    }

    /// Current publisher description, including the current source's renditions.
    pub fn current_track(&self) -> Option<v1::Track> {
        let state = self.store.read();
        (state.generation == self.generation)
            .then(|| state.tracks.get(&self.track.track_id).cloned())
            .flatten()
    }

    /// The actual lower level, if the publisher supplies a smaller picture
    /// or lower frame rate. The relay cannot manufacture intermediate levels.
    pub fn data_saver_rendition(&self) -> Option<v1::Rendition> {
        let track = self.current_track()?;
        let [full, low] = track.renditions.as_slice() else {
            return None;
        };
        (low.height < full.height || low.fps < full.fps).then(|| low.clone())
    }

    /// Whether Auto can serve this physical tile using the smaller picture.
    pub fn fits_lower_level(&self, tile: Option<(u32, u32)>) -> bool {
        self.data_saver_rendition()
            .is_some_and(|low| fits_tile(tile, &low))
    }

    /// Change only the layout hint. A missing tile means no size restriction.
    pub async fn set_video_tile(&self, tile: Option<(u32, u32)>) -> Result<(), Error> {
        self.update_limits(Change::Tile(tile)).await
    }

    /// Change the viewer's preference without overwriting the current layout.
    pub async fn set_quality(&self, quality: PlaybackQuality) -> Result<(), Error> {
        self.update_limits(Change::Choice(quality)).await
    }

    async fn update_limits(&self, change: Change) -> Result<(), Error> {
        let mut current = self.quality.lock().await;
        if !self.valid() {
            return Err(Error::Disconnected);
        }
        let low = self.data_saver_rendition();
        let mut next = *current;
        match change {
            Change::Choice(PlaybackQuality::DataSaver) if low.is_none() => {
                return Err(Error::Protocol("lower rendition unavailable"));
            }
            Change::Choice(choice) => next.choice = choice,
            Change::Tile(tile) => next.tile = tile,
        }
        let limits = next.limits(low.as_ref());
        if (current.sent != limits || next.tile.is_some() != current.tile.is_some())
            && !self.slot.pending.lock().paused
        {
            let (max_height, max_fps, prefer_full) = limits;
            self.command(Msg::SetPreferredQuality(v1::SetPreferredQuality {
                tile: next.tile.is_some(),
                sample: None,
                track_id: self.track.track_id,
                max_height,
                max_fps,
                prefer_full,
            }))
            .await?;
            next.sent = limits;
        }
        *current = next;
        Ok(())
    }

    /// Best-effort feedback. Dropping a sample must never delay pause,
    /// placement or recovery controls.
    pub async fn report_playback(&self, sample: v1::PlaybackSample) {
        {
            let pending = self.slot.pending.lock();
            if pending.paused || pending.media_id != sample.media_id {
                return;
            }
        }
        let msg = Msg::SetPreferredQuality(v1::SetPreferredQuality {
            track_id: self.track.track_id,
            sample: Some(sample),
            ..Default::default()
        });
        let _ = tokio::time::timeout(Duration::from_millis(500), self.command(msg)).await;
    }

    /// Attach to the voice session's output once per watched publication.
    /// The worker holds only a weak reference between render calls.
    pub fn enable_share_sound(self: &Arc<Self>) -> Option<ShareMix> {
        if !self.audible() || !self.valid() {
            return None;
        }
        let mut sound = self.sound.lock();
        if sound.mix.is_none() {
            let slots = self.slots.lock();
            let first = !slots.values().any(|slot| slot.listener.get().is_some());
            self.slot.listener.set(Arc::downgrade(self)).ok()?;
            sound.mix = Some(ShareMix::new(sound.focus.unwrap_or(first)));
        }
        sound.mix
    }

    /// Preferences follow the subscription, even when the picture is hidden.
    pub fn share_mix(&self) -> Option<ShareMix> {
        self.sound.lock().mix
    }

    /// The output gate applies to every share without changing its mix.
    pub fn share_deafened(&self) -> bool {
        self.media.video.lock().deafened()
    }

    /// Change local app sound only. Discard queued audio across silent periods.
    pub fn set_share_mix(&self, mix: ShareMix) -> Result<(), Error> {
        if mix.volume > 100 {
            return Err(Error::Voice("share volume exceeds 100%".into()));
        }
        let mut sound = self.sound.lock();
        let previous = sound.mix.ok_or(Error::Protocol("share sound inactive"))?;
        if previous.muted != mix.muted {
            sound.manual_mute = true;
        }
        self.apply_mix(&mut sound, previous, mix);
        Ok(())
    }

    /// Follow the selected picture until the listener explicitly mutes or
    /// unmutes this share. Volume and conversation attenuation are independent.
    pub fn focus_share_sound(&self, focused: bool) {
        let mut sound = self.sound.lock();
        sound.focus = Some(focused);
        if !sound.manual_mute
            && let Some(previous) = sound.mix
        {
            let mix = ShareMix {
                muted: !focused,
                ..previous
            };
            self.apply_mix(&mut sound, previous, mix);
        }
    }

    fn apply_mix(&self, sound: &mut Sound, previous: ShareMix, mix: ShareMix) {
        if previous.silent() != mix.silent() {
            sound.clear();
            self.slot.pending.lock().audio = app_audio::Inbox::default();
        }
        sound.mix = Some(mix);
    }

    /// Pull one 10 ms stereo quantum on a playback worker, outside the audio
    /// callback. The clock describes its first sample. Clear queued sound on
    /// deafen, pause, access loss or disconnect, including any decoder tail.
    pub fn render_app_audio(
        &self,
        now: Instant,
        output: &mut ss_audio::mixer::StereoFrame,
    ) -> Result<Option<AudioClock>, Error> {
        output.fill(0.0);
        let audible =
            self.audible() && !self.media.video.lock().deafened() && self.can_receive(true);
        let mut sound = self.sound.lock();
        if sound.mix.is_some() {
            return Err(Error::Protocol("voice worker owns share playback"));
        }
        self.pull(&mut sound, audible, now, output)
    }

    pub(crate) fn mix_into(
        &self,
        mixer: &mut ss_audio::mixer::Mixer,
        speaking: bool,
        deaf: bool,
        ahead: Duration,
        now: Instant,
    ) {
        let audible = !deaf && self.can_receive(true);
        let mut sound = self.sound.lock();
        let mut samples = [0.; 960];
        match self.pull(&mut sound, audible, now, &mut samples) {
            Ok(Some(clock)) => sound.add(mixer, &samples, speaking, clock, ahead),
            Ok(None) => sound.clock = None,
            Err(_) => sound.clear(),
        }
    }

    fn pull(
        &self,
        sound: &mut Sound,
        audible: bool,
        now: Instant,
        output: &mut ss_audio::mixer::StereoFrame,
    ) -> Result<Option<AudioClock>, Error> {
        let mut pending = self.slot.pending.lock();
        if sound.route != pending.media_id {
            sound.clear();
            sound.route = pending.media_id;
        }
        let packets = pending.audio.drain();
        let paused = pending.paused || pending.media_id == 0 || !pending.app_audio;
        drop(pending);
        if paused || !audible || sound.mix.is_some_and(ShareMix::silent) {
            sound.clear();
            return Ok(None);
        }
        app_audio::Playout::render(&mut sound.decoder, packets, now, output)
            .map_err(|e| Error::Voice(e.to_string()))
    }

    /// Recheck on every display tick; a stale frame must not survive access loss.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.can_receive(false)
    }

    // A second device signed in as this user cannot inherit this subscription.
    fn can_receive(&self, audio: bool) -> bool {
        let state = self.store.read();
        state.generation == self.generation
            && state.connection == ConnectionState::Connected
            && state.tracks.contains_key(&self.track.track_id)
            && state
                .own_conn
                .and_then(|id| state.voice_states.get(&id))
                .is_some_and(|seat| {
                    seat.channel_id.as_ref() == Some(&self.track.channel_id)
                        && (!audio || !seat.self_deaf)
                })
            && ss_core::Id::try_from(self.track.channel_id.as_ref())
                .ok()
                .and_then(|id| state.permissions(id))
                .is_some_and(|p| {
                    p.contains(ss_core::Permissions::VIEW_CHANNEL | ss_core::Permissions::CONNECT)
                })
    }
    /// Wait for the newest GOP of either rendition; superseded pending groups
    /// are reset on drop. Feed them to a [`super::Switcher`].
    pub async fn next_group(&self) -> Option<GroupReader> {
        loop {
            let notified = self.slot.notify.notified();
            if !self.valid() {
                return None;
            }
            let pending = self
                .slot
                .pending
                .lock()
                .group
                .iter_mut()
                .find_map(Option::take);
            if let Some(group) = pending {
                return Some(group);
            }
            tokio::select! { ()=notified=>{}, ()=tokio::time::sleep(Duration::from_millis(100))=>{} }
        }
    }
    /// Codec of `rendition`: its own when announced, else the track's.
    #[must_use]
    pub fn codec(&self, rendition: u8) -> Option<v1::Codec> {
        let state = self.store.read();
        if state.generation != self.generation {
            return None;
        }
        let current = state.tracks.get(&self.track.track_id)?;
        current
            .renditions
            .get(usize::from(rendition))
            .and_then(|r| r.codec.as_ref())
            .or(current.codec.as_ref())
            .cloned()
    }
    /// Request an IDR; caller throttles recovery requests.
    pub async fn request_keyframe(&self) -> Result<(), Error> {
        self.command(Msg::RequestKeyframe(v1::RequestKeyframe {
            track_id: self.track.track_id,
            rendition: 0,
        }))
        .await
    }
    /// Pause network delivery while retaining this track's exclusive local slot.
    /// Discard pending media so the next visible picture starts with a new group.
    pub async fn pause(&self) -> Result<(), Error> {
        // Don't keep playing sound while a previous control request waits
        // for the relay. A queued resume could reopen the slot before our
        // turn, so close it again once we own the control lock.
        let _control = if let Ok(guard) = self.quality.try_lock() {
            guard
        } else {
            self.pause_local();
            self.quality.lock().await
        };
        self.pause_local();
        self.command(Msg::UnsubscribeTrack(v1::UnsubscribeTrack {
            track_id: self.track.track_id,
        }))
        .await
    }

    fn pause_local(&self) {
        let mut sound = self.sound.lock();
        let mut pending = self.slot.pending.lock();
        sound.clear();
        pending.audio = app_audio::Inbox::default();
        pending.paused = true;
        pending.group = [None, None];
    }

    /// Start or resume delivery after releasing any host client lock.
    pub async fn subscribe(&self) -> Result<(), Error> {
        let mut quality = self.quality.lock().await;
        // A source change can remove the low lane while this viewer is
        // hidden. Keep the preference and accept the only available picture.
        let (max_height, max_fps, prefer_full) =
            quality.limits(self.data_saver_rendition().as_ref());
        // The first keyframe may arrive before the control reply.
        {
            let mut pending = self.slot.pending.lock();
            if pending.paused {
                pending.watching_since = Some(Instant::now());
                pending.first_header = None;
                pending.paused = false;
            }
        }
        let result = self
            .command(Msg::SubscribeTrack(v1::SubscribeTrack {
                tile: quality.tile.is_some(),
                track_id: self.track.track_id,
                renditions: true,
                max_height,
                max_fps,
                prefer_full,
            }))
            .await;
        if result.is_ok() {
            quality.sent = (max_height, max_fps, prefer_full);
        } else {
            self.pause_local();
        }
        result
    }
    async fn command(&self, message: Msg) -> Result<(), Error> {
        if !self.valid() {
            return Err(Error::Disconnected);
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
            .map_err(|_| Error::Disconnected)?;
        response.await.map_err(|_| Error::Disconnected)??;
        Ok(())
    }
    /// App audio has its own clock even if the sharer's microphone is muted.
    /// Use the microphone reference only for video-only publications.
    #[must_use]
    pub fn audio_clock(&self) -> Option<AudioClock> {
        if self.media_id() == 0 {
            return None;
        }
        if self.audible() {
            let sound = self.sound.lock();
            return sound.clock.filter(|_| sound.route == self.media_id());
        }
        let state = self.store.read();
        let voice = state.tracks.values().find(|t| {
            t.kind == v1::TrackKind::Audio as i32
                && t.user_id == self.track.user_id
                && t.conn_id == self.track.conn_id
        })?;
        self.media.audio_clocks.lock().get(&voice.track_id).copied()
    }
}
impl Drop for VideoSubscription {
    fn drop(&mut self) {
        self.slots.lock().remove(&self.track.track_id);
        let (reply, _) = oneshot::channel();
        let _ = self.commands.try_send(Command {
            message: Msg::UnsubscribeTrack(v1::UnsubscribeTrack {
                track_id: self.track.track_id,
            }),
            generation: self.generation,
            replayable: false,
            leaves: None,
            reply,
        });
    }
}
impl Client {
    /// Reserve one local slot per track, independent of the presentation target.
    pub fn prepare_video(&self, track_id: u32) -> Result<VideoSubscription, Error> {
        let (track, generation) = {
            let state = self.store.read();
            let track = state
                .tracks
                .get(&track_id)
                .filter(|t| t.kind == v1::TrackKind::Screen as i32)
                .cloned()
                .ok_or(Error::Protocol("screen track unavailable"))?;
            (track, state.generation)
        };
        let connection = self.media.quic().ok_or(Error::Disconnected)?;
        let mut hub = self.media.video.lock();
        if hub.generation != generation {
            hub.generation = generation;
            hub.link = connection.stable_id();
            hub.slots = Arc::default();
            let slots = hub.slots.clone();
            hub.header_stats = Arc::default();
            let metrics = hub.header_stats.clone();
            let store = self.store.clone();
            tokio::spawn(async move {
                let mut groups = ss_net::media::stream::IncomingGroups::default();
                loop {
                    if store.read().generation != generation
                        || store.read().connection != ConnectionState::Connected
                    {
                        break;
                    }
                    tokio::select! {
                        result = groups.next(&connection) => {
                            let Ok((at, group)) = result else { break };
                            if store.read().generation != generation {
                                break;
                            }
                            if let Some(slot) = slots.lock().values()
                                .find(|s| s.pending.lock().media_id == group.header.media.track_id)
                            {
                                slot.offer(at, group);
                            }
                        }
                        () = tokio::time::sleep(Duration::from_millis(100)) => {}
                    }
                    *metrics.lock() = groups.stats();
                }
                slots.lock().clear();
            });
        }
        let slots = hub.slots.clone();
        drop(hub);
        let slot = Arc::new(Slot {
            pending: Mutex::new(Pending {
                media_id: track.media_id,
                app_audio: track.app_audio,
                paused: true,
                ..Default::default()
            }),
            ..Default::default()
        });
        {
            let mut slots = slots.lock();
            if slots.contains_key(&track_id) || slots.len() >= MAX_SUBSCRIPTIONS {
                return Err(Error::Protocol("viewer already open or limit reached"));
            }
            // Close the race between the first metadata read and registering the slot.
            let state = self.store.read();
            let current = state.tracks.get(&track_id).ok_or(Error::Disconnected)?;
            let mut pending = slot.pending.lock();
            pending.media_id = current.media_id;
            pending.app_audio = current.app_audio;
            slots.insert(track_id, slot.clone());
        }
        let subscription = VideoSubscription {
            track,
            slot,
            slots,
            commands: self.commands.clone(),
            store: self.store.clone(),
            generation,
            media: self.media.clone(),
            sound: Mutex::default(),
            quality: tokio::sync::Mutex::default(),
        };
        Ok(subscription)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn header_completion_cannot_cross_pause_rewatch_route_or_wrapping_group_order() {
        let old = Instant::now();
        let now = old + Duration::from_millis(1);
        let mut p = Pending {
            media_id: 7,
            watching_since: Some(now),
            newest: [Some(u32::MAX), Some(10)],
            ..Pending::default()
        };
        assert!(!p.accepts(old, 7, 0, 0));
        assert!(!p.accepts(now, 6, 0, 0));
        assert!(p.accepts(now, 7, 0, 0));
        assert!(!p.accepts(now, 7, 1, 10));
        assert!(!p.accepts(now, 7, 1, 9));
        assert!(p.accepts(now, 7, 1, 11));
        p.paused = true;
        assert!(!p.accepts(now, 7, 1, 11));
    }
}
