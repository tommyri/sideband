//! Permission-checked opaque video tracks and bounded per-viewer group relay.
//!
//! A publisher may announce a second, lower rendition. Each subscriber that
//! declared it decodes both is forwarded one of them, chosen per subscriber
//! in [`adapt`] and switched only when a new group (a keyframe) begins.
mod adapt;
mod relay;
use crate::{
    events::Cause,
    handlers::Error,
    perms::PermissionService,
    registry::ConnectionRegistry,
    voice::rooms::{Rooms, Shared},
};
use adapt::{Link, Selection};
use ss_core::{Id, Permissions};
use ss_proto::{v1, validate::id_to_bytes};
use std::{
    collections::{HashMap, VecDeque},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
use v1::{client_envelope::Msg, server_envelope::Msg as Event};

/// Groups retained per rendition, for the publisher and for each subscriber.
const GROUP_BUDGET: usize = 2;
const MAX_SUBSCRIPTIONS: usize = 16;
const KEYFRAME_INTERVAL: Duration = Duration::from_millis(500);
/// A track carries the full rendition and at most one lower one.
const MAX_RENDITIONS: usize = 2;
/// Largest per-rendition codec description.
const MAX_RENDITION_CONFIG: usize = 4096;

/// Video relay counters, separate from the allocation-free audio path.
#[derive(Debug, Clone, Copy, Default)]
pub struct Stats {
    /// Published screen/video tracks.
    pub active: usize,
    /// Bytes written to downstream streams, including their prefixes.
    pub bytes_forwarded: u64,
    /// Of `bytes_forwarded`, bytes per rendition (full, low).
    pub bytes_by_rendition: [u64; MAX_RENDITIONS],
    /// Downstream groups reset due to cancellation, overflow, or source failure.
    pub resets: u64,
    /// Invalid, unauthorized, or resource-limited incoming groups.
    pub rejected: u64,
    /// Subscribers moved to a lower rendition.
    pub switches_down: u64,
    /// Subscribers moved back to a higher rendition.
    pub switches_up: u64,
    /// Payload offered during full probes.
    pub probe_bytes: u64,
    /// Maximum age of a queued chunk when dequeued, milliseconds.
    pub queue_ms: u64,
    /// Groups dropped on a downstream deadline.
    pub expired: u64,
    /// Queue overflows or active group evictions on a subscriber.
    pub overflow: u64,
    /// Transfers explicitly cancelled by the source or subscription.
    pub cancelled: u64,
}
#[derive(Default)]
struct Counters {
    bytes: AtomicU64,
    rendition_bytes: [AtomicU64; MAX_RENDITIONS],
    resets: AtomicU64,
    rejected: AtomicU64,
    down: AtomicU64,
    up: AtomicU64,
    expired: AtomicU64,
    overflow: AtomicU64,
    cancelled: AtomicU64,
    queue_ms: AtomicU64,
    probe_bytes: AtomicU64,
}
#[derive(Clone)]
struct Cancel(tokio::sync::watch::Sender<bool>);
impl Cancel {
    fn new() -> Self {
        Self(tokio::sync::watch::channel(false).0)
    }
    fn stop(&self) {
        self.0.send_replace(true);
    }
    async fn cancelled(&self) {
        let mut rx = self.0.subscribe();
        if !*rx.borrow_and_update() {
            let _ = rx.changed().await;
        }
    }
}
/// One retained group: its cancel switch and whether its transfer finished.
#[derive(Clone)]
struct Group {
    cancel: Cancel,
    done: Arc<AtomicBool>,
}
impl Group {
    fn new() -> Self {
        Self {
            cancel: Cancel::new(),
            done: Arc::default(),
        }
    }
    fn live(&self) -> bool {
        !self.done.load(Ordering::Relaxed)
    }
}
/// Per-track, per-rendition counters reported to the publisher each second.
#[derive(Default)]
struct RenditionCounters {
    bytes: [AtomicU64; MAX_RENDITIONS],
    resets: [AtomicU32; MAX_RENDITIONS],
}
struct Subscriber {
    user: Id,
    connection: quinn::Connection,
    height: u32,
    fps: u32,
    link: Arc<Link>,
    failed: Arc<AtomicBool>,
    feedback: adapt::Feedback,
    tile: bool,
    /// Rendition choice; always rendition 0 for a viewer that did not opt in.
    select: Selection,
    groups: [VecDeque<Group>; MAX_RENDITIONS],
}
impl Subscriber {
    fn cancel(self) {
        for groups in self.groups {
            cancel_all(groups);
        }
    }
}
struct Track {
    wire: v1::Track,
    owner: Id,
    channel: Id,
    user: Id,
    viewers: HashMap<Id, Subscriber>,
    /// Incoming groups per rendition. A finished group is never cancelled
    /// from here, so a healthy viewer's tail is not reset at a boundary.
    groups: [VecDeque<Group>; MAX_RENDITIONS],
    last_keyframe: [Option<Instant>; MAX_RENDITIONS],
    pending_keyframes: [bool; MAX_RENDITIONS],
    counters: Arc<RenditionCounters>,
    reported: [u32; 3],
    revision: u64,
}
impl Track {
    fn renditions(&self) -> usize {
        self.wire.renditions.len().max(1)
    }
    fn demand(&self) -> [u32; 3] {
        let low = self.low_subscribers();
        let full = u32::try_from(self.viewers.len()).unwrap_or(u32::MAX) - low;
        let probes = self.viewers.values().filter(|s| s.select.probing()).count();
        [full, low, u32::try_from(probes).unwrap_or(u32::MAX)]
    }
    fn low_subscribers(&self) -> u32 {
        let count = self
            .viewers
            .values()
            .filter(|s| s.select.receives_low())
            .count();
        u32::try_from(count).unwrap_or(u32::MAX)
    }
}
pub(crate) struct State {
    tracks: HashMap<u32, Track>,
    // A subscription outlives its packet route. Retired routes never reopen.
    routes: HashMap<u32, u32>,
    links: HashMap<Id, Arc<Link>>,
    registry: Arc<ConnectionRegistry>,
    counters: Arc<Counters>,
}
impl State {
    /// Borrow the live subscription list under the same lock as voice seats.
    /// Only an opted-in screen publication can own this datagram kind.
    pub(super) fn app_audio_viewers(
        &self,
        id: u32,
        owner: Id,
        channel: Id,
    ) -> Option<impl Iterator<Item = Id> + '_> {
        let track = self.tracks.get(self.routes.get(&id)?)?;
        (track.owner == owner && track.channel == channel && track.wire.app_audio)
            .then(|| track.viewers.keys().copied())
    }

    pub(crate) fn new(registry: Arc<ConnectionRegistry>) -> Self {
        Self {
            tracks: HashMap::new(),
            routes: HashMap::new(),
            links: HashMap::new(),
            registry,
            counters: Arc::default(),
        }
    }
    pub(crate) fn snapshot(&self, visible: impl Fn(Id) -> bool) -> Vec<v1::Track> {
        self.tracks
            .values()
            .filter(|t| visible(t.channel))
            .map(|t| t.wire.clone())
            .collect()
    }
    pub(crate) fn channel_events(&self, channel: Id) -> Vec<Event> {
        self.tracks
            .values()
            .filter(|t| t.channel == channel)
            .map(|t| added(&t.wire))
            .collect()
    }
    pub(crate) fn depart(&mut self, conn: Id) -> Vec<Event> {
        let events = self.stop_owned(conn).into_iter().collect();
        for track in self.tracks.values_mut() {
            if let Some(sub) = track.viewers.remove(&conn) {
                sub.cancel();
                hint(&self.registry, track);
                report_demand(&self.registry, track);
            }
        }
        self.links.remove(&conn);
        events
    }
    // A connection can own at most one publication.
    fn stop_owned(&mut self, conn: Id) -> Option<Event> {
        let id = self
            .tracks
            .iter()
            .find_map(|(id, t)| (t.owner == conn).then_some(*id))?;
        self.remove(id)
    }
    fn remove(&mut self, id: u32) -> Option<Event> {
        let track = self.tracks.remove(&id)?;
        self.routes.remove(&track.wire.media_id);
        for groups in track.groups {
            cancel_all(groups);
        }
        for (_, sub) in track.viewers {
            sub.cancel();
        }
        Some(Event::TrackRemoved(v1::TrackRemoved { track_id: id }))
    }
    pub(crate) fn refresh(&mut self, perms: &PermissionService) -> Vec<Event> {
        let revoked: Vec<_> = self
            .tracks
            .iter()
            .filter(|(_, t)| {
                !allowed(
                    perms,
                    t.user,
                    t.channel,
                    Permissions::VIEW_CHANNEL | Permissions::STREAM,
                )
            })
            .map(|(id, _)| *id)
            .collect();
        let events = revoked
            .into_iter()
            .filter_map(|id| self.remove(id))
            .collect();
        for track in self.tracks.values_mut() {
            let removed: Vec<_> = track
                .viewers
                .iter()
                .filter(|(_, s)| !allowed(perms, s.user, track.channel, Permissions::VIEW_CHANNEL))
                .map(|(id, _)| *id)
                .collect();
            let changed = !removed.is_empty();
            for conn in removed {
                if let Some(sub) = track.viewers.remove(&conn) {
                    sub.cancel();
                }
            }
            if changed {
                hint(&self.registry, track);
                report_demand(&self.registry, track);
            }
        }
        events
    }
    fn link(&mut self, conn: Id) -> Arc<Link> {
        Arc::clone(self.links.entry(conn).or_default())
    }
}
fn cancel_all(groups: VecDeque<Group>) {
    for group in groups {
        group.cancel.stop();
    }
}
fn allowed(perms: &PermissionService, user: Id, channel: Id, permission: Permissions) -> bool {
    perms.check(user, Some(channel), permission).is_ok()
}
fn added(t: &v1::Track) -> Event {
    Event::TrackAdded(v1::TrackAdded {
        track_id: t.track_id,
        user_id: t.user_id.clone(),
        conn_id: t.conn_id.clone(),
        kind: t.kind,
        codec: t.codec.clone(),
        channel_id: t.channel_id.clone(),
        app_audio: t.app_audio,
        media_id: t.media_id,
        renditions: t.renditions.clone(),
    })
}
fn hint(registry: &ConnectionRegistry, track: &Track) {
    // The hint picks the full rendition's preset. Use the viewers' highest
    // requested limits; any unspecified preference leaves that dimension
    // uncapped (zero). The relay serves lower preferences from the low
    // rendition when there is one.
    let height = if track.viewers.values().any(|s| s.height == 0) {
        0
    } else {
        track.viewers.values().map(|s| s.height).max().unwrap_or(0)
    };
    let fps = if track.viewers.values().any(|s| s.fps == 0) {
        0
    } else {
        track.viewers.values().map(|s| s.fps).max().unwrap_or(0)
    };
    registry.enqueue(
        track.owner,
        v1::ServerEnvelope {
            request_id: 0,
            msg: Some(Event::SubscriberHint(v1::SubscriberHint {
                track_id: track.wire.track_id,
                max_height: height,
                max_fps: fps,
                viewer_count: u32::try_from(track.viewers.len()).unwrap_or(u32::MAX),
            })),
        },
    );
}

