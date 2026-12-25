//! Messages keep the order they were saved in, whoever sent them.

use axum::http::StatusCode;
use base64::Engine;
use futures::future::join_all;
use serde_json::{Value, json};
use ss_core::{Id, Permissions, Timestamp};
use ss_proto::{
    v1::{self, ack, client_envelope::Msg, server_envelope::Msg as Event},
    validate::id_from_bytes,
};

use super::{
    cards::Posting,
    common,
    groups::{Member, created, episode, send},
    post,
};

const EACH: usize = 5;
const POSTS: usize = 10;

async fn bot_token(owner: &mut common::Stream) -> String {
    let create = Msg::CreateBot(v1::CreateBot {
        username: "helper".into(),
        display_name: String::new(),
        scopes: (Permissions::VIEW_CHANNEL | Permissions::SEND_MESSAGES).bits(),
    });
    match send(owner, create).await.msg {
        Some(Event::Ack(v1::Ack {
            result: Some(ack::Result::Bot(bot)),
            ..
        })) => bot.token.unwrap(),
        other => panic!("expected a bot, got {other:?}"),
    }
}

async fn say(member: &mut Member, channel: Id, text: &str) {
    let message = Msg::SendMessage(v1::SendMessage {
        channel_id: channel.as_bytes().to_vec().into(),
        content: text.into(),
        ..Default::default()
    });
    let answer = send(&mut member.stream, message).await;
    assert!(matches!(answer.msg, Some(Event::Ack(_))), "{answer:?}");
}

/// Members, a bot, a webhook and a waiting group all post at once, within one
/// millisecond of the server's clock.
#[tokio::test]
async fn messages_from_every_sender_keep_the_order_they_were_saved_in() {
    let mut posting = Posting::new().await;
    let token = format!("Bot {}", bot_token(&mut posting.owner).await);
    let mut members = Vec::new();
    for name in ["bea", "cyd", "dan"] {
        posting.enroll(name).await;
        members.push(posting.sign_in(name).await);
    }
    posting.enroll("eve").await;
    let mut watcher = posting.sign_in("eve").await;
    let (status, _) = posting.post(&episode(1)).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let group = posting.waiting().await.remove(0);
    let channel: Id = posting.channel.parse().unwrap();

    let now = Timestamp::now();
    posting.world.pool.set_clock(move || now);
    let posting = &posting;
    let path = format!("/api/v1/channels/{channel}/messages");
    let from_members = join_all(members.iter_mut().map(async |member| {
        for n in 0..EACH {
            say(member, channel, &format!("member {n}")).await;
        }
    }));
    let from_the_bot = join_all((0..EACH).map(async |n| {
        let body = json!({"content": format!("bot {n}")});
        let (status, answer) = posting.request("POST", &path, &token, &body).await;
        assert_eq!(status, StatusCode::OK, "{answer}");
    }));
    let from_the_webhook = join_all((0..POSTS).map(async |n| {
        let body = json!({"content": format!("webhook {n}")});
        let (status, _) = post(&posting.world, &posting.hook, &body).await;
        assert_eq!(status, StatusCode::OK);
    }));
    let (_, _, _, (status, _)) = tokio::join!(
        from_members,
        from_the_bot,
        from_the_webhook,
        posting.post_now(&posting.session, &group),
    );
    assert_eq!(status, StatusCode::OK);

    // SQLite numbers rows in the order they are inserted.
    let saved: Vec<Id> = sqlx::query_scalar("SELECT id FROM messages ORDER BY rowid")
        .fetch_all(&mut *posting.world.pool.read().await.unwrap())
        .await
        .unwrap();
    assert_eq!(saved.len(), 4 * EACH + POSTS + 1);
    let shown: Vec<Id> = posting.history().await.iter().map(id_of).collect();
    assert_eq!(shown, saved);
    let mut told = Vec::new();
    for _ in &saved {
        let message = created(&mut watcher.stream).await.message.unwrap();
        told.push(id_from_bytes(&message.id).unwrap());
    }
    assert_eq!(told, saved);
}

fn id_of(message: &Value) -> Id {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(message["id"].as_str().unwrap())
        .unwrap();
    id_from_bytes(&bytes).unwrap()
}
