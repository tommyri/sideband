//! Chat and voice share a room id, but never require the same membership.

use super::{
    Client, ClientEvent, Id, Permissions, WAIT, World, db, https, named, own_id, post, timeout,
    unread, until, v1, wire,
};
use ss_client_core::{
    authority::{ChatRights, voice_room_chat},
    notifications::{self, Preferences},
    search::SearchRequest,
};

async fn deny(owner: &Client, room: Id, denied: Permissions) {
    owner
        .set_channel_override(v1::SetChannelOverride {
            expected: None,
            channel_id: wire(room),
            role_id: wire(db::EVERYONE_ROLE_ID),
            deny: denied.bits(),
            allow: 0,
        })
        .await
        .unwrap();
}

async fn expect_typing(owner: &Client, member: &Client, room: Id) {
    let mut events = owner.subscribe();
    let user = own_id(member);
    member
        .typing(v1::Typing {
            channel_id: wire(room),
        })
        .await
        .unwrap();
    timeout(WAIT, async {
        loop {
            if let ClientEvent::Typing {
                channel,
                user: author,
            } = events.recv().await.unwrap()
                && channel == room
                && author == user
            {
                break;
            }
        }
    })
    .await
    .expect("room typing event");
}

#[tokio::test]
async fn voice_room_chat_uses_text_permissions_without_a_voice_connection() {
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let member = world.guest(&owner).await;
    let room = named(&owner.state().read(), "General", v1::ChannelKind::Voice);
    let mut events = owner.subscribe();
    let mut member_events = member.subscribe();
    deny(&owner, room, Permissions::CONNECT | Permissions::SPEAK).await;
    until(&member, &mut member_events, |state| {
        state
            .permissions(room)
            .is_some_and(|p| !p.contains(Permissions::CONNECT))
    })
    .await;
    assert!(voice_room_chat(&member.state().read()));
    assert!(ChatRights::of(&member.state().read(), room).unwrap().send);
    expect_typing(&owner, &member, room).await;
    let message = member
        .send_message(post(room, &format!("<@{}> soundcheck", own_id(&owner))))
        .await
        .unwrap();
    until(&owner, &mut events, |s| unread::is_unread(s, room)).await;
    assert_eq!(notifications::mention_count(&owner.state().read()), 1);
    assert!(
        notifications::alert(
            &owner.state().read(),
            &Preferences::default(),
            "local",
            room,
            message,
            false
        )
        .is_some()
    );
    owner
        .mark_read(v1::MarkRead {
            channel_id: wire(room),
            message_id: wire(message),
        })
        .await
        .unwrap();
    until(&owner, &mut events, |s| !unread::is_unread(s, room)).await;
    assert_eq!(notifications::mention_count(&owner.state().read()), 0);
    let mut reply = post(room, "ready");
    reply.reply_to = Some(wire(message));
    let response = owner.send_message(reply).await.unwrap();
    member
        .edit_message(v1::EditMessage {
            message_id: wire(message),
            content: "rehearsal".into(),
            ..Default::default()
        })
        .await
        .unwrap();
    member
        .add_reaction(v1::AddReaction {
            message_id: wire(response),
            emoji: Some(v1::ReactionEmoji {
                kind: Some(v1::reaction_emoji::Kind::Unicode("👍".into())),
            }),
        })
        .await
        .unwrap();
    assert_eq!(world.server.voice_members(), 0);
    // A fresh client sees the persisted conversation even in an empty room.
    let reader = world.named_guest(&owner, "reader").await;
    let rows = reader.load_older(room, None).await.unwrap();
    assert_eq!(rows.len(), 2);
    let original = rows.iter().find(|m| m.id == wire(message)).unwrap();
    assert_eq!(original.content, "rehearsal");
    let replied = rows.iter().find(|m| m.id == wire(response)).unwrap();
    assert_eq!(replied.reply_to, Some(wire(message)));
    assert_eq!(replied.reactions[0].count, 1);
    owner
        .delete_message(v1::DeleteMessage {
            message_id: wire(response),
        })
        .await
        .unwrap();
    assert_eq!(reader.load_older(room, None).await.unwrap().len(), 1);
    task.abort();
}

