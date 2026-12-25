//! Repeated IDs, groups that wait, and topics members follow.

use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use base64::Engine;
use serde_json::{Value, json};
use ss_core::Timestamp;
use ss_proto::{
    v1::{self, ack, client_envelope::Msg, server_envelope::Msg as Event},
    validate::id_from_bytes,
};
use ss_server::connection;
use tokio::time::timeout;
use tower::ServiceExt;

use super::{
    DEADLINE, audit_actions, cards::Posting, command, common, error_text, hello, login_hello,
    register,
};

pub(super) fn episode(number: u32) -> Value {
    json!({
        "content": format!("Episode {number} is ready"),
        "username": "Jellyfin",
        "card": [{"text": "The Last Ferry", "as": "title"}, {"text": format!("From {number}")}],
        "id": format!("episode-{number}"),
        "topic": {"name": "The Last Ferry", "id": "42"},
        "group": {
            "name": "The Last Ferry · Season 2", "id": "42-2",
            "line": format!("{number} · Episode"), "count": "new episodes"
        }
    })
}

fn topical(content: &str) -> Value {
    json!({"content": content, "topic": {"name": "The Last Ferry"}})
}

fn ulid(base64: &Value) -> String {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(base64.as_str().unwrap())
        .unwrap();
    id_from_bytes(&bytes).unwrap().to_string()
}

pub(super) struct Member {
    pub(super) stream: common::Stream,
    session: String,
    _connection: ss_net::Connection,
}

impl Posting {
    async fn call(
        &self,
        method: &str,
        path: &str,
        session: &str,
        body: &Value,
    ) -> (StatusCode, Value) {
        self.request(method, path, &format!("Bearer {session}"), body)
            .await
    }

    pub(super) async fn request(
        &self,
        method: &str,
        path: &str,
        authorization: &str,
        body: &Value,
    ) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header("authorization", authorization)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let routes = self.world.server.public_routes();
        let response = routes.oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), 1024 * 1024)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    pub(super) async fn waiting(&self) -> Vec<Value> {
        let (status, list) = self
            .call("GET", "/api/v1/webhooks", &self.session, &Value::Null)
            .await;
        assert_eq!(status, StatusCode::OK);
        list[0]["waiting"].as_array().unwrap().clone()
    }

    pub(super) async fn post_now(&self, session: &str, group: &Value) -> (StatusCode, Value) {
        let path = format!(
            "/api/v1/webhooks/{}/groups/{}/post",
            self.hook.id,
            ulid(&group["id"])
        );
        self.call("POST", &path, session, &Value::Null).await
    }

    pub(super) async fn enroll(&mut self, name: &str) {
        let invite = Msg::CreateInvite(v1::CreateInvite::default());
        let Some(Event::Ack(ack)) = send(&mut self.owner, invite).await.msg else {
            panic!("no invite");
        };
        let Some(ack::Result::Invite(invite)) = ack.result else {
            panic!("no invite in {ack:?}");
        };
        let new = register(&invite.code, name);
        common::enroll(&self.world.pool, self.world.port, &new).await;
    }

    pub(super) async fn sign_in(&self, name: &str) -> Member {
        let (connection, mut stream) = self.world.connect().await;
        let welcome = hello(&mut stream, login_hello(name)).await;
        Member {
            stream,
            session: welcome.resume_token,
            _connection: connection,
        }
    }

    /// A second server on the same database, as after a restart.
    async fn restart(&self) -> connection::Server {
        connection::Server::open(Arc::clone(&self.world.pool))
            .await
            .unwrap()
    }
}

/// Request numbers must rise on each connection.
pub(super) async fn send(stream: &mut common::Stream, msg: Msg) -> v1::ServerEnvelope {
    static NEXT: AtomicU32 = AtomicU32::new(100);
    command(stream, NEXT.fetch_add(1, Ordering::Relaxed), msg).await
}

async fn follow(stream: &mut common::Stream, topic: &v1::Topic, followed: bool) -> Option<Event> {
    let set = Msg::SetTopicFollowed(v1::SetTopicFollowed {
        topic_id: topic.id.clone(),
        followed,
    });
    send(stream, set).await.msg
}

