//! Cards in webhook posts, and what a refused post is told.

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use serde_json::{Value, json};
use ss_proto::{
    v1::{self, client_envelope::Msg},
    validate::id_from_bytes,
};
use tower::ServiceExt;

use super::{
    Hook, World, ack_webhook, command, common, hello, next_message, post, register_owner,
    text_named,
};

struct Posting {
    world: World,
    owner: common::Stream,
    session: String,
    channel: String,
    webhook: v1::Webhook,
    hook: Hook,
    _connection: ss_net::Connection,
}

impl Posting {
    async fn new() -> Self {
        let world = World::new().await;
        let (connection, mut owner) = world.connect().await;
        let welcome = hello(&mut owner, register_owner(&world, "ada").await).await;
        let channel = text_named(welcome.snapshot.as_ref().unwrap(), "general");
        let create = Msg::CreateWebhook(v1::CreateWebhook {
            channel_id: channel.clone(),
            name: "news".into(),
        });
        let webhook = ack_webhook(&command(&mut owner, 2, create).await);
        Self {
            session: welcome.resume_token,
            channel: id_from_bytes(&channel).unwrap().to_string(),
            hook: Hook {
                id: id_from_bytes(&webhook.id).unwrap().to_string(),
                token: webhook.token.clone().unwrap(),
            },
            world,
            owner,
            webhook,
            _connection: connection,
        }
    }

    async fn post(&self, body: &Value) -> (StatusCode, Value) {
        post(&self.world, &self.hook, body).await
    }

    /// The whole channel, as the desktop app reads it.
    async fn history(&self) -> Vec<Value> {
        let path = format!("/api/v1/channels/{}/messages", self.channel);
        let (status, body) = self.get(&path).await;
        assert_eq!(status, StatusCode::OK);
        serde_json::from_slice(&body).unwrap()
    }

    async fn get(&self, path: &str) -> (StatusCode, Vec<u8>) {
        let request = Request::builder()
            .uri(path)
            .header("authorization", format!("Bearer {}", self.session))
            .body(Body::empty())
            .unwrap();
        let response = self
            .world
            .server
            .public_routes()
            .oneshot(request)
            .await
            .unwrap();
        let status = response.status();
        let body = axum::body::to_bytes(response.into_body(), 1024 * 1024)
            .await
            .unwrap();
        (status, body.to_vec())
    }
}

fn film() -> Value {
    json!([
        {"row": [
            {"picture": "https://films.example/ferry.jpg", "alt": "Poster for The Last Ferry", "as": "poster"},
            {"column": [
                {"text": "The Last Ferry", "as": "title"},
                {"text": "Season 2", "as": "note"},
                {"button": "Open", "link": "https://films.example/ferry"}
            ]}
        ]},
        {"text": "The harbour has **closed**."}
    ])
}

#[tokio::test]
async fn a_card_is_the_same_live_and_in_history() {
    let mut posting = Posting::new().await;
    let body = json!({
        "content": "Season 2 is ready: https://films.example/ferry",
        "username": "Jellyfin",
        "card": film()
    });
    let (status, answer) = posting.post(&body).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert!(answer.get("changes").is_none(), "{answer}");

    let live = next_message(&mut posting.owner).await;
    assert_eq!(live.content, body["content"].as_str().unwrap());
    assert_eq!(live.webhook_name.as_deref(), Some("Jellyfin"));
    assert_eq!(serde_json::to_value(&live.card).unwrap(), film());
    let history = posting.history().await;
    assert_eq!(history[0]["card"], film());
    assert_eq!(history[0]["content"], body["content"]);

    // A post without one says nothing about cards.
    posting.post(&json!({"content": "plain"})).await;
    assert!(posting.history().await[1].get("card").is_none());

    // Revoking the webhook stops posts and leaves its cards.
    let revoke = Msg::DeleteWebhook(v1::DeleteWebhook {
        webhook_id: posting.webhook.id.clone(),
    });
    command(&mut posting.owner, 3, revoke).await;
    assert_eq!(posting.post(&body).await.0, StatusCode::NOT_FOUND);
    let history = posting.history().await;
    assert_eq!(history.len(), 2);
    assert_eq!(history[0]["card"], film());
}

