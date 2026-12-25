//! Message reactions (#79, T-123): adding and removing, the events and who
//! receives them, permissions and overrides, both limits and their
//! ceilings, emoji validation, custom emoji, members who leave, message
//! deletion, the who-reacted list, history and search, the history page
//! budget, the rate limit, concurrency and bots.

mod common;

use std::{sync::Arc, time::Duration};

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use base64::Engine;
use bytes::Bytes;
use futures::StreamExt;
use serde_json::Value;
use ss_core::{Id, Permissions};
use ss_net::{
    client,
    pins::{MemoryPinStore, PinStore, ServerId},
    server::Endpoint,
    tls,
};
use ss_proto::{
    v1::{self, client_envelope::Msg, reaction_emoji::Kind, server_envelope::Msg as Event},
    validate::{id_from_bytes, id_to_bytes},
};
use ss_server::{
    auth,
    connection::Server,
    db::{self, EVERYONE_ROLE_ID, NewInvite, NewMessage, invites, messages},
    handlers::{bots::create_account, delete_account},
    perms::PermissionService,
    snapshot,
    storage::UploadPolicy,
};
use tokio::time::timeout;
use tower::ServiceExt;

const DEADLINE: Duration = Duration::from_secs(5);
const BOUNDARY: &str = "reaction-test-boundary-41c9";

struct World {
    endpoint: Endpoint,
    port: u16,
    pins: Arc<MemoryPinStore>,
    task: tokio::task::JoinHandle<()>,
    server: Arc<Server>,
    pool: Arc<db::Pool>,
    code: String,
    _dir: tempfile::TempDir,
}

struct Account {
    id: Id,
    login: v1::Hello,
    bearer: String,
}

struct Session {
    _connection: ss_net::Connection,
    stream: common::Stream,
    next: u32,
    welcome: v1::Welcome,
    /// Frames that arrived while a command waited for its reply.
    held: std::collections::VecDeque<v1::ServerEnvelope>,
}

impl World {
    async fn new() -> Self {
        Self::with_policy(UploadPolicy::default()).await
    }

    async fn with_policy(policy: UploadPolicy) -> Self {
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
        pins.set(
            &ServerId::new("127.0.0.1", endpoint.local_addr().unwrap().port()).unwrap(),
            fingerprint,
        )
        .unwrap();
        let server = Arc::new(Server::open_with(Arc::clone(&pool), policy).await.unwrap());
        let task = tokio::spawn(Arc::clone(&server).run(endpoint.clone()));
        Self {
            port: endpoint.local_addr().unwrap().port(),
            endpoint,
            pins,
            task,
            server,
            pool,
            code,
            _dir: dir,
        }
    }

    async fn owner(&self, username: &str) -> Account {
        let registered = common::enroll(
            &self.pool,
            self.port,
            &common::member(username, &self.code, "test"),
        )
        .await;
        Account {
            id: registered.user.id,
            login: common::member(username, "", "desk"),
            bearer: registered.resume_token,
        }
    }

    async fn member(&self, owner: &Account, username: &str) -> Account {
        let mut conn = self.pool.write().await;
        invites::insert(
            &mut conn,
            NewInvite {
                id: Id::generate(),
                code: username.into(),
                created_by: owner.id,
                max_uses: Some(1),
                expires_at: None,
            },
        )
        .await
        .unwrap();
        drop(conn);
        let registered = common::enroll(
            &self.pool,
            self.port,
            &common::member(username, username, "test"),
        )
        .await;
        Account {
            id: registered.user.id,
            login: common::member(username, "", "desk"),
            bearer: registered.resume_token,
        }
    }

    async fn sign_in(&self, account: &Account) -> Session {
        let mut connection = timeout(
            DEADLINE,
            client::connect("127.0.0.1", self.port, self.pins.clone()),
        )
        .await
        .unwrap()
        .unwrap();
        let stream = common::Stream::open(&mut connection).await;
        let mut session = Session {
            _connection: connection,
            stream,
            next: 1,
            welcome: v1::Welcome::default(),
            held: std::collections::VecDeque::new(),
        };
        let hello = session.stream.signed(account.login.clone());
        match session.command(Msg::Hello(hello)).await.msg {
            Some(Event::Welcome(welcome)) => session.welcome = welcome,
            other => panic!("expected Welcome, got {other:?}"),
        }
        session
    }

    async fn request(&self, request: Request<Body>) -> (StatusCode, axum::http::HeaderMap, Bytes) {
        let response = self.server.public_routes().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let body = axum::body::to_bytes(response.into_body(), 8 * 1024 * 1024)
            .await
            .unwrap();
        (status, headers, body)
    }

    /// A history page as `account` reads it.
    async fn history(&self, account: &Account, channel: Id, query: &str) -> Vec<Value> {
        let (status, _, body) = self.history_raw(account, channel, query).await;
        assert_eq!(status, StatusCode::OK);
        serde_json::from_slice(&body).unwrap()
    }

    async fn history_raw(
        &self,
        account: &Account,
        channel: Id,
        query: &str,
    ) -> (StatusCode, axum::http::HeaderMap, Bytes) {
        self.request(
            Request::builder()
                .uri(format!("/api/v1/channels/{channel}/messages{query}"))
                .header(header::AUTHORIZATION, format!("Bearer {}", account.bearer))
                .body(Body::empty())
                .unwrap(),
        )
        .await
    }

    /// One message's `reactions` from a history page, as
    /// `(emoji, count, me)`; custom emoji as `:name:`.
    async fn reactions(
        &self,
        account: &Account,
        channel: Id,
        message: Id,
    ) -> Vec<(String, u64, bool)> {
        let page = self.history(account, channel, "?limit=100").await;
        let wanted = b64(message);
        let row = page
            .iter()
            .find(|row| row["id"] == wanted.as_str())
            .expect("the message is in the page");
        summaries(&row["reactions"])
    }

    async fn rows(&self) -> i64 {
        let mut conn = self.pool.write().await;
        sqlx::query_scalar("SELECT COUNT(*) FROM message_reactions")
            .fetch_one(&mut *conn)
            .await
            .unwrap()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        self.endpoint.close(0, b"test ended");
        self.task.abort();
    }
}

impl Session {
    async fn command(&mut self, msg: Msg) -> v1::ServerEnvelope {
        let request_id = self.next;
        self.next += 1;
        self.stream
            .send(&v1::ClientEnvelope {
                request_id,
                msg: Some(msg),
            })
            .await
            .unwrap();
        loop {
            let frame = timeout(DEADLINE, self.stream.recv())
                .await
                .unwrap()
                .unwrap();
            if frame.request_id == request_id {
                return frame;
            }
            self.held.push_back(frame);
        }
    }

    async fn ack(&mut self, msg: Msg) -> v1::ack::Result {
        match self.command(msg).await.msg {
            Some(Event::Ack(ack)) => ack.result.expect("an ack result"),
            other => panic!("expected Ack, got {other:?}"),
        }
    }

    async fn refused(&mut self, msg: Msg) -> v1::Error {
        match self.command(msg).await.msg {
            Some(Event::Error(error)) => error,
            other => panic!("expected Error, got {other:?}"),
        }
    }

    /// The next reaction event, skipping every other frame.
    async fn reaction(&mut self) -> Event {
        loop {
            let frame = match self.held.pop_front() {
                Some(frame) => frame,
                None => timeout(DEADLINE, self.stream.recv())
                    .await
                    .expect("no reaction event in time")
                    .unwrap(),
            };
            if let Some(event @ (Event::ReactionAdded(_) | Event::ReactionRemoved(_))) = frame.msg {
                return event;
            }
        }
    }

    fn general(&self) -> Id {
        let snapshot = self.welcome.snapshot.as_ref().unwrap();
        let channel = snapshot
            .channels
            .iter()
            .find(|channel| channel.kind == i32::from(v1::ChannelKind::Text))
            .expect("a text channel");
        id_from_bytes(&channel.id).unwrap()
    }

    async fn send(&mut self, channel: Id, content: &str) -> Id {
        match self
            .ack(Msg::SendMessage(v1::SendMessage {
                channel_id: id_to_bytes(channel),
                content: content.into(),
                ..Default::default()
            }))
            .await
        {
            v1::ack::Result::MessageId(id) => id_from_bytes(&id).unwrap(),
            other => panic!("expected a message id, got {other:?}"),
        }
    }

    async fn add(&mut self, message: Id, emoji: v1::ReactionEmoji) -> v1::ServerEnvelope {
        self.command(Msg::AddReaction(v1::AddReaction {
            message_id: id_to_bytes(message),
            emoji: Some(emoji),
        }))
        .await
    }

