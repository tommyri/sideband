//! Real authenticated QUIC clients exercise opaque video relay policy.
mod common;

use bytes::{Bytes, BytesMut};
use ss_client_core::media::{PlaybackQuality, VideoSubscription};
use ss_core::{Id, Permissions};
use ss_net::{
    client,
    control::ClientControl,
    media::{
        DatagramHeader, StreamHeader,
        stream::{Frame, GroupReader, GroupWriter, RESET_GROUP},
    },
    pins::{MemoryPinStore, PinStore, ServerId},
    server::Endpoint,
    tls,
};
use ss_proto::{
    v1::{self, client_envelope::Msg as Cmd, server_envelope::Msg as Event},
    validate::{id_from_bytes, id_to_bytes},
};
use ss_server::{
    auth,
    connection::Server,
    db::{self, NewInvite, invites},
};
use std::{sync::Arc, time::Duration};
use tokio::{sync::mpsc, time::timeout};
const WAIT: Duration = Duration::from_secs(10);
/// Gap between 16 KiB frames in the relay load tests: about 32 Mb/s, four times
/// the 1080p60 preset. A healthy viewer is reset only after falling 32 chunks
/// (about 128 ms) behind, so a busy test runner does not trip it.
const PACE: Duration = Duration::from_millis(4);
struct World {
    endpoint: Endpoint,
    pins: Arc<MemoryPinStore>,
    server: Arc<Server>,
    task: tokio::task::JoinHandle<()>,
    pool: Arc<db::Pool>,
    code: String,
    _dir: tempfile::TempDir,
}
struct Peer {
    conn: ss_net::Connection,
    control: ClientControl,
    events: mpsc::Receiver<v1::ServerEnvelope>,
    welcome: v1::Welcome,
}
impl World {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let pool = Arc::new(db::Pool::open(dir.path().join("db")).await.unwrap());
        let code = auth::ensure_owner_invite(&pool).await.unwrap().unwrap();
        let identity = tls::generate_self_signed(dir.path()).await.unwrap();
        let fingerprint = tls::fingerprint(identity.certificates[0].as_ref());
        let endpoint = Endpoint::bind("127.0.0.1:0".parse().unwrap(), identity).unwrap();
        let pins = Arc::new(MemoryPinStore::default());
        pins.set(
            &ServerId::new("127.0.0.1", endpoint.local_addr().unwrap().port()).unwrap(),
            fingerprint,
        )
        .unwrap();
        let server = Arc::new(Server::open(Arc::clone(&pool)).await.unwrap());
        let task = tokio::spawn(Arc::clone(&server).run(endpoint.clone()));
        Self {
            endpoint,
            pins,
            server,
            task,
            pool,
            code,
            _dir: dir,
        }
    }
    async fn peer(&self, name: &str, inviter: Option<Id>) -> Peer {
        let code = if let Some(inviter) = inviter {
            let mut db = self.pool.write().await;
            invites::insert(
                &mut db,
                NewInvite {
                    id: Id::generate(),
                    code: name.into(),
                    created_by: inviter,
                    max_uses: Some(1),
                    expires_at: None,
                },
            )
            .await
            .unwrap();
            name.to_owned()
        } else {
            self.code.clone()
        };
        let mut conn = client::connect(
            "127.0.0.1",
            self.endpoint.local_addr().unwrap().port(),
            self.pins.clone(),
        )
        .await
        .unwrap();
        let stream = common::Stream::open(&mut conn).await;
        let hello = stream.signed(common::member(name, &code, name));
        let (control, events) = ClientControl::start(stream.into_inner());
        let reply = timeout(WAIT, control.request(Cmd::Hello(hello)))
            .await
            .unwrap()
            .unwrap();
        let Some(Event::Welcome(welcome)) = reply.msg else {
            panic!("expected welcome")
        };
        Peer {
            conn,
            control,
            events,
            welcome,
        }
    }
}
impl Drop for World {
    fn drop(&mut self) {
        self.endpoint.close(0, b"test finished");
        self.task.abort();
    }
}
impl Peer {
    fn user(&self) -> Id {
        id_from_bytes(&self.welcome.user.as_ref().unwrap().id).unwrap()
    }
    fn channel(&self) -> Bytes {
        self.welcome
            .snapshot
            .as_ref()
            .unwrap()
            .channels
            .iter()
            .find(|c| c.kind == i32::from(v1::ChannelKind::Voice))
            .unwrap()
            .id
            .clone()
    }
    async fn call(&self, msg: Cmd) -> v1::ack::Result {
        let reply = timeout(WAIT, self.control.request(msg))
            .await
            .unwrap()
            .unwrap();
        let Some(Event::Ack(ack)) = reply.msg else {
            panic!("expected ack, got {:?}", reply.msg)
        };
        ack.result.unwrap()
    }
    async fn join(&self) {
        self.call(Cmd::JoinVoice(v1::JoinVoice {
            channel_id: self.channel(),
            self_mute: false,
            self_deaf: false,
        }))
        .await;
    }
    async fn start(&self) -> u32 {
        let v1::ack::Result::TrackId(id) = self.call(start()).await else {
            panic!("expected track id")
        };
        id
    }
    async fn subscribe(&self, id: u32) {
        self.call(Cmd::SubscribeTrack(v1::SubscribeTrack {
            track_id: id,
            renditions: false,
            ..Default::default()
        }))
        .await;
    }
    async fn event(&mut self, predicate: impl Fn(&Event) -> bool) -> Event {
        timeout(WAIT, async {
            loop {
                let event = self.events.recv().await.unwrap().msg.unwrap();
                if predicate(&event) {
                    return event;
                }
            }
        })
        .await
        .unwrap()
    }
}
fn start() -> Cmd {
    Cmd::StartStream(v1::StartStream {
        update_track_id: 0,
        resume: false,
        kind: v1::TrackKind::Screen.into(),
        codec: Some(v1::Codec {
            name: "avc1.64001f".into(),
            description: Bytes::from_static(b"opaque codec config"),
            ..Default::default()
        }),
        app_audio: false,
        renditions: Vec::new(),
    })
}
fn header(track: u32, group_id: u32) -> StreamHeader {
    StreamHeader {
        media: DatagramHeader {
            version: 0,
            kind: 1,
            flags: 0,
            track_id: track,
            seq: 0,
            timestamp: 48000,
        },
        group_id,
    }
}
fn frame() -> Frame {
    Frame {
        timestamp: 48000,
        keyframe: true,
        payload: Bytes::from_static(b"synthetic frame bytes"),
    }
}

