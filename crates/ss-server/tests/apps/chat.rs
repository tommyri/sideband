//! The chat beside an app: it follows the seal of what the app keeps.

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use bytes::Bytes;
use serde_json::{Value, json};
use ss_core::{Id, Permissions};
use ss_proto::{
    v1::{self, ErrorCode, client_envelope::Msg, server_envelope::Msg as Event},
    validate::{id_from_bytes, id_to_bytes},
};
use ss_server::perms::PermissionService;
use tower::ServiceExt;

use super::{
    Account, Device, TODAY, TOMORROW, World, code, dive, installing, krillion, random, remove_app,
};

fn talking() -> Value {
    let mut rules = krillion();
    rules["chat"] = json!({ "name": "Answers", "follows": "dives" });
    rules
}

impl World {
    async fn get(&self, who: &Account, path: &str) -> (StatusCode, Value) {
        let request = Request::builder()
            .uri(format!("/api/v1/{path}"))
            .header(header::AUTHORIZATION, format!("Bearer {}", who.bearer))
            .body(Body::empty())
            .unwrap();
        let answer = self.server.public_routes().oneshot(request).await.unwrap();
        let status = answer.status();
        let body = axum::body::to_bytes(answer.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, serde_json::from_slice(&body).unwrap_or_default())
    }
}

impl Device {
    /// The chat that watch 1 shows.
    fn chat(&self) -> Id {
        let chat = self.shown[&1].chat.as_ref().unwrap();
        id_from_bytes(&chat.channel.as_ref().unwrap().id).unwrap()
    }

    async fn says(
        &mut self,
        chat: Id,
        words: &str,
        about: Option<v1::AppEntryRef>,
    ) -> Result<Bytes, v1::Error> {
        let sent = self
            .command(Msg::SendMessage(v1::SendMessage {
                channel_id: id_to_bytes(chat),
                content: words.into(),
                about,
                ..Default::default()
            }))
            .await;
        match sent {
            Event::Ack(v1::Ack {
                result: Some(v1::ack::Result::MessageId(id)),
                ..
            }) => Ok(id),
            Event::Error(error) => Err(error),
            other => panic!("expected an answer, got {other:?}"),
        }
    }

    /// What it has heard said. Asking for something puts what was sent before
    /// the answer in here.
    async fn heard(&mut self) -> Vec<String> {
        self.watch_apps().await;
        self.heard
            .iter()
            .filter_map(|event| match event {
                Event::MessageCreated(made) => Some(made.message.clone().unwrap().content),
                Event::ChannelCreated(_) | Event::ChannelUpdated(_) | Event::ChannelDeleted(_) => {
                    panic!("a chat beside an app isn't in the channel list: {event:?}")
                }
                _ => None,
            })
            .collect()
    }
}

fn about(id: &Bytes, row: Option<u32>) -> v1::AppEntryRef {
    v1::AppEntryRef {
        list: "dives".into(),
        entry_id: id.clone(),
        row,
    }
}

