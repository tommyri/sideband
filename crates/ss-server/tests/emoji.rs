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

    /// One request through a fresh public router.
    async fn request(&self, request: Request<Body>) -> Reply {
        reply(self.server.public_routes().oneshot(request).await.unwrap()).await
    }

    /// `POST /api/v1/emoji` with `authorization` (`Bearer …` or `Bot …`).
    async fn add(&self, authorization: &str, name: &str, image: &[u8]) -> Reply {
        self.request(add_request(authorization, name, image)).await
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

async fn reply(response: axum::response::Response) -> Reply {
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

/// One multipart part; a `file` part gets a file name.
fn part(name: &str, data: &[u8]) -> Vec<u8> {
    let file = if name == "file" {
        "; filename=\"emoji\"\r\nContent-Type: application/octet-stream"
    } else {
        ""
    };
    let mut out =
        format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"{file}\r\n\r\n")
            .into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\r\n");
    out
}

fn closing() -> Vec<u8> {
    format!("--{BOUNDARY}--\r\n").into_bytes()
}

fn post(path: &str, authorization: &str, body: Body) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri(path)
        .header(header::AUTHORIZATION, authorization)
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={BOUNDARY}"),
        )
        .body(body)
        .unwrap()
}

fn add_request(authorization: &str, name: &str, image: &[u8]) -> Request<Body> {
    let mut body = part("name", name.as_bytes());
    body.extend(part("file", image));
    body.extend(closing());
    post("/api/v1/emoji", authorization, Body::from(body))
}

fn image_request(authorization: &str, attachment: &Bytes) -> Request<Body> {
    Request::builder()
        .uri(image_path(attachment))
        .header(header::AUTHORIZATION, authorization)
        .body(Body::empty())
        .unwrap()
}

/// A request body fed chunk by chunk; the channel holds one chunk, so a
/// send returns only once the server took the chunk before it.
fn channel_body() -> (tokio::sync::mpsc::Sender<Bytes>, Body) {
    let (sender, receiver) = tokio::sync::mpsc::channel::<Bytes>(1);
    let stream = futures::stream::unfold(receiver, |mut receiver| async move {
        receiver
            .recv()
            .await
            .map(|chunk| (Ok::<_, std::io::Error>(chunk), receiver))
    });
    (sender, Body::from_stream(stream))
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

fn jpeg(width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let pixels = vec![90_u8; usize::try_from(width * height * 3).unwrap()];
    image::codecs::jpeg::JpegEncoder::new(&mut out)
        .encode(&pixels, width, height, image::ExtendedColorType::Rgb8)
        .unwrap();
    out
}

/// One JPEG marker segment.
fn segment(code: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![0xFF, code];
    out.extend_from_slice(&u16::try_from(body.len() + 2).unwrap().to_be_bytes());
    out.extend_from_slice(body);
    out
}

/// A TIFF block (the body of EXIF) as a camera writes it: make, model,
/// `orientation` if given, a date, an EXIF directory with a user comment, a
/// GPS directory with a latitude, and an `IFD1` thumbnail.
fn camera_tiff(orientation: Option<u16>) -> Vec<u8> {
    let entry = |out: &mut Vec<u8>, tag: u16, kind: u16, count: u32, value: [u8; 4]| {
        out.extend_from_slice(&tag.to_be_bytes());
        out.extend_from_slice(&kind.to_be_bytes());
        out.extend_from_slice(&count.to_be_bytes());
        out.extend_from_slice(&value);
    };
    let at = |offset: usize| u32::try_from(offset).unwrap().to_be_bytes();
    let ifd0_entries: u16 = if orientation.is_some() { 6 } else { 5 };
    let make = 8 + 2 + 12 * usize::from(ifd0_entries) + 4;
    let exif_ifd = make + 40;
    let comment = exif_ifd + 18;
    let gps_ifd = comment + 22;
    let latitude = gps_ifd + 18;
    let ifd1 = latitude + 24;
    let mut out = b"MM\0*\0\0\0\x08".to_vec();
    out.extend_from_slice(&ifd0_entries.to_be_bytes());
    entry(&mut out, 0x010F, 2, 10, at(make));
    entry(&mut out, 0x0110, 2, 10, at(make + 10));
    if let Some(value) = orientation {
        let [high, low] = value.to_be_bytes();
        entry(&mut out, 0x0112, 3, 1, [high, low, 0, 0]);
    }
    entry(&mut out, 0x0132, 2, 20, at(make + 20));
    entry(&mut out, 0x8769, 4, 1, at(exif_ifd));
    entry(&mut out, 0x8825, 4, 1, at(gps_ifd));
    out.extend_from_slice(&at(ifd1));
    out.extend_from_slice(b"SecretCam\0SecretPro\x002026:12:06 12:00:00\0");
    out.extend_from_slice(&[0, 1]);
    entry(&mut out, 0x9286, 7, 22, at(comment));
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(b"ASCII\0\0\0secret comment");
    out.extend_from_slice(&[0, 1]);
    entry(&mut out, 0x0002, 5, 3, at(latitude));
    out.extend_from_slice(&[0; 4]);
    for value in [59_u32, 1, 54, 1, 50, 1] {
        out.extend_from_slice(&value.to_be_bytes());
    }
    out.extend_from_slice(&[0, 2]);
    entry(&mut out, 0x0201, 4, 1, at(ifd1 + 30));
    entry(&mut out, 0x0202, 4, 1, at(13));
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(b"THUMBNAILDATA");
    out
}

/// What a camera's EXIF, XMP and a comment would put in a file.
const PERSONAL: [&[u8]; 8] = [
    b"SecretCam",
    b"SecretPro",
    b"2026:12:06",
    b"secret comment",
    b"THUMBNAILDATA",
    b"xmpmeta",
    b"secret note",
    b"Author",
];

/// A camera JPEG: `exif` as its EXIF body, then XMP and a comment.
fn camera_jpeg(width: u32, height: u32, exif: &[u8]) -> Vec<u8> {
    let plain = jpeg(width, height);
    let mut app1 = b"Exif\0\0".to_vec();
    app1.extend_from_slice(exif);
    let mut out = plain[..2].to_vec();
    out.extend(segment(0xE1, &app1));
    out.extend(segment(0xE1, b"http://ns.adobe.com/xap/1.0/\0<x:xmpmeta/>"));
    out.extend(segment(0xFE, b"secret note"));
    out.extend_from_slice(&plain[2..]);
    out
}

/// The orientation the `image` crate reads, as the attachment store does.
fn read_orientation(bytes: &[u8]) -> image::metadata::Orientation {
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .unwrap();
    let mut decoder = reader.into_decoder().unwrap();
    image::ImageDecoder::orientation(&mut decoder).unwrap()
}

fn same_pixels(before: &[u8], after: &[u8]) {
    let before = image::load_from_memory(before).unwrap().to_rgba8();
    let after = image::load_from_memory(after).unwrap().to_rgba8();
    assert_eq!(before, after);
}

/// The CRC-32 a PNG chunk carries.
fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(u32::MAX, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
            if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            }
        })
    })
}

