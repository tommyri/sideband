//! Permission-checked join, mute, and the Welcome voice snapshot.
//!
//! Every change goes through [`rooms::Edit`], which announces it before
//! anyone can make the next one. A moderator's move or mute is recorded in
//! the audit log first, in a transaction that commits right after the
//! change: a row the database refuses stops the action before it happens,
//! and an action that did not happen leaves no row. The transaction holds
//! the database writer, never the rooms, while it waits.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Duration,
};

use parking_lot::Mutex;
use sqlx::Connection as _;
use ss_core::{ChannelKind, Id, Permissions, VoiceProfile};
use ss_proto::{v1, validate::id_from_bytes};

use crate::{
    db::{self, NewAuditEntry, audit_log, channels, users},
    events::{Cause, EventBus},
    handlers::Error,
    media::Forwarder,
    perms::{AccessError, PermissionService},
    voice::rooms::{self, JoinError, JoinPlan, Placement, Shared},
};

/// Authenticated voice sessions. One user occupies one connection.
pub struct Voice {
    perms: Arc<PermissionService>,
    rooms: Arc<Shared>,
    streams: Arc<crate::media::streams::Streams>,
    leases: Mutex<Leases>,
    /// Holds a moderator's change between taking effect and being recorded.
    #[cfg(test)]
    pub(crate) gate: crate::handlers::bots::Gate,
}

/// What [`Voice::fill`] filled in.
pub(crate) struct Filled {
    /// The last change ([`crate::events::VoiceNews::change`]) it covers: an
    /// event up to it is older than the snapshot.
    pub change: u64,
    /// The rooms with people in them that were left out because the viewer
    /// may not see them.
    pub hidden: HashSet<Id>,
}

#[derive(Clone, Copy)]
struct Lease {
    conn: Id,
    user: Id,
    /// Which grant this is. A resume keeps the connection id, so a second
    /// disconnect leases the same `conn` again; only the timer started for
    /// this grant may end it.
    grant: u64,
}

/// Seats held for a resume, by session token.
#[derive(Default)]
struct Leases {
    held: HashMap<String, Lease>,
    grants: u64,
}

impl Leases {
    /// Holds `conn`'s seat for `token`. Returns the grant its timer ends.
    fn grant(&mut self, token: String, conn: Id, user: Id) -> u64 {
        self.grants += 1;
        let grant = self.grants;
        self.held.insert(token, Lease { conn, user, grant });
        grant
    }

    /// Takes the lease `token` holds for `user`, ending it.
    fn take(&mut self, token: &str, user: Id) -> Option<Lease> {
        match self.held.get(token) {
            Some(lease) if lease.user == user => self.held.remove(token),
            _ => None,
        }
    }

    /// Ends `grant` if `token` still holds it. `true` when its seat must now
    /// be dropped; a lease granted again since is left alone.
    fn expire(&mut self, token: &str, grant: u64) -> bool {
        let expired = self
            .held
            .get(token)
            .is_some_and(|lease| lease.grant == grant);
        if expired {
            self.held.remove(token);
        }
        expired
    }
}

const RESUME_LEASE: Duration = Duration::from_secs(60);

impl Voice {
    pub(crate) fn open(
        perms: Arc<PermissionService>,
        registry: Arc<crate::registry::ConnectionRegistry>,
        bus: EventBus,
    ) -> (Arc<Self>, Arc<Forwarder>) {
        let rooms = Arc::new(Shared::new(registry, bus));
        let streams = Arc::new(crate::media::streams::Streams::new(
            Arc::clone(&rooms),
            Arc::clone(&perms),
        ));
        let voice = Arc::new(Self {
            streams,
            perms,
            rooms: Arc::clone(&rooms),
            leases: Mutex::new(Leases::default()),
            #[cfg(test)]
            gate: crate::handlers::bots::Gate::default(),
        });
        (voice, Arc::new(Forwarder::new(rooms)))
    }

    pub(crate) fn streams(&self) -> Arc<crate::media::streams::Streams> {
        Arc::clone(&self.streams)
    }

