//! Every HTTP route for a signed-in member answers a missing session, an
//! account that may not sign in, a failing database and a spent quota the
//! same way. `authorization_audit.rs` checks that no route has its own
//! sign-in check, so a new route belongs in [`ROUTES`] too.

mod common;

use std::sync::Arc;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{HeaderMap, Request, StatusCode, header},
};
use serde_json::{Value, json};
use ss_core::pairing;
use ss_server::{auth, connection::Server, db};
use tower::ServiceExt;

/// An id no row has.
const ID: &str = "01ARZ3NDEKTSV4RRFFQ69G5FAV";

/// What a route needs in its body before its handler runs.
#[derive(Clone, Copy)]
enum Input {
    Nothing,
    Json(&'static str),
    Form,
    Pairing,
}
use Input::{Form, Json, Nothing, Pairing};

/// Sets no server password: with one, a session without a live connection is
/// refused, and every route after this one would answer that.
const SETTINGS: &str = r#"{"name":"a","description":"","iconId":null,"publicIcon":false,
    "profileSync":false,"registrationMode":"open","serverPasswordRequired":false,
    "revision":"0"}"#;
const PASSWORD: &str = r#"{"name":"a","description":"","iconId":null,"publicIcon":false,
    "profileSync":false,"registrationMode":"open","serverPasswordRequired":true,
    "serverPassword":"correct horse","revision":"0"}"#;
const CLEANUP: &str = r#"{"kind":"cleanup","rule":{"kind":"selection","ids":[]}}"#;
const CONFIRMED: &str =
    r#"{"change":{"kind":"cleanup","rule":{"kind":"selection","ids":[]}},"token":"x"}"#;

