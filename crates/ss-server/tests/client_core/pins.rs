//! Pinned messages (#191): two accounts pinning, reading and losing access.

use super::{
    Client, Duration, Error, Id, Permissions, WAIT, World, db, https, id_from_bytes, named, own_id,
    post, timeout, until, v1, wire,
};
use ss_client_core::ClientEvent;
use tokio::sync::broadcast;

async fn pin(client: &Client, message: Id) -> Result<(), Error> {
    client
        .pin_message(v1::PinMessage {
            message_id: wire(message),
        })
        .await
}

async fn unpin(client: &Client, message: Id) -> Result<(), Error> {
    client
        .unpin_message(v1::UnpinMessage {
            message_id: wire(message),
        })
        .await
}

async fn send(client: &Client, channel: Id, content: &str) -> Id {
    client.send_message(post(channel, content)).await.unwrap()
}

/// The pinned texts as `client` reads them.
async fn pinned(client: &Client, channel: Id) -> Vec<String> {
    client
        .pinned_messages(channel)
        .await
        .unwrap()
        .into_iter()
        .map(|pin| pin.message.content)
        .collect()
}

async fn everyone(owner: &Client, room: Id, allow: Permissions, deny: Permissions) {
    owner
        .set_channel_override(v1::SetChannelOverride {
            expected: None,
            channel_id: wire(room),
            role_id: wire(db::EVERYONE_ROLE_ID),
            allow: allow.bits(),
            deny: deny.bits(),
        })
        .await
        .unwrap();
}

fn refused(result: Result<(), Error>, expected: v1::ErrorCode) {
    match result {
        Err(Error::Server { code, .. }) => assert_eq!(code, i32::from(expected)),
        other => panic!("expected {expected:?}, got {other:?}"),
    }
}

async fn pins_changed(events: &mut broadcast::Receiver<ClientEvent>, room: Id) {
    timeout(WAIT, async {
        loop {
            if let ClientEvent::PinsChanged { channel } = events.recv().await.unwrap()
                && channel == room
            {
                break;
            }
        }
    })
    .await
    .expect("no pin event in time");
}

fn marked(client: &Client, channel: Id, message: Id) -> bool {
    client
        .state()
        .read()
        .messages
        .get(&channel)
        .is_some_and(|cache| {
            cache
                .ordered()
                .iter()
                .any(|row| row.id == wire(message) && row.pinned)
        })
}

#[tokio::test]
async fn pins_follow_their_messages_and_survive_a_restart() {
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let member = world.guest(&owner).await;
    let general = named(&owner.state().read(), "general", v1::ChannelKind::Text);
    let mut heard = member.subscribe();
    let first = send(&owner, general, "server address").await;
    let second = send(&member, general, "house rules").await;
    until(&member, &mut heard, |s| {
        s.messages
            .get(&general)
            .is_some_and(|cache| cache.ordered().len() == 2)
    })
    .await;
    assert_eq!(pinned(&member, general).await, [""; 0]);

    // The newest pin comes first, whichever message is newer.
    pin(&owner, second).await.unwrap();
    pins_changed(&mut heard, general).await;
    pin(&owner, first).await.unwrap();
    pins_changed(&mut heard, general).await;
    assert_eq!(
        pinned(&member, general).await,
        ["server address", "house rules"]
    );
    let rows = member.pinned_messages(general).await.unwrap();
    assert_eq!(rows[0].pinned_by.as_deref(), Some("owner"));
    assert!(rows[0].pinned_at > 0 && rows[0].message.pinned);
    assert!(marked(&member, general, first) && marked(&member, general, second));

    // Again: nothing changes, not even the order, and nobody is told.
    pin(&owner, second).await.unwrap();
    // An edit shows once, in place, and leaves the mark.
    owner
        .edit_message(v1::EditMessage {
            message_id: wire(first),
            content: "new address".into(),
            ..Default::default()
        })
        .await
        .unwrap();
    timeout(WAIT, async {
        loop {
            match heard.recv().await.unwrap() {
                ClientEvent::PinsChanged { .. } => panic!("the repeated pin was announced"),
                ClientEvent::MessageRevised { message } if message == first => break,
                _ => {}
            }
        }
    })
    .await
    .unwrap();
    assert!(marked(&member, general, first));
    assert_eq!(
        pinned(&member, general).await,
        ["new address", "house rules"]
    );

    // A history page says which are pinned.
    let reader = world.named_guest(&owner, "reader").await;
    let other = send(&owner, general, "just chatting").await;
    let page = reader.load_older(general, None).await.unwrap();
    let marks: Vec<bool> = page.iter().map(|row| row.pinned).collect();
    assert_eq!(marks, [true, true, false]);

    world.restart().await;
    let mut events = owner.subscribe();
    until(&owner, &mut events, |s| {
        s.connection == ss_client_core::ConnectionState::Connected
    })
    .await;
    task.abort();
    let mut conn = world.pool.write().await;
    let ids: Vec<Id> = db::pins::list(&mut conn, general)
        .await
        .unwrap()
        .iter()
        .map(|pin| pin.message_id)
        .collect();
    assert_eq!(ids, [first, second]);
    // Deleting a pinned message unpins it.
    db::messages::soft_delete(&mut conn, second, ss_core::Timestamp::now())
        .await
        .unwrap();
    assert_eq!(db::pins::count(&mut conn, general).await.unwrap(), 1);
    assert!(!db::pins::has(&mut conn, other).await.unwrap());
}

