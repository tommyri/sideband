//! In-memory voice seats, behind one `parking_lot::RwLock` shared with the
//! datagram forwarder: forwarding and snapshots read, membership edits write.
//!
//! One rule keeps every session's picture right: a change is announced
//! before the lock it was made under is released. The methods here note their
//! events in [`News`], and [`Edit`], the only way to change the rooms,
//! publishes them when it is dropped. Publishing never waits: the bus is in
//! memory and each session writes to its own client later. Never hold an
//! [`Edit`] across an `await`.

use std::{
    collections::{HashMap, HashSet},
    ops::{Deref, DerefMut},
    sync::Arc,
};

use parking_lot::{RwLock, RwLockReadGuard, RwLockWriteGuard};
use ss_core::{Id, VoiceProfile};
use ss_proto::{
    v1::{self, server_envelope::Msg as Event},
    validate::id_to_bytes,
};

use crate::{
    events::{Cause, EventBus, VoiceNews},
    registry::ConnectionRegistry,
};

/// The rooms, their lock, and the bus their changes are announced on.
pub(crate) struct Shared {
    rooms: RwLock<Rooms>,
    bus: EventBus,
}

impl Shared {
    pub(crate) fn new(registry: Arc<ConnectionRegistry>, bus: EventBus) -> Self {
        Self {
            rooms: RwLock::new(Rooms::new(registry)),
            bus,
        }
    }

    pub(crate) fn read(&self) -> RwLockReadGuard<'_, Rooms> {
        self.rooms.read()
    }

    /// For changes no command asked for: a disconnect, an expired lease.
    pub(crate) fn write(&self) -> Edit<'_> {
        self.edit(None)
    }

    /// For changes made by the command `cause`.
    pub(crate) fn write_for(&self, cause: Cause) -> Edit<'_> {
        self.edit(Some(cause))
    }

    fn edit(&self, cause: Option<Cause>) -> Edit<'_> {
        Edit {
            rooms: self.rooms.write(),
            bus: &self.bus,
            cause,
        }
    }
}

/// Write access to the rooms. Dropping it publishes what changed, then
/// releases the lock.
pub(crate) struct Edit<'a> {
    rooms: RwLockWriteGuard<'a, Rooms>,
    bus: &'a EventBus,
    cause: Option<Cause>,
}

impl Deref for Edit<'_> {
    type Target = Rooms;

    fn deref(&self) -> &Rooms {
        &self.rooms
    }
}

impl DerefMut for Edit<'_> {
    fn deref_mut(&mut self) -> &mut Rooms {
        &mut self.rooms
    }
}

impl Drop for Edit<'_> {
    fn drop(&mut self) {
        let News { events, mut direct } = std::mem::take(&mut self.rooms.news);
        if events.is_empty() {
            return;
        }
        self.rooms.change += 1;
        let change = self.rooms.change;
        for msg in events {
            let news = VoiceNews {
                change,
                direct: direct.take(),
            };
            self.bus.publish_voice(self.cause, news, msg);
        }
    }
}

/// What the current [`Edit`] has changed so far.
#[derive(Default)]
struct News {
    events: Vec<Event>,
    /// For the connection that entered a room: who was there already.
    direct: Option<(Id, Arc<[Event]>)>,
}

pub(crate) struct Rooms {
    peers: HashMap<Id, Peer>,
    by_user: HashMap<Id, Id>,
    channels: HashMap<Id, HashSet<Id>>,
    server_mute: HashSet<Id>,
    next_track: u32,
    pub(crate) video: crate::media::streams::State,
    news: News,
    /// How many changes have been announced.
    change: u64,
}

struct Peer {
    user: Id,
    connection: quinn::Connection,
    seat: Option<Seat>,
}

#[derive(Clone, Copy)]
pub(crate) struct Seat {
    pub channel: Id,
    pub track: u32,
    pub flags: Flags,
    pub codec_channels: u8,
    pub max_bitrate_bps: u32,
}