#[tokio::test]
async fn pipes_before_fin_relays_hints_and_keyframes_and_unsubscribes() {
    let world = World::new().await;
    let mut sender = world.peer("publisher", None).await;
    let receiver = world.peer("viewer", Some(sender.user())).await;
    let outsider = world.peer("outsider", Some(sender.user())).await;
    sender.join().await;
    receiver.join().await;
    outsider.join().await;
    let track = sender.start().await;
    receiver.subscribe(track).await;
    sender
        .event(
            |e| matches!(e, Event::RequestKeyframe(k) if k.track_id == track && k.rendition == 0),
        )
        .await;
    receiver
        .call(Cmd::SetPreferredQuality(v1::SetPreferredQuality {
            tile: false,
            sample: None,
            track_id: track,
            max_height: 720,
            max_fps: 30,
            prefer_full: false,
        }))
        .await;
    let hint = sender
        .event(|e| matches!(e, Event::SubscriberHint(h) if h.max_height == 720))
        .await;
    assert!(matches!(hint, Event::SubscriberHint(h) if h.viewer_count == 1 && h.max_fps == 30));
    for _ in 0..4 {
        receiver
            .call(Cmd::RequestKeyframe(v1::RequestKeyframe {
                track_id: track,
                rendition: 0,
            }))
            .await;
    }
    sender
        .event(|e| matches!(e, Event::RequestKeyframe(k) if k.track_id == track))
        .await;
    assert!(
        timeout(Duration::from_millis(100), async {
            loop {
                if matches!(
                    sender.events.recv().await.unwrap().msg,
                    Some(Event::RequestKeyframe(_))
                ) {
                    break;
                }
            }
        })
        .await
        .is_err()
    );
    let mut outgoing = GroupWriter::open(sender.conn.quic(), header(track, 1))
        .await
        .unwrap();
    outgoing.write_frame(&frame()).await.unwrap();
    let mut incoming = timeout(WAIT, GroupReader::accept(receiver.conn.quic()))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(incoming.header, header(track, 1));
    assert_eq!(
        timeout(WAIT, incoming.next_frame()).await.unwrap().unwrap(),
        Some(frame())
    );
    // No FIN yet: delivery proves the relay pipes rather than buffering a GOP.
    assert!(
        timeout(
            Duration::from_millis(100),
            outsider.conn.quic().accept_uni()
        )
        .await
        .is_err()
    );
    receiver
        .call(Cmd::UnsubscribeTrack(v1::UnsubscribeTrack {
            track_id: track,
        }))
        .await;
    assert!(timeout(WAIT, incoming.next_frame()).await.unwrap().is_err());
    outgoing.reset();
    sender.call(Cmd::StopStream(v1::StopStream {})).await;
    assert_eq!(world.server.stream_stats().active, 0);
}

#[tokio::test]
async fn slow_viewer_resets_while_two_healthy_viewers_receive_identical_frames() {
    let world = World::new().await;
    let sender = world.peer("publisher", None).await;
    let fast1 = world.peer("fastone", Some(sender.user())).await;
    let fast2 = world.peer("fasttwo", Some(sender.user())).await;
    let slow = world.peer("slowview", Some(sender.user())).await;
    for peer in [&sender, &fast1, &fast2, &slow] {
        peer.join().await;
    }
    let track = sender.start().await;
    for peer in [&fast1, &fast2, &slow] {
        peer.subscribe(track).await;
    }
    let receive = |connection: quinn::Connection| async move {
        let mut reader = GroupReader::accept(&connection).await.unwrap();
        let mut count = 0;
        while let Some(frame) = reader.next_frame().await.unwrap() {
            assert!(frame.payload.iter().all(|byte| *byte == 37));
            count += 1;
        }
        count
    };
    let read1 = tokio::spawn(receive(fast1.conn.quic().clone()));
    let read2 = tokio::spawn(receive(fast2.conn.quic().clone()));
    let mut writer = GroupWriter::open(sender.conn.quic(), header(track, 1))
        .await
        .unwrap();
    let mut data = Frame {
        timestamp: 0,
        keyframe: true,
        payload: Bytes::from(vec![37; 16384]),
    };
    for tick in 0..512 {
        data.timestamp = tick * 480;
        writer.write_frame(&data).await.unwrap();
        data.keyframe = false;
        tokio::time::sleep(PACE).await;
    }
    writer.finish().unwrap();
    assert_eq!(timeout(WAIT, read1).await.unwrap().unwrap(), 512);
    assert_eq!(timeout(WAIT, read2).await.unwrap().unwrap(), 512);
    // This subscriber did not read its stream, exhausting its stream window.
    let mut incoming = timeout(WAIT, slow.conn.quic().accept_uni())
        .await
        .unwrap()
        .unwrap();
    assert!(
        timeout(WAIT, incoming.read_to_end(16 * 1024 * 1024))
            .await
            .unwrap()
            .is_err()
    );
    assert!(world.server.stream_stats().resets >= 1);
}

#[tokio::test]
async fn forged_track_and_sender_reset_do_not_escape_ownership() {
    let world = World::new().await;
    let sender = world.peer("publisher", None).await;
    let viewer = world.peer("viewer", Some(sender.user())).await;
    sender.join().await;
    viewer.join().await;
    let track = sender.start().await;
    viewer.subscribe(track).await;
    let mut forged = viewer.conn.quic().open_uni().await.unwrap();
    let mut bytes = BytesMut::new();
    header(track, 1).encode_into(&mut bytes).unwrap();
    forged.write_all(&bytes).await.unwrap();
    assert_eq!(
        timeout(WAIT, forged.stopped()).await.unwrap().unwrap(),
        Some(RESET_GROUP.into())
    );
    let mut writer = GroupWriter::open(sender.conn.quic(), header(track, 2))
        .await
        .unwrap();
    writer.write_frame(&frame()).await.unwrap();
    let mut reader = timeout(WAIT, GroupReader::accept(viewer.conn.quic()))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(reader.next_frame().await.unwrap(), Some(frame()));
    writer.reset();
    assert!(timeout(WAIT, reader.next_frame()).await.unwrap().is_err());
    sender.call(Cmd::LeaveVoice(v1::LeaveVoice {})).await;
    assert_eq!(world.server.stream_stats().active, 0);
}

#[tokio::test]
async fn permission_revocation_stops_publication_and_active_groups() {
    let world = World::new().await;
    let admin = world.peer("admin", None).await;
    let publisher = world.peer("publisher", Some(admin.user())).await;
    admin.join().await;
    publisher.join().await;
    let track = publisher.start().await;
    admin.subscribe(track).await;
    let mut writer = GroupWriter::open(publisher.conn.quic(), header(track, 1))
        .await
        .unwrap();
    writer.write_frame(&frame()).await.unwrap();
    let mut reader = timeout(WAIT, GroupReader::accept(admin.conn.quic()))
        .await
        .unwrap()
        .unwrap();
    assert!(reader.next_frame().await.unwrap().is_some());
    admin
        .call(Cmd::SetChannelOverride(v1::SetChannelOverride {
            expected: None,
            channel_id: admin.channel(),
            role_id: id_to_bytes(db::EVERYONE_ROLE_ID),
            allow: 0,
            deny: Permissions::STREAM.bits(),
        }))
        .await;
    assert_eq!(world.server.stream_stats().active, 0);
    assert!(timeout(WAIT, reader.next_frame()).await.unwrap().is_err());
    let denied = publisher.control.request(start()).await.unwrap();
    assert!(
        matches!(denied.msg, Some(Event::Error(e)) if e.code == i32::from(v1::ErrorCode::Forbidden))
    );
}