#[tokio::test]
async fn deleting_and_unpinning_clear_the_pin() {
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let member = world.guest(&owner).await;
    // Voice room chat has pins too, for someone who isn't in the call.
    let room = named(&owner.state().read(), "General", v1::ChannelKind::Voice);
    let kept = send(&owner, room, "kept").await;
    let gone = send(&member, room, "gone").await;
    let mut heard = member.subscribe();
    pin(&owner, kept).await.unwrap();
    pin(&owner, gone).await.unwrap();
    assert_eq!(world.server.voice_members(), 0);
    assert_eq!(pinned(&member, room).await, ["gone", "kept"]);
    member
        .delete_message(v1::DeleteMessage {
            message_id: wire(gone),
        })
        .await
        .unwrap();
    assert_eq!(pinned(&member, room).await, ["kept"]);
    refused(pin(&owner, gone).await, v1::ErrorCode::NotFound);

    for _ in 0..2 {
        pins_changed(&mut heard, room).await;
    }
    unpin(&owner, kept).await.unwrap();
    pins_changed(&mut heard, room).await;
    assert!(!marked(&member, room, kept));
    assert_eq!(pinned(&member, room).await, [""; 0]);
    unpin(&owner, kept).await.unwrap();
    task.abort();
}

#[tokio::test]
async fn only_message_managers_pin_and_only_readers_see_pins() {
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let member = world.guest(&owner).await;
    let general = named(&owner.state().read(), "general", v1::ChannelKind::Text);
    let message = send(&member, general, "mine").await;
    // Even the author needs the permission, and it is checked every time.
    refused(pin(&member, message).await, v1::ErrorCode::Forbidden);
    let none = Permissions::empty();
    everyone(&owner, general, Permissions::MANAGE_MESSAGES, none).await;
    pin(&member, message).await.unwrap();
    everyone(&owner, general, none, none).await;
    refused(unpin(&member, message).await, v1::ErrorCode::Forbidden);
    assert_eq!(pinned(&member, general).await, ["mine"]);

    // Someone who loses the channel loses its pins and hears no more of them.
    let mut events = member.subscribe();
    everyone(&owner, general, none, Permissions::VIEW_CHANNEL).await;
    until(&member, &mut events, |s| !s.channels.contains_key(&general)).await;
    assert!(member.pinned_messages(general).await.is_err());
    refused(unpin(&member, message).await, v1::ErrorCode::NotFound);
    unpin(&owner, message).await.unwrap();
    let hidden = timeout(
        Duration::from_millis(300),
        pins_changed(&mut events, general),
    )
    .await;
    assert!(hidden.is_err());

    // Direct messages have none.
    let dm = owner
        .create_dm(v1::CreateDm {
            user_ids: vec![wire(own_id(&member))],
        })
        .await
        .unwrap();
    let dm = id_from_bytes(&dm.id).unwrap();
    let private = send(&owner, dm, "between us").await;
    refused(pin(&owner, private).await, v1::ErrorCode::Invalid);
    assert!(owner.pinned_messages(dm).await.is_err());
    task.abort();
}

#[tokio::test]
async fn simultaneous_pins_stop_at_the_limit() {
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let member = world.guest(&owner).await;
    let general = named(&owner.state().read(), "general", v1::ChannelKind::Text);
    everyone(
        &owner,
        general,
        Permissions::MANAGE_MESSAGES,
        Permissions::empty(),
    )
    .await;
    // Stored directly: sending is rate limited.
    let mut messages = Vec::new();
    {
        let mut conn = world.pool.write().await;
        for n in 0..51 {
            let row = db::messages::insert(
                &mut conn,
                db::NewMessage {
                    channel_id: general,
                    author_id: Some(own_id(&owner)),
                    webhook_id: None,
                    webhook_name: None,
                    content: format!("note {n}"),
                    reply_to: None,
                    mentions: Vec::new(),
                    mentions_everyone: false,
                },
            )
            .await
            .unwrap();
            messages.push(row.id);
        }
    }
    for &message in &messages[..48] {
        pin(&owner, message).await.unwrap();
    }
    // Both pin the same message, and it counts once.
    let same = messages[48];
    let (a, b) = tokio::join!(pin(&owner, same), pin(&member, same));
    a.unwrap();
    b.unwrap();
    assert_eq!(pinned(&owner, general).await.len(), 49);
    // One place is left for two different ones.
    let (a, b) = tokio::join!(pin(&owner, messages[49]), pin(&member, messages[50]));
    assert_ne!(a.is_ok(), b.is_ok());
    refused(a.and(b), v1::ErrorCode::PinLimit);
    assert_eq!(pinned(&member, general).await.len(), 50);
    // Pinned already, so the limit doesn't matter.
    pin(&owner, same).await.unwrap();
    task.abort();
}