#[tokio::test]
async fn voice_room_upload_and_post_permissions_are_independent_of_connect() {
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let member = world.guest(&owner).await;
    let room = named(&owner.state().read(), "General", v1::ChannelKind::Voice);
    let files = member.attachment_session().await.unwrap();
    deny(&owner, room, Permissions::CONNECT).await;
    let upload = || files.upload(room, "song.txt".into(), b"lyrics".to_vec());
    let file = upload().await.unwrap();
    let mut attached = post(room, "lyrics");
    attached.attachment_ids = vec![wire(file)];
    deny(&owner, room, Permissions::ATTACH_FILES).await;
    assert!(upload().await.is_err());
    assert!(member.send_message(attached.clone()).await.is_err());
    let _ = member.send_message(post(room, "plain")).await.unwrap();
    deny(&owner, room, Permissions::SEND_MESSAGES).await;
    assert!(member.send_message(post(room, "blocked")).await.is_err());
    assert!(member.send_message(attached.clone()).await.is_err());
    assert!(
        member
            .typing(v1::Typing {
                channel_id: wire(room)
            })
            .await
            .is_err()
    );
    deny(&owner, room, Permissions::CONNECT).await;
    let _ = member.send_message(attached).await.unwrap();
    assert_eq!(
        owner
            .attachment_session()
            .await
            .unwrap()
            .download(file, "song.txt")
            .await
            .unwrap(),
        b"lyrics"
    );
    task.abort();
}

#[tokio::test]
async fn private_voice_room_chat_and_files_follow_invitation_and_revocation() {
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let member = world.guest(&owner).await;
    let mut events = member.subscribe();
    let room = owner
        .create_private_channel(v1::CreateChannel {
            kind: v1::ChannelKind::Voice.into(),
            name: "Backstage".into(),
            ..Default::default()
        })
        .await
        .unwrap();
    let invitation = |invited| v1::SetRoomInvitation {
        channel_id: wire(room),
        user_id: wire(own_id(&member)),
        invited,
    };
    let file = owner
        .attachment_session()
        .await
        .unwrap()
        .upload(room, "list.txt".into(), b"private".to_vec())
        .await
        .unwrap();
    let mut attached = post(room, "backstage");
    attached.attachment_ids = vec![wire(file)];
    let message = owner.send_message(attached).await.unwrap();
    let query = SearchRequest {
        q: "backstage".into(),
        ..Default::default()
    };
    let files = member.attachment_session().await.unwrap();
    assert!(member.search_messages(&query).await.unwrap().is_empty());
    assert!(member.send_message(post(room, "no invite")).await.is_err());
    assert!(
        files
            .upload(room, "list.txt".into(), b"test".to_vec())
            .await
            .is_err()
    );
    assert!(files.download(file, "list.txt").await.is_err());
    owner.set_room_invitation(invitation(true)).await.unwrap();
    until(&member, &mut events, |s| s.channels.contains_key(&room)).await;
    assert_eq!(
        member.search_messages(&query).await.unwrap()[0].id,
        message.to_string()
    );
    assert_eq!(
        member.load_around(room, message).await.unwrap()[0].id,
        wire(message)
    );
    assert_eq!(files.download(file, "list.txt").await.unwrap(), b"private");
    let _ = member.send_message(post(room, "invited")).await.unwrap();
    owner.set_room_invitation(invitation(false)).await.unwrap();
    until(&member, &mut events, |s| !s.channels.contains_key(&room)).await;
    assert!(!member.state().read().messages.contains_key(&room));
    assert!(member.load_older(room, None).await.is_err());
    assert!(member.send_message(post(room, "removed")).await.is_err());
    assert!(member.search_messages(&query).await.unwrap().is_empty());
    assert!(files.download(file, "list.txt").await.is_err());
    task.abort();
}