    async fn remove(&mut self, message: Id, emoji: v1::ReactionEmoji) -> v1::ServerEnvelope {
        self.command(Msg::RemoveReaction(v1::RemoveReaction {
            message_id: id_to_bytes(message),
            emoji: Some(emoji),
        }))
        .await
    }

    async fn set_everyone(&mut self, permissions: Permissions) {
        self.ack(Msg::UpdateRole(v1::UpdateRole {
            role_id: id_to_bytes(EVERYONE_ROLE_ID),
            permissions: Some(permissions.bits()),
            ..Default::default()
        }))
        .await;
    }

    async fn limits(&mut self, msg: Msg) -> v1::ReactionSettings {
        match self.ack(msg).await {
            v1::ack::Result::ReactionLimits(settings) => settings,
            other => panic!("expected reaction limits, got {other:?}"),
        }
    }
}

fn unicode(text: &str) -> v1::ReactionEmoji {
    v1::ReactionEmoji {
        kind: Some(Kind::Unicode(text.into())),
    }
}

fn custom(name: &str) -> v1::ReactionEmoji {
    v1::ReactionEmoji {
        kind: Some(Kind::Custom(name.into())),
    }
}

fn b64(id: Id) -> String {
    base64::engine::general_purpose::STANDARD.encode(id.as_bytes())
}

fn summaries(value: &Value) -> Vec<(String, u64, bool)> {
    value
        .as_array()
        .map(|list| {
            list.iter()
                .map(|summary| {
                    let emoji = &summary["emoji"];
                    let text = emoji["unicode"].as_str().map_or_else(
                        || format!(":{}:", emoji["customId"]["name"].as_str().unwrap()),
                        str::to_owned,
                    );
                    (
                        text,
                        summary["count"].as_u64().unwrap(),
                        summary["me"].as_bool().unwrap_or(false),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

fn acked(frame: &v1::ServerEnvelope) {
    assert!(
        matches!(frame.msg, Some(Event::Ack(_))),
        "expected Ack, got {frame:?}"
    );
}

fn error_code(frame: &v1::ServerEnvelope) -> v1::ErrorCode {
    match &frame.msg {
        Some(Event::Error(error)) => v1::ErrorCode::try_from(error.code).unwrap(),
        other => panic!("expected Error, got {other:?}"),
    }
}

/// `(user, emoji, count, added)` of a reaction event.
fn parts(event: &Event) -> (Id, Kind, u32, bool) {
    let (user, emoji, count, added) = match event {
        Event::ReactionAdded(added) => (&added.user_id, &added.emoji, added.count, true),
        Event::ReactionRemoved(removed) => (&removed.user_id, &removed.emoji, removed.count, false),
        other => panic!("not a reaction event: {other:?}"),
    };
    (
        id_from_bytes(user).unwrap(),
        emoji.clone().unwrap().kind.unwrap(),
        count,
        added,
    )
}

fn png(seed: u8) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, 32, 32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[seed; 32 * 32 * 4]).unwrap();
    }
    out
}

/// Adds custom emoji `name` as `account` over `POST /api/v1/emoji`.
async fn add_custom(world: &World, account: &Account, name: &str, seed: u8) {
    let mut body = Vec::new();
    for (field, data, file) in [
        ("name", name.as_bytes().to_vec(), ""),
        (
            "file",
            png(seed),
            "; filename=\"emoji\"\r\nContent-Type: application/octet-stream",
        ),
    ] {
        body.extend(
            format!(
                "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{field}\"{file}\r\n\r\n"
            )
            .into_bytes(),
        );
        body.extend(data);
        body.extend(b"\r\n");
    }
    body.extend(format!("--{BOUNDARY}--\r\n").into_bytes());
    let (status, _, reply) = world
        .request(
            Request::builder()
                .method("POST")
                .uri("/api/v1/emoji")
                .header(header::AUTHORIZATION, format!("Bearer {}", account.bearer))
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={BOUNDARY}"),
                )
                .body(Body::from(body))
                .unwrap(),
        )
        .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "{}",
        String::from_utf8_lossy(&reply)
    );
}

#[tokio::test]
#[allow(
    clippy::too_many_lines,
    reason = "one message's reactions, step by step"
)]
async fn reactions_are_added_counted_and_removed_with_events_to_every_viewer() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let bea = world.member(&ada, "bea").await;
    let mut ada_session = world.sign_in(&ada).await;
    let mut bea_session = world.sign_in(&bea).await;
    let features = &bea_session.welcome.server_info.as_ref().unwrap().features;
    assert!(features.iter().any(|feature| feature == "reactions"));
    let general = ada_session.general();
    let message = ada_session.send(general, "hello").await;

    acked(&bea_session.add(message, unicode("👍")).await);
    // Every viewer hears it, the member who reacted included, with the count.
    for session in [&mut ada_session, &mut bea_session] {
        let event = session.reaction().await;
        let Event::ReactionAdded(added) = &event else {
            panic!("{event:?}")
        };
        assert_eq!(added.message_id, id_to_bytes(message));
        assert_eq!(added.channel_id, id_to_bytes(general));
        assert_eq!(parts(&event), (bea.id, Kind::Unicode("👍".into()), 1, true));
    }
    // A repeated add is a no-op: an ack and no event.
    acked(&bea_session.add(message, unicode("👍")).await);
    // Typed without U+FE0F, the heart is the catalog's, sent as it spells it.
    // (A pause, so the two emoji were first added in different milliseconds.)
    tokio::time::sleep(Duration::from_millis(5)).await;
    acked(&ada_session.add(message, unicode("\u{2764}")).await);
    acked(&ada_session.add(message, unicode("👍")).await);
    let next = bea_session.reaction().await;
    assert_eq!(
        parts(&next),
        (ada.id, Kind::Unicode("\u{2764}\u{FE0F}".into()), 1, true),
        "the repeated add sent no event"
    );
    assert_eq!(
        parts(&bea_session.reaction().await),
        (ada.id, Kind::Unicode("👍".into()), 2, true)
    );
    // Ada hears her own two, in the same order.
    for expected in ["\u{2764}\u{FE0F}", "👍"] {
        assert_eq!(
            parts(&ada_session.reaction().await).1,
            Kind::Unicode(expected.into())
        );
    }
    // The same heart typed with the selector is the same reaction.
    acked(&ada_session.add(message, unicode("\u{2764}\u{FE0F}")).await);
    assert_eq!(world.rows().await, 3);

    // History: per emoji, ordered by first added, with `me` per reader.
    assert_eq!(
        world.reactions(&bea, general, message).await,
        [
            ("👍".to_owned(), 2, true),
            ("\u{2764}\u{FE0F}".to_owned(), 1, false)
        ]
    );
    assert_eq!(
        world.reactions(&ada, general, message).await,
        [
            ("👍".to_owned(), 2, true),
            ("\u{2764}\u{FE0F}".to_owned(), 1, true)
        ]
    );
    // A reaction does not edit the message.
    let page = world.history(&ada, general, "").await;
    assert!(page.iter().all(|row| row.get("editedAt").is_none()));

    acked(&bea_session.remove(message, unicode("👍")).await);
    assert_eq!(
        parts(&ada_session.reaction().await),
        (bea.id, Kind::Unicode("👍".into()), 1, false)
    );
    assert_eq!(
        parts(&bea_session.reaction().await),
        (bea.id, Kind::Unicode("👍".into()), 1, false)
    );
    // Removing a reaction you do not have is a no-op too.
    acked(&bea_session.remove(message, unicode("👍")).await);
    acked(
        &ada_session
            .remove(message, unicode("\u{2764}\u{FE0F}"))
            .await,
    );
    assert_eq!(
        parts(&bea_session.reaction().await),
        (ada.id, Kind::Unicode("\u{2764}\u{FE0F}".into()), 0, false)
    );
    assert_eq!(
        world.reactions(&bea, general, message).await,
        [("👍".to_owned(), 1, false)]
    );

    // Search hits carry the reactions too.
    let (status, _, body) = world
        .request(
            Request::builder()
                .uri("/api/v1/search?q=hello")
                .header(header::AUTHORIZATION, format!("Bearer {}", ada.bearer))
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let hits: Vec<Value> = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        summaries(&hits[0]["reactions"]),
        [("👍".to_owned(), 1, true)]
    );
}