/// Mute, deaf, speak, and moved bits stored on a seat. Separate `bool` fields
/// trip the pedantic struct lint without making the hot path clearer.
#[derive(Clone, Copy)]
pub(crate) struct Flags(u8);

impl Flags {
    const SELF_MUTE: u8 = 1;
    const SELF_DEAF: u8 = 1 << 1;
    const SERVER_MUTE: u8 = 1 << 2;
    const CAN_SPEAK: u8 = 1 << 3;
    /// Placed by `MoveUser`, which bypasses `CONNECT`.
    const MOVED: u8 = 1 << 4;

    pub(crate) fn arriving(self_mute: bool, self_deaf: bool, can_speak: bool) -> Self {
        Self(u8::from(self_mute) | (u8::from(self_deaf) << 1) | (u8::from(can_speak) << 3))
    }

    pub(crate) const fn self_mute(self) -> bool {
        self.0 & Self::SELF_MUTE != 0
    }

    pub(crate) const fn self_deaf(self) -> bool {
        self.0 & Self::SELF_DEAF != 0
    }

    pub(crate) const fn server_mute(self) -> bool {
        self.0 & Self::SERVER_MUTE != 0
    }

    pub(crate) const fn can_speak(self) -> bool {
        self.0 & Self::CAN_SPEAK != 0
    }

    pub(crate) const fn moved(self) -> bool {
        self.0 & Self::MOVED != 0
    }

    fn with(self, bit: u8, enabled: bool) -> Self {
        if enabled {
            Self(self.0 | bit)
        } else {
            Self(self.0 & !bit)
        }
    }

    fn set_local(self, self_mute: bool, self_deaf: bool) -> Self {
        self.with(Self::SELF_MUTE, self_mute)
            .with(Self::SELF_DEAF, self_deaf)
    }

    fn with_server_mute(self, muted: bool) -> Self {
        self.with(Self::SERVER_MUTE, muted)
    }

    fn with_speak(self, allowed: bool) -> Self {
        self.with(Self::CAN_SPEAK, allowed)
    }

    fn placed_by(self, placement: Placement) -> Self {
        self.with(Self::MOVED, placement == Placement::Moved)
    }
}

impl Rooms {
    fn new(registry: Arc<ConnectionRegistry>) -> Self {
        Self {
            peers: HashMap::new(),
            by_user: HashMap::new(),
            channels: HashMap::new(),
            server_mute: HashSet::new(),
            next_track: 0,
            video: crate::media::streams::State::new(registry),
            news: News::default(),
            change: 0,
        }
    }

    /// Adds `events` to what this [`Edit`] announces.
    pub(crate) fn announce(&mut self, events: impl IntoIterator<Item = Event>) {
        self.news.events.extend(events);
    }

    pub(crate) fn allocate_track(&mut self) -> Option<u32> {
        let next = self.peek_track()?;
        self.next_track = next;
        Some(next)
    }

    fn peek_track(&self) -> Option<u32> {
        self.next_track
            .checked_add(1)
            .filter(|id| *id <= ss_net::media::MAX_TRACK_ID)
    }

    pub(crate) fn attach(&mut self, conn: Id, user: Id, connection: quinn::Connection) {
        self.peers.insert(
            conn,
            Peer {
                user,
                connection,
                seat: None,
            },
        );
    }

    pub(crate) fn reattach(&mut self, conn: Id, user: Id, connection: quinn::Connection) -> bool {
        let Some(peer) = self.peers.get_mut(&conn) else {
            return false;
        };
        if peer.user != user || peer.seat.is_none() {
            return false;
        }
        peer.connection = connection;
        true
    }

    pub(crate) fn is_seated(&self, conn: Id) -> bool {
        self.peers
            .get(&conn)
            .is_some_and(|peer| peer.seat.is_some())
    }

    pub(crate) fn detach(&mut self, conn: Id) {
        self.leave(conn);
        self.peers.remove(&conn);
    }

    pub(crate) fn member_count(&self) -> usize {
        self.peers
            .values()
            .filter(|peer| peer.seat.is_some())
            .count()
    }