/// Start and stop each encoder without waiting for the periodic repair report.
fn report_demand(registry: &ConnectionRegistry, track: &mut Track) {
    if track.wire.media_id != 0 && track.demand() != track.reported {
        registry.enqueue(track.owner, stats_envelope(track, false));
    }
}

/// Per-rendition report for the publisher. `drain` resets the interval counters.
fn stats_envelope(track: &mut Track, drain: bool) -> v1::ServerEnvelope {
    let renditions = (0..track.renditions())
        .map(|index| {
            let on = track
                .viewers
                .values()
                .filter(|s| usize::from(s.select.rendition()) == index);
            let (mut subscribers, mut congested, mut backlog) = (0_u32, 0_u32, 0_u32);
            for sub in on {
                subscribers += 1;
                if sub.link.congested() {
                    congested += 1;
                }
                backlog = backlog.max(sub.link.backlog_ms());
            }
            if index == 1 {
                // A viewer probing the full rendition still receives the low one.
                subscribers = track.low_subscribers();
            }
            let (bytes, resets) = if drain {
                (
                    track.counters.bytes[index].swap(0, Ordering::Relaxed),
                    track.counters.resets[index].swap(0, Ordering::Relaxed),
                )
            } else {
                (0, 0)
            };
            v1::RenditionStats {
                index: u32::try_from(index).unwrap_or(0),
                subscribers,
                congested,
                resets,
                max_backlog_ms: backlog,
                bytes,
            }
        })
        .collect();
    track.reported = track.demand();
    track.revision += 1;
    v1::ServerEnvelope {
        request_id: 0,
        msg: Some(Event::SubscriberStats(v1::SubscriberStats {
            revision: track.revision,
            media_id: track.wire.media_id,
            full_probes: track.reported[2],
            track_id: track.wire.track_id,
            renditions,
        })),
    }
}