#[tokio::test]
async fn adding_needs_add_reactions_and_the_message_in_view_and_removing_your_own_does_not() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let bea = world.member(&ada, "bea").await;
    let mut ada_session = world.sign_in(&ada).await;
    let mut bea_session = world.sign_in(&bea).await;
    let general = ada_session.general();
    let message = ada_session.send(general, "hello").await;
    acked(&bea_session.add(message, unicode("👍")).await);

    // A fresh server grants ADD_REACTIONS to @everyone.
    let everyone = Permissions::EVERYONE;
    assert!(everyone.contains(Permissions::ADD_REACTIONS));
    ada_session
        .set_everyone(everyone.difference(Permissions::ADD_REACTIONS))
        .await;
    assert_eq!(
        error_code(&bea_session.add(message, unicode("🎉")).await),
        v1::ErrorCode::Forbidden
    );
    // Taking your own back needs no ADD_REACTIONS.
    acked(&bea_session.remove(message, unicode("👍")).await);
    assert_eq!(world.rows().await, 0);

    // An announcement channel: no sending for @everyone, but reacting.
    ada_session.set_everyone(everyone).await;
    let deny_send = Msg::SetChannelOverride(v1::SetChannelOverride {
        expected: None,
        channel_id: id_to_bytes(general),
        role_id: id_to_bytes(EVERYONE_ROLE_ID),
        allow: Permissions::ADD_REACTIONS.bits(),
        deny: Permissions::SEND_MESSAGES.bits(),
    });
    ada_session.ack(deny_send).await;
    ada_session
        .set_everyone(everyone.difference(Permissions::ADD_REACTIONS))
        .await;
    let refused = bea_session
        .refused(Msg::SendMessage(v1::SendMessage {
            channel_id: id_to_bytes(general),
            content: "no".into(),
            ..Default::default()
        }))
        .await;
    assert_eq!(refused.code, i32::from(v1::ErrorCode::Forbidden));
    acked(&bea_session.add(message, unicode("🎉")).await);

    // A channel bea cannot see: the message is not found, either way.
    ada_session
        .ack(Msg::SetChannelOverride(v1::SetChannelOverride {
            expected: None,
            channel_id: id_to_bytes(general),
            role_id: id_to_bytes(EVERYONE_ROLE_ID),
            allow: 0,
            deny: Permissions::VIEW_CHANNEL.bits(),
        }))
        .await;
    for frame in [
        bea_session.add(message, unicode("🔥")).await,
        bea_session.remove(message, unicode("🎉")).await,
    ] {
        assert_eq!(error_code(&frame), v1::ErrorCode::NotFound);
    }
    let listed = bea_session
        .refused(Msg::ListReactions(v1::ListReactions {
            message_id: id_to_bytes(message),
            emoji: Some(unicode("🎉")),
            ..Default::default()
        }))
        .await;
    assert_eq!(listed.code, i32::from(v1::ErrorCode::NotFound));
    // An unknown message is not found.
    assert_eq!(
        error_code(&ada_session.add(Id::generate(), unicode("🔥")).await),
        v1::ErrorCode::NotFound
    );
}

#[tokio::test]
async fn nobody_removes_another_members_reaction_whatever_their_permissions() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let bea = world.member(&ada, "bea").await;
    let mut ada_session = world.sign_in(&ada).await;
    let mut bea_session = world.sign_in(&bea).await;
    let general = ada_session.general();
    let message = ada_session.send(general, "hello").await;
    acked(&bea_session.add(message, unicode("👍")).await);
    // Ada is an administrator (MANAGE_MESSAGES and every other bit); her
    // removal names only her own reaction, which she does not have.
    acked(&ada_session.remove(message, unicode("👍")).await);
    assert_eq!(
        world.reactions(&ada, general, message).await,
        [("👍".to_owned(), 1, false)]
    );
    // The command has no field naming another member at all; deleting the
    // message is how a moderator clears reactions.
    ada_session
        .ack(Msg::DeleteMessage(v1::DeleteMessage {
            message_id: id_to_bytes(message),
        }))
        .await;
    assert_eq!(world.rows().await, 0);
}

#[tokio::test]
#[allow(clippy::too_many_lines, reason = "both limits and their interplay")]
async fn both_limits_refuse_with_their_own_codes_and_lowering_keeps_reactions() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let bea = world.member(&ada, "bea").await;
    let cy = world.member(&ada, "cyd").await;
    let mut ada_session = world.sign_in(&ada).await;
    let mut bea_session = world.sign_in(&bea).await;
    let mut cy_session = world.sign_in(&cy).await;
    let general = ada_session.general();
    let message = ada_session.send(general, "hello").await;
    let initial = ada_session
        .limits(Msg::SetReactionLimits(v1::SetReactionLimits {
            expected_revision: "0".into(),
            emoji_per_message: Some(3),
            per_member: Some(2),
        }))
        .await;

    // Per member: two, then the member limit.
    acked(&bea_session.add(message, unicode("👍")).await);
    acked(&bea_session.add(message, unicode("😄")).await);
    let third = bea_session.add(message, unicode("🎉")).await;
    assert_eq!(error_code(&third), v1::ErrorCode::MemberReactionLimit);
    // A repeat of one she has is still a no-op, not a refusal.
    acked(&bea_session.add(message, unicode("👍")).await);

    // Per message: a third emoji, then the message limit for a new one...
    acked(&cy_session.add(message, unicode("🎉")).await);
    let fourth = cy_session.add(message, unicode("🔥")).await;
    assert_eq!(error_code(&fourth), v1::ErrorCode::MessageReactionLimit);
    // ...but anyone may still add an emoji already on the message.
    acked(&cy_session.add(message, unicode("👍")).await);
    acked(&ada_session.add(message, unicode("😄")).await);

    // Lowering a limit below what a message has keeps every reaction; new
    // emoji stay refused, emoji already there may still be added.
    ada_session
        .limits(Msg::SetReactionLimits(v1::SetReactionLimits {
            expected_revision: initial.revision,
            emoji_per_message: Some(1),
            per_member: Some(3),
        }))
        .await;
    assert_eq!(world.rows().await, 5);
    acked(&ada_session.add(message, unicode("🎉")).await);
    assert_eq!(
        error_code(&ada_session.add(message, unicode("🚀")).await),
        v1::ErrorCode::MessageReactionLimit
    );
    // A reaction taken back may be added again while its emoji is there.
    acked(&bea_session.remove(message, unicode("😄")).await);
    acked(&bea_session.add(message, unicode("🎉")).await);
    // (Sorted: the order follows each emoji's oldest remaining reaction,
    // and these may share a millisecond.)
    let mut seen = world.reactions(&cy, general, message).await;
    seen.sort();
    let mut expected = [
        ("👍".to_owned(), 2, true),
        ("😄".to_owned(), 1, false),
        ("🎉".to_owned(), 3, true),
    ];
    expected.sort();
    assert_eq!(seen, expected);
}

#[tokio::test]
async fn limits_default_change_audit_and_stop_at_the_ceilings() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let bea = world.member(&ada, "bea").await;
    let mut ada_session = world.sign_in(&ada).await;
    let mut bea_session = world.sign_in(&bea).await;
    let settings = bea_session
        .limits(Msg::GetReactionLimits(v1::GetReactionLimits {}))
        .await;
    let pair = |limits: Option<v1::ReactionLimits>| {
        let limits = limits.unwrap();
        (limits.emoji_per_message, limits.per_member)
    };
    assert_eq!(pair(settings.limits), (50, 23));
    assert_eq!(pair(settings.ceilings), (100, 50));

    // MANAGE_SERVER only.
    let refused = bea_session
        .refused(Msg::SetReactionLimits(v1::SetReactionLimits {
            expected_revision: settings.revision.clone(),
            emoji_per_message: Some(10),
            per_member: None,
        }))
        .await;
    assert_eq!(refused.code, i32::from(v1::ErrorCode::Forbidden));
    for (emoji, member) in [
        (Some(0), None),
        (Some(101), None),
        (None, Some(51)),
        (None, Some(0)),
    ] {
        let refused = ada_session
            .refused(Msg::SetReactionLimits(v1::SetReactionLimits {
                expected_revision: settings.revision.clone(),
                emoji_per_message: emoji,
                per_member: member,
            }))
            .await;
        assert_eq!(
            refused.code,
            i32::from(v1::ErrorCode::Invalid),
            "{emoji:?} {member:?}"
        );
    }
    let set = ada_session
        .limits(Msg::SetReactionLimits(v1::SetReactionLimits {
            expected_revision: settings.revision,
            emoji_per_message: Some(100),
            per_member: None,
        }))
        .await;
    // Only the field named changes.
    assert_eq!(pair(set.limits), (100, 23));
    let mut conn = world.pool.write().await;
    let entries = db::audit_log::recent(&mut conn, 10).await.unwrap();
    drop(conn);
    let entry = entries
        .iter()
        .find(|entry| entry.action == "reactions.limits")
        .expect("the change is audited");
    let details: Value = serde_json::from_str(&entry.details).unwrap();
    assert_eq!(details["before"]["emojiPerMessage"], 50);
    assert_eq!(details["after"]["emojiPerMessage"], 100);
    assert_eq!(entry.actor_id, Some(ada.id));
}