    /// Seats currently in a voice channel.
    #[must_use]
    pub fn member_count(&self) -> usize {
        self.rooms.read().member_count()
    }

    pub(crate) fn attach(&self, conn: Id, user: Id, connection: quinn::Connection) {
        self.rooms.write().attach(conn, user, connection);
    }

    /// Reattaches a leased seat when the member may still hold it, and
    /// returns its connection id. A leased seat the member lost access to is
    /// dropped instead.
    fn resume(&self, token: &str, user: Id, connection: quinn::Connection) -> Option<Id> {
        let lease = self.leases.lock().take(token, user)?;
        let mut rooms = self.rooms.write();
        let allowed = rooms
            .seat(lease.conn)
            .is_some_and(|seat| self.may_hold(user, seat.channel, seat.flags.moved()));
        if allowed && rooms.reattach(lease.conn, user, connection) {
            return Some(lease.conn);
        }
        rooms.detach(lease.conn);
        None
    }

    /// Attaches `conn`, or the leased seat `token` names, and returns the
    /// connection id in use.
    pub(crate) fn connect(
        &self,
        conn: Id,
        token: &str,
        user: Id,
        connection: quinn::Connection,
    ) -> Id {
        if let Some(resumed) = self.resume(token, user, connection.clone()) {
            return resumed;
        }
        self.attach(conn, user, connection);
        conn
    }

    pub(crate) fn lease(self: &Arc<Self>, token: String, conn: Id, user: Id) -> bool {
        // Only voice survives a resume. End publications and subscriptions
        // before the same connection id can be reclaimed on a new transport.
        {
            let mut rooms = self.rooms.write();
            if !rooms.is_seated(conn) {
                return false;
            }
            rooms.depart_video(conn);
        }
        let granted = self.leases.lock().grant(token.clone(), conn, user);
        let voice = Arc::clone(self);
        tokio::spawn(async move {
            tokio::time::sleep(RESUME_LEASE).await;
            if voice.leases.lock().expire(&token, granted) {
                voice.detach(conn);
            }
        });
        true
    }

    pub(crate) fn detach(&self, conn: Id) {
        self.rooms.write().detach(conn);
    }

    /// `Some` when `msg` is a voice command this task owns.
    pub(crate) async fn dispatch(
        &self,
        cause: Cause,
        user: Id,
        msg: &v1::client_envelope::Msg,
    ) -> Option<Result<v1::ack::Result, Error>> {
        if let Some(result) = self.streams.dispatch(cause, user, msg) {
            return Some(result);
        }
        let done = match msg {
            v1::client_envelope::Msg::JoinVoice(command) => self.join(cause, user, command).await,
            v1::client_envelope::Msg::LeaveVoice(_) => {
                self.leave(cause);
                Ok(())
            }
            v1::client_envelope::Msg::SetVoiceState(command) => {
                self.set_flags(cause, command.self_mute, command.self_deaf)
            }
            v1::client_envelope::Msg::ServerMuteUser(command) => {
                self.server_mute(cause, user, command).await
            }
            _ => return None,
        };
        Some(done.map(|()| v1::ack::Result::Empty(v1::Empty {})))
    }

    /// Rechecks every seat after a permission change. A member who lost
    /// `VIEW_CHANNEL`, or `CONNECT` on a seat they joined themselves, is
    /// removed; the rest get their speak bit updated. Video publishers and
    /// viewers are rechecked too. `cause` is the command that changed them.
    pub(crate) fn refresh_seats(&self, cause: Option<Cause>) {
        let mut rooms = match cause {
            Some(cause) => self.rooms.write_for(cause),
            None => self.rooms.write(),
        };
        let removed = rooms.video.refresh(&self.perms);
        rooms.announce(removed);
        rooms.refresh(|user, channel, moved| {
            self.may_hold(user, channel, moved).then(|| {
                self.perms
                    .check(user, Some(channel), Permissions::SPEAK)
                    .is_ok()
            })
        });
    }

    fn sees(&self, user: Id, channel: Id) -> bool {
        self.perms
            .check(user, Some(channel), Permissions::VIEW_CHANNEL)
            .is_ok()
    }