#[tokio::test]
async fn it_opens_with_what_you_add_and_for_everyone_when_the_round_closes() {
    let world = World::new().await;
    let app = world.install(&talking()).await;
    let owen_account = world.member("owen").await;
    // Alex owns the server, which opens nothing.
    let mut alex = world.sign_in(&world.owner).await;
    let mut mina = world.joins("mina").await;
    let mut owen = world.sign_in(&owen_account).await;
    for device in [&mut alex, &mut mina, &mut owen] {
        assert_eq!(device.watch(app, 1, None).await, None);
        assert!(device.shown[&1].chat.is_none());
    }

    let hers = mina
        .add(app, Some(TODAY), "dives", &dive(612))
        .await
        .unwrap();
    mina.until(|shown| shown.chat.is_some()).await;
    let chat = mina.chat();
    let told = mina.shown[&1].chat.clone().unwrap().channel.unwrap();
    assert_eq!(
        (told.name.as_str(), told.kind()),
        ("Answers", v1::ChannelKind::App)
    );
    mina.says(
        chat,
        "Penguins were a giveaway",
        Some(about(&hers, Some(3))),
    )
    .await
    .unwrap();
    assert_eq!(mina.heard().await, ["Penguins were a giveaway"]);
    assert!(mina.heard.iter().any(|event| matches!(
        event,
        Event::MessageCreated(made)
            if made.message.as_ref().unwrap().about == Some(about(&hers, Some(3)))
    )));

    // The others learn that she has dived, and nothing about the chat.
    let quiet = [
        format!("channels/{chat}/messages"),
        format!("channels/{chat}/messages/around/{}", Id::generate()),
    ];
    for (device, account) in [(&mut alex, &world.owner), (&mut owen, &owen_account)] {
        device
            .until(|shown| shown.lists["dives"].facts.count == Some(1))
            .await;
        assert!(device.shown[&1].chat.is_none());
        assert_eq!(device.heard().await, [""; 0]);
        assert_eq!(
            code(device.says(chat, "Let me in", None).await),
            ErrorCode::NotFound
        );
        for path in &quiet {
            assert_eq!(world.get(account, path).await.0, StatusCode::NOT_FOUND);
        }
        for path in [
            "search?q=giveaway".to_owned(),
            format!("search?q=giveaway&channel={chat}"),
        ] {
            let (status, found) = world.get(account, &path).await;
            assert!(
                status != StatusCode::OK || !found.to_string().contains("giveaway"),
                "{path}: {found}"
            );
        }
    }

    // With his own he reads all of it, and what is new counts as in a DM.
    owen.add(app, Some(TODAY), "dives", &dive(540))
        .await
        .unwrap();
    owen.until(|shown| shown.chat.is_some()).await;
    assert_eq!(owen.chat(), chat);
    let read = owen.shown[&1].chat.clone().unwrap().read_state.unwrap();
    assert_eq!(read.unread_count, 1);
    let (status, page) = world.get(&owen_account, &quiet[0]).await;
    assert_eq!(status, StatusCode::OK);
    let text = page.to_string();
    assert!(
        text.contains("giveaway") && text.contains(r#""row":3"#),
        "{text}"
    );
    owen.says(chat, "Not for me", None).await.unwrap();
    assert!(mina.heard().await.contains(&"Not for me".to_owned()));
    assert_eq!(alex.heard().await, [""; 0]);

    // The next round has a chat of its own, and this one opens.
    alex.watch(app, 2, Some(TODAY)).await;
    let closes = alex.shown[&1].round.as_ref().unwrap().closes;
    world.set_time(closes - 300);
    alex.watch(app, 3, None).await;
    alex.until(|shown| shown.day() == TOMORROW).await;
    while alex.shown[&2].chat.is_none() {
        alex.receive().await;
    }
    assert!(alex.shown[&1].chat.is_none());
    alex.says(chat, "So that was it", None).await.unwrap();
    assert!(mina.heard().await.contains(&"So that was it".to_owned()));
    mina.until(|shown| shown.day() == TOMORROW).await;
    assert!(mina.shown[&1].chat.is_none());
    mina.add(app, Some(TOMORROW), "dives", &dive(1))
        .await
        .unwrap();
    mina.until(|shown| shown.chat.is_some()).await;
    assert_ne!(mina.chat(), chat);
}

#[tokio::test]
async fn an_update_that_adds_it_lets_in_those_who_had_added_theirs() {
    let world = World::new().await;
    let owen_account = world.member("owen").await;
    let mut alex = world.sign_in(&world.owner).await;
    let mut mina = world.joins("mina").await;
    let mut owen = world.sign_in(&owen_account).await;
    let app = world
        .server
        .install_app(world.owner.id, installing::first(&krillion()), None, None)
        .await
        .unwrap();
    for device in [&mut alex, &mut mina, &mut owen] {
        device.watch(app, 1, None).await;
    }
    for device in [&mut alex, &mut mina] {
        device
            .add(app, Some(TODAY), "dives", &dive(612))
            .await
            .unwrap();
    }

    world.updates(app, &talking()).await;
    for device in [&mut alex, &mut mina] {
        device.until(|shown| shown.chat.is_some()).await;
    }
    let chat = mina.chat();
    assert_eq!(alex.chat(), chat);
    mina.says(chat, "At last", None).await.unwrap();
    assert_eq!(alex.heard().await, ["At last"]);

    // Owen hasn't dived, so the seal holds.
    owen.watch(app, 2, None).await;
    assert!(owen.shown[&2].chat.is_none());
    assert_eq!(owen.heard().await, Vec::<String>::new());
    let path = format!("channels/{chat}/messages");
    assert_eq!(
        world.get(&owen_account, &path).await.0,
        StatusCode::NOT_FOUND
    );
    owen.add(app, Some(TODAY), "dives", &dive(1)).await.unwrap();
    owen.until(|shown| shown.chat.is_some()).await;
    assert_eq!(owen.chat(), chat);
}

#[tokio::test]
async fn it_goes_and_comes_back_with_the_app_and_the_role() {
    let world = World::new().await;
    let account = world.member("mina").await;
    let mut alex = world.sign_in(&world.owner).await;
    let mut mina = world.sign_in(&account).await;
    let role = world.role(&mut alex, mina.me, Permissions::empty()).await;
    let app = world
        .server
        .install_app(
            world.owner.id,
            installing::file(&talking()),
            Some(vec![role]),
            None,
        )
        .await
        .unwrap();
    mina.watch(app, 1, None).await;
    mina.add(app, Some(TODAY), "dives", &dive(612))
        .await
        .unwrap();
    mina.until(|shown| shown.chat.is_some()).await;
    let chat = mina.chat();
    mina.says(chat, "Hello", None).await.unwrap();
    let path = format!("channels/{chat}/messages");

    // After a restart the server reads the same from what it saved.
    let again = PermissionService::open(world.pool.clone()).await.unwrap();
    for (user, reads) in [(mina.me, true), (alex.me, false)] {
        let may = again.check(user, Some(chat), Permissions::VIEW_CHANNEL);
        assert_eq!(may.is_ok(), reads);
    }

    alex.set_roles(mina.me, vec![]).await;
    assert_eq!(world.get(&account, &path).await.0, StatusCode::NOT_FOUND);
    alex.set_roles(mina.me, vec![id_to_bytes(role)]).await;
    assert_eq!(world.get(&account, &path).await.0, StatusCode::OK);

    alex.manage(remove_app(app)).await.unwrap();
    assert_eq!(world.get(&account, &path).await.0, StatusCode::NOT_FOUND);
    alex.manage(installing::restore(app)).await.unwrap();
    assert_eq!(world.get(&account, &path).await.0, StatusCode::OK);
    alex.manage(remove_app(app)).await.unwrap();
    alex.manage(installing::delete(app)).await.unwrap();
    assert_eq!(world.get(&account, &path).await.0, StatusCode::NOT_FOUND);
    let mut conn = world.pool.read().await.unwrap();
    let left: i64 = sqlx::query_scalar(
        "SELECT (SELECT COUNT(*) FROM app_chats)
              + (SELECT COUNT(*) FROM messages WHERE deleted_at IS NULL)",
    )
    .fetch_one(&mut *conn)
    .await
    .unwrap();
    assert_eq!(left, 0);
}

#[tokio::test]
async fn a_message_is_only_about_what_its_chat_stands_beside() {
    let world = World::new().await;
    let app = world.install(&talking()).await;
    let mut mina = world.joins("mina").await;
    mina.watch(app, 1, None).await;
    let hers = mina
        .add(app, Some(TODAY), "dives", &dive(612))
        .await
        .unwrap();
    mina.until(|shown| shown.chat.is_some()).await;
    let chat = mina.chat();
    let other = world.install(&talking()).await;
    let elsewhere = mina
        .add(other, Some(TODAY), "dives", &dive(3))
        .await
        .unwrap();
    let mut list = about(&hers, None);
    list.list = "guesses".into();
    for wrong in [about(&random(), None), about(&elsewhere, None), list] {
        let sent = mina.says(chat, "Look", Some(wrong)).await;
        assert_eq!(code(sent), ErrorCode::NotFound);
    }
    // Someone who can't read the chat isn't told what is in it.
    let mut alex = world.sign_in(&world.owner).await;
    let (one, two) = tokio::join!(
        alex.says(chat, "Let me in", Some(about(&hers, None))),
        mina.says(chat, "Here", Some(about(&hers, None))),
    );
    assert_eq!(code(one), ErrorCode::NotFound);
    two.unwrap();
}