    /// Connection and current seat for a user who is in voice.
    pub(crate) fn placed(&self, user: Id) -> Option<(Id, Seat)> {
        let conn = *self.by_user.get(&user)?;
        Some((conn, self.seat(conn)?))
    }

    /// Hot-path lookup. Copies the seat so the caller can borrow the channel set.
    pub(crate) fn seat(&self, conn: Id) -> Option<Seat> {
        self.peers.get(&conn).and_then(|peer| peer.seat)
    }

    pub(crate) fn members(&self, channel: Id) -> Option<&HashSet<Id>> {
        self.channels.get(&channel)
    }

    /// Connection and deaf flag for one recipient.
    pub(crate) fn send_target(&self, conn: Id) -> Option<(&quinn::Connection, bool)> {
        let peer = self.peers.get(&conn)?;
        Some((
            &peer.connection,
            peer.seat.is_some_and(|seat| seat.flags.self_deaf()),
        ))
    }

    pub(crate) fn leave(&mut self, conn: Id) {
        self.depart_video(conn);
        let (user, seat) = {
            let Some(peer) = self.peers.get_mut(&conn) else {
                return;
            };
            let Some(seat) = peer.seat.take() else {
                return;
            };
            (peer.user, seat)
        };
        if self.by_user.get(&user) == Some(&conn) {
            self.by_user.remove(&user);
        }
        if let Some(members) = self.channels.get_mut(&seat.channel) {
            members.remove(&conn);
            if members.is_empty() {
                self.channels.remove(&seat.channel);
            }
        }
        self.announce([
            track_removed(seat.track),
            voice_state(user, conn, None, false, false, seat.flags.server_mute()),
        ]);
    }

    /// Ends `conn`'s publication and its subscriptions, not its seat.
    pub(crate) fn depart_video(&mut self, conn: Id) {
        let removed = self.video.depart(conn);
        self.announce(removed);
    }

    /// Move `plan.conn` into `plan.channel`, or update mute flags in place.
    /// A second connection for the same user is removed from voice first,
    /// and that seat does not count against the channel's limit. A refused
    /// join (`Full`, `TracksExhausted`) changes no seat.
    pub(crate) fn join(&mut self, plan: JoinPlan) -> Result<(), JoinError> {
        let JoinPlan {
            conn,
            channel,
            self_mute,
            self_deaf,
            codec_channels,
            max_bitrate_bps,
            can_speak,
            placement,
            limit,
        } = plan;
        let Some(user) = self.peers.get(&conn).map(|peer| peer.user) else {
            return Err(JoinError::NotAttached);
        };
        let other = self
            .by_user
            .get(&user)
            .copied()
            .filter(|other| *other != conn);
        let staying = self.seat(conn).is_some_and(|seat| seat.channel == channel);
        // Every refusal is decided before any seat moves: a refused join keeps
        // both of the user's seats, so there is nothing to announce.
        if !staying {
            if let Some(limit) = limit.filter(|limit| *limit > 0) {
                let occupied = self.members(channel).map_or(0, |members| {
                    members
                        .iter()
                        .filter(|member| Some(**member) != other)
                        .count()
                });
                if i64::try_from(occupied).unwrap_or(i64::MAX) >= limit {
                    return Err(JoinError::Full);
                }
            }
            if self.peek_track().is_none() {
                return Err(JoinError::TracksExhausted);
            }
        }
        if let Some(other) = other {
            self.leave(other);
        }
        if staying {
            return self.set_flags(conn, self_mute, self_deaf);
        }
        self.leave(conn);
        let track = self.allocate_track().ok_or(JoinError::TracksExhausted)?;
        let server_mute = self.server_mute.contains(&user);
        let seat = Seat {
            channel,
            track,
            flags: Flags::arriving(self_mute, self_deaf, can_speak)
                .with_server_mute(server_mute)
                .placed_by(placement),
            codec_channels,
            max_bitrate_bps,
        };
        let present = self.present(channel);
        {
            let Some(peer) = self.peers.get_mut(&conn) else {
                return Err(JoinError::NotAttached);
            };
            peer.seat = Some(seat);
        }
        self.by_user.insert(user, conn);
        self.channels.entry(channel).or_default().insert(conn);
        self.news.direct = Some((conn, present.into()));
        self.announce([
            track_added(user, conn, seat),
            voice_state(user, conn, Some(channel), self_mute, self_deaf, server_mute),
        ]);
        Ok(())
    }

