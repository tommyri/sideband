//! Custom emoji (#78, T-120): the add upload, the image route, the list,
//! removal, the limits, the name hold, the add rate, bots, and backups.

mod common;

use std::{path::Path, sync::Arc, time::Duration};

use axum::{
    body::Body,
    http::{HeaderMap, Request, StatusCode, header},
};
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
    v1::{self, client_envelope::Msg, server_envelope::Msg as Event},
    validate::{id_from_bytes, id_to_bytes},
};
use ss_server::{
    auth,
    connection::Server,
    db::{self, EVERYONE_ROLE_ID, NewInvite, invites},
    handlers::bots::create_account,
};
use tokio::time::timeout;
use tower::ServiceExt;

const DEADLINE: Duration = Duration::from_secs(5);
const BOUNDARY: &str = "emoji-test-boundary-7b1f0c2e9a";

struct World {
    endpoint: Endpoint,
    port: u16,
    pins: Arc<MemoryPinStore>,
    task: tokio::task::JoinHandle<()>,
    server: Arc<Server>,
    pool: Arc<db::Pool>,
    code: String,
    dir: tempfile::TempDir,
}

/// A registered account: its id, a sign-in `Hello` and a session bearer.
struct Account {
    id: Id,
    login: v1::Hello,
    bearer: String,
}

/// A signed-in control stream with its next request id.
struct Session {
    _connection: ss_net::Connection,
    stream: common::Stream,
    next: u32,
    welcome: v1::Welcome,
}

struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    body: Bytes,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }

    fn code(&self) -> String {
        self.json()["code"].as_str().unwrap_or("").to_owned()
    }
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
        pins.set(
            &ServerId::new("127.0.0.1", endpoint.local_addr().unwrap().port()).unwrap(),
            fingerprint,
        )
        .unwrap();
        let server = Arc::new(Server::open(Arc::clone(&pool)).await.unwrap());
        let task = tokio::spawn(Arc::clone(&server).run(endpoint.clone()));
        Self {
            port: endpoint.local_addr().unwrap().port(),
            endpoint,
            pins,
            task,
            server,
            pool,
            code,
            dir,
        }
    }

    async fn owner(&self, username: &str) -> Account {
        let registered =
            common::enroll(&self.pool, self.port, &register(&self.code, username)).await;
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
        let registered = common::enroll(&self.pool, self.port, &register(username, username)).await;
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
        };
        let hello = session.stream.signed(account.login.clone());
        match session.command(Msg::Hello(hello)).await.msg {
            Some(Event::Welcome(welcome)) => session.welcome = welcome,
            other => panic!("expected Welcome, got {other:?}"),
        }
        session
    }

    /// One request through the public router.
    async fn request(&self, request: Request<Body>) -> Reply {
        let response = self.server.public_routes().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let body = axum::body::to_bytes(response.into_body(), 4 * 1024 * 1024)
            .await
            .unwrap();
        Reply {
            status,
            headers,
            body,
        }
    }

    /// `POST /api/v1/emoji` with `authorization` (`Bearer …` or `Bot …`).
    async fn add(&self, authorization: &str, name: &str, image: &[u8]) -> Reply {
        let mut body = Vec::new();
        body.extend_from_slice(
            format!(
                "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"name\"\r\n\r\n{name}\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(
            format!(
                "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"emoji\"\r\nContent-Type: application/octet-stream\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(image);
        body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
        self.request(
            Request::builder()
                .method("POST")
                .uri("/api/v1/emoji")
                .header(header::AUTHORIZATION, authorization)
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={BOUNDARY}"),
                )
                .body(Body::from(body))
                .unwrap(),
        )
        .await
    }

    async fn get(&self, authorization: Option<&str>, path: &str) -> Reply {
        let mut request = Request::builder().uri(path);
        if let Some(authorization) = authorization {
            request = request.header(header::AUTHORIZATION, authorization);
        }
        self.request(request.body(Body::empty()).unwrap()).await
    }

    async fn audit(&self) -> Vec<(String, String)> {
        let mut conn = self.pool.write().await;
        db::audit_log::recent(&mut conn, 50)
            .await
            .unwrap()
            .into_iter()
            .map(|entry| (entry.action, entry.details))
            .collect()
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

    async fn list(&mut self, cursor: Option<Bytes>, limit: u32) -> v1::EmojiPage {
        match self
            .ack(Msg::ListEmoji(v1::ListEmoji { cursor, limit }))
            .await
        {
            v1::ack::Result::EmojiPage(page) => page,
            other => panic!("expected an emoji page, got {other:?}"),
        }
    }

    async fn delete(&mut self, emoji: &Bytes) -> v1::ServerEnvelope {
        self.command(Msg::DeleteEmoji(v1::DeleteEmoji {
            emoji_id: emoji.clone(),
        }))
        .await
    }

    /// The next event `pick` accepts, skipping others.
    async fn event<T>(&mut self, pick: impl Fn(Event) -> Option<T>) -> T {
        loop {
            let frame = timeout(DEADLINE, self.stream.recv())
                .await
                .expect("no event in time")
                .unwrap();
            if let Some(found) = frame.msg.and_then(&pick) {
                return found;
            }
        }
    }
}

fn register(code: &str, username: &str) -> v1::Hello {
    common::member(username, code, "test")
}

fn bearer(account: &Account) -> String {
    format!("Bearer {}", account.bearer)
}

fn png(width: u32, height: u32) -> Vec<u8> {
    png_seeded(width, height, 0)
}

/// A distinct PNG per `seed`, so uploads do not share a blob by accident.
fn png_seeded(width: u32, height: u32, seed: u8) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        let pixels = vec![seed; usize::try_from(width * height * 4).unwrap()];
        writer.write_image_data(&pixels).unwrap();
    }
    out
}

