//! Voice changes reach every session in the order they happened.
//!
//! Each test signs real clients in and replays what they were sent the way a
//! client does. A [`Gate`](crate::handlers::bots::Gate) stops a command or a
//! sign-in at the point where another change used to overtake it, so nothing
//! here depends on timing. A `ServerNotice` published on the bus marks the
//! point up to which every client is read.

#[path = "../../tests/common/mod.rs"]
mod common;

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    time::Duration,
};

use bytes::Bytes;
use ss_core::Id;
use ss_net::{
    client,
    pins::{MemoryPinStore, PinStore, ServerId},
    server::Endpoint,
    tls,
};
use ss_proto::{
    v1::{self, client_envelope::Msg, server_envelope::Msg as Event},
    validate::{id_from_bytes, id_to_bytes},
};
use tokio::time::timeout;

use super::Server;
use crate::{
    auth,
    db::{self, NewInvite, invites},
};

const DEADLINE: Duration = Duration::from_secs(10);

struct World {
    endpoint: Endpoint,
    port: u16,
    pins: Arc<MemoryPinStore>,
    task: tokio::task::JoinHandle<()>,
    server: Arc<Server>,
    pool: Arc<db::Pool>,
    _dir: tempfile::TempDir,
}

impl Drop for World {
    fn drop(&mut self) {
        self.endpoint.close(0, b"test ended");
        self.task.abort();
    }
}

/// Ada (the owner), Bea and Cyd, signed in, with two voice rooms. Bea sits in
/// `general`; `stage` is empty.
struct Cast {
    ada: Person,
    bea: Person,
    cyd: Person,
    general: Bytes,
    stage: Bytes,
}

impl World {
    async fn new() -> (Self, Cast) {
        let dir = tempfile::tempdir().unwrap();
        let pool = Arc::new(db::Pool::open(dir.path().join("t.db")).await.unwrap());
        let code = auth::ensure_owner_invite(&pool).await.unwrap().unwrap();
        let identity = tls::generate_self_signed(dir.path()).await.unwrap();
        let fingerprint = tls::fingerprint(identity.certificates[0].as_ref());
        let endpoint = Endpoint::bind("127.0.0.1:0".parse().unwrap(), identity).unwrap();
        let port = endpoint.local_addr().unwrap().port();
        let pins = Arc::new(MemoryPinStore::default());
        pins.set(&ServerId::new("127.0.0.1", port).unwrap(), fingerprint)
            .unwrap();
        let server = Arc::new(Server::open(Arc::clone(&pool)).await.unwrap());
        let task = tokio::spawn(Arc::clone(&server).run(endpoint.clone()));
        let world = Self {
            endpoint,
            port,
            pins,
            task,
            server,
            pool,
            _dir: dir,
        };
        let mut ada = world.sign_in("ada", &code).await;
        let general = ada
            .welcome
            .channels
            .iter()
            .find(|channel| channel.kind == i32::from(v1::ChannelKind::Voice))
            .unwrap()
            .id
            .clone();
        let created = ada
            .command(Msg::CreateChannel(v1::CreateChannel {
                kind: i32::from(v1::ChannelKind::Voice),
                name: "stage".into(),
                position: 2,
                voice: Some(v1::VoiceSettings {
                    profile: i32::from(v1::VoiceProfile::Voice),
                    ..Default::default()
                }),
                ..Default::default()
            }))
            .await;
        let Ok(Some(v1::ack::Result::ChannelId(stage))) = created else {
            panic!("no channel: {created:?}");
        };
        world.invite(ada.user, "bea").await;
        world.invite(ada.user, "cyd").await;
        let mut bea = world.sign_in("bea", "bea").await;
        let cyd = world.sign_in("cyd", "cyd").await;
        bea.command(join(&general)).await.unwrap();
        let mut cast = Cast {
            ada,
            bea,
            cyd,
            general,
            stage,
        };
        world.settle(&mut cast).await;
        cast.forget();
        (world, cast)
    }

    async fn invite(&self, created_by: Id, code: &str) {
        let mut conn = self.pool.write().await;
        invites::insert(
            &mut conn,
            NewInvite {
                id: Id::generate(),
                code: code.into(),
                created_by,
                max_uses: Some(1),
                expires_at: None,
            },
        )
        .await
        .unwrap();
    }