    /// Whether `user` may keep a seat in `channel`. A moved seat skips `CONNECT`.
    fn may_hold(&self, user: Id, channel: Id, moved: bool) -> bool {
        let needed = if moved {
            Permissions::VIEW_CHANNEL
        } else {
            Permissions::VIEW_CHANNEL | Permissions::CONNECT
        };
        self.perms.check(user, Some(channel), needed).is_ok()
    }

    /// Drop every seat in a channel the command `cause` deleted.
    pub(crate) fn evacuate(&self, cause: Cause, channel: Id) {
        let mut rooms = self.rooms.write_for(cause);
        for conn in rooms.channel_conns(channel) {
            rooms.leave(conn);
        }
    }

    /// Fills in who is in voice and what they publish, as `viewer` may see
    /// it.
    pub(crate) fn fill(&self, snapshot: &mut v1::Snapshot, viewer: Id) -> Filled {
        self.fill_rooms(snapshot, viewer, |_| true)
    }

    /// [`Self::fill`] for a `Welcome`, which names only the rooms it lists:
    /// access can come or go since its channels were read.
    pub(crate) fn fill_welcome(&self, snapshot: &mut v1::Snapshot, viewer: Id) -> Filled {
        let listed: HashSet<Id> = snapshot
            .channels
            .iter()
            .filter_map(|channel| id_from_bytes(&channel.id).ok())
            .collect();
        self.fill_rooms(snapshot, viewer, |room| listed.contains(&room))
    }

    fn fill_rooms(
        &self,
        snapshot: &mut v1::Snapshot,
        viewer: Id,
        listed: impl Fn(Id) -> bool,
    ) -> Filled {
        let rooms = self.rooms.read();
        let (visible, hidden): (HashSet<Id>, HashSet<Id>) = rooms
            .occupied()
            .filter(|room| listed(*room))
            .partition(|room| self.sees(viewer, *room));
        let (states, tracks) = rooms.snapshot(|room| visible.contains(&room));
        snapshot.voice_states = states;
        snapshot.tracks = tracks;
        Filled {
            change: rooms.change(),
            hidden,
        }
    }

    /// Who is in `room` and what they publish, and the last change that
    /// covers, as for [`Self::fill`]. The caller checks who may see it.
    pub(crate) fn present(&self, room: Id) -> (Vec<v1::server_envelope::Msg>, u64) {
        let rooms = self.rooms.read();
        (rooms.present(room), rooms.change())
    }

    async fn join(&self, cause: Cause, user: Id, command: &v1::JoinVoice) -> Result<(), Error> {
        // Bots do not join voice in v1; their permissions never hold the
        // voice bits either (`perms::BOT_DENIED`).
        if self.perms.is_bot(user) {
            return Err(Error::Forbidden("bots cannot join voice"));
        }
        let channel_id = id_from_bytes(&command.channel_id)
            .map_err(|_| Error::Invalid("channel id must be 16 bytes"))?;
        let channel = {
            let mut conn = self.perms.pool().read().await?;
            live_channel(&mut conn, channel_id).await?
        };
        if channel.kind != ChannelKind::Voice {
            return Err(Error::Invalid("not a voice channel"));
        }
        // Checked under the lock, so the answer still holds when the seat is taken.
        let mut rooms = self.rooms.write_for(cause);
        self.allow(
            user,
            channel_id,
            Permissions::VIEW_CHANNEL,
            "missing view channel",
        )?;
        self.allow(user, channel_id, Permissions::CONNECT, "missing connect")?;
        let bypass_limit = self
            .perms
            .check(user, Some(channel_id), Permissions::MOVE_MEMBERS)
            .is_ok();
        let profile = channel.voice_profile.unwrap_or(VoiceProfile::Voice);
        rooms
            .join(JoinPlan {
                conn: cause.conn,
                channel: channel_id,
                self_mute: command.self_mute,
                self_deaf: command.self_deaf,
                codec_channels: rooms::codec_channels(profile),
                max_bitrate_bps: profile.encoder_params().max_bitrate_bps,
                can_speak: self
                    .perms
                    .check(user, Some(channel_id), Permissions::SPEAK)
                    .is_ok(),
                placement: Placement::Joined,
                limit: if bypass_limit {
                    None
                } else {
                    channel.user_limit
                },
            })
            .map_err(join_error)
    }