/// What a command did: its answer, and the events that announce it.
struct Outcome {
    ack: v1::ack::Result,
    events: Vec<Event>,
}

/// Owns video policy and receives uni streams after authenticated Hello.
pub struct Streams {
    rooms: Arc<Shared>,
    perms: Arc<PermissionService>,
    counters: Arc<Counters>,
}
impl Streams {
    pub(crate) fn new(rooms: Arc<Shared>, perms: Arc<PermissionService>) -> Self {
        let counters = Arc::clone(&rooms.read().video.counters);
        Self {
            rooms,
            perms,
            counters,
        }
    }
    /// Current publication count and cumulative forwarding/reset totals.
    pub fn stats(&self) -> Stats {
        Stats {
            active: self.rooms.read().video.tracks.len(),
            bytes_forwarded: self.counters.bytes.load(Ordering::Relaxed),
            bytes_by_rendition: [
                self.counters.rendition_bytes[0].load(Ordering::Relaxed),
                self.counters.rendition_bytes[1].load(Ordering::Relaxed),
            ],
            resets: self.counters.resets.load(Ordering::Relaxed),
            rejected: self.counters.rejected.load(Ordering::Relaxed),
            switches_down: self.counters.down.load(Ordering::Relaxed),
            switches_up: self.counters.up.load(Ordering::Relaxed),
            expired: self.counters.expired.load(Ordering::Relaxed),
            overflow: self.counters.overflow.load(Ordering::Relaxed),
            cancelled: self.counters.cancelled.load(Ordering::Relaxed),
            queue_ms: self.counters.queue_ms.load(Ordering::Relaxed),
            probe_bytes: self.counters.probe_bytes.load(Ordering::Relaxed),
        }
    }
    pub(crate) fn dispatch(
        &self,
        cause: Cause,
        user: Id,
        command: &Msg,
    ) -> Option<Result<v1::ack::Result, Error>> {
        match command {
            Msg::StartStream(_)
            | Msg::PauseStream(_)
            | Msg::StopStream(_)
            | Msg::SubscribeTrack(_)
            | Msg::UnsubscribeTrack(_)
            | Msg::SetPreferredQuality(_)
            | Msg::RequestKeyframe(_) => Some(self.command(cause, user, command)),
            _ => None,
        }
    }
    fn command(&self, cause: Cause, user: Id, command: &Msg) -> Result<v1::ack::Result, Error> {
        let mut rooms = self.rooms.write_for(cause);
        let Outcome { ack, events } = self.apply(&mut rooms, cause.conn, user, command)?;
        rooms.announce(events);
        Ok(ack)
    }
    fn apply(
        &self,
        rooms: &mut Rooms,
        conn: Id,
        user: Id,
        command: &Msg,
    ) -> Result<Outcome, Error> {
        let mut outcome = Outcome {
            ack: v1::ack::Result::Empty(v1::Empty {}),
            events: Vec::new(),
        };
        if matches!(command, Msg::StopStream(_)) {
            outcome.events.extend(rooms.video.stop_owned(conn));
            return Ok(outcome);
        }
        let channel = rooms
            .seat(conn)
            .ok_or(Error::Invalid("join voice before using video"))?
            .channel;
        if !allowed(&self.perms, user, channel, Permissions::VIEW_CHANNEL) {
            return Err(Error::Forbidden("missing view channel"));
        }
        if let Msg::PauseStream(pause) = command {
            return pause_track(&mut rooms.video, conn, channel, pause.track_id);
        }
        if let Msg::StartStream(start) = command {
            return start_track(rooms, &self.perms, conn, user, channel, start);
        }
        let id = target_track(command)?;
        let subscribed = rooms
            .video
            .tracks
            .values()
            .filter(|t| t.viewers.contains_key(&conn))
            .count();
        let connection = rooms
            .send_target(conn)
            .ok_or(Error::Invalid("unknown connection"))?
            .0
            .clone();
        let link = rooms.video.link(conn);
        let registry = Arc::clone(&rooms.video.registry);
        let track = rooms
            .video
            .tracks
            .get_mut(&id)
            .ok_or(Error::NotFound("unknown video track"))?;
        if track.channel != channel || track.owner == conn {
            return Err(Error::Forbidden("video belongs to another channel or self"));
        }
        match command {
            Msg::SubscribeTrack(subscribe) => {
                let cap = quality_cap(track, subscribe.max_height, subscribe.max_fps)?;
                if let std::collections::hash_map::Entry::Vacant(entry) = track.viewers.entry(conn)
                {
                    if subscribed >= MAX_SUBSCRIPTIONS {
                        return Err(Error::Invalid("too many video subscriptions"));
                    }
                    let now = Instant::now();
                    let mut select = Selection::new(subscribe.renditions, now);
                    select.prefer_full(subscribe.prefer_full);
                    let effect = select.set_cap(cap, now);
                    entry.insert(Subscriber {
                        user,
                        connection,
                        height: subscribe.max_height,
                        fps: subscribe.max_fps,
                        link,
                        failed: Arc::default(),
                        feedback: adapt::Feedback::default(),
                        tile: subscribe.tile,
                        select,
                        groups: Default::default(),
                    });
                    apply_preference(&registry, track, effect);
                    if effect != adapt::Cap::Down {
                        request_keyframe(&registry, track, 0);
                    }
                }
            }
            Msg::UnsubscribeTrack(_) => {
                if let Some(sub) = track.viewers.remove(&conn) {
                    sub.cancel();
                    hint(&registry, track);
                    report_demand(&registry, track);
                }
            }
            Msg::SetPreferredQuality(quality) => {
                prefer(&registry, track, conn, quality)?;
                if quality.sample.is_none() {
                    adapt::schedule_probe(&mut rooms.video, conn, Instant::now());
                }
            }
            Msg::RequestKeyframe(_) => {
                let rendition = track
                    .viewers
                    .get(&conn)
                    .ok_or(Error::Forbidden("subscribe before requesting keyframes"))?
                    .select
                    .rendition();
                request_keyframe(&registry, track, rendition);
            }
            _ => {}
        }
        Ok(outcome)
    }
}

