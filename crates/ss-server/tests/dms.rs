//! Direct messages, group membership, and DM history.

mod common;

use std::{sync::Arc, time::Duration};

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use bytes::Bytes;
use serde_json::Value;
use ss_core::{Id, Timestamp};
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
use ss_server::{
    auth,
    db::{self, NewBan, NewInvite, bans, invites, users},
    http,
};
use tokio::time::timeout;
use tower::ServiceExt;

const DEADLINE: Duration = Duration::from_secs(5);

struct World {
    endpoint: Endpoint,
    port: u16,
    pins: Arc<MemoryPinStore>,
    task: tokio::task::JoinHandle<()>,
    pool: Arc<db::Pool>,
    code: String,
    _dir: tempfile::TempDir,
}

impl World {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let pool = Arc::new(
            db::Pool::open(dir.path().join("socialspeak.db"))
                .await
                .unwrap(),
        );
        let code = auth::ensure_owner_invite(&pool).await.unwrap().unwrap();
        let identity = tls::generate_self_signed(dir.path()).await.unwrap();
        let fingerprint = tls::fingerprint(identity.certificates[0].as_ref());
        let endpoint = Endpoint::bind("127.0.0.1:0".parse().unwrap(), identity).unwrap();
        let pins = Arc::new(MemoryPinStore::default());
        let port = endpoint.local_addr().unwrap().port();
        pins.set(&ServerId::new("127.0.0.1", port).unwrap(), fingerprint)
            .unwrap();
        let server = Arc::new(
            ss_server::connection::Server::open(Arc::clone(&pool))
                .await
                .unwrap(),
        );
        let task = tokio::spawn(Arc::clone(&server).run(endpoint.clone()));
        Self {
            port,
            endpoint,
            pins,
            task,
            pool,
            code,
            _dir: dir,
        }
    }

    async fn connect(&self) -> common::Stream {
        let mut connection = timeout(
            DEADLINE,
            client::connect("127.0.0.1", self.port, self.pins.clone()),
        )
        .await
        .unwrap()
        .unwrap();
        common::Stream::open(&mut connection).await
    }
}

impl Drop for World {
    fn drop(&mut self) {
        self.endpoint.close(0, b"test ended");
        self.task.abort();
    }
}

#[tokio::test]
async fn direct_message_is_reused_and_hidden() {
    let world = World::new().await;
    let (ada_id, ada_login) = register_owner(&world, "ada").await;
    let (bea_id, bea_login) = member(&world, ada_id, "bea").await;
    let (cy_id, cy_login) = member(&world, ada_id, "cyd").await;
    let (dot_id, _) = member(&world, ada_id, "dot").await;
    let (zed_id, _) = member(&world, ada_id, "zed").await;
    disable(&world, dot_id).await;
    ban(&world, ada_id, zed_id).await;

    let mut ada = world.connect().await;
    hello(&mut ada, ada_login).await;
    let mut bea = world.connect().await;
    hello(&mut bea, bea_login).await;
    let mut cy = world.connect().await;
    hello(&mut cy, cy_login).await;

    reject_targets(&mut ada, dot_id, zed_id).await;

    let opened = ack_dm(&command(&mut ada, 8, create_dm(&[id_to_bytes(bea_id)])).await);
    let created = next_channel(&mut bea, true).await;
    assert_eq!(created.id, opened.id);
    assert_eq!(created.kind, i32::from(v1::ChannelKind::Dm));
    assert!(has_member(&created, ada_id));
    assert!(has_member(&created, bea_id));

    let again = ack_dm(&command(&mut bea, 2, create_dm(&[id_to_bytes(ada_id)])).await);
    assert_eq!(again.id, opened.id);

    expect_error(
        &mut cy,
        2,
        send(&opened.id, "nope"),
        forbidden(),
        "unknown channel",
    )
    .await;
    let message = ack_message(&command(&mut ada, 9, send(&opened.id, "ping")).await);
    let _ = command(&mut bea, 3, mark(&opened.id, &message)).await;

    let mut bea_again = world.connect().await;
    let welcome = hello(&mut bea_again, login("bea", "again")).await;
    assert_snapshot(&welcome, &opened.id, &message, ada_id, bea_id);

    let bea_token = login_token(&world, "bea").await;
    let page = history(&world, &bea_token, &opened.id).await;
    assert_eq!(page.status, StatusCode::OK);
    assert_eq!(contents(&page.body), vec!["ping".to_owned()]);
    let cy_token = login_token(&world, "cyd").await;
    let hidden = history(&world, &cy_token, &opened.id).await;
    assert_eq!(hidden.status, StatusCode::NOT_FOUND);

    let private = ack_dm(&command(&mut bea, 4, create_dm(&[id_to_bytes(cy_id)])).await);
    let invited = next_channel(&mut cy, true).await;
    assert_eq!(invited.id, private.id);
    expect_error(
        &mut ada,
        10,
        send(&private.id, "spy"),
        forbidden(),
        "unknown channel",
    )
    .await;
    let ada_token = login_token(&world, "ada").await;
    let spied = history(&world, &ada_token, &private.id).await;
    assert_eq!(spied.status, StatusCode::NOT_FOUND);
    expect_error(
        &mut bea,
        5,
        Msg::LeaveDm(v1::LeaveDm {
            channel_id: opened.id,
        }),
        invalid(),
        "a direct message cannot be left",
    )
    .await;
}