    fn leave(&self, cause: Cause) {
        self.rooms.write_for(cause).leave(cause.conn);
    }

    fn set_flags(&self, cause: Cause, self_mute: bool, self_deaf: bool) -> Result<(), Error> {
        self.rooms
            .write_for(cause)
            .set_flags(cause.conn, self_mute, self_deaf)
            .map_err(join_error)
    }

    fn may_mute(&self, actor: Id, target: Id) -> Result<(), Error> {
        self.perms
            .check(actor, None, Permissions::MUTE_MEMBERS)
            .map_err(|_| Error::Forbidden("missing mute members"))?;
        // Same hierarchy rule as kick and ban: a moderator cannot silence
        // someone whose highest role is at or above their own. Moving is
        // looser and reaches equal roles (`Perms::can_move`).
        if !self.perms.can_act_on(actor, target) {
            return Err(Error::Forbidden("cannot act on that member"));
        }
        Ok(())
    }

    async fn server_mute(
        &self,
        cause: Cause,
        actor: Id,
        command: &v1::ServerMuteUser,
    ) -> Result<(), Error> {
        let user = id_from_bytes(&command.user_id)
            .map_err(|_| Error::Invalid("user id must be 16 bytes"))?;
        self.may_mute(actor, user)?;
        let mut writer = self.perms.pool().write().await;
        let mut tx = writer.begin().await.map_err(db::Error::from)?;
        let entry = audit_log::insert(
            &mut tx,
            moderated(
                actor,
                "user.mute",
                user,
                &serde_json::json!({ "muted": command.muted }),
            ),
        )
        .await?;
        if users::get(&mut tx, user).await?.is_none() {
            return Err(Error::NotFound("unknown user"));
        }
        // Again, now that the wait for the database is over.
        self.may_mute(actor, user)?;
        self.rooms.write_for(cause).server_mute(user, command.muted);
        self.record(tx, &entry).await
    }

    /// Moves `target`, who is already in voice, into `channel_id`.
    ///
    /// The caller has already required `MOVE_MEMBERS`, and `may_move` asks
    /// again once the database is ready. `actor` must see both
    /// the destination and the channel `target` sits in: a destination they
    /// cannot see is not found, and a target in a channel they cannot see is
    /// not in voice as far as they can tell. `target` still needs view.
    /// Connect and the user limit are bypassed.
    pub(crate) async fn move_member(
        &self,
        actor: Id,
        target: Id,
        channel_id: Id,
        cause: Cause,
        may_move: impl Fn() -> Result<(), Error> + Send,
    ) -> Result<(), Error> {
        let mut writer = self.perms.pool().write().await;
        let mut tx = writer.begin().await.map_err(db::Error::from)?;
        let entry = audit_log::insert(
            &mut tx,
            moderated(
                actor,
                "user.move",
                target,
                &serde_json::json!({ "channel": channel_id.to_string() }),
            ),
        )
        .await?;
        let channel = live_channel(&mut tx, channel_id).await?;
        may_move()?;
        self.place(actor, target, &channel, cause)?;
        self.record(tx, &entry).await
    }