fn target_track(command: &Msg) -> Result<u32, Error> {
    Ok(match command {
        Msg::SubscribeTrack(c) => c.track_id,
        Msg::UnsubscribeTrack(c) => c.track_id,
        Msg::SetPreferredQuality(c) => c.track_id,
        Msg::RequestKeyframe(c) => c.track_id,
        _ => return Err(Error::Invalid("unsupported video command")),
    })
}

fn quality_cap(track: &Track, height: u32, fps: u32) -> Result<u8, Error> {
    if height > 4320 || fps > 240 {
        return Err(Error::Invalid("video preference exceeds limit"));
    }
    Ok(adapt::cap(&track.wire.renditions, height, fps))
}

/// Store a viewer's preference and cap its rendition by it.
fn prefer(
    registry: &ConnectionRegistry,
    track: &mut Track,
    conn: Id,
    quality: &v1::SetPreferredQuality,
) -> Result<(), Error> {
    let cap = quality_cap(track, quality.max_height, quality.max_fps)?;
    let sub = track
        .viewers
        .get_mut(&conn)
        .ok_or(Error::Forbidden("subscribe before setting quality"))?;
    if let Some(sample) = quality.sample {
        if sample.media_id == track.wire.media_id && sample.media_id != 0 {
            sub.feedback.record(sample, Instant::now());
        }
        return Ok(());
    }
    sub.tile = quality.tile;
    sub.select.prefer_full(quality.prefer_full);
    sub.height = quality.max_height;
    sub.fps = quality.max_fps;
    let effect = sub.select.set_cap(cap, Instant::now());
    if effect == adapt::Cap::ProbeEnded {
        // The probe's full groups are over the cap; the low rendition kept flowing.
        cancel_all(std::mem::take(&mut sub.groups[0]));
    }
    apply_preference(registry, track, effect);
    Ok(())
}