/// One PNG chunk with its CRC-32.
fn png_chunk(kind: [u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = u32::try_from(data.len()).unwrap().to_be_bytes().to_vec();
    let mut typed = kind.to_vec();
    typed.extend_from_slice(data);
    out.extend_from_slice(&typed);
    out.extend_from_slice(&crc32(&typed).to_be_bytes());
    out
}

/// A PNG with text, time, density, background and EXIF (GPS, no
/// orientation) chunks before its image data.
fn camera_png(width: u32, height: u32) -> Vec<u8> {
    let plain = png(width, height);
    let mut out = plain[..33].to_vec();
    for (kind, data) in [
        (*b"tEXt", &b"Author\0SecretCam"[..]),
        (*b"iTXt", &b"Location\0\0\0\0\0secret comment"[..]),
        (*b"tIME", &[7, 234, 12, 6, 12, 0, 0][..]),
        (*b"pHYs", &[0, 0, 11, 19, 0, 0, 11, 19, 1][..]),
        (*b"bKGD", &[0, 1, 0, 2, 0, 3][..]),
        (*b"eXIf", &camera_tiff(None)[..]),
    ] {
        out.extend(png_chunk(kind, data));
    }
    out.extend_from_slice(&plain[33..]);
    out
}

/// A looping GIF with a comment, an XMP application extension and a plain
/// text extension before its first frame, and the same GIF without them.
fn camera_gif() -> (Vec<u8>, Vec<u8>) {
    let mut plain = Vec::new();
    {
        let mut encoder = gif::Encoder::new(&mut plain, 64, 64, &[0, 0, 0, 255, 255, 255]).unwrap();
        encoder.set_repeat(gif::Repeat::Infinite).unwrap();
        for _ in 0..2 {
            let mut frame = gif::Frame::from_indexed_pixels(8, 8, vec![1; 64], None);
            frame.delay = 4;
            encoder.write_frame(&frame).unwrap();
        }
    }
    let text = [
        0x21, 0x01, 12, 0, 0, 0, 0, 8, 0, 8, 0, 8, 8, 0, 1, 2, b'h', b'i', 0,
    ];
    let first = plain
        .windows(2)
        .position(|pair| pair == [0x21, 0xF9])
        .unwrap();
    let mut out = plain[..first].to_vec();
    out.extend_from_slice(&[0x21, 0xFE, 11]);
    out.extend_from_slice(b"secret note");
    out.push(0);
    out.extend_from_slice(&[0x21, 0xFF, 11]);
    out.extend_from_slice(b"XMP DataXMP");
    out.push(9);
    out.extend_from_slice(b"<xmpmeta>");
    out.push(0);
    out.extend_from_slice(&text);
    out.extend_from_slice(&plain[first..]);
    // Every block before the first frame goes, plain text included.
    let expected = plain;
    (out, expected)
}

fn gif_frames(bytes: &[u8]) -> Vec<(u16, Vec<u8>)> {
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let mut decoder = options.read_info(std::io::Cursor::new(bytes)).unwrap();
    let mut frames = Vec::new();
    while let Some(frame) = decoder.read_next_frame().unwrap() {
        frames.push((frame.delay, frame.buffer.to_vec()));
    }
    frames
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    use std::fmt::Write;
    sha2::Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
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

/// A 128 x 128 GIF of `frames` frames of noise, which LZW cannot shrink.
fn noisy_gif(frames: u32) -> Vec<u8> {
    let palette: Vec<u8> = (0..=255_u8).flat_map(|n| [n, n, n]).collect();
    let mut state = 0x2545_f491_u32;
    let mut out = Vec::new();
    {
        let mut encoder = gif::Encoder::new(&mut out, 128, 128, &palette).unwrap();
        for _ in 0..frames {
            let pixels: Vec<u8> = (0..128 * 128)
                .map(|_| {
                    state ^= state << 13;
                    state ^= state >> 17;
                    state ^= state << 5;
                    state.to_le_bytes()[0]
                })
                .collect();
            let frame = gif::Frame::from_indexed_pixels(128, 128, pixels, None);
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
            avatar_revision: 1,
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
        // Every catalog alias counts: Slack's, and names kept from before #99.
        ("Thumbsup", png(32, 32), StatusCode::BAD_REQUEST, "name_built_in", "name"),
        ("thinking_face", png(32, 32), StatusCode::BAD_REQUEST, "name_built_in", "name"),
        ("thinking", png(32, 32), StatusCode::BAD_REQUEST, "name_built_in", "name"),
        ("shovel", png(32, 32), StatusCode::BAD_REQUEST, "name_built_in", "name"),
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

/// #78's collision rule: when the catalog grows to take a name a server's
/// custom emoji already has, that custom emoji wins on the server. It stays
/// listed, served and removable; only a new add under the name is refused.
#[tokio::test]
async fn a_custom_emoji_keeps_a_name_the_catalog_takes_later() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let mut session = world.sign_in(&ada).await;
    let image = png(48, 48);
    let (emoji_id, attachment, _) = created(&world.add(&bearer(&ada), "myshovel", &image).await);
    // `shovel` came with Emoji 16.0: rename the row as if it had been added
    // under that name before the catalog listed it.
    {
        let mut conn = world.pool.write().await;
        sqlx::query("UPDATE custom_emoji SET name = 'shovel' WHERE name = 'myshovel'")
            .execute(&mut *conn)
            .await
            .unwrap();
    }

    let page = session.list(None, 0).await;
    assert_eq!(page.total, 1);
    assert_eq!(page.emoji[0].name, "shovel");
    assert_eq!(page.emoji[0].id, emoji_id);
    let served = world
        .get(Some(&bearer(&ada)), &image_path(&attachment))
        .await;
    assert_eq!(served.status, StatusCode::OK);
    assert_eq!(served.body.as_ref(), image.as_slice());
    let again = world.add(&bearer(&ada), "shovel", &png(32, 32)).await;
    assert_eq!(
        (again.status, again.code().as_str()),
        (StatusCode::BAD_REQUEST, "name_built_in")
    );

    let removed = session.delete(&emoji_id).await;
    assert!(matches!(removed.msg, Some(Event::Ack(_))), "{removed:?}");
    assert_eq!(session.list(None, 0).await.total, 0);
    let after = world.add(&bearer(&ada), "shovel", &png(32, 32)).await;
    assert_eq!(after.code(), "name_built_in");
}

#[tokio::test]
async fn removing_your_own_needs_create_emoji_and_removing_any_needs_manage_emoji() {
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
    let (kept, _, _) = created(
        &world
            .add(&bearer(&bea), "bea3", &png_seeded(32, 32, 5))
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
    let forbidden = |reply: &v1::ServerEnvelope| matches!(&reply.msg, Some(Event::Error(error)) if error.code == i32::from(v1::ErrorCode::Forbidden));

    // CREATE_EMOJI removes your own emoji, not someone else's.
    let others = bea_session.delete(&adas).await;
    assert!(forbidden(&others), "{others:?}");
    let own = bea_session.delete(&beas).await;
    assert!(matches!(own.msg, Some(Event::Ack(_))), "{own:?}");

    // Without CREATE_EMOJI a member can neither add nor remove their own.
    let everyone = Permissions::EVERYONE.difference(Permissions::CREATE_EMOJI);
    set_everyone(&mut ada_session, everyone).await;
    let blocked = world
        .add(&bearer(&bea), "bea2", &png_seeded(32, 32, 3))
        .await;
    assert_eq!(blocked.status, StatusCode::FORBIDDEN);
    assert_eq!(blocked.code(), "forbidden");
    let lost = bea_session.delete(&kept).await;
    assert!(forbidden(&lost), "{lost:?}");
    assert_eq!(bea_session.list(None, 0).await.total, 2);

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
            expected: None,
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
    for emoji in [&adas, &kept] {
        let removed = cara_session.delete(emoji).await;
        assert!(matches!(removed.msg, Some(Event::Ack(_))), "{removed:?}");
    }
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

/// The image limit holds for the file as stored: one that grows past it
/// when its colour profile is given a neutral name is refused.
#[tokio::test]
async fn the_image_limit_holds_for_the_stored_file() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let mut session = world.sign_in(&ada).await;
    // A profile already in its stored form, compressed as the server does,
    // under a one-letter name: storing it adds ten bytes of name.
    let profile =
        ss_server::emoji::icc::sanitize(&moxcms::ColorProfile::new_display_p3().encode().unwrap())
            .unwrap()
            .unwrap();
    let mut iccp = b"a\0\0".to_vec();
    iccp.extend(miniz_oxide::deflate::compress_to_vec_zlib(&profile, 9));
    let plain = png_seeded(64, 64, 5);
    let mut upload = plain[..33].to_vec();
    upload.extend(png_chunk(*b"iCCP", &iccp));
    upload.extend_from_slice(&plain[33..]);
    let stored = ss_server::emoji::image::prepare(&upload, 50).unwrap().bytes;
    assert_eq!(stored.len(), upload.len() + 10);

    for (limit, name) in [(upload.len(), "grown"), (stored.len() - 1, "grown")] {
        session
            .ack(Msg::SetEmojiLimits(v1::SetEmojiLimits {
                image_bytes: Some(u64::try_from(limit).unwrap()),
                ..Default::default()
            }))
            .await;
        let refused = world.add(&bearer(&ada), name, &upload).await;
        assert_eq!(refused.status, StatusCode::PAYLOAD_TOO_LARGE, "{limit}");
        assert_eq!(refused.code(), "image_too_large");
    }
    session
        .ack(Msg::SetEmojiLimits(v1::SetEmojiLimits {
            image_bytes: Some(u64::try_from(stored.len()).unwrap()),
            ..Default::default()
        }))
        .await;
    created(&world.add(&bearer(&ada), "grown", &upload).await);
    assert_eq!(session.list(None, 0).await.total, 1);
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
    // Each event names the marker before it, so a bot can tell it missed one.
    assert_eq!(gone["previousRevision"], heard["revision"]);

    let mut ada_session = world.sign_in(&ada).await;
    ada_session
        .ack(Msg::SetEmojiLimits(v1::SetEmojiLimits {
            emoji: Some(9),
            ..Default::default()
        }))
        .await;
    let changed = stream.next_of("emojiLimitsChanged").await;
    assert_eq!(changed["limits"]["emoji"], 9);
    assert_eq!(changed["previousRevision"], gone["revision"]);
    assert_ne!(changed["revision"], gone["revision"]);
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

#[tokio::test]
async fn an_image_without_pixel_data_is_refused_and_never_listed() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let mut ada_session = world.sign_in(&ada).await;
    // The signature, an IHDR of 64 x 64, then IEND: 45 bytes, no IDAT.
    let mut bytes = png(64, 64)[..33].to_vec();
    bytes.extend_from_slice(&[0, 0, 0, 0]);
    bytes.extend_from_slice(b"IEND");
    bytes.extend_from_slice(&[0xAE, 0x42, 0x60, 0x82]);
    assert_eq!(bytes.len(), 45);
    let refused = world.add(&bearer(&ada), "hollow", &bytes).await;
    assert_eq!(
        refused.status,
        StatusCode::BAD_REQUEST,
        "{:?}",
        refused.json()
    );
    assert_eq!(refused.code(), "image_unreadable");
    assert_eq!(refused.json()["field"], "file");
    assert_eq!(ada_session.list(None, 0).await.total, 0);
}

#[tokio::test]
async fn losing_create_emoji_while_the_image_streams_refuses_the_add() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let bea = world.member(&ada, "bea").await;
    let mut ada_session = world.sign_in(&ada).await;
    let image = png(64, 64);
    let (sender, body) = channel_body();
    let pending = tokio::spawn(world.server.public_routes().oneshot(post(
        "/api/v1/emoji",
        &bearer(&bea),
        body,
    )));
    let mut head = part("name", b"slowpoke");
    head.extend(
        format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"e\"\r\n\r\n"
        )
        .as_bytes(),
    );
    head.extend_from_slice(&image[..8]);
    sender.send(Bytes::from(head)).await.unwrap();
    sender
        .send(Bytes::copy_from_slice(&image[8..16]))
        .await
        .unwrap();
    // The second chunk is only read from inside the file field, so the name
    // was admitted before this send returns.
    sender
        .send(Bytes::copy_from_slice(&image[16..24]))
        .await
        .unwrap();
    set_everyone(
        &mut ada_session,
        Permissions::EVERYONE.difference(Permissions::CREATE_EMOJI),
    )
    .await;
    let mut rest = image[24..].to_vec();
    rest.extend_from_slice(b"\r\n");
    rest.extend(closing());
    sender.send(Bytes::from(rest)).await.unwrap();
    drop(sender);
    let answer = reply(timeout(DEADLINE, pending).await.unwrap().unwrap().unwrap()).await;
    assert_eq!(answer.status, StatusCode::FORBIDDEN, "{:?}", answer.json());
    assert_eq!(answer.code(), "forbidden");
    assert_eq!(ada_session.list(None, 0).await.total, 0);
}

#[tokio::test]
async fn fields_before_the_name_are_refused_unread_and_refusals_cost_no_upload_allowance() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let bea = world.member(&ada, "bea").await;
    let mut ada_session = world.sign_in(&ada).await;

    // A field before the name is refused without reading it: the body
    // never ends, so only an answer that skips it can arrive.
    let (sender, body) = channel_body();
    let pending = tokio::spawn(world.server.public_routes().oneshot(post(
        "/api/v1/emoji",
        &bearer(&bea),
        body,
    )));
    let mut junk = format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"junk\"\r\n\r\n")
        .into_bytes();
    junk.extend(vec![b'x'; 64 * 1024]);
    sender.send(Bytes::from(junk)).await.unwrap();
    let answer = reply(
        timeout(DEADLINE, pending)
            .await
            .expect("answered without reading the field")
            .unwrap()
            .unwrap(),
    )
    .await;
    assert_eq!(answer.status, StatusCode::BAD_REQUEST);
    assert_eq!(answer.code(), "field_order");
    assert_eq!(answer.json()["field"], "name");
    drop(sender);

    // Refused adds spend none of the shared upload allowance (burst 10).
    set_everyone(
        &mut ada_session,
        Permissions::EVERYONE.difference(Permissions::CREATE_EMOJI),
    )
    .await;
    let routes = world.server.public_routes();
    for n in 0..12_u8 {
        let refused = reply(
            routes
                .clone()
                .oneshot(add_request(
                    &bearer(&bea),
                    &format!("try{n}x"),
                    &png(32, 32),
                ))
                .await
                .unwrap(),
        )
        .await;
        assert_eq!(refused.status, StatusCode::FORBIDDEN, "add {n}");
        assert_eq!(refused.code(), "forbidden", "add {n}");
    }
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
    let mut body = part(
        "channel_id",
        id_from_bytes(&channel).unwrap().to_string().as_bytes(),
    );
    body.extend(part("file", b"plain text attachment"));
    body.extend(closing());
    let upload = reply(
        routes
            .clone()
            .oneshot(post("/api/v1/attachments", &bearer(&bea), Body::from(body)))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(upload.status, StatusCode::OK, "{:?}", upload.json());
}

#[tokio::test]
async fn add_rate_refusals_cost_no_upload_allowance() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let bea = world.member(&ada, "bea").await;
    let mut ada_session = world.sign_in(&ada).await;
    ada_session
        .ack(Msg::SetEmojiLimits(v1::SetEmojiLimits {
            adds_per_10_minutes: Some(1),
            ..Default::default()
        }))
        .await;
    let routes = world.server.public_routes();
    created(
        &reply(
            routes
                .clone()
                .oneshot(add_request(&bearer(&bea), "onlyone", &png(32, 32)))
                .await
                .unwrap(),
        )
        .await,
    );
    // The upload rate allows a burst of 10; one is spent above.
    for n in 0..11_u8 {
        let refused = reply(
            routes
                .clone()
                .oneshot(add_request(
                    &bearer(&bea),
                    &format!("more{n}x"),
                    &png_seeded(32, 32, n),
                ))
                .await
                .unwrap(),
        )
        .await;
        assert_eq!(refused.status, StatusCode::TOO_MANY_REQUESTS, "add {n}");
        assert_eq!(refused.code(), "emoji_rate_limited", "add {n}");
    }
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
    let mut body = part(
        "channel_id",
        id_from_bytes(&channel).unwrap().to_string().as_bytes(),
    );
    body.extend(part("file", b"plain text attachment"));
    body.extend(closing());
    let upload = reply(
        routes
            .clone()
            .oneshot(post("/api/v1/attachments", &bearer(&bea), Body::from(body)))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(upload.status, StatusCode::OK, "{:?}", upload.json());
}

#[tokio::test]
#[allow(clippy::too_many_lines, reason = "one table of refusals")]
async fn every_refusal_of_the_add_route_carries_a_code() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let auth = bearer(&ada);
    let image = png(32, 32);
    let body = |parts: &[(&str, &[u8])], close: bool| {
        let mut out = Vec::new();
        for (name, data) in parts {
            out.extend(part(name, data));
        }
        if close {
            out.extend(closing());
        }
        Body::from(out)
    };
    let big = vec![0x89_u8; 700 * 1024];
    let cases: Vec<(&str, Request<Body>, StatusCode, &str, Value)> = vec![
        (
            "file first",
            post(
                "/api/v1/emoji",
                &auth,
                body(&[("file", &image), ("name", b"late")], true),
            ),
            StatusCode::BAD_REQUEST,
            "field_order",
            "name".into(),
        ),
        (
            "nothing",
            post("/api/v1/emoji", &auth, body(&[], true)),
            StatusCode::BAD_REQUEST,
            "name_missing",
            "name".into(),
        ),
        (
            "no file",
            post("/api/v1/emoji", &auth, body(&[("name", b"lonely")], true)),
            StatusCode::BAD_REQUEST,
            "file_missing",
            "file".into(),
        ),
        (
            "name twice",
            post(
                "/api/v1/emoji",
                &auth,
                body(&[("name", b"twice"), ("name", b"again")], true),
            ),
            StatusCode::BAD_REQUEST,
            "field_order",
            "file".into(),
        ),
        (
            "extra field",
            post(
                "/api/v1/emoji",
                &auth,
                body(
                    &[("name", b"extra"), ("file", &image), ("more", b"x")],
                    true,
                ),
            ),
            StatusCode::BAD_REQUEST,
            "field_unexpected",
            Value::Null,
        ),
        (
            "truncated",
            post(
                "/api/v1/emoji",
                &auth,
                body(&[("name", b"cut"), ("file", &image)], false),
            ),
            StatusCode::BAD_REQUEST,
            "upload_invalid",
            Value::Null,
        ),
        (
            "over the body cap",
            post(
                "/api/v1/emoji",
                &auth,
                body(&[("name", b"huge"), ("file", &big)], true),
            ),
            StatusCode::PAYLOAD_TOO_LARGE,
            "image_too_large",
            "file".into(),
        ),
        (
            "not multipart",
            Request::builder()
                .method("POST")
                .uri("/api/v1/emoji")
                .header(header::AUTHORIZATION, &auth)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("{}"))
                .unwrap(),
            StatusCode::BAD_REQUEST,
            "upload_invalid",
            Value::Null,
        ),
        (
            "no credentials",
            add_request("", "nobody", &image),
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            Value::Null,
        ),
        (
            "unknown session",
            add_request("Bearer not-a-session", "nobody", &image),
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            Value::Null,
        ),
    ];
    for (case, request, status, code, field) in cases {
        let answer = world.request(request).await;
        assert_eq!(answer.status, status, "{case}: {:?}", answer.json());
        assert_eq!(answer.code(), code, "{case}");
        assert_eq!(answer.json()["field"], field, "{case}");
        assert!(answer.json()["error"].is_string(), "{case}");
    }
    assert_eq!(ada_session_total(&world, &ada).await, 0);

    // The shared upload rate (burst 10) answers with its own code.
    let routes = world.server.public_routes();
    for n in 0..10_u8 {
        created(
            &reply(
                routes
                    .clone()
                    .oneshot(add_request(
                        &auth,
                        &format!("burst{n}x"),
                        &png_seeded(32, 32, n),
                    ))
                    .await
                    .unwrap(),
            )
            .await,
        );
    }
    let limited = reply(
        routes
            .clone()
            .oneshot(add_request(&auth, "burstover", &png_seeded(32, 32, 99)))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(limited.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(limited.code(), "upload_rate_limited");
    assert!(limited.headers.contains_key(header::RETRY_AFTER));
}

async fn ada_session_total(world: &World, ada: &Account) -> u32 {
    world.sign_in(ada).await.list(None, 0).await.total
}

/// Adds `upload` as `name` and returns what is served for it and its
/// listing.
async fn add_and_serve(
    world: &World,
    ada: &Account,
    session: &mut Session,
    name: &str,
    upload: &[u8],
) -> (Bytes, v1::CustomEmoji) {
    let added = world.add(&bearer(ada), name, upload).await;
    let (_, attachment, _) = created(&added);
    let served = world
        .get(Some(&bearer(ada)), &image_path(&attachment))
        .await;
    assert_eq!(served.status, StatusCode::OK, "{name}");
    assert_eq!(
        served.headers[header::ETAG].to_str().unwrap(),
        format!("\"{}\"", sha256_hex(&served.body)),
        "{name}"
    );
    let page = session.list(None, 0).await;
    let listed = page
        .emoji
        .into_iter()
        .find(|emoji| emoji.name == name)
        .unwrap();
    assert_eq!(
        listed.size,
        u64::try_from(served.body.len()).unwrap(),
        "{name}"
    );
    // The add's answer and the listing agree on the size as shown.
    let announced = &added.json()["emoji"];
    assert_eq!(announced["width"], listed.width, "{name}");
    assert_eq!(announced["height"], listed.height, "{name}");
    (served.body, listed)
}

fn assert_no_personal(name: &str, bytes: &[u8]) {
    for field in PERSONAL {
        assert!(
            !contains(bytes, field),
            "{name}: {:?}",
            String::from_utf8_lossy(field)
        );
    }
}

#[tokio::test]
async fn jpeg_metadata_is_removed_and_its_orientation_kept() {
    use image::metadata::Orientation;
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let mut session = world.sign_in(&ada).await;

    // Stored 64 x 48, turned a quarter turn by orientation 6: shown 48 x 64.
    let photo = camera_jpeg(64, 48, &camera_tiff(Some(6)));
    assert!(contains(&photo, b"SecretCam") && contains(&photo, b"THUMBNAILDATA"));
    assert_eq!(read_orientation(&photo), Orientation::Rotate90);
    let (served, listed) = add_and_serve(&world, &ada, &mut session, "turned", &photo).await;
    assert_no_personal("turned", &served);
    assert_ne!(&served[..], &photo[..]);
    assert_eq!(read_orientation(&served), Orientation::Rotate90);
    // EXIF holds the orientation and nothing else.
    let mut minimal = vec![0xFF, 0xE1, 0, 34];
    minimal.extend_from_slice(
        b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0",
    );
    assert!(contains(&served, &minimal));
    same_pixels(&photo, &served);
    assert_eq!((listed.width, listed.height), (48, 64));

    // Without an orientation, no EXIF is left at all.
    let upright = camera_jpeg(64, 48, &camera_tiff(None));
    let (served, listed) = add_and_serve(&world, &ada, &mut session, "upright", &upright).await;
    assert_no_personal("upright", &served);
    assert!(!contains(&served, b"Exif"));
    assert_eq!(read_orientation(&served), Orientation::NoTransforms);
    same_pixels(&upright, &served);
    assert_eq!((listed.width, listed.height), (64, 48));

    // A malformed EXIF block is dropped, not trusted.
    let mut broken = camera_tiff(Some(6));
    broken[4..8].copy_from_slice(&[0x7F, 0xFF, 0, 0]);
    let odd = camera_jpeg(64, 48, &broken);
    let (served, listed) = add_and_serve(&world, &ada, &mut session, "odd", &odd).await;
    assert_no_personal("odd", &served);
    assert!(!contains(&served, b"Exif"));
    assert_eq!((listed.width, listed.height), (64, 48));

    // The size rule reads the shown sides as well as the stored ones.
    let wide = camera_jpeg(200, 48, &camera_tiff(Some(6)));
    let refused = world.add(&bearer(&ada), "wide", &wide).await;
    assert_eq!(refused.code(), "image_dimensions");
}

#[tokio::test]
async fn png_and_gif_metadata_is_removed_and_how_they_look_kept() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let mut session = world.sign_in(&ada).await;

    let drawing = camera_png(64, 40);
    let (served, listed) = add_and_serve(&world, &ada, &mut session, "drawing", &drawing).await;
    assert_no_personal("drawing", &served);
    for gone in [&b"tEXt"[..], b"iTXt", b"tIME", b"eXIf"] {
        assert!(!contains(&served, gone), "{gone:?}");
    }
    assert!(contains(&served, b"pHYs") && contains(&served, b"bKGD"));
    same_pixels(&drawing, &served);
    assert_eq!((listed.width, listed.height), (64, 40));

    let (animation, expected) = camera_gif();
    let (served, listed) = add_and_serve(&world, &ada, &mut session, "animation", &animation).await;
    assert_no_personal("animation", &served);
    assert!(!contains(&served, b"XMP"));
    assert!(contains(&served, b"NETSCAPE2.0"));
    // Plain text is a free-text field no decoder the app uses draws.
    assert!(!contains(&served, &[0x21, 0x01]));
    assert_eq!(&served[..], &expected[..]);
    assert_eq!(gif_frames(&animation), gif_frames(&served));
    assert!(listed.animated);
}

/// A limits change, then an add, then a reconnect: every event names the
/// marker before it, so a connection that missed the limits change sees the
/// gap at the add and refetches, and one that heard it applies the add
/// knowing the limits it holds are current.
#[tokio::test]
async fn a_missed_limits_change_shows_as_a_gap_at_the_next_add() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let bea = world.member(&ada, "bea").await;
    let mut ada_session = world.sign_in(&ada).await;
    let mut bea_session = world.sign_in(&bea).await;
    let welcome_marker = |session: &Session| {
        session
            .welcome
            .snapshot
            .as_ref()
            .unwrap()
            .emoji_revision
            .clone()
            .unwrap()
    };
    let held = welcome_marker(&bea_session);

    ada_session
        .ack(Msg::SetEmojiLimits(v1::SetEmojiLimits {
            frames: Some(7),
            ..Default::default()
        }))
        .await;
    // Every connection hears the new limits with the marker they follow.
    let changed = bea_session
        .event(|event| match event {
            Event::EmojiLimitsChanged(changed) => Some(changed),
            _ => None,
        })
        .await;
    assert_eq!(changed.previous_revision, held);
    assert_ne!(changed.revision, held);
    assert_eq!(changed.limits.unwrap().frames, 7);
    assert_eq!(
        changed.ceilings.unwrap(),
        ss_server::emoji::Limits::CEILINGS.to_proto()
    );

    let (_, _, revision) = created(&world.add(&bearer(&ada), "ourwave", &png(64, 64)).await);
    let added = bea_session
        .event(|event| match event {
            Event::EmojiCreated(created) => Some(created),
            _ => None,
        })
        .await;
    assert_eq!(added.revision, revision);
    // A client that heard the limits change holds its marker: the add
    // follows on, and it applies it.
    assert_eq!(added.previous_revision, changed.revision);
    // A client that missed it still holds the sign-in marker: the add does
    // not follow on, so it refetches and gets the new limits.
    assert_ne!(added.previous_revision, held);
    let page = bea_session.list(None, 0).await;
    assert_eq!(page.limits.unwrap().frames, 7);
    assert_eq!(page.revision, revision);

    // On reconnect the snapshot's marker is the add's, which the client
    // reaches only by applying every event or by the refetch.
    drop(bea_session);
    let again = world.sign_in(&bea).await;
    assert_eq!(welcome_marker(&again), revision);
}