    /// Signs `username` in on a new connection; `code` registers them.
    async fn sign_in(&self, username: &str, code: &str) -> Person {
        let mut connection = client::connect("127.0.0.1", self.port, self.pins.clone())
            .await
            .unwrap();
        let mut stream = common::Stream::open(&mut connection).await;
        let hello = stream.signed(common::member(username, code, "test"));
        stream
            .send(&v1::ClientEnvelope {
                request_id: 1,
                msg: Some(Msg::Hello(hello)),
            })
            .await
            .unwrap();
        let frame = timeout(DEADLINE, stream.recv()).await.unwrap().unwrap();
        let Some(Event::Welcome(welcome)) = frame.msg else {
            panic!("expected Welcome, got {frame:?}");
        };
        Person {
            user: id_from_bytes(&welcome.user.unwrap().id).unwrap(),
            conn: welcome.conn_id,
            welcome: welcome.snapshot.unwrap(),
            requests: 1,
            seen: Vec::new(),
            stream,
            _connection: connection,
        }
    }

    /// Reads each client up to a mark published now, then requires each one's
    /// picture of who is in voice to be the server's own.
    async fn agree(&self, people: &mut [&mut Person]) {
        let mark = Id::generate().to_string();
        self.server.bus.publish(
            None,
            Event::ServerNotice(v1::ServerNotice { text: mark.clone() }),
        );
        for person in people {
            person.read_to(&mark).await;
            let mut now = v1::Snapshot::default();
            self.server.voice.fill(&mut now, person.user);
            assert_eq!(person.picture(), Picture::of(&now));
        }
    }

    async fn settle(&self, cast: &mut Cast) {
        self.agree(&mut [&mut cast.ada, &mut cast.bea, &mut cast.cyd])
            .await;
    }

    async fn sql(&self, statement: &'static str) {
        let mut conn = self.pool.write().await;
        sqlx::raw_sql(statement).execute(&mut *conn).await.unwrap();
    }

    async fn audited(&self, action: &str) -> usize {
        let mut conn = self.pool.read().await.unwrap();
        db::audit_log::recent(&mut conn, 100)
            .await
            .unwrap()
            .iter()
            .filter(|entry| entry.action == action)
            .count()
    }
}

impl Cast {
    fn forget(&mut self) {
        for person in [&mut self.ada, &mut self.bea, &mut self.cyd] {
            person.forget();
        }
    }

    /// The rooms Bea was announced in, in order, as each of the three saw it.
    fn announced(&self) -> [Vec<Option<Bytes>>; 3] {
        [&self.ada, &self.bea, &self.cyd].map(|person| person.rooms(&self.bea.conn))
    }
}

struct Person {
    user: Id,
    conn: Bytes,
    welcome: v1::Snapshot,
    requests: u32,
    /// Every event since the `Welcome` or [`Self::forget`], in order.
    seen: Vec<Event>,
    stream: common::Stream,
    _connection: ss_net::Connection,
}

/// Who is in voice and which tracks exist, as one client has it.
#[derive(Debug, Default, PartialEq)]
struct Picture {
    /// Connection to room and server mute.
    seats: BTreeMap<Bytes, (Bytes, bool)>,
    tracks: BTreeSet<u32>,
}

impl Picture {
    fn of(snapshot: &v1::Snapshot) -> Self {
        Self {
            seats: snapshot
                .voice_states
                .iter()
                .map(|state| {
                    let room = state.channel_id.clone().unwrap();
                    (state.conn_id.clone(), (room, state.server_mute))
                })
                .collect(),
            tracks: snapshot.tracks.iter().map(|track| track.track_id).collect(),
        }
    }

    fn apply(&mut self, event: &Event) {
        match event {
            Event::VoiceStateUpdated(state) => {
                let _ = match state.channel_id.clone() {
                    Some(room) => self
                        .seats
                        .insert(state.conn_id.clone(), (room, state.server_mute)),
                    None => self.seats.remove(&state.conn_id),
                };
            }
            Event::TrackAdded(track) => {
                self.tracks.insert(track.track_id);
            }
            Event::TrackRemoved(track) => {
                self.tracks.remove(&track.track_id);
            }
            _ => {}
        }
    }
}

impl Person {
    async fn send(&mut self, msg: Msg) -> u32 {
        self.requests += 1;
        self.stream
            .send(&v1::ClientEnvelope {
                request_id: self.requests,
                msg: Some(msg),
            })
            .await
            .unwrap();
        self.requests
    }

    async fn frame(&mut self) -> v1::ServerEnvelope {
        timeout(DEADLINE, self.stream.recv())
            .await
            .expect("no frame in time")
            .unwrap()
    }

    /// The reply to `request`. Events that arrive first are kept.
    async fn reply(&mut self, request: u32) -> Result<Option<v1::ack::Result>, v1::Error> {
        loop {
            let frame = self.frame().await;
            match frame.msg.unwrap() {
                Event::Ack(ack) if frame.request_id == request => return Ok(ack.result),
                Event::Error(error) if frame.request_id == request => return Err(error),
                event => self.seen.push(event),
            }
        }
    }