fn gif(frames: u32) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = gif::Encoder::new(&mut out, 64, 64, &[0, 0, 0, 255, 255, 255]).unwrap();
        for _ in 0..frames {
            let frame = gif::Frame::from_indexed_pixels(8, 8, vec![1; 64], None);
            encoder.write_frame(&frame).unwrap();
        }
    }
    out
}

fn apng() -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, 32, 32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_animated(2, 0).unwrap();
        let mut writer = encoder.write_header().unwrap();
        for _ in 0..2 {
            writer.write_image_data(&[0_u8; 32 * 32 * 4]).unwrap();
        }
    }
    out
}

/// The emoji in an add's JSON answer (`EmojiCreated`).
fn created(reply: &Reply) -> (Bytes, Bytes, Bytes) {
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.json());
    let body = reply.json();
    let emoji = &body["emoji"];
    let decode = |value: &Value| -> Bytes {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD
            .decode(value.as_str().unwrap())
            .unwrap()
            .into()
    };
    (
        decode(&emoji["id"]),
        decode(&emoji["attachmentId"]),
        decode(&body["revision"]),
    )
}

fn image_path(attachment: &Bytes) -> String {
    format!(
        "/api/v1/emoji/images/{}",
        id_from_bytes(attachment).unwrap()
    )
}

fn stored_files(dir: &Path) -> usize {
    fn walk(path: &Path) -> usize {
        let Ok(entries) = std::fs::read_dir(path) else {
            return 0;
        };
        let mut count = 0;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.file_name().and_then(|name| name.to_str()) == Some(".incoming") {
                continue;
            }
            if path.is_dir() {
                count += walk(&path);
            } else {
                count += 1;
            }
        }
        count
    }
    walk(&dir.join("attachments"))
}

async fn set_everyone(owner: &mut Session, permissions: Permissions) {
    owner
        .ack(Msg::UpdateRole(v1::UpdateRole {
            role_id: id_to_bytes(EVERYONE_ROLE_ID),
            permissions: Some(permissions.bits()),
            ..Default::default()
        }))
        .await;
}