/// Two adds at once: their events are published after the write lock is
/// released, so they can arrive in either order. A client that applies an
/// event only when it follows on from the marker it holds, and refetches
/// otherwise, ends with the server's set and marker in both orders.
#[tokio::test]
async fn concurrent_adds_leave_every_client_with_the_servers_set() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let bea = world.member(&ada, "bea").await;
    let mut bea_session = world.sign_in(&bea).await;
    let held = bea_session
        .welcome
        .snapshot
        .as_ref()
        .unwrap()
        .emoji_revision
        .clone()
        .unwrap();
    let (ada_bearer, bea_bearer) = (bearer(&ada), bearer(&bea));
    let (one, two) = (png_seeded(32, 32, 1), png_seeded(32, 32, 2));
    let (first, second) = tokio::join!(
        world.add(&ada_bearer, "first", &one),
        world.add(&bea_bearer, "second", &two),
    );
    created(&first);
    created(&second);
    let mut heard = Vec::new();
    while heard.len() < 2 {
        heard.push(
            bea_session
                .event(|event| match event {
                    Event::EmojiCreated(created) => Some(created),
                    _ => None,
                })
                .await,
        );
    }
    // The two events chain: one follows the sign-in marker, the other the
    // first one's.
    let starts = heard
        .iter()
        .filter(|event| event.previous_revision == held)
        .count();
    assert_eq!(starts, 1);
    assert!(
        heard
            .iter()
            .any(|a| heard.iter().any(|b| a.revision == b.previous_revision))
    );

    let page = bea_session.list(None, 0).await;
    let mut server: Vec<String> = page.emoji.iter().map(|emoji| emoji.name.clone()).collect();
    server.sort();
    for order in [[0, 1], [1, 0]] {
        let mut marker = held.clone();
        let mut names: Vec<String> = Vec::new();
        for index in order {
            let event = &heard[index];
            if event.previous_revision == marker {
                names.push(event.emoji.as_ref().unwrap().name.clone());
                marker = event.revision.clone();
            } else {
                // A gap: refetch, as a client does.
                names = page.emoji.iter().map(|emoji| emoji.name.clone()).collect();
                marker = page.revision.clone();
            }
        }
        names.sort();
        assert_eq!(names, server, "{order:?}");
        assert_eq!(marker, page.revision, "{order:?}");
    }
}