fn apply_preference(registry: &ConnectionRegistry, track: &mut Track, effect: adapt::Cap) {
    hint(registry, track);
    report_demand(registry, track);
    if effect == adapt::Cap::Down {
        request_keyframe(registry, track, 1);
    }
}

fn start_track(
    rooms: &mut Rooms,
    perms: &PermissionService,
    conn: Id,
    user: Id,
    channel: Id,
    start: &v1::StartStream,
) -> Result<Outcome, Error> {
    let mut outcome = Outcome {
        ack: v1::ack::Result::Empty(v1::Empty {}),
        events: Vec::new(),
    };
    if !allowed(perms, user, channel, Permissions::STREAM) {
        return Err(Error::Forbidden("missing stream"));
    }
    let codec = start
        .codec
        .clone()
        .ok_or(Error::Invalid("missing video codec"))?;
    if !matches!(
        v1::TrackKind::try_from(start.kind),
        Ok(v1::TrackKind::Screen | v1::TrackKind::Video)
    ) || !valid_codec(&codec)
    {
        return Err(Error::Invalid("invalid video codec or kind"));
    }
    if !valid_renditions(&start.renditions) {
        return Err(Error::Invalid("invalid video renditions"));
    }
    if start.app_audio && start.kind != i32::from(v1::TrackKind::Screen) {
        return Err(Error::Invalid("app audio requires a screen share"));
    }
    if start.resume {
        return resume_track(rooms, conn, channel, start);
    }
    if start.update_track_id != 0 {
        return update_track(rooms, conn, channel, start);
    }
    if rooms.video.tracks.values().any(|t| t.owner == conn) {
        return Err(Error::Invalid("one video track per connection"));
    }
    let id = rooms
        .allocate_track()
        .ok_or(Error::Invalid("track id space exhausted"))?;
    let wire = v1::Track {
        track_id: id,
        user_id: id_to_bytes(user),
        conn_id: id_to_bytes(conn),
        kind: start.kind,
        codec: Some(codec),
        channel_id: id_to_bytes(channel),
        app_audio: start.app_audio,
        media_id: id,
        renditions: start.renditions.clone(),
    };
    outcome.events.push(added(&wire));
    outcome.ack = v1::ack::Result::TrackId(id);
    rooms.video.routes.insert(id, id);
    rooms.video.tracks.insert(
        id,
        Track {
            wire,
            owner: conn,
            user,
            channel,
            viewers: HashMap::new(),
            groups: Default::default(),
            last_keyframe: [None; MAX_RENDITIONS],
            pending_keyframes: [false; MAX_RENDITIONS],
            counters: Arc::default(),
            reported: [0; 3],
            revision: 0,
        },
    );
    Ok(outcome)
}