#[tokio::test]
#[allow(clippy::too_many_lines, reason = "one emoji's life, step by step")]
async fn an_emoji_is_added_listed_served_and_removed_for_every_member() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let bea = world.member(&ada, "bea").await;
    let mut ada_session = world.sign_in(&ada).await;
    let mut bea_session = world.sign_in(&bea).await;
    let info = bea_session.welcome.server_info.clone().unwrap();
    assert!(
        info.features
            .iter()
            .any(|feature| feature == "custom-emoji")
    );
    let first_marker = bea_session
        .welcome
        .snapshot
        .as_ref()
        .unwrap()
        .emoji_revision
        .clone()
        .expect("Welcome carries the emoji revision");
    assert_eq!(first_marker.len(), 16);

    let image = png(64, 64);
    let added = world.add(&bearer(&ada), "PartyParrot", &image).await;
    let (emoji_id, attachment, revision) = created(&added);
    assert_eq!(added.json()["emoji"]["name"], "partyparrot");
    assert_eq!(added.json()["emoji"]["mime"], "image/png");
    assert_eq!(added.json()["emoji"]["width"], 64);
    assert_ne!(revision, first_marker);

    // Every other connection hears of it without reconnecting.
    let heard = bea_session
        .event(|event| match event {
            Event::EmojiCreated(created) => Some(created),
            _ => None,
        })
        .await;
    assert_eq!(heard.emoji.as_ref().unwrap().name, "partyparrot");
    assert_eq!(heard.revision, revision);

    let page = bea_session.list(None, 0).await;
    assert_eq!(page.total, 1);
    assert_eq!(page.revision, revision);
    assert!(page.next.is_none());
    let listed = &page.emoji[0];
    assert_eq!(
        (
            listed.name.as_str(),
            listed.width,
            listed.height,
            listed.animated
        ),
        ("partyparrot", 64, 64, false)
    );
    assert_eq!(listed.created_by, id_to_bytes(ada.id));
    assert_eq!(listed.size, u64::try_from(image.len()).unwrap());
    let limits = page.limits.unwrap();
    assert_eq!(
        (
            limits.image_bytes,
            limits.frames,
            limits.emoji,
            limits.adds_per_10_minutes
        ),
        (128 * 1024, 50, 1000, 30)
    );
    let ceilings = page.ceilings.unwrap();
    assert_eq!(
        (
            ceilings.image_bytes,
            ceilings.frames,
            ceilings.emoji,
            ceilings.adds_per_10_minutes
        ),
        (512 * 1024, 100, 5000, 100)
    );

    // Any signed-in member gets the image; nobody without a session does.
    let path = image_path(&attachment);
    let served = world.get(Some(&bearer(&bea)), &path).await;
    assert_eq!(served.status, StatusCode::OK);
    assert_eq!(served.body.as_ref(), image.as_slice());
    assert_eq!(served.headers[header::CONTENT_TYPE], "image/png");
    assert_eq!(served.headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    let anonymous = world.get(None, &path).await;
    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
    let with_link = world.get(None, &format!("{path}?token=anything")).await;
    assert_eq!(with_link.status, StatusCode::UNAUTHORIZED);
    let wrong = world.get(Some("Bearer not-a-session"), &path).await;
    assert_eq!(wrong.status, StatusCode::UNAUTHORIZED);

    // The general attachment route never serves it, to its uploader either.
    let general = format!(
        "/api/v1/attachments/{}/partyparrot.png",
        id_from_bytes(&attachment).unwrap()
    );
    let through_attachments = world.get(Some(&bearer(&ada)), &general).await;
    assert_eq!(through_attachments.status, StatusCode::NOT_FOUND);

    // Nor can it become a message file or an avatar.
    let channel = ada_session
        .welcome
        .snapshot
        .as_ref()
        .unwrap()
        .channels
        .iter()
        .find(|channel| channel.kind == i32::from(v1::ChannelKind::Text))
        .unwrap()
        .id
        .clone();
    let claimed = ada_session
        .refused(Msg::SendMessage(v1::SendMessage {
            channel_id: channel,
            content: "mine".into(),
            attachment_ids: vec![attachment.clone()],
            ..Default::default()
        }))
        .await;
    assert_eq!(claimed.code, i32::from(v1::ErrorCode::Invalid));
    let avatar = ada_session
        .refused(Msg::UpdateProfile(v1::UpdateProfile {
            display_name: String::new(),
            avatar_attachment_id: Some(attachment.clone()),
        }))
        .await;
    assert_eq!(avatar.code, i32::from(v1::ErrorCode::Invalid));

    // A member without MANAGE_EMOJI cannot remove someone else's emoji.
    let refused = bea_session.delete(&emoji_id).await;
    assert!(
        matches!(&refused.msg, Some(Event::Error(error)) if error.code == i32::from(v1::ErrorCode::Forbidden)),
        "{refused:?}"
    );

    let files_before = stored_files(world.dir.path());
    let removed = ada_session.delete(&emoji_id).await;
    assert!(matches!(removed.msg, Some(Event::Ack(_))), "{removed:?}");
    let gone = bea_session
        .event(|event| match event {
            Event::EmojiDeleted(deleted) => Some(deleted),
            _ => None,
        })
        .await;
    assert_eq!(gone.emoji.as_ref().unwrap().name, "partyparrot");
    assert_ne!(gone.revision, revision);
    // The image goes at once, for everyone, the uploader included.
    assert_eq!(
        world.get(Some(&bearer(&ada)), &path).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(stored_files(world.dir.path()), files_before - 1);
    let empty = bea_session.list(None, 0).await;
    assert_eq!((empty.total, empty.revision), (0, gone.revision.clone()));

    // A new session's Welcome carries the new marker.
    let again = world.sign_in(&bea).await;
    assert_eq!(
        again.welcome.snapshot.unwrap().emoji_revision,
        Some(gone.revision)
    );

    let audit = world.audit().await;
    for action in ["emoji.create", "emoji.delete"] {
        let (_, details) = audit
            .iter()
            .find(|(name, _)| name == action)
            .unwrap_or_else(|| panic!("no {action} entry"));
        assert!(details.contains("partyparrot"), "{details}");
    }
}

#[tokio::test]
async fn refusals_name_the_rule_and_the_field() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let auth = bearer(&ada);
    created(&world.add(&auth, "taken", &png(32, 32)).await);

    let cases: Vec<(&str, Vec<u8>, StatusCode, &str, &str)> = vec![
        ("a", png(32, 32), StatusCode::BAD_REQUEST, "name_length", "name"),
        ("12345", png(32, 32), StatusCode::BAD_REQUEST, "name_invalid", "name"),
        ("_ab_", png(32, 32), StatusCode::BAD_REQUEST, "name_invalid", "name"),
        ("ab-", png(32, 32), StatusCode::BAD_REQUEST, "name_invalid", "name"),
        ("a b", png(32, 32), StatusCode::BAD_REQUEST, "name_invalid", "name"),
        ("Constructor", png(32, 32), StatusCode::BAD_REQUEST, "name_reserved", "name"),
        ("smile", png(32, 32), StatusCode::BAD_REQUEST, "name_built_in", "name"),
        ("+1", png(32, 32), StatusCode::BAD_REQUEST, "name_invalid", "name"),
        ("TAKEN", png(32, 32), StatusCode::CONFLICT, "name_taken", "name"),
        (
            "webp",
            b"RIFF\x1a\x00\x00\x00WEBPVP8L\x0d\x00\x00\x00\x2f\x00\x00\x00\x10\x07\x10\x11\x11\x88\x88\xfe\x07\x00".to_vec(),
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "image_type",
            "file",
        ),
        (
            "svg",
            br#"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"/>"#.to_vec(),
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "image_type",
            "file",
        ),
        ("apng", apng(), StatusCode::UNSUPPORTED_MEDIA_TYPE, "image_animated_png", "file"),
        ("big", png(129, 64), StatusCode::BAD_REQUEST, "image_dimensions", "file"),
        ("tiny", png(16, 16), StatusCode::BAD_REQUEST, "image_dimensions", "file"),
        ("frames", gif(51), StatusCode::BAD_REQUEST, "image_frames", "file"),
        (
            "heavy",
            vec![0x89; 128 * 1024 + 1],
            StatusCode::PAYLOAD_TOO_LARGE,
            "image_too_large",
            "file",
        ),
    ];
    let files = stored_files(world.dir.path());
    for (name, image, status, code, field) in cases {
        let reply = world.add(&auth, name, &image).await;
        assert_eq!(reply.status, status, "{name}: {:?}", reply.json());
        assert_eq!(reply.code(), code, "{name}");
        assert_eq!(reply.json()["field"], field, "{name}");
    }
    // A refused image leaves nothing behind.
    assert_eq!(stored_files(world.dir.path()), files);

    // A GIF within the frame limit is added and marked animated.
    let animated = world.add(&auth, "dance", &gif(50)).await;
    created(&animated);
    assert_eq!(animated.json()["emoji"]["animated"], true);
    assert_eq!(animated.json()["emoji"]["mime"], "image/gif");

    // The name must come before the file.
    let mut body = Vec::new();
    body.extend_from_slice(
        format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"x\"\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(&png(32, 32));
    body.extend_from_slice(
        format!(
            "\r\n--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"name\"\r\n\r\nlate\r\n--{BOUNDARY}--\r\n"
        )
        .as_bytes(),
    );
    let late = world
        .request(
            Request::builder()
                .method("POST")
                .uri("/api/v1/emoji")
                .header(header::AUTHORIZATION, &auth)
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={BOUNDARY}"),
                )
                .body(Body::from(body))
                .unwrap(),
        )
        .await;
    assert_eq!(late.status, StatusCode::BAD_REQUEST);

    let anonymous = world.add("", "nobody", &png(32, 32)).await;
    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn adding_needs_create_emoji_and_removing_any_needs_manage_emoji() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let bea = world.member(&ada, "bea").await;
    let cara = world.member(&ada, "cara").await;
    let mut ada_session = world.sign_in(&ada).await;
    let mut bea_session = world.sign_in(&bea).await;
    let mut cara_session = world.sign_in(&cara).await;

    // A fresh server seeds CREATE_EMOJI into @everyone, not MANAGE_EMOJI.
    let (beas, _, _) = created(
        &world
            .add(&bearer(&bea), "bea1", &png_seeded(32, 32, 1))
            .await,
    );
    let (adas, _, _) = created(
        &world
            .add(&bearer(&ada), "ada1", &png_seeded(32, 32, 2))
            .await,
    );
    let refused = bea_session
        .refused(Msg::SetEmojiLimits(v1::SetEmojiLimits {
            frames: Some(10),
            ..Default::default()
        }))
        .await;
    assert_eq!(refused.code, i32::from(v1::ErrorCode::Forbidden));

    // Without CREATE_EMOJI a member cannot add, but can still remove their own.
    let everyone = Permissions::EVERYONE.difference(Permissions::CREATE_EMOJI);
    set_everyone(&mut ada_session, everyone).await;
    let blocked = world
        .add(&bearer(&bea), "bea2", &png_seeded(32, 32, 3))
        .await;
    assert_eq!(blocked.status, StatusCode::FORBIDDEN);
    assert_eq!(blocked.code(), "forbidden");
    let own = bea_session.delete(&beas).await;
    assert!(matches!(own.msg, Some(Event::Ack(_))), "{own:?}");

    // MANAGE_EMOJI alone removes anyone's emoji and changes limits, but
    // does not add.
    let role = match ada_session
        .ack(Msg::CreateRole(v1::CreateRole {
            name: "Emoji keepers".into(),
            color: None,
            permissions: Permissions::MANAGE_EMOJI.bits(),
            position: 5,
        }))
        .await
    {
        v1::ack::Result::Role(role) => role,
        other => panic!("expected a role, got {other:?}"),
    };
    ada_session
        .ack(Msg::SetUserRoles(v1::SetUserRoles {
            user_id: id_to_bytes(cara.id),
            role_ids: vec![role.id.clone()],
        }))
        .await;
    let cannot_add = world
        .add(&bearer(&cara), "cara1", &png_seeded(32, 32, 4))
        .await;
    assert_eq!(cannot_add.status, StatusCode::FORBIDDEN);
    let limits = cara_session
        .ack(Msg::SetEmojiLimits(v1::SetEmojiLimits {
            frames: Some(10),
            ..Default::default()
        }))
        .await;
    assert!(
        matches!(&limits, v1::ack::Result::EmojiLimits(limits) if limits.frames == 10),
        "{limits:?}"
    );
    let removed = cara_session.delete(&adas).await;
    assert!(matches!(removed.msg, Some(Event::Ack(_))), "{removed:?}");
    let unknown = cara_session.delete(&adas).await;
    assert!(
        matches!(&unknown.msg, Some(Event::Error(error)) if error.code == i32::from(v1::ErrorCode::NotFound)),
        "{unknown:?}"
    );
    let audit = world.audit().await;
    assert!(audit.iter().any(|(action, _)| action == "emoji.limits"));
}