#[tokio::test]
async fn limit_edits_write_only_their_fields_and_limit_changes_move_the_marker() {
    use ss_server::{
        handlers::EmojiCommands,
        perms::PermissionService,
        storage::{Store, UploadPolicy},
    };
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let marker = |pool: Arc<db::Pool>| async move {
        let mut conn = pool.write().await;
        ss_server::emoji::revision(&mut conn).await.unwrap()
    };
    let start = marker(Arc::clone(&world.pool)).await;

    // The operator lowers the frame ceiling below the stored 50: the
    // effective limit changes, so the marker does, once.
    let lowered = UploadPolicy {
        emoji: ss_server::emoji::Limits {
            frames: 10,
            ..ss_server::emoji::Limits::CEILINGS
        },
        ..UploadPolicy::default()
    };
    let _restarted = Server::open_with(Arc::clone(&world.pool), lowered.clone())
        .await
        .unwrap();
    let after_restart = marker(Arc::clone(&world.pool)).await;
    assert_ne!(after_restart, start);
    let _again = Server::open_with(Arc::clone(&world.pool), lowered.clone())
        .await
        .unwrap();
    assert_eq!(marker(Arc::clone(&world.pool)).await, after_restart);

    // A manager then changes only the image limit.
    let perms = Arc::new(
        PermissionService::open(Arc::clone(&world.pool))
            .await
            .unwrap(),
    );
    let files = Store::open_with_policy(Arc::clone(&world.pool), lowered)
        .await
        .unwrap();
    let commands = EmojiCommands::new(perms, files);
    let command = Msg::SetEmojiLimits(v1::SetEmojiLimits {
        image_bytes: Some(1000),
        ..Default::default()
    });
    let reply = commands.dispatch(ada.id, &command).await.unwrap().unwrap();
    assert!(
        matches!(&reply.ack, v1::ack::Result::EmojiLimits(limits) if limits.frames == 10 && limits.image_bytes == 1000),
        "{reply:?}"
    );
    let after_edit = marker(Arc::clone(&world.pool)).await;
    assert_ne!(after_edit, after_restart);
    // The change goes to every connection with the marker before and after.
    match &reply.events[..] {
        [Event::EmojiLimitsChanged(changed)] => {
            assert_eq!(changed.previous_revision, after_restart);
            assert_eq!(changed.revision, after_edit);
            assert_eq!(changed.limits.as_ref().unwrap().image_bytes, 1000);
            assert_eq!(changed.ceilings.as_ref().unwrap().frames, 10);
        }
        other => panic!("expected one EmojiLimitsChanged, got {other:?}"),
    }
    {
        let mut conn = world.pool.write().await;
        let frames = db::settings::get(&mut conn, ss_server::emoji::MAX_FRAMES_KEY)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            frames.value, "50",
            "an untouched field keeps its stored value"
        );
    }
    // The same value again changes nothing, so the marker stays and no
    // event is sent.
    let same = commands.dispatch(ada.id, &command).await.unwrap().unwrap();
    assert!(same.events.is_empty(), "{:?}", same.events);
    assert_eq!(marker(Arc::clone(&world.pool)).await, after_edit);

    // Raising the ceiling again restores the stored 50 and moves the marker.
    let _raised = Server::open_with(Arc::clone(&world.pool), UploadPolicy::default())
        .await
        .unwrap();
    assert_ne!(marker(Arc::clone(&world.pool)).await, after_edit);
    let mut ada_session = world.sign_in(&ada).await;
    let page = ada_session.list(None, 0).await;
    assert_eq!(page.limits.unwrap().frames, 50);
}