#[tokio::test]
async fn group_conversation_renames_adds_and_leaves() {
    let world = World::new().await;
    let (ada_id, ada_login) = register_owner(&world, "ada").await;
    let (bea_id, bea_login) = member(&world, ada_id, "bea").await;
    let (cy_id, cy_login) = member(&world, ada_id, "cyd").await;
    let (dee_id, dee_login) = member(&world, ada_id, "dee").await;

    let mut ada = world.connect().await;
    hello(&mut ada, ada_login).await;
    let mut bea = world.connect().await;
    hello(&mut bea, bea_login).await;
    let mut cy = world.connect().await;
    hello(&mut cy, cy_login).await;
    let mut dee = world.connect().await;
    hello(&mut dee, dee_login).await;

    let opened = ack_dm(
        &command(
            &mut ada,
            2,
            create_dm(&[id_to_bytes(bea_id), id_to_bytes(cy_id)]),
        )
        .await,
    );
    let created = next_channel(&mut bea, true).await;
    assert_eq!(created.id, opened.id);
    assert_eq!(created.kind, i32::from(v1::ChannelKind::GroupDm));
    assert_eq!(created.member_ids.len(), 3);
    let _ = next_channel(&mut cy, true).await;

    let _ = command(
        &mut ada,
        3,
        Msg::UpdateChannel(v1::UpdateChannel {
            channel_id: opened.id.clone(),
            name: Some("weekend".into()),
            ..Default::default()
        }),
    )
    .await;
    let renamed = next_channel(&mut bea, false).await;
    assert_eq!(renamed.name, "weekend");

    expect_error(
        &mut bea,
        2,
        Msg::AddDmMembers(v1::AddDmMembers {
            channel_id: opened.id.clone(),
            user_ids: vec![id_to_bytes(dee_id)],
        }),
        forbidden(),
        "only the creator can add members",
    )
    .await;
    let _ = command(
        &mut ada,
        4,
        Msg::AddDmMembers(v1::AddDmMembers {
            channel_id: opened.id.clone(),
            user_ids: vec![id_to_bytes(dee_id)],
        }),
    )
    .await;
    // Newly visible conversations are creations in this session's view.
    let added = next_channel(&mut dee, true).await;
    assert!(has_member(&added, dee_id));
    assert_eq!(added.member_ids.len(), 4);
    let _ = next_channel(&mut ada, false).await;

    let _ = command(
        &mut cy,
        2,
        Msg::LeaveDm(v1::LeaveDm {
            channel_id: opened.id.clone(),
        }),
    )
    .await;
    let left = next_channel(&mut ada, false).await;
    assert!(!has_member(&left, cy_id));
    assert_eq!(left.member_ids.len(), 3);

    expect_error(
        &mut cy,
        3,
        send(&opened.id, "gone"),
        forbidden(),
        "unknown channel",
    )
    .await;
    finish_group(&world, &mut ada, &mut bea, &opened.id, bea_id, cy_id).await;
}