#[tokio::test]
async fn group_budget_drops_oldest_and_membership_cleanup_preserves_newer_groups() {
    let world = World::new().await;
    let sender = world.peer("publisher", None).await;
    let viewer = world.peer("viewer", Some(sender.user())).await;
    sender.join().await;
    let track = sender.start().await;
    let denied = viewer
        .control
        .request(Cmd::SubscribeTrack(v1::SubscribeTrack {
            track_id: track,
            renditions: false,
            ..Default::default()
        }))
        .await
        .unwrap();
    assert!(matches!(denied.msg, Some(Event::Error(_))));
    viewer.join().await;
    viewer.subscribe(track).await;
    let duplicate = sender.control.request(start()).await.unwrap();
    assert!(matches!(duplicate.msg, Some(Event::Error(_))));
    let late = world.peer("lateview", Some(sender.user())).await;
    assert!(
        late.welcome
            .snapshot
            .unwrap()
            .tracks
            .iter()
            .any(|t| t.track_id == track)
    );
    let mut writers = Vec::new();
    let mut readers = Vec::new();
    for group in 0..3 {
        let mut writer = GroupWriter::open(sender.conn.quic(), header(track, group))
            .await
            .unwrap();
        writer.write_frame(&frame()).await.unwrap();
        let mut reader = timeout(WAIT, GroupReader::accept(viewer.conn.quic()))
            .await
            .unwrap()
            .unwrap();
        assert!(
            timeout(WAIT, reader.next_frame())
                .await
                .unwrap()
                .unwrap()
                .is_some()
        );
        writers.push(writer);
        readers.push(reader);
    }
    assert!(
        timeout(WAIT, readers[0].next_frame())
            .await
            .unwrap()
            .is_err()
    );
    let newest = writers.pop().unwrap();
    newest.finish().unwrap();
    assert!(
        timeout(WAIT, readers[2].next_frame())
            .await
            .unwrap()
            .unwrap()
            .is_none()
    );
    viewer.call(Cmd::LeaveVoice(v1::LeaveVoice {})).await;
    assert!(
        timeout(WAIT, readers[1].next_frame())
            .await
            .unwrap()
            .is_err()
    );
    sender.call(Cmd::StopStream(v1::StopStream {})).await;
    let replacement = sender.start().await;
    assert!(replacement > track);
    sender.conn.close(0, b"publisher left");
    timeout(WAIT, async {
        while world.server.stream_stats().active != 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}

async fn send_keyframe(
    sender: &mut ss_client_core::media::VideoTrackSender,
    timestamp: u32,
    value: u8,
) {
    let mut group = sender.begin_group(timestamp).await.unwrap();
    group
        .write_frame(&Frame {
            timestamp,
            keyframe: true,
            payload: Bytes::from(vec![value; 8]),
        })
        .await
        .unwrap();
    group.finish().unwrap();
}

async fn client_viewer(world: &World, publisher: &Peer) -> ss_client_core::Client {
    let viewer_invite = {
        let mut db = world.pool.write().await;
        invites::insert(
            &mut db,
            NewInvite {
                id: Id::generate(),
                code: "viewer-code".into(),
                created_by: publisher.user(),
                max_uses: Some(1),
                expires_at: None,
            },
        )
        .await
        .unwrap();
        "viewer-code"
    };
    let viewer_address =
        ss_client_core::ServerAddr::new("127.0.0.1", world.endpoint.local_addr().unwrap().port())
            .unwrap();
    let viewer = ss_client_core::Client::connect(
        viewer_address.clone(),
        common::credentials(&viewer_address, "viewer", viewer_invite),
        world.pins.clone(),
    )
    .await
    .unwrap();
    viewer
        .join_voice(v1::JoinVoice {
            channel_id: publisher.channel(),
            self_mute: true,
            self_deaf: false,
        })
        .await
        .unwrap();
    viewer
}

#[tokio::test]
async fn client_viewers_demux_two_tracks_and_release() {
    let world = World::new().await;
    let publisher = world.peer("publisher", None).await;
    let second = world.peer("second", Some(publisher.user())).await;
    publisher.join().await;
    second.join().await;
    let viewer = client_viewer(&world, &publisher).await;
    let a = publisher.start().await;
    let b = second.start().await;
    timeout(WAIT, async {
        while !viewer.state().read().tracks.contains_key(&b) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    let first = viewer.prepare_video(a).unwrap();
    assert!(first.data_saver_rendition().is_none());
    first.set_video_tile(Some((220, 124))).await.unwrap();
    assert!(first.set_quality(PlaybackQuality::DataSaver).await.is_err());
    first.subscribe().await.unwrap();
    let other = viewer.prepare_video(b).unwrap();
    other.subscribe().await.unwrap();
    assert!(viewer.prepare_video(a).is_err());
    let mut send_a = ss_client_core::media::VideoTrackSender::new(&publisher.conn, a).unwrap();
    let mut send_b = ss_client_core::media::VideoTrackSender::new(&second.conn, b).unwrap();
    send_keyframe(&mut send_a, 0, 1).await;
    send_keyframe(&mut send_b, 0, 2).await;
    let mut group = timeout(WAIT, first.next_group()).await.unwrap().unwrap();
    assert_eq!(group.next_frame().await.unwrap().unwrap().payload[0], 1);
    let mut group = timeout(WAIT, other.next_group()).await.unwrap().unwrap();
    assert_eq!(group.next_frame().await.unwrap().unwrap().payload[0], 2);
    // A mini player pauses the hidden share without surrendering its slot.
    first.pause().await.unwrap();
    assert!(first.valid());
    assert!(viewer.prepare_video(a).is_err());
    assert!(first.request_keyframe().await.is_err());
    other.request_keyframe().await.unwrap();
    send_keyframe(&mut send_b, 48_000, 3).await;
    let mut group = timeout(WAIT, other.next_group()).await.unwrap().unwrap();
    assert_eq!(group.next_frame().await.unwrap().unwrap().payload[0], 3);
    first.subscribe().await.unwrap();
    first.request_keyframe().await.unwrap();
    send_keyframe(&mut send_a, 48_000, 4).await;
    let mut group = timeout(WAIT, first.next_group()).await.unwrap().unwrap();
    assert_eq!(group.next_frame().await.unwrap().unwrap().payload[0], 4);
    drop(first);
    // Reopening a closed viewer is allowed without starting another accept loop.
    let reopened = viewer.prepare_video(a).unwrap();
    reopened.subscribe().await.unwrap();
    // Closing the shared window sends StopStream without another picture.
    // The viewer must leave that track while voice and the other share continue.
    publisher.call(Cmd::StopStream(v1::StopStream {})).await;
    assert!(
        timeout(WAIT, reopened.next_group())
            .await
            .unwrap()
            .is_none()
    );
    assert!(!reopened.valid());
    assert!(other.valid());
    send_keyframe(&mut send_b, 96_000, 5).await;
    let mut group = timeout(WAIT, other.next_group()).await.unwrap().unwrap();
    assert_eq!(group.next_frame().await.unwrap().unwrap().payload[0], 5);
    viewer.leave_voice(v1::LeaveVoice {}).await.unwrap();
    timeout(WAIT, async {
        while reopened.valid() || other.valid() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    assert!(reopened.next_group().await.is_none());
    drop(reopened);
    drop(other);
    viewer.close().await;
}

fn rendition(index: u32, width: u32, height: u32, fps: u32) -> v1::Rendition {
    v1::Rendition {
        index,
        width,
        height,
        fps,
        bitrate: 0,
        codec: None,
    }
}
fn start_two() -> Cmd {
    let Cmd::StartStream(mut start) = start() else {
        unreachable!()
    };
    start.renditions = vec![rendition(0, 1920, 1080, 30), rendition(1, 640, 360, 15)];
    Cmd::StartStream(start)
}
fn low_header(track: u32, group_id: u32) -> StreamHeader {
    let mut header = header(track, group_id);
    header.media.flags = ss_net::media::LOW_RENDITION;
    header
}
fn tagged(value: u8, keyframe: bool) -> Frame {
    Frame {
        timestamp: 48000,
        keyframe,
        payload: Bytes::from(vec![value; 64]),
    }
}
/// Next group on `connection` within `wait`, or `None`.
async fn next_group(connection: &quinn::Connection, wait: Duration) -> Option<GroupReader> {
    timeout(wait, GroupReader::accept(connection))
        .await
        .ok()
        .map(Result::unwrap)
}

async fn publish_group(sender: &Peer, stream: StreamHeader, value: u8) {
    let mut group = GroupWriter::open(sender.conn.quic(), stream).await.unwrap();
    group.write_frame(&tagged(value, true)).await.unwrap();
    group.finish().unwrap();
}

async fn watch_levels(viewer: &ss_client_core::Client, publisher: &Peer) -> VideoSubscription {
    let v1::ack::Result::TrackId(track) = publisher.call(start_two()).await else {
        panic!("expected track id")
    };
    timeout(WAIT, async {
        while !viewer.state().read().tracks.contains_key(&track) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    viewer.prepare_video(track).unwrap()
}

#[tokio::test]
async fn three_shares_trade_focus_without_affecting_another_viewer() {
    async fn expect_group(sub: &VideoSubscription, expected: StreamHeader) {
        let mut group = timeout(WAIT, sub.next_group()).await.unwrap().unwrap();
        assert_eq!(group.header, expected);
        assert!(group.next_frame().await.unwrap().unwrap().keyframe);
    }

    let world = World::new().await;
    let mina = world.peer("mina", None).await;
    let owen = world.peer("owen", Some(mina.user())).await;
    let jules = world.peer("jules", Some(mina.user())).await;
    let friend = world.peer("friend", Some(mina.user())).await;
    for p in [&mina, &owen, &jules, &friend] {
        p.join().await;
    }
    let viewer = client_viewer(&world, &mina).await;
    let main = watch_levels(&viewer, &mina).await;
    let side = watch_levels(&viewer, &owen).await;
    let last = watch_levels(&viewer, &jules).await;
    let (a, b, c) = (
        main.track.track_id,
        side.track.track_id,
        last.track.track_id,
    );
    friend.subscribe(b).await;
    main.subscribe().await.unwrap();
    for tile in [&side, &last] {
        tile.set_video_tile(Some((272, 153))).await.unwrap();
        tile.subscribe().await.unwrap();
    }
    publish_group(&mina, header(a, 0), 1).await;
    publish_group(&owen, header(b, 0), 2).await;
    publish_group(&jules, low_header(c, 0), 3).await;
    expect_group(&main, header(a, 0)).await;
    expect_group(&last, low_header(c, 0)).await;
    assert_eq!(
        next_group(friend.conn.quic(), WAIT).await.unwrap().header,
        header(b, 0)
    );
    assert!(
        timeout(Duration::from_millis(100), side.next_group())
            .await
            .is_err()
    );
    publish_group(&owen, low_header(b, 0), 4).await;
    expect_group(&side, low_header(b, 0)).await;

    // Raise Owen, reduce Mina and scroll Jules out of the strip.
    main.set_video_tile(Some((320, 180))).await.unwrap();
    side.set_video_tile(None).await.unwrap();
    last.pause().await.unwrap();
    publish_group(&mina, low_header(a, 1), 5).await;
    publish_group(&owen, header(b, 1), 6).await;
    publish_group(&jules, low_header(c, 1), 7).await;
    expect_group(&main, low_header(a, 1)).await;
    expect_group(&side, header(b, 1)).await;
    assert_eq!(
        next_group(friend.conn.quic(), WAIT).await.unwrap().header,
        header(b, 1)
    );
    assert!(
        timeout(Duration::from_millis(100), last.next_group())
            .await
            .is_err()
    );

    // Explicit preferences win over both layout and resumption.
    main.set_quality(PlaybackQuality::PreferFull).await.unwrap();
    main.set_video_tile(Some((240, 135))).await.unwrap();
    last.set_quality(PlaybackQuality::DataSaver).await.unwrap();
    last.set_video_tile(None).await.unwrap();
    last.subscribe().await.unwrap();
    // Only one upgrade per receiving connection. Even Prefer full waits
    // for Owen's active probe to finish. Mina's low lane is still usable.
    publish_group(&mina, header(a, 2), 8).await;
    assert!(
        timeout(Duration::from_millis(100), main.next_group())
            .await
            .is_err()
    );
    publish_group(&mina, low_header(a, 2), 10).await;
    expect_group(&main, low_header(a, 2)).await;
    tokio::time::sleep(Duration::from_millis(1100)).await;
    publish_group(&owen, header(b, 2), 11).await;
    expect_group(&side, header(b, 2)).await;
    let mut mina = mina;
    mina.event(|e| {
        matches!(e, Event::SubscriberStats(s)
        if s.media_id == a && s.full_probes == 1 && s.renditions[0].subscribers == 0
            && s.renditions[1].subscribers == 1)
    })
    .await;
    publish_group(&mina, header(a, 3), 12).await;
    publish_group(&jules, low_header(c, 2), 9).await;
    expect_group(&main, header(a, 3)).await;
    expect_group(&last, low_header(c, 2)).await;
    drop((main, side, last));
    viewer.close().await;
}

#[tokio::test]
async fn viewer_quality_cap_survives_pause_and_keeps_another_viewer_full() {
    let world = World::new().await;
    let publisher = world.peer("publisher", None).await;
    let full = world.peer("full", Some(publisher.user())).await;
    publisher.join().await;
    full.join().await;
    let viewer = client_viewer(&world, &publisher).await;
    let watched = watch_levels(&viewer, &publisher).await;
    let track = watched.track.track_id;
    let low = watched.data_saver_rendition().unwrap();
    assert_eq!((low.height, low.fps), (360, 15));
    watched.subscribe().await.unwrap();
    watched
        .set_quality(PlaybackQuality::DataSaver)
        .await
        .unwrap();

    let subscribe = |max_height, max_fps| {
        Cmd::SubscribeTrack(v1::SubscribeTrack {
            tile: false,
            track_id: track,
            renditions: true,
            max_height,
            max_fps,
            prefer_full: false,
        })
    };
    for invalid in [subscribe(4321, 0), subscribe(0, 241)] {
        let reply = full.control.request(invalid).await.unwrap();
        assert!(matches!(reply.msg, Some(Event::Error(_))));
    }
    full.call(subscribe(0, 0)).await;

    for id in 0..2 {
        if id == 1 {
            watched.pause().await.unwrap();
            watched.subscribe().await.unwrap();
        }
        // Send full first. Even on resubscribe it must only reach the other viewer.
        publish_group(&publisher, header(track, id), 10).await;
        let mut high = next_group(full.conn.quic(), WAIT).await.unwrap();
        assert_eq!(high.header, header(track, id));
        assert_eq!(high.next_frame().await.unwrap().unwrap().payload[0], 10);
        assert!(
            timeout(Duration::from_millis(100), watched.next_group())
                .await
                .is_err()
        );
        publish_group(&publisher, low_header(track, id), 20).await;
        let mut small = timeout(WAIT, watched.next_group()).await.unwrap().unwrap();
        assert_eq!(small.header, low_header(track, id));
        assert_eq!(small.next_frame().await.unwrap().unwrap().payload[0], 20);
    }
    // A choice made while hidden takes effect only on resume.
    watched.pause().await.unwrap();
    watched.set_quality(PlaybackQuality::Auto).await.unwrap();
    assert!(watched.request_keyframe().await.is_err());
    watched.subscribe().await.unwrap();
    publish_group(&publisher, header(track, 2), 30).await;
    let mut normal = timeout(WAIT, watched.next_group()).await.unwrap().unwrap();
    assert_eq!(normal.header, header(track, 2));
    assert_eq!(normal.next_frame().await.unwrap().unwrap().payload[0], 30);
    assert_eq!(
        next_group(full.conn.quic(), WAIT).await.unwrap().header,
        header(track, 2)
    );
    drop(watched);
    viewer.close().await;
}

#[tokio::test]
async fn live_quality_keeps_both_subscriptions_and_rejects_foreign_or_audio_changes() {
    let world = World::new().await;
    let sender = world.peer("publisher", None).await;
    let full = world.peer("full", Some(sender.user())).await;
    sender.join().await;
    full.join().await;
    let viewer = client_viewer(&world, &sender).await;
    let Cmd::StartStream(mut publication) = start_two() else {
        unreachable!()
    };
    publication.app_audio = true;
    let v1::ack::Result::TrackId(track) = sender.call(Cmd::StartStream(publication.clone())).await
    else {
        unreachable!()
    };
    timeout(WAIT, async {
        while !viewer.state().read().tracks.contains_key(&track) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    let watched = viewer.prepare_video(track).unwrap();
    watched
        .set_quality(PlaybackQuality::DataSaver)
        .await
        .unwrap();
    watched.subscribe().await.unwrap();
    full.call(Cmd::SubscribeTrack(v1::SubscribeTrack {
        track_id: track,
        renditions: true,
        prefer_full: true,
        ..Default::default()
    }))
    .await;
    publication.update_track_id = track;
    publication.renditions[0] = rendition(0, 2560, 1440, 60);
    publication.renditions[0].codec = publication.codec.clone();
    let mut changed_audio = publication.clone();
    changed_audio.app_audio = false;
    let mut invalid = publication.clone();
    invalid.renditions[0].height = 0;
    for (peer, change) in [
        (&full, publication.clone()),
        (&sender, changed_audio),
        (&sender, invalid),
    ] {
        let reply = peer
            .control
            .request(Cmd::StartStream(change))
            .await
            .unwrap();
        assert!(matches!(reply.msg, Some(Event::Error(_))));
    }
    for id in 0..2 {
        if id == 1 {
            assert_eq!(
                sender.call(Cmd::StartStream(publication.clone())).await,
                v1::ack::Result::TrackId(track)
            );
            timeout(WAIT, async {
                while watched.current_track().unwrap().renditions[0].height != 1440 {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
            })
            .await
            .unwrap();
        }
        let current = watched.current_track().unwrap();
        assert_eq!(
            current.renditions[0].height,
            if id == 0 { 1080 } else { 1440 }
        );
        assert!(current.app_audio);
        publish_group(&sender, header(track, id), 10).await;
        publish_group(&sender, low_header(track, id), 20).await;
        assert_eq!(
            next_group(full.conn.quic(), WAIT).await.unwrap().header,
            header(track, id)
        );
        assert_eq!(
            timeout(WAIT, watched.next_group())
                .await
                .unwrap()
                .unwrap()
                .header,
            low_header(track, id)
        );
    }
    drop(watched);
    viewer.close().await;
}

#[tokio::test]
async fn stalled_subscriber_is_reset_every_group_while_healthy_one_gets_each_group() {
    let world = World::new().await;
    let sender = world.peer("publisher", None).await;
    let healthy = world.peer("healthy", Some(sender.user())).await;
    let stalled = world.peer("stalled", Some(sender.user())).await;
    for peer in [&sender, &healthy, &stalled] {
        peer.join().await;
    }
    let track = sender.start().await;
    healthy.subscribe(track).await;
    stalled.subscribe(track).await;
    // The healthy viewer reads each group to its end and records its id.
    let quic = healthy.conn.quic().clone();
    let reader = tokio::spawn(async move {
        let mut seen = Vec::new();
        while seen.len() < 12 {
            let mut group = GroupReader::accept(&quic).await.unwrap();
            let mut frames = 0;
            while let Some(frame) = group.next_frame().await.unwrap() {
                assert_eq!(frame.payload.len(), 16 * 1024);
                frames += 1;
            }
            assert_eq!(frames, 96, "group {} incomplete", group.header.group_id);
            seen.push(group.header.group_id);
        }
        seen
    });
    // The stalled viewer accepts its streams but never reads them.
    let quic = stalled.conn.quic().clone();
    let held = tokio::spawn(async move {
        let mut held = Vec::new();
        while let Ok(Ok(stream)) = timeout(Duration::from_secs(3), quic.accept_uni()).await {
            held.push(stream);
        }
        held
    });
    let payload = Bytes::from(vec![9; 16 * 1024]);
    // Each 1.5 MiB group is larger than the stalled viewer's stream window.
    for group in 0..12 {
        let mut writer = GroupWriter::open(sender.conn.quic(), header(track, group))
            .await
            .unwrap();
        for index in 0..96 {
            writer
                .write_frame(&Frame {
                    timestamp: group * 96 + index,
                    keyframe: index == 0,
                    payload: payload.clone(),
                })
                .await
                .unwrap();
            tokio::time::sleep(PACE).await;
        }
        writer.finish().unwrap();
    }
    let seen = timeout(Duration::from_secs(30), reader)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(seen, (0..12).collect::<Vec<_>>());
    let held = held.await.unwrap();
    assert!(!held.is_empty());
    for mut stream in held {
        // Every group the stalled viewer got was reset, none delivered whole.
        assert!(
            timeout(WAIT, stream.read_to_end(32 * 1024 * 1024))
                .await
                .unwrap()
                .is_err()
        );
    }
    assert!(world.server.stream_stats().resets >= 12);
}

#[tokio::test]
#[allow(clippy::too_many_lines, reason = "one switch sequence, step by step")]
async fn rendition_switches_happen_only_at_a_new_group() {
    let world = World::new().await;
    let mut sender = world.peer("publisher", None).await;
    let viewer = world.peer("viewer", Some(sender.user())).await;
    let legacy = world.peer("legacy", Some(sender.user())).await;
    for peer in [&sender, &viewer, &legacy] {
        peer.join().await;
    }
    let v1::ack::Result::TrackId(track) = sender.call(start_two()).await else {
        panic!("expected track id")
    };
    viewer
        .call(Cmd::SubscribeTrack(v1::SubscribeTrack {
            track_id: track,
            renditions: true,
            ..Default::default()
        }))
        .await;
    legacy.subscribe(track).await;
    let quic = sender.conn.quic().clone();
    let open = |header: StreamHeader| GroupWriter::open(&quic, header);
    // Rendition 0 group 0 and rendition 1 group 0 run side by side.
    let mut full = open(header(track, 0)).await.unwrap();
    full.write_frame(&tagged(10, true)).await.unwrap();
    let mut low = open(low_header(track, 0)).await.unwrap();
    low.write_frame(&tagged(20, true)).await.unwrap();
    let mut on_full = next_group(viewer.conn.quic(), WAIT).await.unwrap();
    assert_eq!(on_full.header.rendition(), 0);
    let mut legacy_full = next_group(legacy.conn.quic(), WAIT).await.unwrap();
    assert_eq!(legacy_full.header, header(track, 0));
    assert!(
        next_group(viewer.conn.quic(), Duration::from_millis(200))
            .await
            .is_none()
    );

    // Capping the viewer to 360p asks for a low keyframe and reports the low
    // subscriber, but the groups in flight do not change mid-group.
    viewer
        .call(Cmd::SetPreferredQuality(v1::SetPreferredQuality {
            tile: false,
            sample: None,
            track_id: track,
            max_height: 360,
            max_fps: 0,
            prefer_full: false,
        }))
        .await;
    sender
        .event(|e| matches!(e, Event::RequestKeyframe(k) if k.rendition == 1))
        .await;
    sender
        .event(|e| {
            matches!(e, Event::SubscriberStats(s)
                if s.renditions.len() == 2 && s.renditions[1].subscribers == 1)
        })
        .await;
    full.write_frame(&tagged(11, false)).await.unwrap();
    low.write_frame(&tagged(21, false)).await.unwrap();
    assert_eq!(on_full.next_frame().await.unwrap().unwrap().payload[0], 10);
    assert_eq!(on_full.next_frame().await.unwrap().unwrap().payload[0], 11);
    assert!(
        next_group(viewer.conn.quic(), Duration::from_millis(200))
            .await
            .is_none()
    );

    // The next low group starts with a keyframe: that is where the viewer moves.
    low.finish().unwrap();
    let mut low = open(low_header(track, 1)).await.unwrap();
    low.write_frame(&tagged(22, true)).await.unwrap();
    let mut on_low = next_group(viewer.conn.quic(), WAIT).await.unwrap();
    assert_eq!(on_low.header, low_header(track, 1));
    assert_eq!(on_low.next_frame().await.unwrap().unwrap().payload[0], 22);
    full.finish().unwrap();
    assert!(on_full.next_frame().await.unwrap().is_none());
    let mut full = open(header(track, 1)).await.unwrap();
    full.write_frame(&tagged(12, true)).await.unwrap();
    assert!(
        next_group(viewer.conn.quic(), Duration::from_millis(200))
            .await
            .is_none()
    );
    // A viewer that never declared renditions keeps the full rendition only.
    assert_eq!(
        legacy_full.next_frame().await.unwrap().unwrap().payload[0],
        10
    );
    assert_eq!(
        legacy_full.next_frame().await.unwrap().unwrap().payload[0],
        11
    );
    assert!(legacy_full.next_frame().await.unwrap().is_none());
    let mut legacy_next = next_group(legacy.conn.quic(), WAIT).await.unwrap();
    assert_eq!(legacy_next.header, header(track, 1));
    assert_eq!(
        legacy_next.next_frame().await.unwrap().unwrap().payload[0],
        12
    );

    // Lifting the cap probes the full rendition at its next group, while the
    // low rendition keeps flowing; a full group a second later confirms it
    // and the low rendition's group for this viewer is reset.
    viewer
        .call(Cmd::SetPreferredQuality(v1::SetPreferredQuality {
            tile: false,
            sample: None,
            track_id: track,
            max_height: 0,
            max_fps: 0,
            prefer_full: false,
        }))
        .await;
    full.finish().unwrap();
    let mut full = open(header(track, 2)).await.unwrap();
    full.write_frame(&tagged(13, true)).await.unwrap();
    let mut probe = next_group(viewer.conn.quic(), WAIT).await.unwrap();
    assert_eq!(probe.header, header(track, 2));
    assert_eq!(probe.next_frame().await.unwrap().unwrap().payload[0], 13);
    low.write_frame(&tagged(23, false)).await.unwrap();
    assert_eq!(on_low.next_frame().await.unwrap().unwrap().payload[0], 23);
    tokio::time::sleep(Duration::from_millis(1100)).await;
    full.finish().unwrap();
    let mut full = open(header(track, 3)).await.unwrap();
    full.write_frame(&tagged(14, true)).await.unwrap();
    let mut confirmed = next_group(viewer.conn.quic(), WAIT).await.unwrap();
    assert_eq!(confirmed.header, header(track, 3));
    assert_eq!(
        confirmed.next_frame().await.unwrap().unwrap().payload[0],
        14
    );
    assert!(timeout(WAIT, on_low.next_frame()).await.unwrap().is_err());
    assert!(world.server.stream_stats().switches_up >= 1);
    full.reset();
    low.reset();
}

fn app_audio(track_id: u32) -> Bytes {
    let mut bytes = BytesMut::new();
    DatagramHeader {
        kind: ss_net::media::APP_AUDIO,
        track_id,
        ..header(track_id, 0).media
    }
    .encode_into(&mut bytes)
    .unwrap();
    // Deliberately opaque. A relay must never decode these bytes.
    bytes.extend_from_slice(b"shared sound");
    bytes.freeze()
}

async fn publish_audio(peer: &Peer) -> u32 {
    let Cmd::StartStream(mut screen) = start() else {
        unreachable!()
    };
    screen.app_audio = true;
    let v1::ack::Result::TrackId(id) = peer.call(Cmd::StartStream(screen)).await else {
        panic!("expected track id");
    };
    id
}

async fn assert_rejected(world: &World, peer: &Peer, track: u32) {
    let before = world.server.media_stats();
    peer.conn.send_datagram(app_audio(track)).unwrap();
    timeout(WAIT, async {
        while world.server.media_stats().rejected == before.rejected {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(world.server.media_stats().forwarded, before.forwarded);
}

#[tokio::test]
async fn app_audio_follows_live_subscriptions_even_with_a_muted_microphone() {
    let world = World::new().await;
    let sender = world.peer("sharer", None).await;
    let a = world.peer("first", Some(sender.user())).await;
    let b = world.peer("second", Some(sender.user())).await;
    let bystander = world.peer("bystander", Some(sender.user())).await;
    for peer in [&sender, &a, &b, &bystander] {
        peer.join().await;
    }
    sender
        .call(Cmd::SetVoiceState(v1::SetVoiceState {
            self_mute: true,
            self_deaf: false,
        }))
        .await;
    let track = publish_audio(&sender).await;
    let sound = app_audio(track);
    a.subscribe(track).await;
    b.subscribe(track).await;
    sender.conn.send_datagram(sound.clone()).unwrap();
    for viewer in [&a, &b] {
        assert_eq!(
            timeout(WAIT, viewer.conn.read_datagram())
                .await
                .unwrap()
                .unwrap(),
            sound
        );
    }
    a.call(Cmd::SetVoiceState(v1::SetVoiceState {
        self_deaf: true,
        self_mute: true,
    }))
    .await;
    sender.conn.send_datagram(sound.clone()).unwrap();
    assert_eq!(
        timeout(WAIT, b.conn.read_datagram())
            .await
            .unwrap()
            .unwrap(),
        sound
    );
    b.call(Cmd::UnsubscribeTrack(v1::UnsubscribeTrack {
        track_id: track,
    }))
    .await;
    a.call(Cmd::LeaveVoice(v1::LeaveVoice {})).await;
    a.join().await;
    sender.conn.send_datagram(sound).unwrap();
    timeout(WAIT, async {
        while world.server.media_stats().received < 3 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    for peer in [&a, &b, &bystander, &sender] {
        assert!(
            timeout(Duration::from_millis(60), peer.conn.read_datagram())
                .await
                .is_err()
        );
    }
    assert_eq!(world.server.media_stats().forwarded, 3);
}

#[tokio::test]
async fn app_audio_rejects_unannounced_forged_muted_revoked_and_stale_sources() {
    let world = World::new().await;
    let admin = world.peer("admin", None).await;
    let sender = world.peer("publisher", Some(admin.user())).await;
    admin.join().await;
    sender.join().await;
    let Cmd::StartStream(mut video) = start() else {
        unreachable!()
    };
    video.kind = i32::from(v1::TrackKind::Video);
    video.app_audio = true;
    let reply = sender
        .control
        .request(Cmd::StartStream(video))
        .await
        .unwrap();
    assert!(matches!(reply.msg, Some(Event::Error(_))));
    let silent = sender.start().await;
    admin.subscribe(silent).await;
    assert_rejected(&world, &sender, silent).await;
    sender.call(Cmd::StopStream(v1::StopStream {})).await;

    let track = publish_audio(&sender).await;
    admin.subscribe(track).await;
    assert_rejected(&world, &admin, track).await;
    let mute = |muted| {
        Cmd::ServerMuteUser(v1::ServerMuteUser {
            user_id: id_to_bytes(sender.user()),
            muted,
        })
    };
    admin.call(mute(true)).await;
    assert_rejected(&world, &sender, track).await;
    admin.call(mute(false)).await;
    sender.conn.send_datagram(app_audio(track)).unwrap();
    assert_eq!(
        timeout(WAIT, admin.conn.read_datagram())
            .await
            .unwrap()
            .unwrap(),
        app_audio(track)
    );
    let deny = |permission: Permissions| {
        Cmd::SetChannelOverride(v1::SetChannelOverride {
            expected: None,
            channel_id: admin.channel(),
            role_id: id_to_bytes(db::EVERYONE_ROLE_ID),
            allow: 0,
            deny: permission.bits(),
        })
    };
    admin.call(deny(Permissions::SPEAK)).await;
    assert_rejected(&world, &sender, track).await;
    assert_eq!(world.server.stream_stats().active, 1);
    admin.call(deny(Permissions::STREAM)).await;
    assert_eq!(world.server.stream_stats().active, 0);
    assert_rejected(&world, &sender, track).await;
    admin.call(deny(Permissions::empty())).await;
    let replacement = publish_audio(&sender).await;
    admin.subscribe(replacement).await;
    assert_rejected(&world, &sender, track).await;
    sender.call(Cmd::StopStream(v1::StopStream {})).await;
    assert_rejected(&world, &sender, replacement).await;
}

#[tokio::test]
async fn reconnect_lease_retains_neither_app_audio_publication_nor_subscription() {
    let world = World::new().await;
    let mut observer = world.peer("observer", None).await;
    let peer = world.peer("peer", Some(observer.user())).await;
    observer.join().await;
    peer.join().await;
    let retained = publish_audio(&observer).await;
    let removed = publish_audio(&peer).await;
    peer.subscribe(retained).await;
    observer.subscribe(removed).await;
    observer.event(|e| matches!(e, Event::SubscriberHint(h) if h.track_id == retained && h.viewer_count == 1)).await;

    peer.conn.close(73, b"test reconnect");
    // Events can arrive in either order.
    let (mut unpublished, mut unwatched) = (false, false);
    timeout(WAIT, async {
        while !(unpublished && unwatched) {
            match observer.events.recv().await.unwrap().msg {
                Some(Event::TrackRemoved(t)) if t.track_id == removed => unpublished = true,
                Some(Event::SubscriberHint(h)) if h.track_id == retained && h.viewer_count == 0 => {
                    unwatched = true;
                }
                _ => {}
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(world.server.stream_stats().active, 1);
}

#[tokio::test]
async fn privacy_pause_retires_picture_and_sound_routes_without_a_second_watch() {
    let world = World::new().await;
    let sender = world.peer("publisher", None).await;
    let other = world.peer("watcher", Some(sender.user())).await;
    sender.join().await;
    other.join().await;
    let viewer = client_viewer(&world, &sender).await;
    let id = publish_audio(&sender).await;
    timeout(WAIT, async {
        while !viewer.state().read().tracks.contains_key(&id) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    let watch = viewer.prepare_video(id).unwrap();
    watch.subscribe().await.unwrap();
    other.subscribe(id).await;
    let pause = Cmd::PauseStream(v1::PauseStream { track_id: id });
    let denied = other.control.request(pause.clone()).await.unwrap();
    assert!(matches!(denied.msg, Some(Event::Error(_))));
    let mut group = GroupWriter::open(sender.conn.quic(), header(id, 7))
        .await
        .unwrap();
    group.write_frame(&tagged(17, true)).await.unwrap();
    let mut active = next_group(other.conn.quic(), WAIT).await.unwrap();
    active.next_frame().await.unwrap().unwrap();
    sender.call(pause.clone()).await;
    timeout(WAIT, async {
        while watch.media_id() != 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert!(timeout(WAIT, active.next_frame()).await.unwrap().is_err());
    assert!(watch.valid());
    assert_rejected(&world, &sender, id).await;
    publish_group(&sender, header(id, 8), 18).await;
    assert!(
        timeout(Duration::from_millis(80), watch.next_group())
            .await
            .is_err()
    );
    let Cmd::StartStream(mut resume) = start() else {
        unreachable!()
    };
    resume.app_audio = true;
    resume.update_track_id = id;
    let wrong = sender
        .control
        .request(Cmd::StartStream(resume.clone()))
        .await
        .unwrap();
    assert!(matches!(wrong.msg, Some(Event::Error(_))));
    resume.resume = true;
    // A minimized publisher can choose a new quality before resuming.
    resume.renditions = vec![rendition(0, 1280, 720, 30)];
    resume.renditions[0].codec.clone_from(&resume.codec);
    assert_eq!(
        sender.call(Cmd::StartStream(resume.clone())).await,
        v1::ack::Result::TrackId(id)
    );
    timeout(WAIT, async {
        while watch.media_id() == 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let route = watch.media_id();
    assert_ne!(route, id);
    assert_eq!(watch.current_track().unwrap().renditions[0].height, 720);
    assert_rejected(&world, &sender, id).await;
    publish_group(&sender, header(id, 9), 19).await;
    publish_group(&sender, header(route, 0), 20).await;
    let mut first = timeout(WAIT, watch.next_group()).await.unwrap().unwrap();
    let mut second = next_group(other.conn.quic(), WAIT).await.unwrap();
    for group in [&mut first, &mut second] {
        assert_eq!(group.header.media.track_id, route);
        assert_eq!(group.next_frame().await.unwrap().unwrap().payload[0], 20);
    }
    sender.conn.send_datagram(app_audio(route)).unwrap();
    assert_eq!(
        timeout(WAIT, other.conn.read_datagram())
            .await
            .unwrap()
            .unwrap(),
        app_audio(route)
    );
    sender.call(pause).await;
    sender.call(Cmd::StopStream(v1::StopStream {})).await;
    let late = sender
        .control
        .request(Cmd::StartStream(resume))
        .await
        .unwrap();
    assert!(matches!(late.msg, Some(Event::Error(_))));
}

#[tokio::test]
async fn visible_receiver_pressure_is_scoped_and_demand_recovers_from_low_only() {
    let world = World::new().await;
    let mut a = world.peer("focused", None).await;
    let mut b = world.peer("thumbnail", Some(a.user())).await;
    a.join().await;
    b.join().await;
    let viewer = client_viewer(&world, &a).await;
    let main = watch_levels(&viewer, &a).await;
    let tile = watch_levels(&viewer, &b).await;
    main.subscribe().await.unwrap();
    tile.set_video_tile(Some((1280, 720))).await.unwrap();
    tile.subscribe().await.unwrap();
    let id = tile.media_id();
    let first = b.event(|e|matches!(e,Event::SubscriberStats(s) if s.media_id == id && s.renditions[0].subscribers == 1)).await;
    let Event::SubscriberStats(first) = first else {
        unreachable!()
    };
    let mut sample = v1::PlaybackSample {
        media_id: id,
        sequence: 1,
        interval_ms: 1000,
        decoded: 60,
        submitted: 5,
        visible: true,
        late_drops: 42,
        ..Default::default()
    };
    tile.report_playback(sample).await;
    tokio::time::sleep(Duration::from_millis(550)).await;
    sample.sequence += 1;
    tile.report_playback(sample).await;
    b.event(|e|matches!(e,Event::SubscriberStats(s) if s.media_id == id && s.revision > first.revision
        && s.renditions[0].subscribers == 0 && s.renditions[1].subscribers == 1 && s.full_probes == 0)).await;
    publish_group(&a, header(main.media_id(), 0), 1).await;
    publish_group(&b, low_header(id, 0), 2).await;
    let full = timeout(WAIT, main.next_group()).await.unwrap().unwrap();
    let low = timeout(WAIT, tile.next_group()).await.unwrap().unwrap();
    assert_eq!(full.header.rendition(), 0);
    assert_eq!(low.header.rendition(), 1);
    // No full groups arrive. The timer must wake the dormant lane itself.
    b.event(|e| {
        matches!(e,Event::SubscriberStats(s) if s.media_id == id && s.full_probes == 1
        && s.renditions[0].subscribers == 0 && s.renditions[1].subscribers == 1)
    })
    .await;
    tile.pause().await.unwrap();
    b.event(|e| {
        matches!(e,Event::SubscriberStats(s) if s.media_id == id && s.full_probes == 0
        && s.renditions.iter().all(|r| r.subscribers == 0))
    })
    .await;
    main.pause().await.unwrap();
    a.event(|e|matches!(e,Event::SubscriberStats(s) if s.media_id == main.media_id() && s.renditions[0].subscribers == 0)).await;
    drop((main, tile));
    viewer.close().await;
}