#[tokio::test]
async fn only_the_checked_card_is_kept_and_the_answer_says_what_changed() {
    let mut posting = Posting::new().await;
    let (status, answer) = posting
        .post(&json!({"content": "x", "card": [
            {"text": "a"},
            {"text": ""},
            {"poll": ["secret"], "fallback": "Reply with your pick"},
            {"text": "x".repeat(3000)}
        ]}))
        .await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(
        answer["changes"],
        json!([
            {"at": "card[1]", "change": "left out, empty"},
            {"at": "card[2]", "change": "replaced by its fallback"},
            {"at": "card[3]", "change": "shortened"}
        ])
    );
    let card = next_message(&mut posting.owner).await.card;
    assert_eq!(card.len(), 3);
    assert_eq!(card[1].text.as_deref(), Some("Reply with your pick"));
    assert!(!posting.history().await[0].to_string().contains("secret"));

    // Nothing left: an ordinary post.
    let (status, answer) = posting
        .post(&json!({"content": "film", "card": [{"text": null}]}))
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(answer["changes"][0]["change"], "left out, empty");
    let plain = next_message(&mut posting.owner).await;
    assert_eq!((plain.content.as_str(), plain.card.len()), ("film", 0));
}

#[tokio::test]
async fn a_refused_post_says_what_to_fix_and_posts_nothing() {
    let posting = Posting::new().await;
    let long = "x".repeat(2001);
    let cases = [
        (json!({"content": " "}), "content: is empty"),
        (json!({}), "content: is empty"),
        (json!({"content": 5}), "content: must be text"),
        (
            json!({"content": long}),
            "content: has 2001 characters. It can have 2000",
        ),
        (
            json!({"embeds": [{"title": long}]}),
            "embeds: makes a text of 2001 characters. A post can have 2000",
        ),
        (
            json!({"content": "x", "username": "n".repeat(81)}),
            "username: must be at most 80 characters",
        ),
        (json!([]), "body: must be a JSON object"),
        (
            json!({"card": [{"text": "a"}]}),
            "content: is required next to a card",
        ),
        (
            json!({"content": "x", "card": [{"text": "a"}], "embeds": [{"title": "b"}]}),
            "embeds: can't be used together with card",
        ),
        (
            json!({"content": "x", "card": [{"button": "Go", "link": "http://a.example"}]}),
            "card[0].link: must start with https://",
        ),
    ];
    for (body, expected) in cases {
        let (status, answer) = posting.post(&body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{answer}");
        assert_eq!(answer["error"], expected);
        assert_eq!(answer["problems"].as_array().unwrap().len(), 1, "{answer}");
    }

    // All of them at once, wherever they are.
    let (_, answer) = posting
        .post(&json!({"username": "n".repeat(81), "card": [{"titel": "x"}, {"text": 5}]}))
        .await;
    let at: Vec<&str> = answer["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|problem| problem["at"].as_str().unwrap())
        .collect();
    assert_eq!(at, ["username", "content", "card[0]", "card[1].text"]);
    assert_eq!(posting.history().await.len(), 0);
}

#[tokio::test]
async fn broken_json_says_where_and_a_wrong_address_says_nothing() {
    let posting = Posting::new().await;
    let send = async |token: &str, body: &'static str| {
        let request = Request::builder()
            .method("POST")
            .uri(format!("/api/v1/webhooks/{}/{token}", posting.hook.id))
            .header("content-type", "application/json")
            .body(Body::from(body))
            .unwrap();
        let response = posting
            .world
            .server
            .webhook_routes()
            .oneshot(request)
            .await
            .unwrap();
        let status = response.status();
        let body = axum::body::to_bytes(response.into_body(), 64 * 1024)
            .await
            .unwrap();
        (status, serde_json::from_slice::<Value>(&body).unwrap())
    };
    let broken = "{\n  \"content\": \"a\"\n  \"username\": \"b\"\n}";
    let (status, answer) = send(&posting.hook.token, broken).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let error = answer["error"].as_str().unwrap();
    assert!(
        error.starts_with("body: is not valid JSON") && error.contains("line 3"),
        "{error}"
    );
    for body in [broken, "{}", r#"{"content": "x", "card": [{}]}"#] {
        let (status, answer) = send("not-the-token", body).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(answer, json!({"error": "not found"}));
    }
}

#[tokio::test]
async fn a_picture_is_asked_for_by_its_place_only() {
    let posting = Posting::new().await;
    let (_, answer) = posting.post(&json!({"content": "x", "card": film()})).await;
    let pictures = format!(
        "/api/v1/messages/{}/card/pictures",
        answer["id"].as_str().unwrap()
    );
    // `films.example` doesn't exist, and there is no second picture.
    for (place, expected) in [
        ("0", StatusCode::NOT_FOUND),
        ("1", StatusCode::NOT_FOUND),
        ("first", StatusCode::BAD_REQUEST),
        ("-1", StatusCode::BAD_REQUEST),
    ] {
        assert_eq!(
            posting.get(&format!("{pictures}/{place}")).await.0,
            expected
        );
    }
    let anonymous = Request::builder()
        .uri(format!("{pictures}/0"))
        .body(Body::empty())
        .unwrap();
    let routes = posting.world.server.public_routes();
    let status = routes.oneshot(anonymous).await.unwrap().status();
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}