/// Two sessions race over real connections. Whoever is last deletes the
/// group, and every session of both people is told that it is gone.
#[tokio::test]
async fn the_last_two_leaving_together_delete_the_group() {
    let world = World::new().await;
    let (ada_id, ada_login) = register_owner(&world, "ada").await;
    let (bea_id, bea_login) = member(&world, ada_id, "bea").await;
    let (cy_id, cy_login) = member(&world, ada_id, "cyd").await;
    let mut ada = world.connect().await;
    hello(&mut ada, ada_login).await;
    let mut bea = world.connect().await;
    hello(&mut bea, bea_login).await;
    let mut cy = world.connect().await;
    hello(&mut cy, cy_login).await;
    let people = [id_to_bytes(bea_id), id_to_bytes(cy_id)];
    let group = ack_dm(&command(&mut ada, 2, create_dm(&people)).await).id;
    let _ = command(&mut ada, 3, send(&group, "bye")).await;
    let mut laptop = world.connect().await;
    hello(&mut laptop, login("ada", "laptop")).await;

    let leave = Msg::LeaveDm(v1::LeaveDm {
        channel_id: group.clone(),
    });
    let _ = command(&mut cy, 2, leave).await;
    tokio::join!(
        leave_for_good(&mut ada, 4, &group),
        leave_for_good(&mut bea, 2, &group)
    );
    assert_eq!(next_deleted(&mut laptop).await.id, group);

    let id = id_from_bytes(&group).unwrap();
    let mut conn = world.pool.read().await.unwrap();
    let channel = db::channels::get(&mut conn, id).await.unwrap().unwrap();
    assert!(channel.deleted_at.is_some());
    assert_eq!(db::messages::latest_id(&mut conn, id).await.unwrap(), None);
    assert_eq!(
        db::channels::groups_created(&mut conn, ada_id)
            .await
            .unwrap(),
        0
    );
    drop(conn);
    let welcome = hello(&mut world.connect().await, login("ada", "phone")).await;
    assert_eq!(
        welcome.snapshot.unwrap().direct_messages,
        Vec::<v1::Channel>::new()
    );
}

/// `dm-unread-counts`: the snapshot, `DmPage` and `ReadStateUpdated` count
/// the messages after the cursor that someone else wrote, in DMs only.
#[tokio::test]
async fn unread_counts_skip_own_messages_and_follow_reads_on_every_device() {
    let world = World::new().await;
    let (ada_id, ada_login) = register_owner(&world, "ada").await;
    let (bea_id, bea_login) = member(&world, ada_id, "bea").await;

    let mut ada = world.connect().await;
    let welcome = hello(&mut ada, ada_login).await;
    let features = &welcome.server_info.as_ref().expect("server info").features;
    assert!(features.iter().any(|f| f == "dm-unread-counts"));
    let general = welcome
        .snapshot
        .as_ref()
        .expect("snapshot")
        .channels
        .iter()
        .find(|channel| channel.kind == i32::from(v1::ChannelKind::Text))
        .expect("a text channel")
        .id
        .clone();
    let mut bea = world.connect().await;
    hello(&mut bea, bea_login).await;

    let dm = ack_dm(&command(&mut ada, 2, create_dm(&[id_to_bytes(bea_id)])).await);
    let _ = next_channel(&mut bea, true).await;
    let mut sent = Vec::new();
    for (request, text) in (3..).zip(["one", "two", "three", "four"]) {
        sent.push(ack_message(
            &command(&mut ada, request, send(&dm.id, text)).await,
        ));
    }
    let _ = command(&mut bea, 2, send(&dm.id, "mine")).await;
    let deleted = sent.pop().expect("four sent");
    let _ = command(
        &mut ada,
        7,
        Msg::DeleteMessage(v1::DeleteMessage {
            message_id: deleted,
        }),
    )
    .await;

    // Never read: an empty cursor, and every message from the others counts.
    let mut bea_desk = world.connect().await;
    let read = dm_read(&hello(&mut bea_desk, login("bea", "desk 2")).await, &dm.id);
    assert!(read.last_read_message_id.is_empty());
    assert_eq!((read.unread_count, read.mention_count), (3, 0));
    let mut ada_desk = world.connect().await;
    let read = dm_read(&hello(&mut ada_desk, login("ada", "desk 2")).await, &dm.id);
    assert_eq!(read.unread_count, 1, "only bea's message counts for ada");

    // Reading on one device updates the count on each of them.
    let (acting, other) = mark_on(&mut bea, &mut bea_desk, 3, &dm.id, &sent[0]).await;
    assert_eq!((acting.unread_count, other.unread_count), (2, 2));
    assert_eq!(other.last_read_message_id, sent[0]);
    let (acting, other) = mark_on(&mut bea_desk, &mut bea, 2, &dm.id, &sent[2]).await;
    assert_eq!((acting.unread_count, other.unread_count), (0, 0));

    let page = match &command(&mut bea, 4, Msg::ListDms(v1::ListDms::default()))
        .await
        .msg
    {
        Some(Event::Ack(v1::Ack {
            result: Some(v1::ack::Result::DmPage(page)),
            ..
        })) => page.clone(),
        other => panic!("expected a DM page, got {other:?}"),
    };
    let read = page
        .read_states
        .iter()
        .find(|read| read.channel_id == dm.id)
        .expect("page read state");
    assert_eq!(
        (read.last_read_message_id.clone(), read.unread_count),
        (sent[2].clone(), 0)
    );

    // Guild channels keep reporting no count.
    let first = ack_message(&command(&mut ada, 8, send(&general, "hi")).await);
    let _ = command(&mut ada, 9, send(&general, "again")).await;
    let (acting, _) = mark_on(&mut bea, &mut bea_desk, 5, &general, &first).await;
    assert_eq!(acting.unread_count, 0);
}

