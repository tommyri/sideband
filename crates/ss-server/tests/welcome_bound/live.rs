//! The same two profiles sign in to a real QUIC listener. Only the background
//! roster, grants, channels and read history are inserted directly in SQLite.
use super::{Guild, Seeded, Strings, Topics, channel, common, seed_rooms};
use bytes::Bytes;
use metrics_exporter_prometheus::{PrometheusBuilder, PrometheusHandle};
use prost::Message as _;
use ss_core::{ChannelKind, Id, Permissions};
use ss_net::{
    Connection, client,
    pins::{MemoryPinStore, PinStore, ServerId},
    server::Endpoint,
    tls,
};
use ss_proto::{
    MAX_FRAME_LEN,
    v1::{self, client_envelope::Msg as Cmd, server_envelope::Msg as Event},
    validate::id_to_bytes,
};
use ss_server::{
    connection::Server,
    db::{self, channels, roles},
    limits, snapshot,
};
use std::{sync::Arc, time::Duration};
use tokio::time::timeout;

const WAIT: Duration = Duration::from_secs(15);

#[path = "paging.rs"]
mod paging;

struct Live {
    seeded: Seeded,
    endpoint: Endpoint,
    pins: Arc<MemoryPinStore>,
    task: tokio::task::JoinHandle<()>,
    server: Arc<Server>,
    publisher: Id,
    viewer: Id,
    room: Id,
}

impl Drop for Live {
    fn drop(&mut self) {
        self.endpoint.close(0, b"finished");
        self.task.abort();
    }
}

impl Live {
    /// Reuse this guild in T-140. Two profiles bring the roster to 1,000.
    /// Only the 998 background members hold the extra roles.
    async fn at_caps(held: usize) -> Self {
        Self::open(Guild {
            strings: Strings::Longest,
            members: 998,
            roles: limits::MAX_ROLES - 3,
            held,
            channels: limits::MAX_CHANNELS - 1,
            topics: Topics::Spread(limits::CHANNEL_TOPIC_BYTES),
        })
        .await
    }

    async fn open(guild: Guild) -> Self {
        let seeded = seed_rooms(guild, 1).await;
        let identity = tls::generate_self_signed(seeded.dir.path()).await.unwrap();
        let fingerprint = tls::fingerprint(identity.certificates[0].as_ref());
        let endpoint = Endpoint::bind("127.0.0.1:0".parse().unwrap(), identity).unwrap();
        let port = endpoint.local_addr().unwrap().port();
        let pins = Arc::new(MemoryPinStore::default());
        pins.set(&ServerId::new("127.0.0.1", port).unwrap(), fingerprint)
            .unwrap();
        let pool = &seeded.pool;
        db::invites::insert(
            &mut *pool.write().await,
            db::NewInvite {
                id: Id::generate(),
                code: "test".into(),
                created_by: seeded.viewer,
                max_uses: Some(2),
                expires_at: None,
            },
        )
        .await
        .unwrap();
        let enroll = async |name| {
            common::enroll(pool, port, &common::member(name, "test", name))
                .await
                .user
                .id
        };
        let publisher = enroll("sender").await;
        let viewer = enroll("viewer").await;
        let mut guard = pool.write().await;
        roles::assign(&mut guard, publisher, db::ADMIN_ROLE_ID)
            .await
            .unwrap();
        let rows = channels::list_guild(&mut guard).await.unwrap();
        let room = rows
            .iter()
            .find(|c| c.kind == ChannelKind::Voice)
            .unwrap()
            .id;
        let mut tx = sqlx::Connection::begin(&mut *guard).await.unwrap();
        for row in rows.iter().filter(|c| c.kind == ChannelKind::Text) {
            let message = Id::generate();
            db::messages::insert(
                &mut tx,
                db::NewMessage {
                    id: message,
                    channel_id: row.id,
                    author_id: Some(publisher),
                    webhook_id: None,
                    webhook_name: None,
                    content: "hello".into(),
                    reply_to: None,
                    mentions: vec![],
                    mentions_everyone: false,
                },
            )
            .await
            .unwrap();
            db::read_states::upsert(&mut tx, viewer, row.id, message)
                .await
                .unwrap();
        }
        tx.commit().await.unwrap();
        drop(guard);
        let server = Arc::new(Server::open(Arc::clone(pool)).await.unwrap());
        let task = tokio::spawn(Arc::clone(&server).run(endpoint.clone()));
        Self {
            seeded,
            endpoint,
            pins,
            task,
            server,
            publisher,
            viewer,
            room,
        }
    }

    async fn hello(&self, name: &str) -> (Connection, common::Stream, v1::ServerEnvelope) {
        self.sign_in(common::member(name, "", name)).await
    }