#[tokio::test]
async fn an_operator_ceiling_clamps_the_limits_in_force() {
    let world = World::with_policy(UploadPolicy {
        reactions: ss_server::reactions::Limits {
            emoji_per_message: 4,
            per_member: 2,
        },
        ..UploadPolicy::default()
    })
    .await;
    let ada = world.owner("ada").await;
    let mut ada_session = world.sign_in(&ada).await;
    let settings = ada_session
        .limits(Msg::GetReactionLimits(v1::GetReactionLimits {}))
        .await;
    assert_eq!(settings.limits.unwrap().emoji_per_message, 4);
    assert_eq!(settings.limits.unwrap().per_member, 2);
    let refused = ada_session
        .refused(Msg::SetReactionLimits(v1::SetReactionLimits {
            expected_revision: settings.revision,
            emoji_per_message: Some(5),
            per_member: None,
        }))
        .await;
    assert_eq!(refused.code, i32::from(v1::ErrorCode::Invalid));
    let general = ada_session.general();
    let message = ada_session.send(general, "hello").await;
    acked(&ada_session.add(message, unicode("👍")).await);
    acked(&ada_session.add(message, unicode("😄")).await);
    assert_eq!(
        error_code(&ada_session.add(message, unicode("🎉")).await),
        v1::ErrorCode::MemberReactionLimit
    );
}

#[tokio::test]
async fn anything_but_one_catalog_emoji_or_a_known_custom_emoji_is_refused() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let mut ada_session = world.sign_in(&ada).await;
    let general = ada_session.general();
    let message = ada_session.send(general, "hello").await;
    for emoji in [
        unicode(""),
        unicode("👍👍"),
        unicode("😄🎉"),
        unicode("ok"),
        unicode("👍 "),
        unicode(":smile:"),
        unicode("\u{1F3FD}"),
        custom("a"),
        custom(":partyparrot:"),
        custom("has space"),
        v1::ReactionEmoji { kind: None },
    ] {
        assert_eq!(
            error_code(&ada_session.add(message, emoji.clone()).await),
            v1::ErrorCode::Invalid,
            "{emoji:?}"
        );
    }
    assert_eq!(
        error_code(
            &ada_session
                .command(Msg::AddReaction(v1::AddReaction {
                    message_id: id_to_bytes(message),
                    emoji: None,
                }))
                .await
        ),
        v1::ErrorCode::Invalid
    );
    // A stale v1 client cannot act on a replacement by name.
    assert_eq!(
        error_code(&ada_session.add(message, custom("partyparrot")).await),
        v1::ErrorCode::Invalid
    );
    assert_eq!(world.rows().await, 0);
}

async fn party(session: &mut Session) -> v1::ReactionEmoji {
    let Some(id) = (match session.ack(Msg::ListEmoji(v1::ListEmoji::default())).await {
        v1::ack::Result::EmojiPage(page) => page.emoji.first().map(|e| e.id.clone()),
        _ => None,
    }) else {
        panic!("missing emoji")
    };
    v1::ReactionEmoji {
        kind: Some(Kind::CustomId(v1::CustomReaction {
            id,
            name: "partyparrot".into(),
            legacy: false,
        })),
    }
}

#[tokio::test]
async fn same_name_new_upload_cannot_inherit_messages_or_reactors() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let bea = world.member(&ada, "bea").await;
    let mut a = world.sign_in(&ada).await;
    let mut b = world.sign_in(&bea).await;
    let general = a.general();
    let unknown = a.send(general, ":partyparrot:").await;
    add_custom(&world, &ada, "partyparrot", 1).await;
    let old = party(&mut a).await;
    let Some(Kind::CustomId(first)) = old.kind.clone() else {
        panic!()
    };
    let message = a.send(general, "🎉 :Partyparrot: ` :partyparrot: `").await;
    acked(&b.add(message, old.clone()).await);
    assert_eq!(
        parts(&a.reaction().await),
        (bea.id, old.kind.clone().unwrap(), 1, true)
    );
    a.ack(Msg::DeleteEmoji(v1::DeleteEmoji {
        emoji_id: first.id.clone(),
    }))
    .await;
    add_custom(&world, &ada, "partyparrot", 2).await;
    let new = party(&mut a).await;
    let Some(Kind::CustomId(second)) = new.kind.clone() else {
        panic!()
    };
    assert_ne!(first.id, second.id);
    assert_eq!(
        error_code(&a.add(message, old.clone()).await),
        v1::ErrorCode::NotFound
    );
    acked(&a.add(message, new.clone()).await);
    let rows = world.history(&bea, general, "?limit=100").await;
    let find = |id| rows.iter().find(|r| r["id"] == b64(id)).unwrap();
    assert!(find(unknown)["emojiRefs"][0]["emojiId"].is_null());
    let row = find(message);
    let refs = row["emojiRefs"].as_array().unwrap();
    assert_eq!(refs.len(), 1);
    assert_eq!(refs[0]["startByte"], 5);
    assert_eq!(refs[0]["emojiId"], b64(id_from_bytes(&first.id).unwrap()));
    let counters = row["reactions"].as_array().unwrap();
    assert_eq!(counters.len(), 2);
    for counter in counters {
        assert_eq!(counter["count"], 1);
        assert_eq!(
            counter["me"].as_bool().unwrap_or(false),
            counter["emoji"]["customId"]["id"] == refs[0]["emojiId"]
        );
    }
    let page = b
        .ack(Msg::ListReactions(v1::ListReactions {
            message_id: id_to_bytes(message),
            emoji: Some(old.clone()),
            ..Default::default()
        }))
        .await;
    let v1::ack::Result::ReactionPage(page) = page else {
        panic!()
    };
    assert_eq!(page.count, 1);
    assert_eq!(
        page.reactors[0].user.as_ref().unwrap().id,
        id_to_bytes(bea.id)
    );
    acked(&b.add(message, new.clone()).await);
    acked(&b.remove(message, old.clone()).await);
    assert_eq!(
        world.reactions(&bea, general, message).await,
        [(":partyparrot:".to_owned(), 2, true)]
    );
    check_edits(&world, &ada, &mut a, general, message, &first, &second).await;
}

async fn check_edits(
    world: &World,
    ada: &Account,
    a: &mut Session,
    general: Id,
    message: Id,
    first: &v1::CustomReaction,
    second: &v1::CustomReaction,
) {
    let bindings = v1::EmojiBindings {
        base_edited_at: 0,
        refs: vec![
            v1::EmojiRef {
                start_byte: 0,
                byte_len: 13,
                emoji_id: Some(first.id.clone()),
            },
            v1::EmojiRef {
                start_byte: 14,
                byte_len: 13,
                emoji_id: Some(second.id.clone()),
            },
        ],
    };
    let edit = v1::EditMessage {
        message_id: id_to_bytes(message),
        content: ":Partyparrot: :partyparrot:".into(),
        emoji_bindings: Some(bindings.clone()),
        card: Vec::new(),
    };
    a.ack(Msg::EditMessage(edit.clone())).await;
    assert_eq!(
        error_code(&a.command(Msg::EditMessage(edit)).await),
        v1::ErrorCode::Invalid
    );
    let rows = world.history(ada, general, "?limit=100").await;
    let edited = rows.iter().find(|r| r["id"] == b64(message)).unwrap();
    assert_eq!(
        edited["emojiRefs"][0]["emojiId"],
        b64(id_from_bytes(&first.id).unwrap())
    );
    assert_eq!(
        edited["emojiRefs"][1]["emojiId"],
        b64(id_from_bytes(&second.id).unwrap())
    );
    // A text-only bot edit can rebase both spellings without guessing.
    a.ack(Msg::EditMessage(v1::EditMessage {
        message_id: id_to_bytes(message),
        content: "🎉 :Partyparrot: :partyparrot:".into(),
        ..Default::default()
    }))
    .await;
    let page = world.history(ada, general, "?limit=100").await;
    let rebased = page.iter().find(|r| r["id"] == b64(message)).unwrap();
    for i in 0..2 {
        assert_eq!(
            rebased["emojiRefs"][i]["emojiId"],
            edited["emojiRefs"][i]["emojiId"]
        );
    }
    assert_eq!(rebased["emojiRefs"][0]["startByte"], 5);
    let stale = v1::SendMessage {
        channel_id: id_to_bytes(general),
        content: ":Partyparrot: :partyparrot:".into(),
        emoji_bindings: Some(bindings),
        ..Default::default()
    };
    assert_eq!(
        error_code(&a.command(Msg::SendMessage(stale)).await),
        v1::ErrorCode::Invalid
    );
}