    async fn command(&mut self, msg: Msg) -> Result<Option<v1::ack::Result>, v1::Error> {
        let request = self.send(msg).await;
        self.reply(request).await
    }

    async fn read_to(&mut self, mark: &str) {
        loop {
            match self.frame().await.msg.unwrap() {
                Event::ServerNotice(notice) if notice.text == mark => return,
                event => self.seen.push(event),
            }
        }
    }

    fn picture(&self) -> Picture {
        let mut picture = Picture::of(&self.welcome);
        for event in &self.seen {
            picture.apply(event);
        }
        picture
    }

    /// Folds what was seen so far into the starting point.
    fn forget(&mut self) {
        let mut voice = std::mem::take(&mut self.welcome.voice_states);
        let mut tracks = std::mem::take(&mut self.welcome.tracks);
        for event in self.seen.drain(..) {
            match event {
                Event::VoiceStateUpdated(state) => {
                    voice.retain(|held| held.conn_id != state.conn_id);
                    if state.channel_id.is_some() {
                        voice.push(v1::VoiceState {
                            user_id: state.user_id,
                            conn_id: state.conn_id,
                            channel_id: state.channel_id,
                            self_mute: state.self_mute,
                            self_deaf: state.self_deaf,
                            server_mute: state.server_mute,
                        });
                    }
                }
                Event::TrackAdded(track) => tracks.push(v1::Track {
                    track_id: track.track_id,
                    ..Default::default()
                }),
                Event::TrackRemoved(track) => {
                    tracks.retain(|held| held.track_id != track.track_id);
                }
                _ => {}
            }
        }
        self.welcome.voice_states = voice;
        self.welcome.tracks = tracks;
    }

    fn rooms(&self, conn: &Bytes) -> Vec<Option<Bytes>> {
        self.seen
            .iter()
            .filter_map(|event| match event {
                Event::VoiceStateUpdated(state) if state.conn_id == conn => {
                    Some(state.channel_id.clone())
                }
                _ => None,
            })
            .collect()
    }
}

fn join(room: &Bytes) -> Msg {
    Msg::JoinVoice(v1::JoinVoice {
        channel_id: room.clone(),
        ..Default::default()
    })
}

fn leave() -> Msg {
    Msg::LeaveVoice(v1::LeaveVoice {})
}

fn move_to(user: Id, room: &Bytes) -> Msg {
    Msg::MoveUser(v1::MoveUser {
        user_id: id_to_bytes(user),
        channel_id: room.clone(),
    })
}

fn mute(user: Id, muted: bool) -> Msg {
    Msg::ServerMuteUser(v1::ServerMuteUser {
        user_id: id_to_bytes(user),
        muted,
    })
}

/// Refuses the audit row itself.
const REFUSE_ROW: &str = "CREATE TRIGGER audit_fault BEFORE INSERT ON audit_log
    BEGIN SELECT RAISE(ABORT, 'audit fault'); END;";
/// Accepts the row and fails its commit.
const REFUSE_COMMIT: &str = "CREATE TABLE audit_fault_row (parent BLOB
        REFERENCES users (id) DEFERRABLE INITIALLY DEFERRED);
    CREATE TRIGGER audit_fault AFTER INSERT ON audit_log
    BEGIN INSERT INTO audit_fault_row VALUES (x'00'); END;";
const HEAL: &str = "DROP TRIGGER audit_fault;";

#[tokio::test]
async fn a_leave_during_a_move_is_announced_after_it() {
    let (world, mut cast) = World::new().await;
    let (reached, release) = world.server.voice.gate.arm();
    let request = cast
        .ada
        .send(move_to(cast.bea.user, &cast.stage.clone()))
        .await;
    reached.await.unwrap();
    cast.bea.command(leave()).await.unwrap();
    release.send(()).unwrap();
    cast.ada.reply(request).await.unwrap();

    world.settle(&mut cast).await;
    let order = vec![None, Some(cast.stage.clone()), None];
    assert_eq!(cast.announced(), [order.clone(), order.clone(), order]);
    assert_eq!(world.audited("user.move").await, 1);
}

#[tokio::test]
async fn a_leave_during_a_mute_is_announced_after_it() {
    let (world, mut cast) = World::new().await;
    let (reached, release) = world.server.voice.gate.arm();
    let request = cast.ada.send(mute(cast.bea.user, true)).await;
    reached.await.unwrap();
    cast.bea.command(leave()).await.unwrap();
    release.send(()).unwrap();
    cast.ada.reply(request).await.unwrap();

    world.settle(&mut cast).await;
    let order = vec![Some(cast.general.clone()), None];
    assert_eq!(cast.announced(), [order.clone(), order.clone(), order]);
    assert_eq!(world.audited("user.mute").await, 1);
}