/// Two sessions of one member mark the same conversation in either order. An
/// older position arriving last changes nothing: both sessions are told the
/// stored position and its counts, and the next sign-in agrees.
#[tokio::test]
async fn an_older_read_position_never_replaces_a_newer_one() {
    // Guild channels report mentions only.
    for direct in [false, true] {
        let world = World::new().await;
        let (ada_id, ada_login) = register_owner(&world, "ada").await;
        let (bea_id, bea_login) = member(&world, ada_id, "bea").await;
        let mut ada = world.connect().await;
        let welcome = hello(&mut ada, ada_login).await;
        let channel = if direct {
            ack_dm(&command(&mut ada, 2, create_dm(&[id_to_bytes(bea_id)])).await).id
        } else {
            let channels = &welcome.snapshot.as_ref().expect("snapshot").channels;
            channels
                .iter()
                .find(|channel| channel.kind == i32::from(v1::ChannelKind::Text))
                .expect("a text channel")
                .id
                .clone()
        };
        let mut desk = world.connect().await;
        hello(&mut desk, bea_login).await;
        let mut laptop = world.connect().await;
        hello(&mut laptop, login("bea", "laptop")).await;

        let ping = format!("<@{bea_id}>");
        let mut sent = Vec::new();
        for request in 3..7 {
            sent.push(ack_message(
                &command(&mut ada, request, send(&channel, &ping)).await,
            ));
        }
        // (from the desk, message marked, position stored, messages after it)
        for (request, (from_desk, marked, stored, left)) in (2..).zip([
            (false, 0, 0, 3),
            (true, 2, 2, 1),
            (false, 1, 2, 1),
            (true, 0, 2, 1),
            (false, 2, 2, 1),
        ]) {
            let (acting, other) = if from_desk {
                mark_on(&mut desk, &mut laptop, request, &channel, &sent[marked]).await
            } else {
                mark_on(&mut laptop, &mut desk, request, &channel, &sent[marked]).await
            };
            assert_eq!(acting, other);
            assert_eq!(acting.last_read_message_id, sent[stored]);
            assert_eq!(acting.mention_count, left);
            assert_eq!(acting.unread_count, if direct { left } else { 0 });
        }

        let mut later = world.connect().await;
        let read = dm_read(&hello(&mut later, login("bea", "later")).await, &channel);
        assert_eq!(read.last_read_message_id, sent[2]);
        assert_eq!(read.mention_count, 1);
        assert_eq!(read.unread_count, u32::from(direct));
    }
}