#[tokio::test]
async fn reactions_outlive_a_kick_and_a_deleted_account() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let bea = world.member(&ada, "bea").await;
    let cyd = world.member(&ada, "cyd").await;
    let mut ada_session = world.sign_in(&ada).await;
    let general = ada_session.general();
    let message = ada_session.send(general, "hello").await;
    {
        let mut bea_session = world.sign_in(&bea).await;
        acked(&bea_session.add(message, unicode("👍")).await);
        let mut cyd_session = world.sign_in(&cyd).await;
        acked(&cyd_session.add(message, unicode("👍")).await);
    }
    // Bea deletes her account (it is anonymised); cyd is kicked.
    delete_account(&world.pool, "bea").await.unwrap();
    ada_session
        .ack(Msg::KickUser(v1::KickUser {
            user_id: id_to_bytes(cyd.id),
            reason: String::new(),
        }))
        .await;
    assert_eq!(
        world.reactions(&ada, general, message).await,
        [("👍".to_owned(), 2, false)]
    );
    let listed = match ada_session
        .ack(Msg::ListReactions(v1::ListReactions {
            message_id: id_to_bytes(message),
            emoji: Some(unicode("👍")),
            ..Default::default()
        }))
        .await
    {
        v1::ack::Result::ReactionPage(page) => page,
        other => panic!("{other:?}"),
    };
    assert_eq!(listed.count, 2);
    let users: Vec<&v1::User> = listed
        .reactors
        .iter()
        .map(|reactor| reactor.user.as_ref().unwrap())
        .collect();
    // The deleted account is listed under its anonymised name, marked deleted.
    assert_eq!(users[0].id, id_to_bytes(bea.id));
    assert!(users[0].deleted);
    assert_ne!(users[0].username, "bea");
    // The kicked member is listed by name.
    assert_eq!(users[1].id, id_to_bytes(cyd.id));
    assert_eq!(users[1].username, "cyd");
    assert!(!users[1].deleted);
}

#[tokio::test]
async fn reaction_events_reach_only_sessions_that_can_see_the_message() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let bea = world.member(&ada, "bea").await;
    let cy = world.member(&ada, "cyd").await;
    let mut ada_session = world.sign_in(&ada).await;
    let mut bea_session = world.sign_in(&bea).await;
    let mut cy_session = world.sign_in(&cy).await;
    let general = ada_session.general();
    let public = ada_session.send(general, "everyone").await;

    // A private room bea is not invited to.
    let room = match ada_session
        .ack(Msg::CreatePrivateChannel(v1::CreatePrivateChannel {
            room: Some(v1::CreateChannel {
                kind: v1::ChannelKind::Text.into(),
                name: "staff".into(),
                ..Default::default()
            }),
        }))
        .await
    {
        v1::ack::Result::ChannelId(id) => id_from_bytes(&id).unwrap(),
        other => panic!("{other:?}"),
    };
    let secret = ada_session.send(room, "staff only").await;
    // A DM between ada and cy.
    let dm = match ada_session
        .ack(Msg::CreateDm(v1::CreateDm {
            user_ids: vec![id_to_bytes(cy.id)],
        }))
        .await
    {
        v1::ack::Result::DmChannel(channel) => id_from_bytes(&channel.id).unwrap(),
        other => panic!("{other:?}"),
    };
    let private = ada_session.send(dm, "just us").await;

    acked(&ada_session.add(secret, unicode("🔥")).await);
    acked(&ada_session.add(private, unicode("🚀")).await);
    acked(&cy_session.add(private, unicode("🎉")).await);
    acked(&ada_session.add(public, unicode("👍")).await);
    // Bea hears only the public one.
    let heard = bea_session.reaction().await;
    assert_eq!(parts(&heard).1, Kind::Unicode("👍".into()));
    // Cy hears the DM's (her own included) and the public one, not the room's.
    let mut cy_heard = Vec::new();
    for _ in 0..3 {
        cy_heard.push(parts(&cy_session.reaction().await).1);
    }
    assert_eq!(
        cy_heard,
        [
            Kind::Unicode("🚀".into()),
            Kind::Unicode("🎉".into()),
            Kind::Unicode("👍".into())
        ]
    );
    // Bea cannot read the DM's reactions either.
    let (status, ..) = world.history_raw(&bea, dm, "").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(
        error_code(&bea_session.add(private, unicode("👍")).await),
        v1::ErrorCode::NotFound
    );
}

/// Opens a DM or group DM from `session` with `others` and returns it.
async fn open_dm(session: &mut Session, others: &[Id]) -> v1::Channel {
    match session
        .ack(Msg::CreateDm(v1::CreateDm {
            user_ids: others.iter().map(|id| id_to_bytes(*id)).collect(),
        }))
        .await
    {
        v1::ack::Result::DmChannel(channel) => channel,
        other => panic!("{other:?}"),
    }
}

/// The next `count` reaction events, and every other frame from the first
/// of them until 200 ms pass without one after the last. Events leave in
/// the order the server stored their changes, so frames before the first
/// reaction belong to earlier changes.
async fn reactions_and_others(session: &mut Session, count: usize) -> (Vec<Event>, Vec<Event>) {
    let (mut reactions, mut others) = (Vec::new(), Vec::new());
    loop {
        let frame = match session.held.pop_front() {
            Some(frame) => frame,
            None if reactions.len() < count => timeout(DEADLINE, session.stream.recv())
                .await
                .expect("no reaction event in time")
                .unwrap(),
            None => match timeout(Duration::from_millis(200), session.stream.recv()).await {
                Ok(frame) => frame.unwrap(),
                Err(_) => break,
            },
        };
        match frame.msg {
            Some(event @ (Event::ReactionAdded(_) | Event::ReactionRemoved(_))) => {
                reactions.push(event);
            }
            Some(event) if !reactions.is_empty() => others.push(event),
            _ => {}
        }
    }
    (reactions, others)
}

/// #79: a reaction is not a message. Reactions on a member's messages, and
/// by them, leave every read state, unread count, mention count and the
/// conversations' newest message as they were, in a channel and a DM, and
/// send no read state, message or edit event.
#[tokio::test]
async fn reactions_leave_read_states_unread_counts_and_newest_messages_alone() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let bea = world.member(&ada, "bea").await;
    let mut ada_session = world.sign_in(&ada).await;
    let mut bea_session = world.sign_in(&bea).await;
    let general = ada_session.general();
    let dm = id_from_bytes(&open_dm(&mut ada_session, &[bea.id]).await.id).unwrap();
    // Ada has read general up to her own message; bea's mention after it is
    // unread.
    let posted = ada_session.send(general, "new mix is up").await;
    let read = |channel: Id, message: Id| {
        Msg::MarkRead(v1::MarkRead {
            channel_id: id_to_bytes(channel),
            message_id: id_to_bytes(message),
        })
    };
    ada_session.ack(read(general, posted)).await;
    let mention = bea_session
        .send(general, &format!("<@{}> sounds great", ada.id))
        .await;
    bea_session.ack(read(general, mention)).await;
    let asked = ada_session.send(dm, "did you hear it?").await;
    let answered = bea_session.send(dm, "yes").await;
    // Each member's read states and newest messages, as the snapshot of a
    // new sign-in has them. (Signing in again would meet the sign-in limit.)
    let seen = async |user: Id| {
        let perms = PermissionService::open(Arc::clone(&world.pool))
            .await
            .unwrap();
        let snapshot = snapshot::build(&perms, user).await.unwrap();
        let mut reads: Vec<_> = snapshot
            .read_states
            .into_iter()
            .filter(|read| [general, dm].map(id_to_bytes).contains(&read.channel_id))
            .collect();
        reads.sort_by(|a, b| a.channel_id.cmp(&b.channel_id));
        let newest: Vec<_> = snapshot
            .channels
            .iter()
            .chain(&snapshot.direct_messages)
            .filter(|channel| [general, dm].map(id_to_bytes).contains(&channel.id))
            .map(|channel| (channel.id.clone(), channel.last_message_id.clone()))
            .collect();
        (reads, newest)
    };
    let before = [seen(ada.id).await, seen(bea.id).await];
    // The fixture counts something: ada has a mention and a DM message unread.
    let ada_reads = &before[0].0;
    assert_eq!(ada_reads.len(), 2);
    assert!(ada_reads.iter().any(|read| read.mention_count == 1));
    assert!(ada_reads.iter().any(|read| read.unread_count == 1));
    assert_eq!(before[1].0.len(), 2);
    assert_eq!(before[0].1.len(), 2);

    acked(&bea_session.add(posted, unicode("👍")).await);
    acked(&bea_session.add(asked, unicode("🎧")).await);
    acked(&ada_session.add(mention, unicode("🔥")).await);
    acked(&ada_session.add(answered, unicode("🎉")).await);
    acked(&bea_session.remove(posted, unicode("👍")).await);
    for session in [&mut ada_session, &mut bea_session] {
        let (heard, others) = reactions_and_others(session, 5).await;
        assert_eq!(heard.len(), 5);
        assert!(
            !others.iter().any(|event| matches!(
                event,
                Event::ReadStateUpdated(_) | Event::MessageCreated(_) | Event::MessageUpdated(_)
            )),
            "{others:?}"
        );
    }
    let after = [seen(ada.id).await, seen(bea.id).await];
    assert_eq!(after, before);
    // No reaction edits a message, in the channel or the DM.
    for channel in [general, dm] {
        let page = world.history(&ada, channel, "").await;
        assert!(page.iter().all(|row| row.get("editedAt").is_none()));
    }
}