#[tokio::test]
async fn a_room_change_during_a_move_and_a_mute_is_announced_after_it() {
    let (world, mut cast) = World::new().await;
    for command in [
        move_to(cast.bea.user, &cast.stage),
        mute(cast.bea.user, true),
    ] {
        let (reached, release) = world.server.voice.gate.arm();
        let request = cast.ada.send(command).await;
        reached.await.unwrap();
        cast.bea.command(leave()).await.unwrap();
        cast.bea.command(join(&cast.general)).await.unwrap();
        release.send(()).unwrap();
        cast.ada.reply(request).await.unwrap();
        world.settle(&mut cast).await;
        for rooms in cast.announced() {
            assert_eq!(rooms.last(), Some(&Some(cast.general.clone())));
        }
    }
}

#[tokio::test]
async fn another_device_taking_the_seat_during_a_move_is_announced_after_it() {
    let (world, mut cast) = World::new().await;
    let mut phone = world.sign_in("bea", "").await;
    let (reached, release) = world.server.voice.gate.arm();
    let request = cast
        .ada
        .send(move_to(cast.bea.user, &cast.stage.clone()))
        .await;
    reached.await.unwrap();
    phone.command(join(&cast.general)).await.unwrap();
    release.send(()).unwrap();
    cast.ada.reply(request).await.unwrap();

    world.settle(&mut cast).await;
    world.agree(&mut [&mut phone]).await;
    assert_eq!(
        cast.cyd.picture().seats.keys().collect::<Vec<_>>(),
        [&phone.conn]
    );
}

/// The moved member is told who is already in the new room. Someone who
/// leaves it meanwhile must not reappear there.
#[tokio::test]
async fn a_moved_member_is_not_told_of_someone_who_has_left() {
    let (world, mut cast) = World::new().await;
    cast.cyd.command(join(&cast.stage)).await.unwrap();
    world.settle(&mut cast).await;
    cast.forget();
    let (reached, release) = world.server.voice.gate.arm();
    let request = cast
        .ada
        .send(move_to(cast.bea.user, &cast.stage.clone()))
        .await;
    reached.await.unwrap();
    cast.cyd.command(leave()).await.unwrap();
    release.send(()).unwrap();
    cast.ada.reply(request).await.unwrap();

    world.settle(&mut cast).await;
    assert_eq!(
        cast.bea.picture().seats.keys().collect::<Vec<_>>(),
        [&cast.bea.conn]
    );
}

#[tokio::test]
async fn a_moderator_action_the_audit_log_refuses_does_not_happen() {
    let (world, mut cast) = World::new().await;
    world.sql(REFUSE_ROW).await;
    for command in [
        move_to(cast.bea.user, &cast.stage),
        mute(cast.bea.user, true),
    ] {
        let refused = cast.ada.command(command).await.unwrap_err();
        assert_eq!(refused.code, i32::from(v1::ErrorCode::Internal));
        world.settle(&mut cast).await;
        assert_eq!(
            cast.cyd.picture().seats.get(&cast.bea.conn),
            Some(&(cast.general.clone(), false))
        );
    }
    world.sql(HEAL).await;
    cast.ada
        .command(move_to(cast.bea.user, &cast.stage.clone()))
        .await
        .unwrap();
    world.settle(&mut cast).await;
    assert_eq!(world.audited("user.move").await, 1);
}

/// The row was accepted, so the change was made; then its commit failed.
#[tokio::test]
async fn a_change_whose_audit_commit_fails_is_still_announced() {
    let (world, mut cast) = World::new().await;
    world.sql(REFUSE_COMMIT).await;
    for command in [
        move_to(cast.bea.user, &cast.stage),
        mute(cast.bea.user, true),
    ] {
        let failed = cast.ada.command(command).await.unwrap_err();
        assert_eq!(failed.code, i32::from(v1::ErrorCode::Internal));
        world.settle(&mut cast).await;
    }
    assert_eq!(
        cast.cyd.picture().seats.get(&cast.bea.conn),
        Some(&(cast.stage.clone(), true)),
        "the change took effect and everyone was told"
    );
    assert_eq!(world.audited("user.move").await, 0);
    // The failed transaction does not leak into the next command.
    world.sql(HEAL).await;
    cast.ada.command(mute(cast.bea.user, false)).await.unwrap();
    world.settle(&mut cast).await;
    assert_eq!(world.audited("user.mute").await, 1);
}