async fn followed(stream: &mut common::Stream) -> Vec<v1::FollowedTopic> {
    let list = Msg::ListFollowedTopics(v1::ListFollowedTopics {});
    match send(stream, list).await.msg {
        Some(Event::Ack(v1::Ack {
            result: Some(ack::Result::FollowedTopics(list)),
            ..
        })) => list.topics,
        other => panic!("expected topics, got {other:?}"),
    }
}

/// What `pick` finds in the next event it wants.
async fn next<T>(stream: &mut common::Stream, pick: impl Fn(Event) -> Option<T>) -> T {
    loop {
        let frame = timeout(DEADLINE, stream.recv()).await.unwrap().unwrap();
        if let Some(found) = frame.msg.and_then(&pick) {
            return found;
        }
    }
}

pub(super) async fn created(stream: &mut common::Stream) -> v1::MessageCreated {
    next(stream, |event| match event {
        Event::MessageCreated(created) => Some(created),
        Event::TopicFollowChanged(_) => panic!("someone else's follow"),
        _ => None,
    })
    .await
}

/// Unread mentions after `read`, a message in the channel.
async fn mentions(stream: &mut common::Stream, read: &v1::Message) -> u32 {
    let mark = Msg::MarkRead(v1::MarkRead {
        channel_id: read.channel_id.clone(),
        message_id: read.id.clone(),
    });
    send(stream, mark).await;
    next(stream, |event| match event {
        Event::ReadStateUpdated(state) => Some(state.mention_count),
        _ => None,
    })
    .await
}