    async fn sign_in(&self, hello: v1::Hello) -> (Connection, common::Stream, v1::ServerEnvelope) {
        let mut conn = client::connect(
            "127.0.0.1",
            self.endpoint.local_addr().unwrap().port(),
            self.pins.clone(),
        )
        .await
        .unwrap();
        let mut stream = common::Stream::open(&mut conn).await;
        let hello = stream.signed(hello);
        stream
            .send(&v1::ClientEnvelope {
                request_id: 1,
                msg: Some(Cmd::Hello(hello)),
            })
            .await
            .unwrap();
        let first = timeout(WAIT, stream.recv()).await.unwrap().unwrap();
        assert_eq!(first.request_id, 1);
        assert_eq!(
            ss_proto::encode(&first).unwrap().len(),
            ss_proto::HEADER_LEN + first.encoded_len()
        );
        (conn, stream, first)
    }

    async fn join(&self) -> Publisher {
        self.join_as("sender").await
    }

    async fn join_as(&self, name: &str) -> Publisher {
        let (conn, stream, reply) = self.hello(name).await;
        assert!(matches!(reply.msg, Some(Event::Welcome(_))));
        let mut sender = Publisher {
            _conn: conn,
            stream,
            request_id: reply.request_id,
            room: self.room,
        };
        sender
            .command(Cmd::JoinVoice(v1::JoinVoice {
                channel_id: id_to_bytes(self.room),
                self_mute: false,
                self_deaf: false,
            }))
            .await;
        sender
    }

    async fn view(&self, metrics: &PrometheusHandle, label: &str) -> (v1::ServerEnvelope, Size) {
        let before = metrics.render();
        let (conn, _, reply) = self.hello("viewer").await;
        conn.close(0, b"next sign-in");
        let after = metrics.render();
        let delta = |key| sample(&after, key) - sample(&before, key);
        let size = Size {
            before: delta("socialspeak_welcome_before_bytes_sum"),
            after: delta("socialspeak_welcome_after_bytes_sum"),
            removed: delta("socialspeak_welcome_dms_removed_total"),
        };
        let refused = size.after > MAX_FRAME_LEN;
        eprintln!(
            "{label}: {} -> {} B, {} DMs removed, {} (limit {MAX_FRAME_LEN} B)",
            size.before,
            size.after,
            size.removed,
            if refused { "refused" } else { "admitted" }
        );
        assert_eq!(delta("socialspeak_welcome_before_bytes_count"), 1);
        assert_eq!(delta("socialspeak_welcome_after_bytes_count"), 1);
        assert_eq!(
            delta("socialspeak_welcome_trimmed_total"),
            usize::from(size.removed > 0)
        );
        assert_eq!(
            delta("socialspeak_welcome_oversize_total"),
            usize::from(refused)
        );
        if refused {
            let Some(Event::Error(error)) = &reply.msg else {
                panic!("expected refusal")
            };
            assert_eq!(error.code, i32::from(v1::ErrorCode::Invalid));
            assert_eq!(error.message, "welcome response is too large");
        } else {
            let Some(Event::Welcome(w)) = &reply.msg else {
                panic!("expected Welcome")
            };
            assert!(w.paging.is_none());
            assert_eq!(w.user.as_ref().unwrap().id, id_to_bytes(self.viewer));
            assert!(w.profile_grant_generation.is_some());
            assert_ne!(w.resume_token, "");
            assert!(
                w.server_info
                    .as_ref()
                    .unwrap()
                    .features
                    .iter()
                    .any(|f| f == "video-streams")
            );
            assert_eq!(reply.encode_to_vec().len(), size.after);
        }
        (reply, size)
    }

    async fn add_dms(&self) {
        let mut guard = self.seeded.pool.write().await;
        let mut tx = sqlx::Connection::begin(&mut *guard).await.unwrap();
        for _ in 0..limits::WELCOME_DMS {
            let row = channel(
                Strings::Longest,
                self.viewer,
                ChannelKind::GroupDm,
                None,
                0,
                0,
            );
            let dm = channels::insert(&mut tx, row).await.unwrap();
            for user in [self.viewer, self.publisher, self.seeded.viewer] {
                channels::add_member(&mut tx, dm.id, user).await.unwrap();
            }
        }
        tx.commit().await.unwrap();
    }
}

struct Size {
    before: usize,
    after: usize,
    removed: usize,
}

fn sample(rendered: &str, key: &str) -> usize {
    rendered
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once(' ')?;
            (name == key).then(|| value.parse().unwrap())
        })
        .unwrap_or_else(|| panic!("missing {key}"))
}

struct Publisher {
    _conn: Connection,
    stream: common::Stream,
    request_id: u32,
    room: Id,
}