#[tokio::test]
async fn a_move_of_someone_who_has_left_is_not_audited() {
    let (world, mut cast) = World::new().await;
    cast.bea.command(leave()).await.unwrap();
    let refused = cast
        .ada
        .command(move_to(cast.bea.user, &cast.stage.clone()))
        .await
        .unwrap_err();
    assert_eq!(refused.message, "not in a voice channel");
    assert_eq!(world.audited("user.move").await, 0);
}

/// Clients take the reply to a join as the start of what follows it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_command_is_answered_before_its_own_events() {
    let (world, mut cast) = World::new().await;
    for _ in 0..15 {
        for command in [leave(), join(&cast.stage), join(&cast.general)] {
            cast.bea.command(command).await.unwrap();
            assert_eq!(cast.bea.rooms(&cast.bea.conn), [], "before the reply");
            world.settle(&mut cast).await;
            assert_ne!(cast.bea.rooms(&cast.bea.conn), []);
            cast.forget();
        }
        for command in [
            move_to(cast.bea.user, &cast.stage),
            mute(cast.bea.user, true),
        ] {
            cast.ada.command(command).await.unwrap();
            assert_eq!(cast.ada.rooms(&cast.bea.conn), [], "before the reply");
            world.settle(&mut cast).await;
            assert_ne!(cast.ada.rooms(&cast.bea.conn), []);
            cast.forget();
        }
    }
}

/// A session subscribes before its snapshot lists who is in voice. What
/// happens in between is in the snapshot and must not follow it as news.
#[tokio::test]
async fn events_the_welcome_already_covers_do_not_follow_it() {
    let (world, mut cast) = World::new().await;
    let (reached, release) = world.server.snapshot_gate.arm();
    let mut signing_in = Box::pin(world.sign_in("cyd", ""));
    tokio::select! {
        reached = reached => reached.unwrap(),
        _ = &mut signing_in => panic!("signed in past the gate"),
    }
    cast.bea.command(join(&cast.stage)).await.unwrap();
    cast.bea.command(leave()).await.unwrap();
    cast.bea.command(join(&cast.general)).await.unwrap();
    release.send(()).unwrap();
    let mut late = signing_in.await;
    world.agree(&mut [&mut late]).await;
    assert_eq!(late.rooms(&cast.bea.conn), [], "older news after Welcome");
    cast.bea.command(join(&cast.stage)).await.unwrap();
    world.agree(&mut [&mut late]).await;
    assert_eq!(late.rooms(&cast.bea.conn), [None, Some(cast.stage.clone())]);
}

/// Moves, mutes, joins and leaves at full speed, with nothing held.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_agrees_after_moves_mutes_joins_and_leaves_at_once() {
    let (world, mut cast) = World::new().await;
    let (target, general, stage) = (cast.bea.user, cast.general.clone(), cast.stage.clone());
    let moderate = async {
        for round in 0..20 {
            // Refused when Bea is out of voice.
            let _ = cast.ada.command(move_to(target, &stage)).await;
            cast.ada
                .command(mute(target, round % 2 == 0))
                .await
                .unwrap();
            let _ = cast.ada.command(move_to(target, &general)).await;
        }
    };
    let wander = async {
        for _ in 0..20 {
            cast.bea.command(join(&stage)).await.unwrap();
            cast.bea.command(leave()).await.unwrap();
            cast.bea.command(join(&general)).await.unwrap();
        }
    };
    tokio::join!(moderate, wander);
    world.settle(&mut cast).await;
}

/// Two devices choose a status at once: the last one announced is the one
/// the server keeps.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_last_presence_announced_is_the_current_one() {
    let (world, mut cast) = World::new().await;
    let mut phone = world.sign_in("bea", "").await;
    let set = |status: v1::PresenceStatus| {
        Msg::SetPresence(v1::SetPresence {
            status: i32::from(status),
            activity: String::new(),
        })
    };
    for _ in 0..40 {
        let (first, second) = tokio::join!(
            cast.bea.command(set(v1::PresenceStatus::Idle)),
            phone.command(set(v1::PresenceStatus::Dnd)),
        );
        first.unwrap();
        second.unwrap();
        world
            .agree(&mut [&mut cast.cyd, &mut cast.bea, &mut phone])
            .await;
        let kept = world.server.registry.presence(cast.bea.user).status;
        for person in [&cast.cyd, &cast.bea, &phone] {
            let last = person.seen.iter().rev().find_map(|event| match event {
                Event::PresenceUpdated(update) => Some(update.status),
                _ => None,
            });
            assert_eq!(last, Some(kept));
        }
    }
}