/// #79 in a group DM: two members react to a message, each hears the
/// other's reaction live, history gives both the same counters, and one
/// takes theirs back. The group's third member hears every event; a member
/// outside the group hears none and cannot react.
#[tokio::test]
#[allow(
    clippy::too_many_lines,
    reason = "one group message's reactions, step by step"
)]
async fn group_dm_members_react_and_hear_each_other_and_outsiders_hear_nothing() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let bea = world.member(&ada, "bea").await;
    let cy = world.member(&ada, "cyd").await;
    let dan = world.member(&ada, "dan").await;
    let mut ada_session = world.sign_in(&ada).await;
    let mut bea_session = world.sign_in(&bea).await;
    let mut cy_session = world.sign_in(&cy).await;
    let mut dan_session = world.sign_in(&dan).await;
    let group = open_dm(&mut ada_session, &[bea.id, cy.id]).await;
    assert_eq!(group.kind, i32::from(v1::ChannelKind::GroupDm));
    let group = id_from_bytes(&group.id).unwrap();
    let message = ada_session.send(group, "set list for friday").await;

    // Bea, then cy: each hears the other's, and ada hears both.
    acked(&bea_session.add(message, unicode("👍")).await);
    acked(&cy_session.add(message, unicode("👍")).await);
    // A pause, so the two emoji were first added in different milliseconds
    // and keep their order once bea's goes.
    tokio::time::sleep(Duration::from_millis(5)).await;
    acked(&cy_session.add(message, unicode("🎸")).await);
    let expected = [
        (bea.id, Kind::Unicode("👍".into()), 1, true),
        (cy.id, Kind::Unicode("👍".into()), 2, true),
        (cy.id, Kind::Unicode("🎸".into()), 1, true),
    ];
    for session in [&mut ada_session, &mut bea_session, &mut cy_session] {
        for want in &expected {
            let event = session.reaction().await;
            let Event::ReactionAdded(added) = &event else {
                panic!("{event:?}")
            };
            assert_eq!(added.message_id, id_to_bytes(message));
            assert_eq!(added.channel_id, id_to_bytes(group));
            assert_eq!(&parts(&event), want);
        }
    }
    // History: the same counters for both reactors, `me` per reader.
    assert_eq!(
        world.reactions(&bea, group, message).await,
        [("👍".to_owned(), 2, true), ("🎸".to_owned(), 1, false)]
    );
    assert_eq!(
        world.reactions(&cy, group, message).await,
        [("👍".to_owned(), 2, true), ("🎸".to_owned(), 1, true)]
    );
    assert_eq!(
        world.reactions(&ada, group, message).await,
        [("👍".to_owned(), 2, false), ("🎸".to_owned(), 1, false)]
    );

    // Bea takes hers back; all three hear it.
    acked(&bea_session.remove(message, unicode("👍")).await);
    for session in [&mut ada_session, &mut bea_session, &mut cy_session] {
        assert_eq!(
            parts(&session.reaction().await),
            (bea.id, Kind::Unicode("👍".into()), 1, false)
        );
    }
    assert_eq!(
        world.reactions(&bea, group, message).await,
        [("👍".to_owned(), 1, false), ("🎸".to_owned(), 1, false)]
    );
    assert_eq!(
        world.reactions(&cy, group, message).await,
        [("👍".to_owned(), 1, true), ("🎸".to_owned(), 1, true)]
    );

    // Dan, outside the group, cannot react or read them, and the first
    // reaction event he hears is a later one in the general channel.
    assert_eq!(
        error_code(&dan_session.add(message, unicode("👍")).await),
        v1::ErrorCode::NotFound
    );
    let (status, ..) = world.history_raw(&dan, group, "").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let general = ada_session.general();
    let public = ada_session.send(general, "see you friday").await;
    acked(&ada_session.add(public, unicode("🎶")).await);
    let heard = dan_session.reaction().await;
    let Event::ReactionAdded(added) = &heard else {
        panic!("{heard:?}")
    };
    assert_eq!(added.message_id, id_to_bytes(public));
    assert_eq!(parts(&heard).1, Kind::Unicode("🎶".into()));
}

#[tokio::test]
async fn deleting_a_message_deletes_its_reactions() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let bea = world.member(&ada, "bea").await;
    let mut ada_session = world.sign_in(&ada).await;
    let mut bea_session = world.sign_in(&bea).await;
    let general = ada_session.general();
    let message = ada_session.send(general, "hello").await;
    let kept = ada_session.send(general, "stays").await;
    acked(&bea_session.add(message, unicode("👍")).await);
    acked(&bea_session.add(kept, unicode("👍")).await);
    ada_session
        .ack(Msg::DeleteMessage(v1::DeleteMessage {
            message_id: id_to_bytes(message),
        }))
        .await;
    assert_eq!(world.rows().await, 1);
    for frame in [
        bea_session.add(message, unicode("🎉")).await,
        bea_session.remove(message, unicode("👍")).await,
    ] {
        assert_eq!(error_code(&frame), v1::ErrorCode::NotFound);
    }
}

#[tokio::test]
async fn who_reacted_pages_oldest_first() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let mut ada_session = world.sign_in(&ada).await;
    let general = ada_session.general();
    let message = ada_session.send(general, "hello").await;
    let mut expected = vec![ada.id];
    acked(&ada_session.add(message, unicode("👍")).await);
    for name in ["bea", "cyd", "dee", "eve"] {
        let account = world.member(&ada, name).await;
        let mut session = world.sign_in(&account).await;
        acked(&session.add(message, unicode("👍")).await);
        expected.push(account.id);
    }
    let mut seen = Vec::new();
    let mut cursor = None;
    loop {
        let page = match ada_session
            .ack(Msg::ListReactions(v1::ListReactions {
                message_id: id_to_bytes(message),
                emoji: Some(unicode("👍")),
                cursor: cursor.clone(),
                limit: 2,
            }))
            .await
        {
            v1::ack::Result::ReactionPage(page) => page,
            other => panic!("{other:?}"),
        };
        assert_eq!(page.count, 5);
        assert!(page.reactors.len() <= 2);
        seen.extend(
            page.reactors
                .iter()
                .map(|reactor| id_from_bytes(&reactor.user.as_ref().unwrap().id).unwrap()),
        );
        match page.next {
            Some(next) => cursor = Some(next),
            None => break,
        }
    }
    assert_eq!(seen, expected);
    let bad = ada_session
        .refused(Msg::ListReactions(v1::ListReactions {
            message_id: id_to_bytes(message),
            emoji: Some(unicode("👍")),
            cursor: Some(Bytes::from_static(b"short")),
            limit: 2,
        }))
        .await;
    assert_eq!(bad.code, i32::from(v1::ErrorCode::Invalid));
}

#[tokio::test]
async fn adds_and_removes_are_rate_limited() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let mut ada_session = world.sign_in(&ada).await;
    let message = ada_session.send(ada_session.general(), "hello").await;
    let mut limited = None;
    for turn in 0..40 {
        let frame = if turn % 2 == 0 {
            ada_session.add(message, unicode("👍")).await
        } else {
            ada_session.remove(message, unicode("👍")).await
        };
        if let Some(Event::Error(error)) = &frame.msg {
            limited = Some((turn, error.clone()));
            break;
        }
    }
    let (turn, error) = limited.expect("the reaction quota refuses a burst");
    assert!(turn >= 20, "{turn}");
    assert_eq!(error.code, i32::from(v1::ErrorCode::RateLimited));
    assert!(error.retry_after_ms.is_some());
}