/// Naming only yourself opens one conversation of your own, apart from every
/// pair you are in. Nobody else can see it, and your notes are never unread.
#[tokio::test]
async fn a_member_can_message_themselves() {
    let world = World::new().await;
    let (ada_id, ada_login) = register_owner(&world, "ada").await;
    let (bea_id, bea_login) = member(&world, ada_id, "bea").await;
    let mut ada = world.connect().await;
    hello(&mut ada, ada_login).await;
    let mut ada_desk = world.connect().await;
    hello(&mut ada_desk, login("ada", "desk")).await;
    let mut bea = world.connect().await;
    hello(&mut bea, bea_login).await;

    let pair = ack_dm(&command(&mut ada, 2, create_dm(&[id_to_bytes(bea_id)])).await);
    let _ = next_channel(&mut ada_desk, true).await;
    let own = ack_dm(&command(&mut ada, 3, create_dm(&[id_to_bytes(ada_id)])).await);
    assert_ne!(own.id, pair.id);
    assert_eq!(own.kind, i32::from(v1::ChannelKind::Dm));
    assert_eq!(own.member_ids, vec![id_to_bytes(ada_id)]);
    assert_eq!(next_channel(&mut ada_desk, true).await.id, own.id);

    // Opening it again, even with the id repeated, reuses it.
    let twice = create_dm(&[id_to_bytes(ada_id), id_to_bytes(ada_id)]);
    assert_eq!(ack_dm(&command(&mut ada, 4, twice).await).id, own.id);
    // Your own id beside someone else's still means the pair, and the pair is
    // still found from the other side.
    let both = create_dm(&[id_to_bytes(ada_id), id_to_bytes(bea_id)]);
    assert_eq!(ack_dm(&command(&mut ada, 5, both).await).id, pair.id);
    let back = create_dm(&[id_to_bytes(ada_id)]);
    assert_eq!(ack_dm(&command(&mut bea, 2, back).await).id, pair.id);
    let bea_own = ack_dm(&command(&mut bea, 3, create_dm(&[id_to_bytes(bea_id)])).await);
    assert_ne!(bea_own.id, own.id);

    let note = ack_message(&command(&mut ada, 6, send(&own.id, "buy milk")).await);
    expect_error(
        &mut bea,
        4,
        send(&own.id, "hi"),
        forbidden(),
        "unknown channel",
    )
    .await;
    let bea_token = login_token(&world, "bea").await;
    let hidden = history(&world, &bea_token, &own.id).await;
    assert_eq!(hidden.status, StatusCode::NOT_FOUND);
    let ada_token = login_token(&world, "ada").await;
    let page = history(&world, &ada_token, &own.id).await;
    assert_eq!(contents(&page.body), vec!["buy milk".to_owned()]);

    let welcome = hello(&mut world.connect().await, login("ada", "later")).await;
    assert_eq!(dm_read(&welcome, &own.id).unread_count, 0);
    let listed = &welcome.snapshot.as_ref().unwrap().direct_messages;
    let listed = listed.iter().find(|dm| dm.id == own.id).unwrap();
    assert_eq!(listed.member_ids, vec![id_to_bytes(ada_id)]);
    assert_eq!(listed.last_message_id.as_ref(), Some(&note));

    // It has one member for good: nobody joins, and it cannot be left.
    expect_error(
        &mut ada,
        7,
        Msg::AddDmMembers(v1::AddDmMembers {
            channel_id: own.id.clone(),
            user_ids: vec![id_to_bytes(bea_id)],
        }),
        invalid(),
        "only a group conversation can gain members",
    )
    .await;
    expect_error(
        &mut ada,
        8,
        Msg::LeaveDm(v1::LeaveDm {
            channel_id: own.id.clone(),
        }),
        invalid(),
        "a direct message cannot be left",
    )
    .await;
}

async fn reject_targets(stream: &mut common::Stream, dot: Id, zed: Id) {
    expect_error(
        stream,
        2,
        create_dm(&[]),
        invalid(),
        "a conversation needs at least one person",
    )
    .await;
    expect_error(
        stream,
        4,
        create_dm(&ten_ids()),
        invalid(),
        "a group conversation can include at most 9 other people",
    )
    .await;
    expect_error(
        stream,
        5,
        create_dm(&[id_to_bytes(Id::generate())]),
        not_found(),
        "unknown user",
    )
    .await;
    expect_error(
        stream,
        6,
        create_dm(&[id_to_bytes(dot)]),
        forbidden(),
        "user cannot be messaged",
    )
    .await;
    expect_error(
        stream,
        7,
        create_dm(&[id_to_bytes(zed)]),
        forbidden(),
        "user cannot be messaged",
    )
    .await;
}

async fn finish_group(
    world: &World,
    ada: &mut common::Stream,
    bea: &mut common::Stream,
    channel: &Bytes,
    bea_id: Id,
    cy_id: Id,
) {
    let _ = command(bea, 3, send(channel, "here")).await;
    let bea_token = login_token(world, "bea").await;
    let page = history(world, &bea_token, channel).await;
    assert_eq!(page.status, StatusCode::OK);
    assert_eq!(contents(&page.body), vec!["here".to_owned()]);
    let cy_token = login_token(world, "cyd").await;
    let hidden = history(world, &cy_token, channel).await;
    assert_eq!(hidden.status, StatusCode::NOT_FOUND);
    let another = ack_dm(
        &command(
            ada,
            5,
            create_dm(&[id_to_bytes(bea_id), id_to_bytes(cy_id)]),
        )
        .await,
    );
    assert_ne!(another.id, *channel);
    expect_error(
        ada,
        6,
        Msg::UpdateChannel(v1::UpdateChannel {
            channel_id: channel.clone(),
            topic: Some("notes".into()),
            ..Default::default()
        }),
        invalid(),
        "only the name of a group conversation can change",
    )
    .await;
}