#[tokio::test]
async fn a_removed_name_is_held_for_thirty_days_except_for_managers() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let bea = world.member(&ada, "bea").await;
    let mut bea_session = world.sign_in(&bea).await;

    let (first, _, _) = created(
        &world
            .add(&bearer(&bea), "ripple", &png_seeded(32, 32, 1))
            .await,
    );
    bea_session.delete(&first).await;
    let held = world
        .add(&bearer(&bea), "Ripple", &png_seeded(32, 32, 2))
        .await;
    assert_eq!(held.status, StatusCode::CONFLICT);
    assert_eq!(held.code(), "name_held");
    // The owner holds every bit, MANAGE_EMOJI included.
    let (second, _, _) = created(
        &world
            .add(&bearer(&ada), "ripple", &png_seeded(32, 32, 3))
            .await,
    );
    let mut ada_session = world.sign_in(&ada).await;
    ada_session.delete(&second).await;

    // Thirty days later the name is free again.
    {
        let mut conn = world.pool.write().await;
        let old = ss_core::Timestamp::now().as_millis() - 31 * 24 * 60 * 60 * 1000;
        sqlx::query("UPDATE custom_emoji_removed SET removed_at = ?")
            .bind(old)
            .execute(&mut *conn)
            .await
            .unwrap();
    }
    created(
        &world
            .add(&bearer(&bea), "ripple", &png_seeded(32, 32, 4))
            .await,
    );
}