#[tokio::test]
async fn concurrent_adds_and_removes_publish_counts_in_stored_order() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let mut ada_session = world.sign_in(&ada).await;
    let general = ada_session.general();
    let message = ada_session.send(general, "hello").await;
    let mut members = Vec::new();
    // Five sign-ins: the per-address sign-in burst.
    for n in 0..4 {
        let account = world.member(&ada, &format!("mem{n}")).await;
        members.push(world.sign_in(&account).await);
    }
    let tasks: Vec<_> = members
        .into_iter()
        .map(|mut session| {
            tokio::spawn(async move {
                for turn in 0..6 {
                    let frame = if turn % 2 == 0 {
                        session.add(message, unicode("🔥")).await
                    } else {
                        session.remove(message, unicode("🔥")).await
                    };
                    acked(&frame);
                }
                acked(&session.add(message, unicode("🔥")).await);
            })
        })
        .collect();
    for task in tasks {
        task.await.unwrap();
    }
    // 4 members x (3 adds + 3 removes + 1 add): 28 changes. Each event's
    // count is one more or one less than the one before, and the last is
    // the stored count.
    let mut count = 0_i64;
    for _ in 0..28 {
        let (_, _, now, added) = parts(&ada_session.reaction().await);
        count += if added { 1 } else { -1 };
        assert_eq!(i64::from(now), count);
    }
    assert_eq!(count, 4);
    assert_eq!(world.rows().await, 4);
}

/// A server-sent event stream, read one `data:` line at a time.
struct Events {
    body: std::pin::Pin<
        Box<dyn futures::Stream<Item = Result<axum::body::Bytes, axum::Error>> + Send>,
    >,
    buffer: String,
}

impl Events {
    async fn open(world: &World, authorization: &str) -> Self {
        let response = world
            .server
            .public_routes()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/events")
                    .header(header::AUTHORIZATION, authorization)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let mut events = Self {
            body: Box::pin(response.into_body().into_data_stream()),
            buffer: String::new(),
        };
        events.next_of("welcome").await;
        events
    }

    async fn next_of(&mut self, kind: &str) -> Value {
        timeout(DEADLINE, async {
            loop {
                while let Some(end) = self.buffer.find('\n') {
                    let line: String = self.buffer.drain(..=end).collect();
                    if let Some(data) = line.trim_end().strip_prefix("data:") {
                        let event: Value = serde_json::from_str(data.trim()).unwrap();
                        if let Some(found) = event.get(kind) {
                            return found.clone();
                        }
                    }
                }
                let chunk = self.body.next().await.unwrap().unwrap();
                self.buffer.push_str(std::str::from_utf8(&chunk).unwrap());
            }
        })
        .await
        .expect("no event in time")
    }
}

#[tokio::test]
async fn settings_edits_reach_bots_without_private_fields() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let mut editor = world.sign_in(&ada).await;
    let (viewer_user, _, viewer) = create_account(
        &world.pool,
        Some(ada.id),
        "viewer",
        "",
        Permissions::VIEW_CHANNEL,
    )
    .await
    .unwrap();
    let mut stream = Events::open(&world, &format!("Bot {}", *viewer)).await;
    let (status, _, _) = world
        .request(
            Request::builder()
                .method("PUT")
                .uri("/api/v1/server/settings")
                .header(header::AUTHORIZATION, format!("Bearer {}", ada.bearer))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "name": "New name",
                        "description": "managers only",
                        "registrationMode": "invite",
                        "serverPasswordRequired": false,
                        "publicIcon": false,
                        "profileSync": false,
                        "revision": "0",
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let profile = stream.next_of("serverSettingsChanged").await;
    assert_eq!(profile["name"], "New name");
    assert!(profile.get("change").is_none());
    assert!(profile.get("fieldChanges").is_none());
    assert!(profile.get("description").is_none());
    assert!(profile.get("registrationMode").is_none());
    let updated = editor
        .limits(Msg::SetReactionLimits(v1::SetReactionLimits {
            expected_revision: "0".into(),
            per_member: Some(3),
            ..Default::default()
        }))
        .await;
    let limits = stream.next_of("reactionLimitsChanged").await;
    assert_eq!(limits["settings"]["limits"]["perMember"], 3);
    assert_eq!(limits["settings"]["revision"], updated.revision);
    assert!(limits["settings"].get("change").is_none());
    assert!(limits["settings"].get("fieldChanges").is_none());
    let mut bot = world
        .sign_in(&Account {
            id: viewer_user.id,
            login: v1::Hello {
                auth: Some(v1::hello::Auth::BotToken(viewer.to_string())),
                ..ada.login.clone()
            },
            bearer: String::new(),
        })
        .await;
    let read = bot
        .limits(Msg::GetReactionLimits(v1::GetReactionLimits {}))
        .await;
    assert!(read.change.is_none());
    assert_eq!(read.field_changes, []);
}