#[tokio::test]
async fn ten_posts_become_one_message_even_after_a_restart() {
    let posting = Posting::new().await;
    let started = Timestamp::now().as_millis();
    for (sent, number) in [10, 3, 1, 2, 9, 8, 7, 6, 5, 4].into_iter().enumerate() {
        let (status, answer) = posting.post(&episode(number)).await;
        assert_eq!(status, StatusCode::ACCEPTED, "{answer}");
        assert_eq!(answer["waiting"], sent + 1);
        let posts_at = answer["postsAt"].as_str().unwrap();
        assert!(
            posts_at.ends_with('Z') && posts_at.len() == 20,
            "{posts_at}"
        );
    }
    // The same script runs again.
    let (status, answer) = posting.post(&episode(3)).await;
    assert_eq!(
        (status, answer),
        (StatusCode::OK, json!({"repeated": true}))
    );

    assert_eq!(posting.history().await, Vec::<Value>::new());
    let waiting = posting.waiting().await;
    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0]["name"], "The Last Ferry · Season 2");
    assert_eq!(waiting[0]["posts"], 10);
    let at: i64 = waiting[0]["postsAt"].as_str().unwrap().parse().unwrap();
    let minutes = (at - started) / 60_000;
    assert!((10..=11).contains(&minutes), "{minutes}");

    sqlx::query("UPDATE waiting_groups SET post_at = 1")
        .execute(&mut *posting.world.pool.write().await)
        .await
        .unwrap();
    let _restarted = posting.restart().await;
    timeout(DEADLINE, async {
        while posting.history().await.is_empty() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(posting.waiting().await, Vec::<Value>::new());
    let history = posting.history().await;
    assert_eq!(history.len(), 1);
    let message = &history[0];
    // The card and name come from the newest post, the lines from all.
    assert_eq!(message["card"][1]["text"], "From 4");
    assert_eq!(message["webhookName"], "Jellyfin");
    assert_eq!(message["topic"]["name"], "The Last Ferry");
    assert_eq!(message["group"]["count"], 10);
    assert_eq!(message["group"]["label"], "new episodes");
    let lines = message["group"]["lines"].as_array().unwrap();
    assert_eq!(
        (&lines[0], &lines[9]),
        (&json!("1 · Episode"), &json!("10 · Episode"))
    );
    let content = message["content"].as_str().unwrap();
    assert!(content.starts_with("The Last Ferry · Season 2: 10 new episodes\n1 · Episode\n"));

    // It is out, so the next one starts a new group.
    assert_eq!(posting.post(&episode(11)).await.1["waiting"], 1);
}

#[tokio::test]
async fn a_repeated_id_posts_nothing_and_returns_the_first_message() {
    let posting = Posting::new().await;
    let body = json!({"content": "The backup is done", "id": "backup-1"});
    let first = posting.post(&body).await.1;
    assert!(first["id"].is_string());
    let (status, again) = posting.post(&body).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(again, json!({"id": first["id"], "repeated": true}));
    assert_eq!(posting.history().await.len(), 1);
    // A refused post doesn't use up its ID.
    let wrong = json!({"content": "x", "id": "backup-2", "group": {"name": "a", "wait": 99}});
    let (status, answer) = posting.post(&wrong).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(answer["problems"][0]["at"], "group.wait");
    let body = json!({"content": "x", "id": "backup-2"});
    assert!(posting.post(&body).await.1["id"].is_string());
    // GitHub's own fields are not ours.
    let github = json!({
        "id": 7, "group": "x", "topic": 1,
        "ref": "refs/heads/main", "repository": {"full_name": "acme/site"}
    });
    assert_eq!(posting.post(&github).await.0, StatusCode::OK);
}

#[tokio::test]
async fn copies_at_the_same_moment_make_one_message() {
    let posting = Posting::new().await;
    let body = json!({"content": "The backup is done", "id": "backup-1"});
    let copies = (0..8).map(|_| posting.post(&body));
    let answers = futures::future::join_all(copies).await;
    assert_eq!(posting.history().await.len(), 1);
    let mut firsts = 0;
    for (status, answer) in &answers {
        assert_eq!(*status, StatusCode::OK);
        assert_eq!(answer["id"], answers[0].1["id"], "{answers:?}");
        firsts += usize::from(answer.get("repeated").is_none());
    }
    assert!(answers[0].1["id"].is_string());
    assert_eq!(firsts, 1, "{answers:?}");
}

#[tokio::test]
async fn a_post_that_failed_can_be_sent_again() {
    let posting = Posting::new().await;
    let sql = async |sql: &'static str| {
        let mut conn = posting.world.pool.write().await;
        sqlx::query(sql).execute(&mut *conn).await.unwrap();
    };
    let body = json!({"content": "The backup is done", "id": "backup-1"});
    sql("CREATE TRIGGER broken BEFORE INSERT ON messages
         BEGIN SELECT RAISE(ABORT, 'broken'); END")
    .await;
    let (status, _) = posting.post(&body).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    sql("DROP TRIGGER broken").await;

    let (status, answer) = posting.post(&body).await;
    assert_eq!(status, StatusCode::OK);
    assert!(answer["id"].is_string());
    assert_eq!(answer.get("repeated"), None);
    assert_eq!(posting.history().await.len(), 1);
}

#[tokio::test]
async fn each_webhook_has_its_own_ids() {
    let mut posting = Posting::new().await;
    let create = Msg::CreateWebhook(v1::CreateWebhook {
        channel_id: posting.webhook.channel_id.clone(),
        name: "other".into(),
    });
    let other = super::ack_webhook(&send(&mut posting.owner, create).await);
    let other = super::Hook {
        id: id_from_bytes(&other.id).unwrap().to_string(),
        token: other.token.unwrap(),
    };
    let body = json!({"content": "The backup is done", "id": "backup-1"});
    let first = posting.post(&body).await.1;
    let (status, second) = super::post(&posting.world, &other, &body).await;
    assert_eq!(status, StatusCode::OK);
    assert!(second["id"].is_string());
    assert_ne!(second["id"], first["id"]);
    assert_eq!(second.get("repeated"), None);
    assert_eq!(posting.history().await.len(), 2);
}

#[tokio::test]
async fn only_followers_are_told_and_nobody_learns_who_they_are() {
    let mut posting = Posting::new().await;
    posting.enroll("bob").await;
    let mut bob = posting.sign_in("bob").await;
    let mut laptop = posting.sign_in("bob").await;

    posting.post(&topical("one")).await;
    let first = created(&mut bob.stream).await;
    assert!(!first.followed);
    created(&mut laptop.stream).await;
    assert!(!created(&mut posting.owner).await.followed);
    let first = first.message.unwrap();
    let topic = first.topic.clone().unwrap();
    assert_eq!(topic.name, "The Last Ferry");

    // Following twice is fine, and Bob's other device hears about it.
    for _ in 0..2 {
        let answer = follow(&mut bob.stream, &topic, true).await;
        assert!(matches!(answer, Some(Event::Ack(_))), "{answer:?}");
    }
    let change = next(&mut laptop.stream, |event| match event {
        Event::TopicFollowChanged(change) => Some(change),
        _ => None,
    })
    .await;
    assert!(change.followed && change.topic_id == topic.id);
    let list = followed(&mut laptop.stream).await;
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].sender, "news");
    assert_eq!(list[0].topic.as_ref(), Some(&topic));
    assert_eq!(followed(&mut posting.owner).await, []);

    posting.post(&topical("two")).await;
    let for_bob = next(&mut bob.stream, |event| match event {
        Event::MessageCreated(created) => Some(created),
        _ => None,
    })
    .await;
    assert!(for_bob.followed);
    // `created` panics on a follow event that isn't the owner's.
    let for_owner = created(&mut posting.owner).await;
    assert!(!for_owner.followed);
    assert_eq!(for_owner.message, for_bob.message);
    assert_eq!(for_owner.message.unwrap().mentions.len(), 0);
    assert_eq!(mentions(&mut bob.stream, &first).await, 1);
    assert_eq!(mentions(&mut posting.owner, &first).await, 0);

    // Stopping keeps what was already unread, and nothing new counts.
    follow(&mut bob.stream, &topic, false).await;
    posting.post(&topical("three")).await;
    assert_eq!(mentions(&mut bob.stream, &first).await, 1);
    assert_eq!(followed(&mut bob.stream).await, []);
    let unknown = v1::Topic {
        id: vec![9_u8; 16].into(),
        name: String::new(),
    };
    let refused = send(
        &mut bob.stream,
        Msg::SetTopicFollowed(v1::SetTopicFollowed {
            topic_id: unknown.id,
            followed: true,
        }),
    )
    .await;
    assert_eq!(error_text(&refused), "unknown topic");
}