fn valid_codec(codec: &v1::Codec) -> bool {
    !codec.name.is_empty()
        && codec.name.len() <= 128
        && codec.description.len() <= 65536
        && codec.sample_rate == 0
        && codec.channels == 0
}

fn pause_track(state: &mut State, conn: Id, channel: Id, id: u32) -> Result<Outcome, Error> {
    let track = state
        .tracks
        .get_mut(&id)
        .filter(|t| {
            t.owner == conn
                && t.channel == channel
                && t.wire.kind == i32::from(v1::TrackKind::Screen)
        })
        .ok_or(Error::Forbidden("not your screen share"))?;
    state.routes.remove(&track.wire.media_id);
    track.wire.media_id = 0;
    track.pending_keyframes.fill(false);
    for groups in &mut track.groups {
        cancel_all(std::mem::take(groups));
    }
    for viewer in track.viewers.values_mut() {
        for groups in &mut viewer.groups {
            cancel_all(std::mem::take(groups));
        }
    }
    Ok(Outcome {
        ack: v1::ack::Result::Empty(v1::Empty {}),
        events: vec![added(&track.wire)],
    })
}

fn resume_track(
    rooms: &mut Rooms,
    conn: Id,
    channel: Id,
    start: &v1::StartStream,
) -> Result<Outcome, Error> {
    let id = start.update_track_id;
    if start.kind != i32::from(v1::TrackKind::Screen)
        || !rooms.video.tracks.get(&id).is_some_and(|t| {
            t.owner == conn
                && t.channel == channel
                && t.wire.kind == start.kind
                && t.wire.media_id == 0
        })
        || start
            .renditions
            .first()
            .is_some_and(|r| r.codec != start.codec)
    {
        return Err(Error::Invalid("expected a paused screen share"));
    }
    let media = rooms
        .allocate_track()
        .ok_or(Error::Invalid("track id space exhausted"))?;
    let state = &mut rooms.video;
    let track = state
        .tracks
        .get_mut(&id)
        .ok_or(Error::NotFound("missing share"))?;
    track.wire.media_id = media;
    track.wire.codec.clone_from(&start.codec);
    track.wire.app_audio = start.app_audio;
    track.wire.renditions.clone_from(&start.renditions);
    track.last_keyframe = [None; MAX_RENDITIONS];
    track.counters = Arc::default();
    track.reported = [0; 3];
    let now = Instant::now();
    for sub in track.viewers.values_mut() {
        sub.feedback = adapt::Feedback::default();
        sub.failed = Arc::default();
        sub.select
            .restart(adapt::cap(&start.renditions, sub.height, sub.fps), now);
    }
    state.routes.insert(media, id);
    hint(&state.registry, track);
    report_demand(&state.registry, track);
    Ok(Outcome {
        ack: v1::ack::Result::TrackId(id),
        events: vec![added(&track.wire)],
    })
}