impl Publisher {
    async fn command(&mut self, message: Cmd) -> v1::ack::Result {
        self.request_id += 1;
        self.stream
            .send(&v1::ClientEnvelope {
                request_id: self.request_id,
                msg: Some(message),
            })
            .await
            .unwrap();
        timeout(WAIT, async {
            loop {
                let frame = self.stream.recv().await.unwrap();
                if frame.request_id == self.request_id {
                    let Some(Event::Ack(ack)) = frame.msg else {
                        panic!("command failed: {:?}", frame.msg)
                    };
                    break ack.result.unwrap();
                }
            }
        })
        .await
        .unwrap()
    }

    async fn access(&mut self, visible: bool) {
        self.command(Cmd::SetChannelOverride(v1::SetChannelOverride {
            expected: None,
            channel_id: id_to_bytes(self.room),
            role_id: id_to_bytes(db::EVERYONE_ROLE_ID),
            allow: 0,
            deny: if visible {
                0
            } else {
                Permissions::VIEW_CHANNEL.bits()
            },
        }))
        .await;
    }
}

fn screen(full: bool) -> v1::StartStream {
    let codec = |limit| v1::Codec {
        name: "avc1.64001f".into(),
        description: Bytes::from(vec![1; if full { limit } else { 32 }]),
        ..Default::default()
    };
    v1::StartStream {
        update_track_id: 0,
        resume: false,
        kind: v1::TrackKind::Screen.into(),
        codec: Some(codec(65_536)),
        app_audio: true,
        renditions: (0..2)
            .map(|index| v1::Rendition {
                index,
                width: 1920 >> index,
                height: 1080 >> index,
                fps: 60 >> index,
                bitrate: 8_000_000 >> index,
                codec: Some(codec(4096)),
            })
            .collect(),
    }
}

fn state(frame: &mut v1::ServerEnvelope) -> &mut v1::Snapshot {
    let Some(Event::Welcome(w)) = &mut frame.msg else {
        panic!("expected Welcome")
    };
    w.snapshot.as_mut().unwrap()
}

#[tokio::test]
async fn a_small_group_sees_only_permitted_live_tracks_across_sign_ins() {
    let recorder = PrometheusBuilder::new().build_recorder();
    let _local = metrics::set_default_local_recorder(&recorder);
    let metrics = recorder.handle();
    let live = Live::open(Guild {
        strings: Strings::Typical,
        members: 6,
        roles: 2,
        held: 1,
        channels: 5,
        topics: Topics::Absent,
    })
    .await;
    let mut sender = live.join().await;
    let start = screen(false);
    sender.command(Cmd::StartStream(start.clone())).await;
    let (mut first, size) = live.view(&metrics, "8 members, visible screen").await;
    assert_eq!(size.before, size.after);
    assert_eq!(size.removed, 0);
    let visible = state(&mut first);
    assert_eq!(visible.members.len(), 8);
    assert_eq!(visible.read_states.len(), 4);
    assert_eq!(visible.voice_states.len(), 1);
    assert_eq!(visible.tracks.len(), 2);
    let video = visible
        .tracks
        .iter()
        .find(|t| t.kind == start.kind)
        .unwrap();
    assert_eq!(video.renditions, start.renditions);
    assert_eq!(video.codec, start.codec);
    sender.access(false).await;
    let (mut second, hidden) = live.view(&metrics, "8 members, hidden screen").await;
    let private = state(&mut second);
    assert!(hidden.after < size.after);
    assert!(private.tracks.is_empty() && private.voice_states.is_empty());
    assert!(
        !private
            .channels
            .iter()
            .any(|c| c.id == id_to_bytes(live.room))
    );
    sender.access(true).await;
    let (mut third, restored) = live.view(&metrics, "8 members, restored access").await;
    assert_eq!(restored.after, size.after);
    assert_eq!(state(&mut third).tracks, visible.tracks);
}

/// Compare with the same live track and four more grants per seeded member below.
#[tokio::test]
async fn full_screen_descriptions_fit_after_paging_dms_with_fewer_grants() {
    let recorder = PrometheusBuilder::new().build_recorder();
    let _local = metrics::set_default_local_recorder(&recorder);
    let metrics = recorder.handle();
    let live = Live::at_caps(14).await;
    let mut sender = live.join().await;
    let start = screen(true);
    sender.command(Cmd::StartStream(start.clone())).await;
    let (mut first, base) = live.view(&metrics, "14 grants, full screen").await;
    let original = state(&mut first);
    let video = original
        .tracks
        .iter()
        .find(|t| t.kind == start.kind)
        .unwrap();
    assert_eq!(video.codec, start.codec);
    assert_eq!(video.renditions, start.renditions);
    assert_eq!(base.before, base.after);
    live.add_dms().await;
    let (mut second, size) = live
        .view(&metrics, "14 grants, full screen and 100 DMs")
        .await;
    let trimmed = state(&mut second);
    assert!(size.before > MAX_FRAME_LEN && size.after <= MAX_FRAME_LEN);
    assert_eq!(trimmed.tracks, original.tracks);
    assert_eq!(trimmed.members, original.members);
    assert_eq!(
        trimmed.direct_messages.len(),
        limits::WELCOME_DMS - size.removed
    );
    assert!(trimmed.direct_messages_next.is_some());
}