#[tokio::test]
async fn limits_move_within_the_ceilings_and_apply_to_the_next_upload() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let bea = world.member(&ada, "bea").await;
    let mut ada_session = world.sign_in(&ada).await;

    for (field, command) in [
        (
            "zero",
            v1::SetEmojiLimits {
                frames: Some(0),
                ..Default::default()
            },
        ),
        (
            "above the ceiling",
            v1::SetEmojiLimits {
                image_bytes: Some(512 * 1024 + 1),
                ..Default::default()
            },
        ),
        (
            "above the count ceiling",
            v1::SetEmojiLimits {
                emoji: Some(5001),
                ..Default::default()
            },
        ),
    ] {
        let error = ada_session.refused(Msg::SetEmojiLimits(command)).await;
        assert_eq!(error.code, i32::from(v1::ErrorCode::Invalid), "{field}");
    }

    let big = png_seeded(128, 128, 9);
    let (kept, _, _) = created(&world.add(&bearer(&bea), "keep", &big).await);
    // Lowering the image limit keeps the emoji and refuses the next upload
    // at once, without a restart.
    let small = u64::try_from(big.len()).unwrap() - 1;
    ada_session
        .ack(Msg::SetEmojiLimits(v1::SetEmojiLimits {
            image_bytes: Some(small),
            emoji: Some(3),
            adds_per_10_minutes: Some(2),
            ..Default::default()
        }))
        .await;
    let page = ada_session.list(None, 0).await;
    assert_eq!(page.total, 1);
    assert_eq!(page.emoji[0].id, kept);
    assert_eq!(page.limits.unwrap().image_bytes, small);
    let too_big = world.add(&bearer(&bea), "again", &big).await;
    assert_eq!(too_big.status, StatusCode::PAYLOAD_TOO_LARGE);

    // The add rate: bea has one add in the window, so one more fits.
    created(
        &world
            .add(&bearer(&bea), "second", &png_seeded(32, 32, 1))
            .await,
    );
    let limited = world
        .add(&bearer(&bea), "third", &png_seeded(32, 32, 2))
        .await;
    assert_eq!(limited.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(limited.code(), "emoji_rate_limited");
    let retry: u64 = limited.headers[header::RETRY_AFTER]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!((1..=600).contains(&retry), "{retry}");

    // The per-server count: the limit is three.
    created(
        &world
            .add(&bearer(&ada), "third", &png_seeded(32, 32, 3))
            .await,
    );
    let full = world
        .add(&bearer(&ada), "fourth", &png_seeded(32, 32, 4))
        .await;
    assert_eq!(full.status, StatusCode::CONFLICT);
    assert_eq!(full.code(), "emoji_limit_reached");
}