fn assert_snapshot(welcome: &v1::Welcome, channel: &Bytes, message: &Bytes, ada: Id, bea: Id) {
    let snap = welcome.snapshot.as_ref().expect("snapshot");
    let dm = snap
        .direct_messages
        .iter()
        .find(|item| item.id == *channel)
        .expect("dm in snapshot");
    assert_eq!(dm.last_message_id.as_ref(), Some(message));
    assert!(has_member(dm, ada));
    assert!(has_member(dm, bea));
    let read = snap
        .read_states
        .iter()
        .find(|state| state.channel_id == *channel)
        .expect("read state");
    assert_eq!(read.last_read_message_id, *message);
    assert_eq!(read.mention_count, 0);
}

async fn member(world: &World, created_by: Id, username: &str) -> (Id, v1::Hello) {
    let mut conn = world.pool.write().await;
    invites::insert(
        &mut conn,
        NewInvite {
            id: Id::generate(),
            code: username.into(),
            created_by,
            max_uses: Some(1),
            expires_at: None,
        },
    )
    .await
    .unwrap();
    drop(conn);
    let registered = common::enroll(&world.pool, world.port, &register(username, username)).await;
    (registered.user.id, login(username, "desk"))
}

async fn disable(world: &World, id: Id) {
    let mut conn = world.pool.write().await;
    users::set_disabled(&mut conn, id, Some(Timestamp::now()))
        .await
        .unwrap();
}

async fn ban(world: &World, banned_by: Id, user_id: Id) {
    let mut conn = world.pool.write().await;
    bans::insert(
        &mut conn,
        NewBan {
            id: Id::generate(),
            user_id,
            banned_by,
            reason: None,
            expires_at: None,
        },
    )
    .await
    .unwrap();
}

async fn register_owner(world: &World, username: &str) -> (Id, v1::Hello) {
    let registered =
        common::enroll(&world.pool, world.port, &register(&world.code, username)).await;
    (registered.user.id, login(username, "desk"))
}

fn register(code: &str, username: &str) -> v1::Hello {
    common::member(username, code, "test")
}

fn login(username: &str, client_name: &str) -> v1::Hello {
    common::member(username, "", client_name)
}

async fn hello(stream: &mut common::Stream, hello: v1::Hello) -> v1::Welcome {
    let hello = stream.signed(hello);
    let envelope = command(stream, 1, Msg::Hello(hello)).await;
    match envelope.msg {
        Some(Event::Welcome(welcome)) => welcome,
        other => panic!("expected Welcome, got {other:?}"),
    }
}

async fn command(stream: &mut common::Stream, request_id: u32, msg: Msg) -> v1::ServerEnvelope {
    stream
        .send(&v1::ClientEnvelope {
            request_id,
            msg: Some(msg),
        })
        .await
        .unwrap();
    loop {
        let frame = timeout(DEADLINE, stream.recv()).await.unwrap().unwrap();
        if frame.request_id == request_id {
            return frame;
        }
    }
}

async fn expect_error(
    stream: &mut common::Stream,
    request_id: u32,
    msg: Msg,
    code: i32,
    text: &str,
) {
    let envelope = command(stream, request_id, msg).await;
    assert_eq!(error_of(&envelope), (code, text));
}

async fn next_channel(stream: &mut common::Stream, created: bool) -> v1::Channel {
    let deadline = tokio::time::Instant::now() + DEADLINE;
    loop {
        let frame = timeout(
            deadline.saturating_duration_since(tokio::time::Instant::now()),
            stream.recv(),
        )
        .await
        .unwrap()
        .unwrap();
        let channel = match frame.msg {
            Some(Event::ChannelCreated(message)) if created => message.channel,
            Some(Event::ChannelUpdated(message)) if !created => message.channel,
            _ => None,
        };
        if let Some(channel) = channel {
            return channel;
        }
    }
}