/// Every member route. `{id}` stands for [`ID`].
const ROUTES: &[(&str, &str, Input)] = &[
    ("GET", "/api/v1/audit-log", Nothing),
    ("GET", "/api/v1/invites", Nothing),
    ("GET", "/api/v1/webhooks", Nothing),
    ("GET", "/api/v1/moderation/members", Nothing),
    ("GET", "/api/v1/moderation/bans", Nothing),
    ("GET", "/api/v1/moderation/devices?user={id}", Nothing),
    ("GET", "/api/v1/search?q=a", Nothing),
    ("GET", "/api/v1/recent-channels", Nothing),
    (
        "POST",
        "/api/v1/members/{id}/role-access",
        Json(r#"{"roles":[]}"#),
    ),
    ("GET", "/api/v1/channels/{id}/overrides", Nothing),
    ("GET", "/api/v1/channels/{id}/admins", Nothing),
    ("GET", "/api/v1/channels/{id}/room-access", Nothing),
    ("GET", "/api/v1/channels/{id}/messages", Nothing),
    ("GET", "/api/v1/channels/{id}/messages/around/{id}", Nothing),
    (
        "GET",
        "/api/v1/channels/{id}/messages/{id}/reaction-summaries?cursor=100.x",
        Nothing,
    ),
    ("POST", "/api/v1/messages/{id}/thumbnail", Nothing),
    ("GET", "/api/v1/messages/{id}/card/pictures/0", Nothing),
    ("GET", "/api/v1/me/photo", Nothing),
    ("GET", "/api/v1/me/text-stats?from=0&to=1", Nothing),
    ("POST", "/api/v1/me/photo", Nothing),
    ("POST", "/api/v1/attachments", Form),
    ("GET", "/api/v1/attachments/{id}/a.png", Nothing),
    ("POST", "/api/v1/emoji", Form),
    ("GET", "/api/v1/emoji/images/{id}", Nothing),
    ("POST", "/api/v1/gifs/search", Nothing),
    ("GET", "/api/v1/gifs/preview/abc", Nothing),
    ("GET", "/api/v1/gifs/media/abc", Nothing),
    ("GET", "/api/v1/me/profile-devices", Nothing),
    (
        "POST",
        "/api/v1/me/profile-devices/remove",
        Json(r#"{"key":null}"#),
    ),
    ("GET", "/api/v1/profile-sync/status", Nothing),
    ("GET", "/api/v1/profile-sync/copy", Nothing),
    ("PUT", "/api/v1/profile-sync/copy", Nothing),
    ("DELETE", "/api/v1/profile-sync/copy", Nothing),
    ("GET", "/api/v1/profile-sync/stats", Nothing),
    ("GET", "/api/v1/profile-sync/stats/part", Nothing),
    ("PUT", "/api/v1/profile-sync/stats/part", Nothing),
    ("DELETE", "/api/v1/profile-sync/stats/part", Nothing),
    ("POST", "/api/v1/pairing/owner", Pairing),
    ("GET", "/api/v1/server/settings", Nothing),
    ("PUT", "/api/v1/server/settings", Json(SETTINGS)),
    ("POST", "/api/v1/server/icon", Nothing),
    ("GET", "/api/v1/server/welcome", Nothing),
    (
        "PUT",
        "/api/v1/server/welcome",
        Json(r#"{"action":"reset","revision":"0"}"#),
    ),
    ("GET", "/api/v1/server/storage", Nothing),
    ("GET", "/api/v1/server/storage/period", Nothing),
    (
        "GET",
        "/api/v1/server/storage/files?sort=largest&offset=0&limit=1",
        Nothing,
    ),
    (
        "GET",
        "/api/v1/server/storage/breakdown?group=channel&offset=0&limit=1",
        Nothing,
    ),
    ("POST", "/api/v1/server/storage/review", Json(CLEANUP)),
    ("POST", "/api/v1/server/storage/apply", Json(CONFIRMED)),
    ("POST", "/api/v1/webhooks/{id}/preview", Nothing),
    ("POST", "/api/v1/webhooks/{id}/preview/pictures/0", Nothing),
    ("POST", "/api/v1/webhooks/{id}/test", Nothing),
    ("POST", "/api/v1/webhooks/{id}/groups/{id}/post", Nothing),
];

struct World {
    app: Router,
    pool: Arc<db::Pool>,
    bearer: String,
    _dir: tempfile::TempDir,
}

struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    text: String,
}

impl Reply {
    fn error(&self) -> String {
        let body: Value = serde_json::from_str(&self.text).unwrap_or_default();
        body["error"].as_str().unwrap_or_default().to_owned()
    }

    /// Whole seconds from `Retry-After`, or zero.
    fn wait(&self) -> u64 {
        self.headers
            .get(header::RETRY_AFTER)
            .and_then(|value| value.to_str().ok()?.parse().ok())
            .unwrap_or(0)
    }
}

impl World {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let pool = Arc::new(db::Pool::open(dir.path().join("test.db")).await.unwrap());
        let code = auth::ensure_owner_invite(&pool).await.unwrap().unwrap();
        let hello = common::member("ada", &code, "test");
        let bearer = common::enroll(&pool, common::NO_SERVER, &hello)
            .await
            .resume_token;
        let server = Arc::new(Server::open(Arc::clone(&pool)).await.unwrap());
        Self {
            app: server.public_routes(),
            pool,
            bearer: format!("Bearer {bearer}"),
            _dir: dir,
        }
    }

    async fn sql(&self, statement: &'static str) {
        sqlx::query(statement)
            .execute(&mut *self.pool.write().await)
            .await
            .unwrap();
    }

    async fn send(&self, route: (&str, &str, Input), authorization: Option<&str>) -> Reply {
        let (method, path, input) = route;
        let (kind, body) = match input {
            Nothing => ("application/octet-stream", String::new()),
            Json(body) => ("application/json", body.to_owned()),
            Form => (
                "multipart/form-data; boundary=x",
                "--x\r\ncontent-disposition: form-data; name=\"name\"\r\n\r\nwave\r\n--x--\r\n"
                    .to_owned(),
            ),
            Pairing => (
                "application/json",
                serde_json::to_string(&pairing::Request {
                    slot: [1; 32],
                    action: pairing::Owner::Inspect,
                })
                .unwrap(),
            ),
        };
        let mut request = Request::builder()
            .method(method)
            .uri(path.replace("{id}", ID))
            .header(header::CONTENT_TYPE, kind);
        if let Some(value) = authorization {
            request = request.header(header::AUTHORIZATION, value);
        }
        let response = self
            .app
            .clone()
            .oneshot(request.body(Body::from(body)).unwrap())
            .await
            .unwrap();
        let (parts, body) = response.into_parts();
        let bytes = to_bytes(body, 1024 * 1024).await.unwrap();
        Reply {
            status: parts.status,
            headers: parts.headers,
            text: String::from_utf8_lossy(&bytes).into_owned(),
        }
    }

    /// Sends every route and lists those that do not answer `status` with a
    /// JSON `error` that `accept` takes.
    async fn expect(
        &self,
        authorization: Option<&str>,
        status: StatusCode,
        accept: impl Fn(&str) -> bool,
    ) {
        let mut wrong = Vec::new();
        for &route in ROUTES {
            let reply = self.send(route, authorization).await;
            if reply.status != status || !accept(&reply.error()) {
                let (method, path, _) = route;
                wrong.push(format!("{method} {path}: {} {}", reply.status, reply.text));
            }
        }
        assert!(wrong.is_empty(), "want {status}:\n  {}", wrong.join("\n  "));
    }
}

#[tokio::test]
async fn every_member_route_refuses_a_caller_without_a_live_session() {
    let world = World::new().await;
    for authorization in [
        None,
        Some("Bearer "),
        Some("Bearer unknown"),
        Some("Bot unknown"),
    ] {
        let refused = StatusCode::UNAUTHORIZED;
        world
            .expect(authorization, refused, |error| !error.is_empty())
            .await;
    }
    // The same session passes the check until its account is disabled.
    for &route in ROUTES {
        let reply = world.send(route, Some(&world.bearer)).await;
        assert_ne!(reply.status, StatusCode::UNAUTHORIZED, "{}", route.1);
    }
    world.sql("UPDATE users SET disabled_at = 1").await;
    world
        .expect(Some(&world.bearer), StatusCode::UNAUTHORIZED, |error| {
            !error.is_empty()
        })
        .await;
}

#[tokio::test]
async fn a_database_failure_is_a_server_error_on_every_member_route() {
    let world = World::new().await;
    // The session lookup fails, then the account lookup after it.
    for (fail, repair) in [
        (
            "ALTER TABLE sessions RENAME TO sessions_gone",
            "ALTER TABLE sessions_gone RENAME TO sessions",
        ),
        (
            "ALTER TABLE bans RENAME TO bans_gone",
            "ALTER TABLE bans_gone RENAME TO bans",
        ),
    ] {
        world.sql(fail).await;
        world
            .expect(
                Some(&world.bearer),
                StatusCode::INTERNAL_SERVER_ERROR,
                // Nothing about the database reaches the caller.
                |error| error == "internal error",
            )
            .await;
        world.sql(repair).await;
    }
}

#[tokio::test]
async fn a_spent_gif_quota_says_when_to_retry() {
    let world = World::new().await;
    for (route, burst) in [
        (("POST", "/api/v1/gifs/search", Nothing), 6),
        (("GET", "/api/v1/gifs/preview/abc", Nothing), 24),
    ] {
        let mut limited = None;
        for _ in 0..burst * 4 {
            let reply = world.send(route, Some(&world.bearer)).await;
            if reply.status == StatusCode::TOO_MANY_REQUESTS {
                limited = Some(reply);
                break;
            }
            // No key is configured, and only a member learns that.
            assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
        }
        let limited = limited.expect("the quota is spent");
        assert_eq!(limited.wait(), 1);
        assert_eq!(limited.error(), "rate limited");
    }
}

#[tokio::test]
async fn a_busy_password_service_says_when_to_retry() {
    let world = World::new().await;
    // Two passwords are hashed at once. The rest are turned away.
    let save = || {
        world.send(
            ("PUT", "/api/v1/server/settings", Json(PASSWORD)),
            Some(&world.bearer),
        )
    };
    let replies = tokio::join!(save(), save(), save(), save(), save(), save());
    let replies = [
        replies.0, replies.1, replies.2, replies.3, replies.4, replies.5,
    ];
    let limited: Vec<_> = replies
        .iter()
        .filter(|reply| reply.status == StatusCode::TOO_MANY_REQUESTS)
        .collect();
    assert!(!limited.is_empty(), "no save was turned away");
    for reply in limited {
        assert_eq!(reply.wait(), 1);
        assert_eq!(
            serde_json::from_str::<Value>(&reply.text).unwrap(),
            json!({ "error": "rate limited" })
        );
    }
}