    pub(crate) fn set_flags(
        &mut self,
        conn: Id,
        self_mute: bool,
        self_deaf: bool,
    ) -> Result<(), JoinError> {
        let Some(peer) = self.peers.get_mut(&conn) else {
            return Err(JoinError::NotAttached);
        };
        let user = peer.user;
        let Some(seat) = peer.seat.as_mut() else {
            return Err(JoinError::NotInVoice);
        };
        seat.flags = seat.flags.set_local(self_mute, self_deaf);
        let channel = seat.channel;
        let server_mute = seat.flags.server_mute();
        self.announce([voice_state(
            user,
            conn,
            Some(channel),
            self_mute,
            self_deaf,
            server_mute,
        )]);
        Ok(())
    }

    pub(crate) fn server_mute(&mut self, user: Id, muted: bool) {
        if muted {
            self.server_mute.insert(user);
        } else {
            self.server_mute.remove(&user);
        }
        let Some(conn) = self.by_user.get(&user).copied() else {
            return;
        };
        let Some(seat) = self
            .peers
            .get_mut(&conn)
            .and_then(|peer| peer.seat.as_mut())
        else {
            return;
        };
        seat.flags = seat.flags.with_server_mute(muted);
        let state = voice_state(
            user,
            conn,
            Some(seat.channel),
            seat.flags.self_mute(),
            seat.flags.self_deaf(),
            muted,
        );
        self.announce([state]);
    }

    /// Rechecks every seat, including seats held for a resume.
    ///
    /// `access(user, channel, moved)` is `None` when the seat may no longer be
    /// held, or `Some(can_speak)`. Evicted seats leave like a `LeaveVoice`.
    pub(crate) fn refresh(&mut self, access: impl Fn(Id, Id, bool) -> Option<bool>) {
        let plan: Vec<(Id, Id, Seat)> = self
            .peers
            .iter()
            .filter_map(|(conn, peer)| peer.seat.map(|seat| (*conn, peer.user, seat)))
            .collect();
        for (conn, user, seat) in plan {
            match access(user, seat.channel, seat.flags.moved()) {
                Some(allowed) => {
                    if let Some(seat) = self
                        .peers
                        .get_mut(&conn)
                        .and_then(|peer| peer.seat.as_mut())
                    {
                        seat.flags = seat.flags.with_speak(allowed);
                    }
                }
                None => self.leave(conn),
            }
        }
    }

    /// The channels someone has a seat in.
    pub(crate) fn occupied(&self) -> impl Iterator<Item = Id> {
        self.channels.keys().copied()
    }

    pub(crate) fn channel_conns(&self, channel: Id) -> Vec<Id> {
        self.members(channel)
            .map(|members| members.iter().copied().collect())
            .unwrap_or_default()
    }

    /// How many changes a [`Self::snapshot`] taken now covers.
    pub(crate) fn change(&self) -> u64 {
        self.change
    }

    pub(crate) fn snapshot(
        &self,
        visible: impl Fn(Id) -> bool,
    ) -> (Vec<v1::VoiceState>, Vec<v1::Track>) {
        let mut states = Vec::new();
        let mut tracks = Vec::new();
        for (conn, peer) in &self.peers {
            let Some(seat) = peer.seat else { continue };
            if !visible(seat.channel) {
                continue;
            }
            states.push(state_message(
                peer.user,
                *conn,
                Some(seat.channel),
                seat.flags.self_mute(),
                seat.flags.self_deaf(),
                seat.flags.server_mute(),
            ));
            tracks.push(track_message(peer.user, *conn, seat));
        }
        tracks.extend(self.video.snapshot(visible));
        (states, tracks)
    }