#[tokio::test]
async fn pages_carry_the_revision_they_were_read_at() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let mut ada_session = world.sign_in(&ada).await;
    for n in 0..5_u8 {
        created(
            &world
                .add(&bearer(&ada), &format!("e{n}x"), &png_seeded(32, 32, n))
                .await,
        );
    }
    let first = ada_session.list(None, 2).await;
    assert_eq!((first.emoji.len(), first.total), (2, 5));
    let second = ada_session.list(first.next.clone(), 2).await;
    assert_eq!(second.revision, first.revision);
    assert_eq!(second.emoji.len(), 2);
    assert!(second.emoji[0].id > first.emoji[1].id);
    // A change while paging shows as a new marker on the next page.
    created(
        &world
            .add(&bearer(&ada), "late", &png_seeded(32, 32, 9))
            .await,
    );
    let third = ada_session.list(second.next.clone(), 2).await;
    assert_ne!(third.revision, first.revision);
    assert_eq!(third.emoji.len(), 2);
    assert!(third.next.is_none());
    let bad = ada_session
        .refused(Msg::ListEmoji(v1::ListEmoji {
            cursor: Some(Bytes::from_static(b"short")),
            limit: 0,
        }))
        .await;
    assert_eq!(bad.code, i32::from(v1::ErrorCode::Invalid));
}