#[tokio::test]
async fn losing_the_channel_hides_the_topic_and_stops_its_alerts() {
    let mut posting = Posting::new().await;
    posting.enroll("bob").await;
    let mut bob = posting.sign_in("bob").await;
    posting.post(&topical("one")).await;
    let topic = created(&mut bob.stream)
        .await
        .message
        .unwrap()
        .topic
        .unwrap();
    follow(&mut bob.stream, &topic, true).await;

    let hide = |deny: u64| {
        Msg::SetChannelOverride(v1::SetChannelOverride {
            channel_id: posting.webhook.channel_id.clone(),
            role_id: ss_server::db::EVERYONE_ROLE_ID.as_bytes().to_vec().into(),
            allow: 0,
            deny,
            ..Default::default()
        })
    };
    let view = ss_core::Permissions::VIEW_CHANNEL.bits();
    let (hidden, shown) = (hide(view), hide(0));
    send(&mut posting.owner, hidden).await;
    assert_eq!(followed(&mut bob.stream).await, []);
    let answer = follow(&mut bob.stream, &topic, true).await;
    assert!(matches!(answer, Some(Event::Error(_))), "{answer:?}");
    posting.post(&topical("while hidden")).await;

    send(&mut posting.owner, shown).await;
    assert_eq!(followed(&mut bob.stream).await.len(), 1);
    let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM message_followers")
        .fetch_one(&mut *posting.world.pool.write().await)
        .await
        .unwrap();
    assert_eq!(rows, 0);
}

#[tokio::test]
async fn a_manager_posts_a_group_early_and_a_revoke_drops_it() {
    let mut posting = Posting::new().await;
    posting.enroll("bob").await;
    let bob = posting.sign_in("bob").await;
    // Without a card or a line of its own.
    let photo = json!({
        "content": "IMG 1\nfrom Saturday",
        "group": {"name": "Saturday's trip", "count": "new photos", "wait": 1}
    });
    posting.post(&photo).await;
    let group = posting.waiting().await.remove(0);

    let (status, _) = posting.post_now(&bob.session, &group).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = posting.post_now("nobody", &group).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, answer) = posting.post_now(&posting.session, &group).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let message = created(&mut posting.owner).await.message.unwrap();
    assert_eq!(
        id_from_bytes(&message.id).unwrap().to_string(),
        answer["id"]
    );
    // One post: its own text, one line, and the group's name as the title.
    assert_eq!(message.content, "IMG 1\nfrom Saturday");
    assert_eq!(message.card[0].text.as_deref(), Some("Saturday's trip"));
    let together = message.group.unwrap();
    assert_eq!(
        (together.count, together.lines),
        (1, vec!["IMG 1".to_owned()])
    );
    let (status, _) = posting.post_now(&posting.session, &group).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let actions = audit_actions(&posting.world).await;
    assert!(actions.iter().any(|action| action == "webhook.post_now"));

    posting.post(&photo).await;
    let revoke = Msg::DeleteWebhook(v1::DeleteWebhook {
        webhook_id: posting.webhook.id.clone(),
    });
    send(&mut posting.owner, revoke).await;
    assert_eq!(posting.waiting().await, Vec::<Value>::new());
    assert_eq!(posting.history().await.len(), 1);
}