#[tokio::test]
async fn bots_react_under_their_scope_and_hear_reactions() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let mut ada_session = world.sign_in(&ada).await;
    let general = ada_session.general();
    let message = ada_session.send(general, "hello").await;
    let (_, _, viewer) = create_account(
        &world.pool,
        Some(ada.id),
        "viewer",
        "",
        Permissions::VIEW_CHANNEL,
    )
    .await
    .unwrap();
    let (reactor_user, _, reactor) = create_account(
        &world.pool,
        Some(ada.id),
        "reactor",
        "",
        Permissions::VIEW_CHANNEL | Permissions::ADD_REACTIONS,
    )
    .await
    .unwrap();
    let viewer = format!("Bot {}", *viewer);
    let reactor = format!("Bot {}", *reactor);
    let mut stream = Events::open(&world, &viewer).await;
    let path = |emoji: &str| {
        format!(
            "/api/v1/messages/{message}/reactions/{}",
            utf8_percent(emoji)
        )
    };
    let call = |method: &str, authorization: &str, uri: String| {
        Request::builder()
            .method(method)
            .uri(uri)
            .header(header::AUTHORIZATION, authorization)
            .body(Body::empty())
            .unwrap()
    };
    // Without the scope, refused; a member reacting is heard.
    let (status, ..) = world.request(call("PUT", &viewer, path("👍"))).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    acked(&ada_session.add(message, unicode("👍")).await);
    let heard = stream.next_of("reactionAdded").await;
    assert_eq!(heard["emoji"]["unicode"], "👍");
    assert_eq!(heard["count"], 1);

    let (status, ..) = world.request(call("PUT", &reactor, path("👍"))).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let heard = stream.next_of("reactionAdded").await;
    assert_eq!(heard["count"], 2);
    assert_eq!(heard["userId"], b64(reactor_user.id));
    // The bot's own reaction, listed with the member's.
    let (status, _, body) = world.request(call("GET", &viewer, path("👍"))).await;
    assert_eq!(status, StatusCode::OK);
    let page: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(page["reactionPage"]["count"], 2);
    assert_eq!(
        page["reactionPage"]["reactors"].as_array().unwrap().len(),
        2
    );
    // A custom ID from the bot event can be used directly in the path.
    add_custom(&world, &ada, "partyparrot", 1).await;
    let Some(Kind::CustomId(upload)) = party(&mut ada_session).await.kind else {
        panic!()
    };
    let key = format!("c:{}", id_from_bytes(&upload.id).unwrap());
    assert_eq!(
        world.request(call("PUT", &reactor, path(&key))).await.0,
        StatusCode::NO_CONTENT
    );
    let heard = stream.next_of("reactionAdded").await;
    let custom = &heard["emoji"]["customId"];
    assert_eq!(custom["name"], "partyparrot");
    let key = format!("c:{}", custom["id"].as_str().unwrap());
    assert_eq!(
        world.request(call("GET", &viewer, path(&key))).await.0,
        StatusCode::OK
    );
    assert_eq!(
        world.request(call("DELETE", &reactor, path(&key))).await.0,
        StatusCode::NO_CONTENT
    );
    stream.next_of("reactionRemoved").await;
    // A limit refusal names its code.
    ada_session
        .limits(Msg::SetReactionLimits(v1::SetReactionLimits {
            expected_revision: "0".into(),
            emoji_per_message: Some(1),
            per_member: None,
        }))
        .await;
    let (status, _, body) = world.request(call("PUT", &reactor, path("🎉"))).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let error: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(error["code"], "ERROR_CODE_MESSAGE_REACTION_LIMIT");
    // Name-only custom commands require an upgrade.
    let (status, ..) = world.request(call("DELETE", &reactor, path("👍"))).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let heard = stream.next_of("reactionRemoved").await;
    assert_eq!(heard["count"], 1);
    let (status, ..) = world.request(call("PUT", &reactor, path(":nosuch:"))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

/// Percent-encodes every byte outside unreserved ASCII.
fn utf8_percent(text: &str) -> String {
    use std::fmt::Write;
    text.bytes().fold(String::new(), |mut out, byte| {
        if byte.is_ascii_alphanumeric() || b"-_.~:".contains(&byte) {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
        out
    })
}

#[tokio::test]
async fn upgraded_groups_page_without_merging_or_silently_skipping_a_counter() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let mut session = world.sign_in(&ada).await;
    let channel = session.general();
    let message = session.send(channel, "overflow").await;
    let mut last = String::new();
    {
        let mut conn = world.pool.write().await;
        // An upgrade may split several names with past owners. Exercise
        // the transport independently of the configured add limits.
        for n in 0..101 {
            last = format!("c:{}", Id::generate());
            sqlx::query("INSERT INTO message_reactions(message_id,user_id,emoji,created_at,custom_name) VALUES (?,?,?,?,?)")
                .bind(message).bind(ada.id).bind(&last).bind(n).bind("partyparrot").execute(&mut *conn).await.unwrap();
        }
    }
    let rows = world.history(&ada, channel, "?limit=1").await;
    assert_eq!(rows[0]["reactions"].as_array().unwrap().len(), 100);
    let cursor = rows[0]["nextReactions"].as_str().unwrap();
    let next = || {
        Request::builder()
            .uri(format!(
                "/api/v1/channels/{channel}/messages/{message}/reaction-summaries?cursor={cursor}"
            ))
            .header(header::AUTHORIZATION, format!("Bearer {}", ada.bearer))
            .body(Body::empty())
            .unwrap()
    };
    let (status, _, body) = world.request(next()).await;
    assert_eq!(status, StatusCode::OK);
    let page: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(page["reactions"].as_array().unwrap().len(), 1);
    assert_eq!(
        page["reactions"][0]["emoji"]["customId"]["id"],
        b64(last[2..].parse().unwrap())
    );
    assert!(page.get("nextReactions").is_none());
    db::reactions::delete(&mut *world.pool.write().await, message, ada.id, &last)
        .await
        .unwrap();
    assert_eq!(world.request(next()).await.0, StatusCode::CONFLICT);
}

#[tokio::test]
async fn a_history_page_stays_within_its_budget_and_paging_reaches_every_message() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let ada_session = world.sign_in(&ada).await;
    let general = ada_session.general();
    // 60 messages at the longest body, each with reactions at the ceiling:
    // 100 different emoji (the longest custom names), from a member who
    // reacted to them all.
    let mut ids = Vec::new();
    {
        let mut conn = world.pool.write().await;
        let body: String = std::iter::repeat_n('𝕏', 4000).collect();
        for _ in 0..60 {
            let id = Id::generate();
            messages::insert_with_id(
                &mut conn,
                id,
                NewMessage {
                    channel_id: general,
                    author_id: Some(ada.id),
                    webhook_id: None,
                    webhook_name: None,
                    content: body.clone(),
                    reply_to: None,
                    mentions: Vec::new(),
                    mentions_everyone: false,
                },
            )
            .await
            .unwrap();
            for n in 0..100 {
                sqlx::query(
                    "INSERT INTO message_reactions(message_id,user_id,emoji,created_at,custom_name)
                 VALUES (?,?,?,1,?)",
                )
                .bind(id)
                .bind(ada.id)
                .bind(format!("c:{}", Id::generate()))
                .bind(format!("{n:a>32}"))
                .execute(&mut *conn)
                .await
                .unwrap();
            }
            ids.push(id);
        }
    }
    ids.sort();
    let (status, headers, body) = world.history_raw(&ada, general, "?limit=100").await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        body.len() <= ss_server::http::messages::PAGE_BYTES,
        "{}",
        body.len()
    );
    assert_eq!(headers[ss_server::http::messages::PARTIAL], "1");
    let first: Vec<Value> = serde_json::from_slice(&body).unwrap();
    assert!(first.len() < 60);
    assert_eq!(first[0]["reactions"].as_array().unwrap().len(), 100);
    // The newest messages, nearest the (absent) cursor.
    assert_eq!(
        first.last().unwrap()["id"],
        b64(*ids.last().unwrap()).as_str()
    );

    // Paging back reaches every message once.
    let mut seen: Vec<String> = Vec::new();
    let mut before: Option<String> = None;
    loop {
        let query = before.as_ref().map_or_else(
            || "?limit=100".to_owned(),
            |b| format!("?limit=100&before={b}"),
        );
        let (_, _, body) = world.history_raw(&ada, general, &query).await;
        assert!(body.len() <= ss_server::http::messages::PAGE_BYTES);
        let page: Vec<Value> = serde_json::from_slice(&body).unwrap();
        if page.is_empty() {
            break;
        }
        let oldest = page[0]["id"].as_str().unwrap().to_owned();
        seen.splice(
            0..0,
            page.iter()
                .map(|row| row["id"].as_str().unwrap().to_owned()),
        );
        let raw = base64::engine::general_purpose::STANDARD
            .decode(&oldest)
            .unwrap();
        before = Some(id_from_bytes(&raw).unwrap().to_string());
    }
    let expected: Vec<String> = ids.iter().map(|id| b64(*id)).collect();
    assert_eq!(seen, expected);

    // Forward and around pages keep the messages nearest their cursor.
    let (_, headers, body) = world
        .history_raw(&ada, general, &format!("?limit=100&after={}", ids[0]))
        .await;
    assert_eq!(headers[ss_server::http::messages::PARTIAL], "1");
    let after: Vec<Value> = serde_json::from_slice(&body).unwrap();
    assert_eq!(after[0]["id"], b64(ids[1]).as_str());
    let target = ids[30];
    let (_, _, body) = world
        .history_raw(&ada, general, &format!("/around/{target}?limit=100"))
        .await;
    assert!(body.len() <= ss_server::http::messages::PAGE_BYTES);
    let around: Vec<Value> = serde_json::from_slice(&body).unwrap();
    assert!(around.iter().any(|row| row["id"] == b64(target).as_str()));
    // A page that fits is not marked.
    let (_, headers, _) = world.history_raw(&ada, general, "?limit=2").await;
    assert!(headers.get(ss_server::http::messages::PARTIAL).is_none());
}

/// What reactions add to a page of search hits at the hard ceilings: 100
/// different emoji with the longest custom names on each of 50 hits (the
/// page the desktop asks for, which it reads up to 1 MiB).
#[tokio::test]
async fn reactions_at_the_ceilings_fit_a_search_page() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let ada_session = world.sign_in(&ada).await;
    let general = ada_session.general();
    let mut conn = world.pool.write().await;
    let mut ids = Vec::new();
    for _ in 0..50 {
        let id = Id::generate();
        messages::insert_with_id(
            &mut conn,
            id,
            NewMessage {
                channel_id: general,
                author_id: Some(ada.id),
                webhook_id: None,
                webhook_name: None,
                content: "needle".into(),
                reply_to: None,
                mentions: Vec::new(),
                mentions_everyone: false,
            },
        )
        .await
        .unwrap();
        ids.push(id);
    }
    drop(conn);
    let search = async || {
        let (status, _, body) = world
            .request(
                Request::builder()
                    .uri("/api/v1/search?q=needle&limit=50")
                    .header(header::AUTHORIZATION, format!("Bearer {}", ada.bearer))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await;
        assert_eq!(status, StatusCode::OK);
        body
    };
    let bare = search().await.len();
    let mut conn = world.pool.write().await;
    for id in &ids {
        for n in 0..100 {
            sqlx::query(
                "INSERT INTO message_reactions(message_id,user_id,emoji,created_at,custom_name)
                 VALUES (?,?,?,1,?)",
            )
            .bind(*id)
            .bind(ada.id)
            .bind(format!("c:{}", Id::generate()))
            .bind(format!("{n:a>32}"))
            .execute(&mut *conn)
            .await
            .unwrap();
        }
    }
    drop(conn);
    let body = search().await;
    let hits: Vec<Value> = serde_json::from_slice(&body).unwrap();
    assert_eq!(hits.len(), 50);
    assert_eq!(hits[0]["reactions"].as_array().unwrap().len(), 100);
    let added = body.len() - bare;
    eprintln!(
        "50 hits: {bare} B bare, {} B with reactions (+{added} B)",
        body.len()
    );
    // Upload IDs and the longest fallback names still leave at least
    // 324 KiB of the desktop's 1 MiB budget for the hits themselves.
    assert!(added <= 700 * 1024, "{added}");
    assert!(body.len() < 1024 * 1024);
}