#[tokio::test]
async fn a_deleted_members_emoji_stay_until_a_manager_removes_them() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let bea = world.member(&ada, "bea").await;
    let (emoji, attachment, _) = created(&world.add(&bearer(&bea), "legacy", &png(40, 40)).await);
    ss_server::handlers::delete_account(&world.pool, "bea")
        .await
        .unwrap();
    let mut ada_session = world.sign_in(&ada).await;
    let page = ada_session.list(None, 0).await;
    assert_eq!(page.total, 1);
    assert_eq!(page.emoji[0].created_by, id_to_bytes(bea.id));
    let served = world
        .get(Some(&bearer(&ada)), &image_path(&attachment))
        .await;
    assert_eq!(served.status, StatusCode::OK);
    let removed = ada_session.delete(&emoji).await;
    assert!(matches!(removed.msg, Some(Event::Ack(_))), "{removed:?}");
    assert_eq!(ada_session.list(None, 0).await.total, 0);
}

#[tokio::test]
async fn ended_sessions_and_banned_members_are_refused_by_the_emoji_routes() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let bea = world.member(&ada, "bea").await;
    let cara = world.member(&ada, "cara").await;
    let dan = world.member(&ada, "dan").await;
    let mut ada_session = world.sign_in(&ada).await;
    let (_, attachment, _) = created(&world.add(&bearer(&ada), "shared", &png(40, 40)).await);
    for account in [&bea, &cara, &dan] {
        let served = world
            .get(Some(&bearer(account)), &image_path(&attachment))
            .await;
        assert_eq!(served.status, StatusCode::OK);
    }
    {
        let mut conn = world.pool.write().await;
        sqlx::query("UPDATE sessions SET expires_at = 1 WHERE user_id = ?")
            .bind(bea.id)
            .execute(&mut *conn)
            .await
            .unwrap();
        sqlx::query("DELETE FROM sessions WHERE user_id = ?")
            .bind(cara.id)
            .execute(&mut *conn)
            .await
            .unwrap();
    }
    ada_session
        .ack(Msg::BanUser(v1::BanUser {
            user_id: id_to_bytes(dan.id),
            reason: String::new(),
            expires_at: None,
        }))
        .await;
    for (who, account) in [("expired", &bea), ("revoked", &cara), ("banned", &dan)] {
        let image = world
            .get(Some(&bearer(account)), &image_path(&attachment))
            .await;
        assert_eq!(image.status, StatusCode::UNAUTHORIZED, "{who}");
        assert_eq!(image.code(), "unauthorized", "{who}");
        let add = world.add(&bearer(account), "intruder", &png(32, 32)).await;
        assert_eq!(add.status, StatusCode::UNAUTHORIZED, "{who}");
        assert_eq!(add.code(), "unauthorized", "{who}");
    }
}