    /// The seats and tracks in `channel`, for a connection about to enter or
    /// to be shown the room.
    pub(crate) fn present(&self, channel: Id) -> Vec<Event> {
        let Some(members) = self.members(channel) else {
            return Vec::new();
        };
        let mut events = self.video.channel_events(channel);
        for conn in members {
            let Some(peer) = self.peers.get(conn) else {
                continue;
            };
            let Some(seat) = peer.seat else { continue };
            events.push(track_added(peer.user, *conn, seat));
            events.push(voice_state(
                peer.user,
                *conn,
                Some(seat.channel),
                seat.flags.self_mute(),
                seat.flags.self_deaf(),
                seat.flags.server_mute(),
            ));
        }
        events
    }
}

#[derive(Clone, Copy)]
pub(crate) struct JoinPlan {
    pub conn: Id,
    pub channel: Id,
    pub self_mute: bool,
    pub self_deaf: bool,
    pub can_speak: bool,
    pub placement: Placement,
    pub codec_channels: u8,
    pub max_bitrate_bps: u32,
    /// `None` or `Some(0)` means no cap. Callers that may move members pass `None`.
    pub limit: Option<i64>,
}

/// Who put a member in their seat.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Placement {
    /// `JoinVoice`, which required `CONNECT`.
    Joined,
    /// `MoveUser`, which bypassed `CONNECT`: losing it later does not evict.
    Moved,
}

#[derive(Clone, Copy)]
pub(crate) enum JoinError {
    NotAttached,
    NotInVoice,
    Full,
    TracksExhausted,
}

fn voice_state(
    user: Id,
    conn: Id,
    channel: Option<Id>,
    self_mute: bool,
    self_deaf: bool,
    server_mute: bool,
) -> Event {
    Event::VoiceStateUpdated(v1::VoiceStateUpdated {
        user_id: id_to_bytes(user),
        conn_id: id_to_bytes(conn),
        channel_id: channel.map(id_to_bytes),
        self_mute,
        self_deaf,
        server_mute,
    })
}

fn state_message(
    user: Id,
    conn: Id,
    channel: Option<Id>,
    self_mute: bool,
    self_deaf: bool,
    server_mute: bool,
) -> v1::VoiceState {
    v1::VoiceState {
        user_id: id_to_bytes(user),
        conn_id: id_to_bytes(conn),
        channel_id: channel.map(id_to_bytes),
        self_mute,
        self_deaf,
        server_mute,
    }
}

fn track_added(user: Id, conn: Id, seat: Seat) -> Event {
    Event::TrackAdded(v1::TrackAdded {
        track_id: seat.track,
        user_id: id_to_bytes(user),
        conn_id: id_to_bytes(conn),
        kind: i32::from(v1::TrackKind::Audio),
        codec: Some(codec(seat.codec_channels)),
        channel_id: id_to_bytes(seat.channel),
        media_id: 0,
        app_audio: false,
        renditions: Vec::new(),
    })
}

fn track_message(user: Id, conn: Id, seat: Seat) -> v1::Track {
    v1::Track {
        track_id: seat.track,
        user_id: id_to_bytes(user),
        conn_id: id_to_bytes(conn),
        kind: i32::from(v1::TrackKind::Audio),
        codec: Some(codec(seat.codec_channels)),
        channel_id: id_to_bytes(seat.channel),
        media_id: 0,
        app_audio: false,
        renditions: Vec::new(),
    }
}

fn track_removed(track: u32) -> Event {
    Event::TrackRemoved(v1::TrackRemoved { track_id: track })
}

fn codec(channels: u8) -> v1::Codec {
    v1::Codec {
        name: "opus".into(),
        sample_rate: 48_000,
        channels: u32::from(channels),
        description: bytes::Bytes::new(),
    }
}

pub(crate) fn codec_channels(profile: VoiceProfile) -> u8 {
    profile.encoder_params().channels
}