/// Leaves `group` and waits for the reply and for the news that the group is
/// gone. The news can come first, when someone else leaves at the same time.
async fn leave_for_good(stream: &mut common::Stream, request_id: u32, group: &Bytes) {
    stream
        .send(&v1::ClientEnvelope {
            request_id,
            msg: Some(Msg::LeaveDm(v1::LeaveDm {
                channel_id: group.clone(),
            })),
        })
        .await
        .unwrap();
    let (mut acked, mut gone) = (false, false);
    while !acked || !gone {
        let frame = timeout(DEADLINE, stream.recv()).await.unwrap().unwrap();
        match frame.msg {
            Some(Event::ChannelDeleted(message)) => {
                assert_eq!(message.channel.unwrap().id, *group);
                gone = true;
            }
            msg if frame.request_id == request_id => {
                assert!(matches!(
                    msg,
                    Some(Event::Ack(v1::Ack {
                        result: Some(v1::ack::Result::Empty(_)),
                        ..
                    }))
                ));
                acked = true;
            }
            _ => {}
        }
    }
}

async fn next_deleted(stream: &mut common::Stream) -> v1::Channel {
    timeout(DEADLINE, async {
        loop {
            let frame = stream.recv().await.unwrap();
            if let Some(Event::ChannelDeleted(message)) = frame.msg {
                return message.channel.unwrap();
            }
        }
    })
    .await
    .unwrap()
}

fn dm_read(welcome: &v1::Welcome, channel: &Bytes) -> v1::ReadState {
    welcome
        .snapshot
        .as_ref()
        .expect("snapshot")
        .read_states
        .iter()
        .find(|read| read.channel_id == *channel)
        .expect("a read state for every DM")
        .clone()
}

/// Marks `message` read on `acting` and returns the `ReadStateUpdated` that
/// `acting` and `other`, the same user's second connection, each receive.
async fn mark_on(
    acting: &mut common::Stream,
    other: &mut common::Stream,
    request_id: u32,
    channel: &Bytes,
    message: &Bytes,
) -> (v1::ReadStateUpdated, v1::ReadStateUpdated) {
    acting
        .send(&v1::ClientEnvelope {
            request_id,
            msg: Some(mark(channel, message)),
        })
        .await
        .unwrap();
    let (mut acked, mut update) = (false, None);
    while !acked || update.is_none() {
        let frame = timeout(DEADLINE, acting.recv()).await.unwrap().unwrap();
        match frame.msg {
            Some(Event::Ack(_)) if frame.request_id == request_id => acked = true,
            Some(Event::ReadStateUpdated(read)) if read.channel_id == *channel => {
                update = Some(read);
            }
            _ => {}
        }
    }
    let elsewhere = loop {
        let frame = timeout(DEADLINE, other.recv()).await.unwrap().unwrap();
        if let Some(Event::ReadStateUpdated(read)) = frame.msg
            && read.channel_id == *channel
        {
            break read;
        }
    };
    (update.expect("loop ends with it"), elsewhere)
}

fn create_dm(user_ids: &[Bytes]) -> Msg {
    Msg::CreateDm(v1::CreateDm {
        user_ids: user_ids.to_vec(),
    })
}

fn send(channel: &Bytes, content: &str) -> Msg {
    Msg::SendMessage(v1::SendMessage {
        channel_id: channel.clone(),
        content: content.into(),
        ..Default::default()
    })
}

fn mark(channel: &Bytes, message: &Bytes) -> Msg {
    Msg::MarkRead(v1::MarkRead {
        channel_id: channel.clone(),
        message_id: message.clone(),
    })
}

fn ten_ids() -> Vec<Bytes> {
    let mut ids = Vec::new();
    for _ in 0..10 {
        ids.push(id_to_bytes(Id::generate()));
    }
    ids
}

fn ack_dm(envelope: &v1::ServerEnvelope) -> v1::Channel {
    match &envelope.msg {
        Some(Event::Ack(ack)) => match &ack.result {
            Some(v1::ack::Result::DmChannel(channel)) => channel.clone(),
            other => panic!("expected a dm channel, got {other:?}"),
        },
        other => panic!("expected Ack, got {other:?}"),
    }
}

fn ack_message(envelope: &v1::ServerEnvelope) -> Bytes {
    match &envelope.msg {
        Some(Event::Ack(ack)) => match &ack.result {
            Some(v1::ack::Result::MessageId(id)) => id.clone(),
            other => panic!("expected a message id, got {other:?}"),
        },
        other => panic!("expected Ack, got {other:?}"),
    }
}

fn has_member(channel: &v1::Channel, user: Id) -> bool {
    let bytes = id_to_bytes(user);
    channel.member_ids.iter().any(|id| id == &bytes)
}