#[tokio::test]
async fn deleting_the_channel_drops_what_waits_for_it() {
    let mut posting = Posting::new().await;
    posting.post(&episode(1)).await;
    let delete = Msg::DeleteChannel(v1::DeleteChannel {
        channel_id: posting.webhook.channel_id.clone(),
    });
    send(&mut posting.owner, delete).await;
    assert_eq!(posting.waiting().await, Vec::<Value>::new());
}

#[tokio::test]
async fn a_test_goes_out_at_once_and_alerts_nobody() {
    let mut posting = Posting::new().await;
    let path = |action: &str| format!("/api/v1/webhooks/{}/{action}", posting.hook.id);
    let (preview, test) = (path("preview"), path("test"));
    let session = posting.session.clone();

    let (_, shown) = posting.call("POST", &preview, &session, &episode(3)).await;
    assert_eq!(shown["topic"], "The Last Ferry");
    assert_eq!(shown["group"]["lines"], json!(["3 · Episode"]));
    assert_eq!(posting.waiting().await, Vec::<Value>::new());

    posting.call("POST", &test, &session, &episode(3)).await;
    let sent = created(&mut posting.owner).await.message.unwrap();
    assert!(sent.test);
    assert_eq!(sent.group.unwrap().count, 1);
    follow(&mut posting.owner, &sent.topic.unwrap(), true).await;
    // The same ID again: a test doesn't use it up.
    let (status, _) = posting.call("POST", &test, &session, &episode(3)).await;
    assert_eq!(status, StatusCode::OK);
    let again = next(&mut posting.owner, |event| match event {
        Event::MessageCreated(created) => Some(created),
        _ => None,
    })
    .await;
    assert!(!again.followed);
    assert_eq!(posting.post(&episode(3)).await.0, StatusCode::ACCEPTED);
}

#[tokio::test]
async fn an_import_of_two_hundred_loses_nothing() {
    let posting = Posting::new().await;
    for number in 1..=200 {
        let (status, _) = posting.post(&episode(number)).await;
        assert_eq!(status, StatusCode::ACCEPTED, "{number}");
    }
    let group = posting.waiting().await.remove(0);
    assert_eq!(group["posts"], 200);
    posting.post_now(&posting.session, &group).await;
    let message = posting.history().await.remove(0);
    assert_eq!(message["group"]["count"], 200);
    assert_eq!(message["group"]["lines"].as_array().unwrap().len(), 20);
}

#[tokio::test]
async fn a_finished_group_waits_its_turn_when_the_webhook_posts_too_much() {
    let posting = Posting::new().await;
    posting.post(&episode(1)).await;
    for _ in 0..30 {
        let (status, _) = posting.post(&json!({"content": "tick"})).await;
        assert_eq!(status, StatusCode::OK);
    }
    let group = posting.waiting().await.remove(0);
    let (status, _) = posting.post_now(&posting.session, &group).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    sqlx::query("UPDATE waiting_groups SET post_at = 1")
        .execute(&mut *posting.world.pool.write().await)
        .await
        .unwrap();
    // Another group wakes the running server, which finds the first one due.
    let other = json!({"content": "x", "group": {"name": "Another"}});
    posting.post(&other).await;
    assert_eq!(posting.history().await.len(), 30);
    assert_eq!(posting.waiting().await.len(), 2);
    timeout(DEADLINE, async {
        while posting.waiting().await.len() == 2 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
    let history = posting.history().await;
    assert_eq!(history.len(), 31);
    assert_eq!(history[30]["group"]["count"], 1);
    assert_eq!(posting.waiting().await[0]["name"], "Another");
}