#[tokio::test]
async fn bots_list_fetch_and_hear_emoji_and_change_them_only_by_scope() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let (_, _, reader) = create_account(
        &world.pool,
        Some(ada.id),
        "reader",
        "",
        Permissions::VIEW_CHANNEL,
    )
    .await
    .unwrap();
    let (_, _, maker) = create_account(
        &world.pool,
        Some(ada.id),
        "maker",
        "",
        Permissions::VIEW_CHANNEL | Permissions::CREATE_EMOJI,
    )
    .await
    .unwrap();
    let reader = format!("Bot {}", *reader);
    let maker = format!("Bot {}", *maker);

    let mut stream = events(&world, &reader).await;
    let refused = world.add(&reader, "readerjoy", &png(32, 32)).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    let (emoji, attachment, _) = created(&world.add(&maker, "makerjoy", &png(32, 32)).await);
    let heard = stream.next_of("emojiCreated").await;
    assert_eq!(heard["emoji"]["name"], "makerjoy");

    let listed = world.get(Some(&reader), "/api/v1/emoji?limit=10").await;
    assert_eq!(listed.status, StatusCode::OK, "{:?}", listed.json());
    assert_eq!(listed.json()["emojiPage"]["emoji"][0]["name"], "makerjoy");
    let image = world.get(Some(&reader), &image_path(&attachment)).await;
    assert_eq!(image.status, StatusCode::OK);

    let path = format!("/api/v1/emoji/{}", id_from_bytes(&emoji).unwrap());
    let delete = |authorization: String| {
        world.request(
            Request::builder()
                .method("DELETE")
                .uri(path.clone())
                .header(header::AUTHORIZATION, authorization)
                .body(Body::empty())
                .unwrap(),
        )
    };
    assert_eq!(delete(reader.clone()).await.status, StatusCode::FORBIDDEN);
    assert_eq!(delete(maker.clone()).await.status, StatusCode::NO_CONTENT);
    let gone = stream.next_of("emojiDeleted").await;
    assert_eq!(gone["emoji"]["name"], "makerjoy");
}

#[tokio::test]
async fn a_backup_restores_the_emoji_and_their_images() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let image = png(48, 48);
    let (_, attachment, revision) = created(&world.add(&bearer(&ada), "keepsake", &image).await);
    let tar = world.dir.path().join("backup.tar");
    ss_server::backup::write(&world.pool, world.dir.path(), &tar)
        .await
        .unwrap();

    let restored = tempfile::tempdir().unwrap();
    tar::Archive::new(std::fs::File::open(&tar).unwrap())
        .unpack(restored.path())
        .unwrap();
    let pool = Arc::new(
        db::Pool::open(restored.path().join("socialspeak.db"))
            .await
            .unwrap(),
    );
    let server = Arc::new(Server::open(Arc::clone(&pool)).await.unwrap());
    let id = id_from_bytes(&attachment).unwrap();
    {
        let mut conn = pool.write().await;
        let emoji = db::custom_emoji::by_attachment(&mut conn, id)
            .await
            .unwrap()
            .expect("the emoji survives the restore");
        assert_eq!(emoji.name, "keepsake");
        assert_eq!(
            ss_server::emoji::revision(&mut conn).await.unwrap(),
            revision.to_vec()
        );
    }
    let response = server
        .public_routes()
        .oneshot(
            Request::builder()
                .uri(image_path(&attachment))
                .header(header::AUTHORIZATION, bearer(&ada))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .unwrap();
    assert_eq!(body.as_ref(), image.as_slice());
}

/// A bot's server-sent event stream, read one `data:` line at a time.
struct Events {
    body: std::pin::Pin<
        Box<dyn futures::Stream<Item = Result<axum::body::Bytes, axum::Error>> + Send>,
    >,
    buffer: String,
}

impl Events {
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

async fn events(world: &World, authorization: &str) -> Events {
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
    let mut events = Events {
        body: Box::pin(response.into_body().into_data_stream()),
        buffer: String::new(),
    };
    events.next_of("welcome").await;
    events
}