#[tokio::test]
async fn the_image_route_has_its_own_transfer_allowance() {
    let world = World::new().await;
    let ada = world.owner("ada").await;
    let auth = bearer(&ada);
    let mut ada_session = world.sign_in(&ada).await;
    ada_session
        .ack(Msg::SetEmojiLimits(v1::SetEmojiLimits {
            image_bytes: Some(512 * 1024),
            ..Default::default()
        }))
        .await;
    // Over two 64 KiB transfer chunks, so an unread body keeps its transfer.
    let heavy = noisy_gif(12);
    assert!(heavy.len() > 2 * 64 * 1024, "{}", heavy.len());
    let (_, attachment, _) = created(&world.add(&auth, "busy", &heavy).await);
    let routes = world.server.public_routes();
    let mut open = Vec::new();
    for _ in 0..16 {
        let response = routes
            .clone()
            .oneshot(image_request(&auth, &attachment))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        // The unread body holds its transfer.
        open.push(response);
    }
    let over = reply(
        routes
            .clone()
            .oneshot(image_request(&auth, &attachment))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(over.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(over.code(), "too_many_transfers");
    assert!(over.headers.contains_key(header::RETRY_AFTER));
    // Adding spends an attachment transfer, which the open images do not use.
    created(
        &reply(
            routes
                .clone()
                .oneshot(add_request(&auth, "stillfine", &png_seeded(32, 32, 7)))
                .await
                .unwrap(),
        )
        .await,
    );
    drop(open);
    // Each transfer ends once its task notices the dropped body, a moment later.
    timeout(DEADLINE, async {
        loop {
            let again = routes
                .clone()
                .oneshot(image_request(&auth, &attachment))
                .await
                .unwrap();
            if again.status() == StatusCode::OK {
                break;
            }
            assert_eq!(again.status(), StatusCode::TOO_MANY_REQUESTS);
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("dropped images free their transfers");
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