/// Only the full encoder is replaced. In particular, no change to source
/// ownership, app audio, subscriptions or the independently running low lane.
fn update_track(
    rooms: &mut Rooms,
    conn: Id,
    channel: Id,
    start: &v1::StartStream,
) -> Result<Outcome, Error> {
    let id = start.update_track_id;
    let registry = &rooms.video.registry;
    let track = rooms
        .video
        .tracks
        .get_mut(&id)
        .filter(|t| t.owner == conn && t.channel == channel)
        .ok_or(Error::Forbidden("not your publication"))?;
    let wire = &mut track.wire;
    if wire.media_id == 0
        || wire.kind != start.kind
        || wire.app_audio != start.app_audio
        || start.renditions.is_empty()
        || wire.renditions.len() != start.renditions.len()
        || wire.renditions[1..] != start.renditions[1..]
        || start.renditions[0].codec != start.codec
    {
        return Err(Error::Invalid("invalid publication change"));
    }
    wire.codec.clone_from(&start.codec);
    wire.renditions.clone_from(&start.renditions);
    let now = Instant::now();
    let mut needs_low = false;
    for sub in track.viewers.values_mut() {
        let cap = adapt::cap(&wire.renditions, sub.height, sub.fps);
        match sub.select.set_cap(cap, now) {
            adapt::Cap::Down => needs_low = true,
            adapt::Cap::ProbeEnded => cancel_all(std::mem::take(&mut sub.groups[0])),
            adapt::Cap::Unchanged => {}
        }
    }
    report_demand(registry, track);
    if needs_low {
        request_keyframe(registry, track, 1);
    }
    Ok(Outcome {
        ack: v1::ack::Result::TrackId(id),
        events: vec![added(&track.wire)],
    })
}

/// Empty, or the full rendition then at most one lower one, numbered in order.
fn valid_renditions(renditions: &[v1::Rendition]) -> bool {
    renditions.len() <= MAX_RENDITIONS
        && renditions.iter().enumerate().all(|(i, r)| {
            usize::try_from(r.index).is_ok_and(|index| index == i)
                && (1..=7680).contains(&r.width)
                && (1..=4320).contains(&r.height)
                && (1..=240).contains(&r.fps)
                && r.codec.as_ref().is_none_or(|codec| {
                    // An H.264 or HEVC configuration is well under 1 KiB; the
                    // bound keeps a track in a Welcome small.
                    valid_codec(codec) && codec.description.len() <= MAX_RENDITION_CONFIG
                })
        })
        && renditions
            .windows(2)
            .all(|pair| pair[1].height <= pair[0].height && pair[1].fps <= pair[0].fps)
}

/// Relay a keyframe request for one rendition, at most once per 500 ms each.
fn request_keyframe(registry: &ConnectionRegistry, track: &mut Track, rendition: u8) {
    if track.wire.media_id == 0 {
        return;
    }
    let index = usize::from(rendition).min(MAX_RENDITIONS - 1);
    let now = Instant::now();
    track.pending_keyframes[index] = true;
    if track.last_keyframe[index].is_none_or(|last| now.duration_since(last) >= KEYFRAME_INTERVAL) {
        track.pending_keyframes[index] = false;
        track.last_keyframe[index] = Some(now);
        registry.enqueue(
            track.owner,
            v1::ServerEnvelope {
                request_id: 0,
                msg: Some(Event::RequestKeyframe(v1::RequestKeyframe {
                    track_id: track.wire.track_id,
                    rendition: u32::from(rendition),
                })),
            },
        );
    }
}