fn error_of(envelope: &v1::ServerEnvelope) -> (i32, &str) {
    match &envelope.msg {
        Some(Event::Error(error)) => (error.code, error.message.as_str()),
        other => panic!("expected Error, got {other:?}"),
    }
}

fn forbidden() -> i32 {
    i32::from(v1::ErrorCode::Forbidden)
}

fn invalid() -> i32 {
    i32::from(v1::ErrorCode::Invalid)
}

fn not_found() -> i32 {
    i32::from(v1::ErrorCode::NotFound)
}

struct Page {
    status: StatusCode,
    body: Value,
}

async fn history(world: &World, token: &str, channel: &Bytes) -> Page {
    let channel_id = id_from_bytes(channel).unwrap();
    let path = format!("/api/v1/channels/{channel_id}/messages?limit=50");
    let perms = Arc::new(
        ss_server::perms::PermissionService::open(Arc::clone(&world.pool))
            .await
            .unwrap(),
    );
    let router = http::messages::router(Arc::new(auth::Auth::new(Arc::clone(&world.pool))), perms);
    let request = Request::builder()
        .uri(path)
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let response = router.oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    Page { status, body }
}

async fn login_token(world: &World, username: &str) -> String {
    common::enroll(&world.pool, world.port, &login(username, "http"))
        .await
        .resume_token
}

fn contents(body: &Value) -> Vec<String> {
    body.as_array()
        .unwrap()
        .iter()
        .filter_map(|message| message["content"].as_str().map(str::to_owned))
        .collect()
}

/// The member-keyed DM queries (`channels::direct_page`, `groups_joined`)
/// search `channel_members` by `user_id` instead of scanning it. The SQL is
/// restated from `db/channels.rs`; keep the two in step.
#[tokio::test]
async fn dm_lookups_by_member_use_the_user_id_index() {
    const DIRECT_PAGE: &str = "EXPLAIN QUERY PLAN SELECT * FROM (
        SELECT c.id, c.kind, c.name, c.topic, c.parent_id, c.position, c.voice_profile, c.voice_bitrate,
               c.user_limit, c.created_by, c.created_at, c.deleted_at,
               (SELECT m.id FROM messages m
                 WHERE m.channel_id = c.id AND m.deleted_at IS NULL
                 ORDER BY m.id DESC LIMIT 1) AS last_message_id
        FROM channel_members cm JOIN channels c ON c.id = cm.channel_id
        WHERE cm.user_id = ? AND c.kind IN (3, 4) AND c.deleted_at IS NULL
     ) WHERE ? IS NULL OR coalesce(last_message_id, id) < ?
     ORDER BY coalesce(last_message_id, id) DESC
     LIMIT ?";
    const GROUPS_JOINED: &str = "EXPLAIN QUERY PLAN
        SELECT COUNT(*) FROM channel_members m JOIN channels c ON c.id = m.channel_id
        WHERE m.user_id = ? AND c.kind = ? AND c.deleted_at IS NULL";
    use sqlx::Row;

    let dir = tempfile::tempdir().unwrap();
    let pool = db::Pool::open(dir.path().join("socialspeak.db"))
        .await
        .unwrap();
    let mut conn = pool.read().await.unwrap();
    let user = Id::generate();
    let direct: Vec<String> = sqlx::query(DIRECT_PAGE)
        .bind(user)
        .bind(Option::<Id>::None)
        .bind(Option::<Id>::None)
        .bind(100_i64)
        .fetch_all(&mut *conn)
        .await
        .unwrap()
        .iter()
        .map(|row| row.get("detail"))
        .collect();
    let joined: Vec<String> = sqlx::query(GROUPS_JOINED)
        .bind(user)
        .bind(4_i64)
        .fetch_all(&mut *conn)
        .await
        .unwrap()
        .iter()
        .map(|row| row.get("detail"))
        .collect();
    for (name, plan, alias) in [
        ("direct_page", &direct, "cm"),
        ("groups_joined", &joined, "m"),
    ] {
        assert!(
            plan.iter()
                .any(|step| step.starts_with(&format!("SEARCH {alias} USING"))
                    && step.contains("channel_members_user_id (user_id=?)")),
            "{name} does not search channel_members by user_id: {plan:?}"
        );
        assert!(
            !plan.iter().any(|step| step == &format!("SCAN {alias}")),
            "{name} scans channel_members: {plan:?}"
        );
    }
}