    /// The move itself, under one [`rooms::Edit`]: a leave, deafen or
    /// transfer cannot slip between reading the seat and placing the new one.
    fn place(
        &self,
        actor: Id,
        target: Id,
        channel: &db::Channel,
        cause: Cause,
    ) -> Result<(), Error> {
        let channel_id = channel.id;
        let mut rooms = self.rooms.write_for(cause);
        if !self.sees(actor, channel_id) {
            return Err(Error::NotFound("unknown channel"));
        }
        if channel.kind != ChannelKind::Voice {
            return Err(Error::Invalid("not a voice channel"));
        }
        self.allow(
            target,
            channel_id,
            Permissions::VIEW_CHANNEL,
            "missing view channel",
        )?;
        let (conn, seat) = rooms
            .placed(target)
            .filter(|(_, seat)| self.sees(actor, seat.channel))
            .ok_or(Error::Invalid("not in a voice channel"))?;
        let profile = channel.voice_profile.unwrap_or(VoiceProfile::Voice);
        rooms
            .join(JoinPlan {
                conn,
                channel: channel_id,
                // Close the microphone before any media can reach a new
                // audience, even if the client has yet to observe the move.
                self_mute: seat.channel != channel_id || seat.flags.self_mute(),
                self_deaf: seat.flags.self_deaf(),
                codec_channels: rooms::codec_channels(profile),
                max_bitrate_bps: profile.encoder_params().max_bitrate_bps,
                can_speak: self
                    .perms
                    .check(target, Some(channel_id), Permissions::SPEAK)
                    .is_ok(),
                placement: Placement::Moved,
                limit: None,
            })
            .map_err(join_error)
    }

    /// Commits the audit row of a change that has just been made and
    /// announced. SQLite took the write lock for the row, so only a failing
    /// disk is left to stop the commit. The change stands even then: the
    /// moderator gets the error and the server log gets the record.
    async fn record(
        &self,
        tx: sqlx::Transaction<'_, sqlx::Sqlite>,
        entry: &db::AuditEntry,
    ) -> Result<(), Error> {
        #[cfg(test)]
        self.gate.pass().await;
        tx.commit().await.map_err(|error| {
            tracing::error!(
                %error,
                actor = ?entry.actor_id.map(|id| id.to_string()),
                action = %entry.action,
                target = ?entry.target_id.map(|id| id.to_string()),
                details = %entry.details,
                "a moderator action took effect but is missing from the audit log"
            );
            Error::from(db::Error::from(error))
        })
    }

    fn allow(
        &self,
        user: Id,
        channel: Id,
        permission: Permissions,
        message: &'static str,
    ) -> Result<(), Error> {
        self.perms
            .check(user, Some(channel), permission)
            .map_err(|error| match error {
                AccessError::NotFound => Error::NotFound("unknown channel"),
                AccessError::Forbidden => Error::Forbidden(message),
            })
    }
}

fn join_error(error: JoinError) -> Error {
    match error {
        JoinError::NotAttached => Error::Invalid("unknown connection"),
        JoinError::NotInVoice => Error::Invalid("not in a voice channel"),
        JoinError::Full => Error::Forbidden("voice channel is full"),
        JoinError::TracksExhausted => Error::Invalid("track id space exhausted"),
    }
}

/// The audit row for something `actor` does to the member `target`.
fn moderated(actor: Id, action: &str, target: Id, details: &serde_json::Value) -> NewAuditEntry {
    NewAuditEntry {
        id: Id::generate(),
        actor_id: Some(actor),
        action: action.to_owned(),
        target_kind: "user".to_owned(),
        target_id: Some(target),
        details: details.to_string(),
    }
}

async fn live_channel(conn: &mut sqlx::SqliteConnection, id: Id) -> Result<db::Channel, Error> {
    channels::get(conn, id)
        .await?
        .filter(|channel| channel.deleted_at.is_none())
        .ok_or(Error::NotFound("unknown channel"))
}

#[cfg(test)]
mod tests {
    use ss_core::Id;

    use super::Leases;

    #[test]
    fn a_first_lease_timer_does_not_end_a_second_lease() {
        let mut leases = Leases::default();
        let (conn, user) = (Id::generate(), Id::generate());
        // Disconnect: the seat is leased and a 60 s timer starts.
        let first = leases.grant("token".into(), conn, user);
        // Resume within the lease keeps the same connection id...
        assert!(leases.take("token", user).is_some());
        // ...and a second disconnect leases the seat again, with its own timer.
        let second = leases.grant("token".into(), conn, user);
        // The first timer fires: the second lease must survive it.
        assert!(
            !leases.expire("token", first),
            "the first lease's timer ended the second lease early"
        );
        assert!(leases.expire("token", second));
        assert!(leases.take("token", user).is_none());
    }
}