#[tokio::test]
async fn live_share_can_exceed_one_frame_even_after_the_last_dm_is_trimmed() {
    let recorder = PrometheusBuilder::new().build_recorder();
    let _local = metrics::set_default_local_recorder(&recorder);
    let metrics = recorder.handle();
    let live = Live::at_caps(18).await;
    let mut sender = live.join().await;
    let (mut audio, baseline) = live.view(&metrics, "18 grants, audio only").await;
    let bare = state(&mut audio);
    assert_eq!(bare.members.len(), 1_000);
    assert_eq!(bare.roles.len(), limits::MAX_ROLES);
    assert_eq!(bare.channels.len(), limits::MAX_CHANNELS);
    assert_eq!(bare.read_states.len(), limits::MAX_CHANNELS - 2);
    assert_eq!(bare.tracks.len(), 1);
    assert_eq!(bare.voice_states.len(), 1);
    let seat = bare.tracks[0].clone();
    assert_eq!(seat.kind, i32::from(v1::TrackKind::Audio));
    assert_eq!(baseline.before, baseline.after);
    live.add_dms().await;
    let (mut trimmed, sizes) = live.view(&metrics, "18 grants, audio and 100 DMs").await;
    let kept = state(&mut trimmed);
    assert!(sizes.before > MAX_FRAME_LEN && sizes.after <= MAX_FRAME_LEN);
    assert!((1..limits::WELCOME_DMS).contains(&sizes.removed));
    assert_eq!(
        kept.direct_messages.len(),
        limits::WELCOME_DMS - sizes.removed
    );
    assert_eq!(
        kept.read_states.len(),
        bare.read_states.len() + kept.direct_messages.len()
    );
    assert_eq!(
        kept.direct_messages_next.as_ref(),
        kept.direct_messages.last().map(|dm| &dm.id)
    );

    // Reconstruct the untrimmed candidate from the database and the real
    // voice seat. Measure whole envelopes so nested length prefixes count.
    let page = snapshot::build(&live.seeded.perms, live.viewer)
        .await
        .unwrap();
    assert_eq!(page.direct_messages.len(), limits::WELCOME_DMS);
    assert_eq!(
        kept.direct_messages,
        page.direct_messages[..kept.direct_messages.len()]
    );
    let mut all = audio.clone();
    state(&mut all).direct_messages = page.direct_messages;
    state(&mut all).read_states = page.read_states;
    assert_eq!(all.encode_to_vec().len(), sizes.before);

    let start = screen(true);
    let v1::ack::Result::TrackId(track_id) = sender.command(Cmd::StartStream(start.clone())).await
    else {
        panic!("screen missing")
    };
    let video = v1::Track {
        track_id,
        kind: start.kind,
        codec: start.codec,
        media_id: track_id,
        app_audio: start.app_audio,
        renditions: start.renditions,
        ..seat
    };
    state(&mut all).tracks.push(video.clone());
    state(&mut audio).tracks.push(video);
    assert!(audio.encoded_len() > MAX_FRAME_LEN);
    // Even trimming the last DM keeps a cursor for paging from the top.
    state(&mut audio).direct_messages_next = Some(Bytes::from_static(&[0xff; 16]));
    let (_, refused) = live
        .view(&metrics, "18 grants, visible full screen and 100 DMs")
        .await;
    assert_eq!(refused.removed, limits::WELCOME_DMS);
    assert_eq!(refused.before, all.encode_to_vec().len());
    assert_eq!(refused.after, audio.encode_to_vec().len());
    assert!(matches!(
        ss_proto::encode(&audio),
        Err(ss_proto::FrameError::TooLarge { .. })
    ));

    sender.access(false).await;
    let (mut hidden, allowed) = live
        .view(&metrics, "18 grants, hidden full screen and 100 DMs")
        .await;
    assert!(allowed.after <= MAX_FRAME_LEN);
    let view = state(&mut hidden);
    assert!(view.tracks.is_empty() && view.voice_states.is_empty());
    assert!(!view.channels.iter().any(|c| c.id == id_to_bytes(live.room)));
    assert!(
        !view
            .read_states
            .iter()
            .any(|r| r.channel_id == id_to_bytes(live.room))
    );
}
