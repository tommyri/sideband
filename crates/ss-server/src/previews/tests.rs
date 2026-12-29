//! Mock-server checks for fetch, cache, and suppression.

use std::{
    net::IpAddr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use futures::StreamExt;
use ss_core::Id;
use ss_proto::v1::server_envelope;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    time::timeout,
};

use crate::{
    db::{self, NewMessage, PreviewStatus, link_previews, messages},
    events::EventBus,
};

use super::{
    PreviewJob, Size,
    fetch::{Fetcher, Lookup},
    worker::enrich,
};

const OG: &[u8] = br#"<html><head>
<meta property="og:title" content="Hello">
<meta property="og:description" content="A page">
<meta property="og:image" content="https://cdn.example/a.png">
<meta property="og:site_name" content="Example">
</head></html>"#;

pub(super) struct Mock {
    pub(super) hits: Arc<AtomicUsize>,
    agent: Arc<Mutex<String>>,
    pub(super) port: u16,
}

pub(super) async fn mock() -> Mock {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let hits = Arc::new(AtomicUsize::new(0));
    let agent = Arc::new(Mutex::new(String::new()));
    let hits_task = Arc::clone(&hits);
    let agent_task = Arc::clone(&agent);
    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            hits_task.fetch_add(1, Ordering::SeqCst);
            let mut buf = [0_u8; 2048];
            let n = sock.read(&mut buf).await.unwrap_or(0);
            let request = String::from_utf8_lossy(buf.get(..n).unwrap_or(&[]));
            remember_agent(&request, &agent_task);
            let mut path = request.split_whitespace().nth(1).unwrap_or("/").to_owned();
            if request.contains("citationstyles") {
                path.insert_str(0, "/cite");
            }
            let (status, kind, extra, body) = routed(&path, port);
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n",
                body.len()
            );
            let _ = sock.write_all(head.as_bytes()).await;
            let _ = sock.write_all(&body).await;
        }
    });
    Mock { hits, agent, port }
}

fn routed(path: &str, port: u16) -> (u16, &'static str, String, Vec<u8>) {
    match path {
        "/og" => (200, "text/html; charset=utf-8", String::new(), OG.to_vec()),
        "/go" => (
            302,
            "text/plain",
            "Location: http://10.1.2.3/secret\r\n".into(),
            Vec::new(),
        ),
        "/login" => (200, "text/html", String::new(), br#"<title>Log in to X / X</title><meta property="og:image" content="https://cdn.example/logo.png">"#.to_vec()),
        "/short" => (
            301,
            "text/html",
            format!("Location: http://landed.test:{port}/story\r\n"),
            Vec::new(),
        ),
        "/story" => (
            200,
            "text/html",
            String::new(),
            br#"<title>Story</title><link rel="icon" href="/favicon.ico">
                <link rel="icon" sizes="16x16" href="https://landed.test/16.png">
                <link rel="apple-touch-icon" href="https://landed.test/touch.png?a=1&amp;b=2">
                <link rel="icon" type="image/svg+xml" sizes="any" href="https://landed.test/x">"#
                .to_vec(),
        ),
        "/programme" => (
            200,
            "application/pdf",
            "Content-Disposition: inline; filename=\"login.pdf\"\r\n".into(),
            vec![b'%'; 3000],
        ),
        "/icon" => (200, "text/html", String::new(), br#"<link rel="icon" href="/icon.png">"#.to_vec()),
        "/image" => {
            let mut data = std::io::Cursor::new(Vec::new());
            image::RgbImage::new(800, 400).write_to(&mut data, image::ImageFormat::Png).unwrap();
            (200, "image/png", String::new(), data.into_inner())
        }
        "/moved" | "/moved-again" | "/around" | "/elsewhere" => {
            let next = match path {
                "/moved" => "preview.test:{port}/image",
                "/moved-again" => "preview.test:{port}/moved",
                "/around" => "preview.test:{port}/around",
                _ => "denied.test:{port}/image",
            }
            .replace("{port}", &port.to_string());
            (307, "text/plain", format!("Location: http://{next}\r\n"), Vec::new())
        }
        "/recipe" => (
            200,
            "text/html",
            String::new(),
            br#"<meta property="og:title" content="Pancakes">
                <meta property="og:image" content="http://cdn.example/plain.jpg">
                <meta property="og:image:secure_url" content="https://cdn.example/cover.jpg">
                <meta name="twitter:image" content="https://cdn.example/cover.jpg">
                <meta name="twitter:image:src" content="https://cdn.example/ignored.jpg">
                <script type="application/ld+json">{"@type":"Recipe","name":"Pancakes",
                  "image":["https://cdn.example/square.jpg","https://cdn.example/table.jpg"]}</script>"#
                .to_vec(),
        ),
        "/feed?token=Ab12Cd34Ef56Gh78" => (
            200,
            "application/rss+xml; charset=utf-8",
            String::new(),
            feed(port),
        ),
        "/spoof" => (200, "image/jpeg", String::new(), OG.to_vec()),
        "/oversized" => (200, "image/png", String::new(), vec![0; 4 * 1024 * 1024 + 1]),
        "/huge" => (200, "text/html", String::new(), huge()),
        // A short video link redirects to a watch page with JSON discovery.
        "/abc123" => (
            302,
            "text/plain",
            format!("Location: http://preview.test:{port}/watch?v=abc123\r\n"),
            Vec::new(),
        ),
        "/watch?v=abc123" => (200, "text/html", String::new(), embed(port)),
        "/alex/status/123" => (
            200,
            "text/html",
            String::new(),
            br#"<meta name="twitter:title" content="Alex">
                <meta name="twitter:description" content="Game night &amp; pizza">
                <meta name="twitter:image" content="https://cdn.example/game.jpg">"#
                .to_vec(),
        ),
        "/oembed.json" => (
            200,
            "application/json",
            String::new(),
            br#"{"title":"Clip","provider_name":"Tube","thumbnail_url":"https://i.example/t.jpg"}"#
                .to_vec(),
        ),
        _ => resource(path, port),
    }
}

fn resource(path: &str, port: u16) -> (u16, &'static str, String, Vec<u8>) {
    match path {
        // A publisher that turns servers away, one that shows a notice, and one
        // that describes the paper.
        "/cite/10.1/closed" | "/cite/10.1/notice" | "/cite/10.1/open" => (
            200,
            "application/vnd.citationstyles.csl+json",
            String::new(),
            br#"{"title":"Low tide","author":[{"given":"Liv","family":"Berg"}],"container-title":"Sea",
                "issued":{"date-parts":[[2026,4,2]]}}"#
                .to_vec(),
        ),
        "/10.1/closed" => (403, "text/html", String::new(), b"<title>Low tide</title>".to_vec()),
        "/10.1/notice" => (
            200,
            "text/html",
            String::new(),
            br#"<title>Redirecting</title><meta property="og:image" content="https://cdn.example/x.png">"#
                .to_vec(),
        ),
        "/10.1/open" | "/10.1/unregistered" => (
            200,
            "text/html",
            String::new(),
            br#"<title>Low tide | Sea</title><meta name="description" content="On tides.">
                <meta property="og:image" content="https://cdn.example/tide.png">"#
                .to_vec(),
        ),
        "/to-feed" => (302, "text/plain", format!("Location: http://preview.test:{port}/feed.ics\r\n"), Vec::new()),
        "/feed.ics" | "/export" => (
            200,
            "text/calendar",
            String::new(),
            b"BEGIN:VCALENDAR\nSUMMARY:<title>Dentist</title>".to_vec(),
        ),
        _ => (404, "text/plain", String::new(), Vec::new()),
    }
}

/// A private podcast with more episodes than a page can have.
fn feed(port: u16) -> Vec<u8> {
    let own = format!("http://preview.test:{port}");
    let mut body = format!(
        r#"<?xml version="1.0"?><!DOCTYPE rss SYSTEM "{own}/evil.dtd"><rss><channel>
        <title>Low tide</title><description>Yours: {own}/feed?token=Ab12Cd34Ef56Gh78</description>
        <itunes:author>Liv</itunes:author><itunes:image href="https://cdn.example/tide.jpg"/>"#
    );
    let item = format!(
        r#"<item><title>High water</title><link>{own}/og</link>
        <enclosure url="{own}/huge" type="audio/mpeg"/></item>"#
    );
    while body.len() < 2 * 1024 * 1024 {
        body.push_str(&item);
    }
    body.into_bytes()
}

fn huge() -> Vec<u8> {
    let mut body = b"<html><head><title>early</title>".to_vec();
    body.resize(1024 * 1024 + 64, b' ');
    body.extend_from_slice(br#"<meta property="og:description" content="late"></head></html>"#);
    body
}

fn embed(port: u16) -> Vec<u8> {
    format!(
        r#"<html><head><title>Page</title>
        <link rel="alternate" type="application/json+oembed" href="http://preview.test:{port}/oembed.json">
        </head></html>"#
    )
    .into_bytes()
}

fn remember_agent(request: &str, agent: &Mutex<String>) {
    for line in request.lines() {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        if name.eq_ignore_ascii_case("user-agent") {
            *agent.lock().expect("agent") = value.trim().to_owned();
        }
    }
}

fn fetcher(allow_loopback: bool, deny: &[&str]) -> Fetcher {
    let mut map = std::collections::HashMap::new();
    for host in ["preview.test", "landed.test", "doi.org"] {
        map.insert(host.into(), vec![IpAddr::from([127, 0, 0, 1])]);
    }
    Fetcher::new(
        Lookup::Fixed(map),
        allow_loopback,
        Vec::new(),
        deny.iter().map(|host| (*host).to_owned()).collect(),
    )
}

fn page(port: u16, path: &str) -> String {
    format!("http://preview.test:{port}{path}")
}

struct World {
    pool: db::TestPool,
    channel: Id,
    author: Id,
}

impl World {
    async fn new() -> Self {
        let pool = db::testing::pool().await;
        let mut conn = pool.write().await;
        let user = db::testing::user(&mut conn, 1).await;
        let channel = db::testing::text_channel(&mut conn, 2, user.id).await;
        let author = user.id;
        let channel = channel.id;
        drop(conn);
        Self {
            pool,
            channel,
            author,
        }
    }

    async fn say(&self, content: &str) -> Id {
        let mut conn = self.pool.write().await;
        let stored = messages::insert(
            &mut conn,
            NewMessage {
                channel_id: self.channel,
                author_id: Some(self.author),
                webhook_id: None,
                webhook_name: None,
                content: content.into(),
                reply_to: None,
                mentions: Vec::new(),
                mentions_everyone: false,
            },
        )
        .await
        .unwrap();
        stored.id
    }
}

async fn title_of(
    events: &mut tokio::sync::broadcast::Receiver<crate::events::ServerEvent>,
) -> String {
    let event = timeout(Duration::from_secs(2), events.recv())
        .await
        .unwrap()
        .unwrap();
    let server_envelope::Msg::MessageUpdated(updated) = event.msg.as_ref() else {
        panic!("expected MessageUpdated");
    };
    updated
        .message
        .as_ref()
        .unwrap()
        .link_previews
        .first()
        .and_then(|preview| preview.title.clone())
        .unwrap_or_default()
}

#[tokio::test]
async fn video_and_post_cards_keep_the_shared_urls_and_order_in_history() {
    let server = mock().await;
    let short = page(server.port, "/abc123");
    let post = page(server.port, "/alex/status/123");
    let watch = page(server.port, "/watch?v=abc123");
    let content = format!("{short} {post} <{watch}>");
    let world = World::new().await;
    let id = world.say(&content).await;
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    enrich(&world.pool, &bus, &fetcher(true, &[]), &job(id, &content))
        .await
        .unwrap();

    let event = events.try_recv().unwrap();
    let server_envelope::Msg::MessageUpdated(update) = event.msg.as_ref() else {
        panic!("expected MessageUpdated");
    };
    let cards = &update.message.as_ref().unwrap().link_previews;
    let [video, status] = cards.as_slice() else {
        panic!("expected only the two unsuppressed links");
    };
    assert_eq!(video.url, short);
    assert_eq!(video.title.as_deref(), Some("Clip"));
    assert_eq!(video.site_name.as_deref(), Some("Tube"));
    assert_eq!(video.image_url.as_deref(), Some("https://i.example/t.jpg"));
    assert_eq!(status.url, post);
    assert_eq!(status.title.as_deref(), Some("Alex"));
    assert_eq!(status.description.as_deref(), Some("Game night & pizza"));
    assert_eq!(
        status.image_url.as_deref(),
        Some("https://cdn.example/game.jpg")
    );
    // One redirect, the watch page, the oEmbed document and the post.
    assert_eq!(server.hits.load(Ordering::SeqCst), 4);
    let mut conn = world.pool.read().await.unwrap();
    let message = messages::get(&mut conn, id).await.unwrap().unwrap();
    let stored = crate::handlers::messages::to_proto(&mut conn, &message)
        .await
        .unwrap();
    assert_eq!(&stored.link_previews, cards);
}

#[tokio::test]
async fn a_feed_is_read_without_its_episodes_and_keeps_its_key_to_itself() {
    let server = mock().await;
    let world = World::new().await;
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let url = page(server.port, "/feed?token=Ab12Cd34Ef56Gh78");
    let id = world.say(&url).await;
    enrich(&world.pool, &bus, &fetcher(true, &[]), &job(id, &url))
        .await
        .unwrap();
    let mut card = first_preview(&events.try_recv().unwrap());
    // The feed, and not its DTD, an episode or its sound.
    assert_eq!(server.hits.load(Ordering::SeqCst), 1);
    assert_eq!(card.title.as_deref(), Some("Low tide"));
    assert_eq!(
        card.image_url.as_deref(),
        Some("https://cdn.example/tide.jpg")
    );
    let details = card.details.clone().unwrap();
    assert_eq!(details.kind.as_deref(), Some("show"));
    assert_eq!(details.author.as_deref(), Some("Liv"));
    // The link in the message is the only place with the key.
    assert_eq!(std::mem::take(&mut card.url), url);
    assert!(!format!("{card:?}").contains("Ab12"));
}

#[tokio::test]
async fn files_and_short_links_say_what_they_lead_to() {
    let server = mock().await;
    let file = page(server.port, "/programme");
    let short = page(server.port, "/short");
    let content = format!("{file} {short}");
    let world = World::new().await;
    let id = world.say(&content).await;
    enrich(
        &world.pool,
        &EventBus::new(),
        &fetcher(true, &[]),
        &job(id, &content),
    )
    .await
    .unwrap();
    let mut conn = world.pool.read().await.unwrap();
    let message = messages::get(&mut conn, id).await.unwrap().unwrap();
    let stored = crate::handlers::messages::to_proto(&mut conn, &message)
        .await
        .unwrap();
    let [file_card, short_card] = stored.link_previews.as_slice() else {
        panic!("expected two cards: {:?}", stored.link_previews);
    };
    // A file may be called what a login page is called.
    assert_eq!(file_card.title.as_deref(), Some("login.pdf"));
    let details = file_card.details.as_ref().unwrap();
    assert_eq!(details.kind.as_deref(), Some("file"));
    assert_eq!(details.format.as_deref(), Some("PDF"));
    assert_eq!(details.size, Some(3000));
    assert_eq!(details.facts, ["PDF document"]);
    assert_eq!(details.landed, None);
    // The card keeps the shared address and names the other site.
    assert_eq!(short_card.url, short);
    let details = short_card.details.as_ref().unwrap();
    assert_eq!(details.landed.as_deref(), Some("landed.test"));
    assert_eq!(
        details.icon.as_deref(),
        Some("https://landed.test/touch.png?a=1&b=2")
    );
}

#[tokio::test]
async fn disabled_previews_skip_queued_requests() {
    let server = mock().await;
    let dir = tempfile::tempdir().unwrap();
    let pool = Arc::new(db::Pool::open(dir.path().join("off.db")).await.unwrap());
    db::settings::set(&mut *pool.write().await, "link_previews", "off")
        .await
        .unwrap();
    let mut config = super::load_config(&pool).await;
    config.allow_loopback = true;
    let url = format!("http://127.0.0.1:{}/og", server.port);
    let (tx, rx) = tokio::sync::mpsc::channel(1);
    tx.try_send(job(Id::generate(), &url)).unwrap();
    drop(tx);
    super::serve(rx, pool.clone(), EventBus::new(), config).await;
    assert_eq!(server.hits.load(Ordering::SeqCst), 0);
    let mut conn = pool.read().await.unwrap();
    assert!(link_previews::get(&mut conn, &url).await.unwrap().is_none());
}

#[tokio::test]
async fn open_graph_is_cached_and_angle_brackets_suppress_it() {
    let server = mock().await;
    let url = page(server.port, "/og");
    let world = World::new().await;
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let client = fetcher(true, &[]);
    let first = world.say(&format!("see {url}")).await;
    enrich(
        &world.pool,
        &bus,
        &client,
        &job(first, &format!("see {url}")),
    )
    .await
    .unwrap();
    assert_eq!(title_of(&mut events).await, "Hello");
    assert!(server.agent.lock().expect("agent").contains("Sideband/"));
    let second = world.say(&format!("again {url}")).await;
    enrich(
        &world.pool,
        &bus,
        &client,
        &job(second, &format!("again {url}")),
    )
    .await
    .unwrap();
    assert_eq!(title_of(&mut events).await, "Hello");
    assert_eq!(server.hits.load(Ordering::SeqCst), 1);

    let hidden = format!("<{}>", page(server.port, "/og"));
    let hidden_id = world.say(&hidden).await;
    enrich(&world.pool, &bus, &client, &job(hidden_id, &hidden))
        .await
        .unwrap();
    assert!(
        timeout(Duration::from_millis(200), events.recv())
            .await
            .is_err()
    );
    assert_eq!(server.hits.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn redirect_to_a_private_address_and_loopback_dns_are_rejected() {
    let server = mock().await;
    let url = page(server.port, "/go");
    let world = World::new().await;
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let id = world.say(&url).await;
    enrich(&world.pool, &bus, &fetcher(true, &[]), &job(id, &url))
        .await
        .unwrap();
    assert_eq!(server.hits.load(Ordering::SeqCst), 1);
    assert_eq!(
        stored_status(&world.pool, &url).await,
        PreviewStatus::Failed
    );
    assert!(
        timeout(Duration::from_millis(200), events.recv())
            .await
            .is_err()
    );

    let (listener, port) = listen().await;
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_task = Arc::clone(&hits);
    tokio::spawn(async move {
        loop {
            if listener.accept().await.is_ok() {
                hits_task.fetch_add(1, Ordering::SeqCst);
            }
        }
    });
    let mut map = std::collections::HashMap::new();
    map.insert("blocked.test".into(), vec![IpAddr::from([127, 0, 0, 1])]);
    let blocked = Fetcher::new(Lookup::Fixed(map), false, Vec::new(), Vec::new());
    let target = format!("http://blocked.test:{port}/");
    let blocked_id = world.say(&target).await;
    enrich(&world.pool, &bus, &blocked, &job(blocked_id, &target))
        .await
        .unwrap();
    assert_eq!(
        stored_status(&world.pool, &target).await,
        PreviewStatus::Failed
    );
    assert_eq!(hits.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn oversized_bodies_are_truncated_and_oembed_is_fetched() {
    let server = mock().await;
    let url = page(server.port, "/huge");
    let world = World::new().await;
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let client = fetcher(true, &[]);
    let id = world.say(&url).await;
    enrich(&world.pool, &bus, &client, &job(id, &url))
        .await
        .unwrap();
    let event = timeout(Duration::from_secs(2), events.recv())
        .await
        .unwrap()
        .unwrap();
    let card = first_preview(&event);
    assert_eq!(card.title.as_deref(), Some("early"));
    assert_eq!(card.description, None);

    let embed = page(server.port, "/watch?v=abc123");
    let embed_id = world.say(&embed).await;
    enrich(&world.pool, &bus, &client, &job(embed_id, &embed))
        .await
        .unwrap();
    assert_eq!(title_of(&mut events).await, "Clip");
    assert_eq!(server.hits.load(Ordering::SeqCst), 3);
}

#[tokio::test]
async fn a_denied_host_is_not_contacted() {
    let server = mock().await;
    let url = page(server.port, "/og");
    let world = World::new().await;
    let id = world.say(&url).await;
    enrich(
        &world.pool,
        &EventBus::new(),
        &fetcher(true, &["preview.test"]),
        &job(id, &url),
    )
    .await
    .unwrap();
    assert_eq!(server.hits.load(Ordering::SeqCst), 0);
    assert_eq!(
        stored_status(&world.pool, &url).await,
        PreviewStatus::Failed
    );
}

fn job(message_id: Id, content: &str) -> PreviewJob {
    PreviewJob {
        message_id,
        content: content.to_owned(),
    }
}

fn first_preview(event: &crate::events::ServerEvent) -> ss_proto::v1::LinkPreview {
    let server_envelope::Msg::MessageUpdated(updated) = event.msg.as_ref() else {
        panic!("expected MessageUpdated");
    };
    updated
        .message
        .as_ref()
        .unwrap()
        .link_previews
        .first()
        .unwrap()
        .clone()
}

async fn stored_status(pool: &db::Pool, url: &str) -> PreviewStatus {
    let mut conn = pool.read().await.unwrap();
    link_previews::get(&mut conn, url)
        .await
        .unwrap()
        .unwrap()
        .status
}

async fn listen() -> (TcpListener, u16) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    (listener, port)
}

#[tokio::test]
async fn negative_cache_reuses_login_and_empty_results() {
    let server = mock().await;
    let world = World::new().await;
    let client = fetcher(true, &[]);
    for path in ["/login", "/icon", "/missing"] {
        let url = page(server.port, path);
        for _ in 0..2 {
            let id = world.say(&url).await;
            enrich(&world.pool, &EventBus::new(), &client, &job(id, &url))
                .await
                .unwrap();
            let mut conn = world.pool.read().await.unwrap();
            assert_eq!(
                link_previews::ready_for_message(&mut conn, id)
                    .await
                    .unwrap(),
                []
            );
        }
        assert_eq!(
            stored_status(&world.pool, &url).await,
            PreviewStatus::Failed
        );
    }
    assert_eq!(server.hits.load(Ordering::SeqCst), 3);
}

#[tokio::test]
async fn edits_invalidate_completed_pending_and_legacy_previews() {
    let server = mock().await;
    let world = World::new().await;
    let client = fetcher(true, &[]);
    let bus = EventBus::new();
    let url = page(server.port, "/og");
    for pending in [false, true] {
        let id = world.say(&url).await;
        if !pending {
            enrich(&world.pool, &bus, &client, &job(id, &url))
                .await
                .unwrap();
        }
        let mut events = bus.subscribe();
        let edited = messages::edit(
            &mut *world.pool.write().await,
            id,
            &format!("<{url}>"),
            &[],
            false,
            ss_core::Timestamp::now(),
        )
        .await
        .unwrap();
        if pending {
            enrich(&world.pool, &bus, &client, &job(id, &url))
                .await
                .unwrap();
        }
        assert!(events.try_recv().is_err());
        let mut conn = world.pool.write().await;
        assert_eq!(link_previews::links(&mut conn, id).await.unwrap(), []);
        // A database upgraded with the old association must not leak it in history.
        link_previews::link(&mut conn, id, &url, 0).await.unwrap();
        let wire = crate::handlers::messages::to_proto(&mut conn, &edited)
            .await
            .unwrap();
        assert_eq!(wire.link_previews, []);
    }
}

#[tokio::test]
async fn thumbnails_coalesce_readers_normalize_pixels_and_reject_invalid_media() {
    let server = mock().await;
    let client = fetcher(true, &[]);
    let cache = super::Thumbnails::default();
    let url = |path| reqwest::Url::parse(&page(server.port, path)).unwrap();
    let src = url("/image");
    let src = std::slice::from_ref(&src);
    let (a, b) = tokio::join!(
        cache.fetch(&client, src, Size::Medium),
        cache.fetch(&client, src, Size::Medium)
    );
    let bytes = a.unwrap();
    assert_eq!(bytes, b.unwrap());
    assert_eq!(
        bytes,
        cache.fetch(&client, src, Size::Medium).await.unwrap()
    );
    assert_eq!(server.hits.load(Ordering::SeqCst), 1);
    let image =
        image::load_from_memory_with_format(&bytes.bytes, image::ImageFormat::Jpeg).unwrap();
    assert_eq!((image.width(), image.height()), (640, 320));
    for path in ["/spoof", "/oversized", "/go", "/og"] {
        assert!(
            cache
                .fetch(&client, &[url(path)], Size::Medium)
                .await
                .is_none(),
            "{path}"
        );
    }
    assert_eq!(server.hits.load(Ordering::SeqCst), 5);
    // Another size is a picture of its own, never the smaller one again.
    let small = cache.fetch(&client, src, Size::Small).await.unwrap();
    assert_ne!(small, bytes);
    assert_eq!(cache.fetch(&client, src, Size::Medium).await, Some(bytes));
    assert_eq!(server.hits.load(Ordering::SeqCst), 6);
}

#[tokio::test]
async fn thumbnails_follow_a_few_redirects_and_check_each_one() {
    let server = mock().await;
    let mut map = std::collections::HashMap::new();
    for host in ["preview.test", "denied.test"] {
        map.insert(host.into(), vec![IpAddr::from([127, 0, 0, 1])]);
    }
    let client = Fetcher::new(
        Lookup::Fixed(map),
        true,
        Vec::new(),
        vec!["denied.test".into()],
    );
    let cache = super::Thumbnails::default();
    // Requests made: every hop is one, and a refused hop is none.
    for (path, shown, requests) in [
        ("/moved", true, 2),
        ("/moved-again", true, 3),
        ("/around", false, 4),
        ("/elsewhere", false, 1),
        ("/go", false, 1),
    ] {
        let before = server.hits.load(Ordering::SeqCst);
        let url = reqwest::Url::parse(&page(server.port, path)).unwrap();
        let image = cache.fetch(&client, &[url], Size::Medium).await;
        assert_eq!(image.is_some(), shown, "{path}");
        let made = server.hits.load(Ordering::SeqCst) - before;
        assert_eq!(made, requests, "{path}");
    }
}

#[tokio::test]
async fn the_next_address_replaces_a_thumbnail_that_fails() {
    let server = mock().await;
    let client = fetcher(true, &[]);
    let cache = super::Thumbnails::default();
    let urls = |paths: &[&str]| -> Vec<_> {
        paths
            .iter()
            .map(|path| reqwest::Url::parse(&page(server.port, path)).unwrap())
            .collect()
    };
    let hits = || server.hits.load(Ordering::SeqCst);
    let list = urls(&["/missing", "/spoof", "/go", "/image"]);
    let (a, b) = tokio::join!(
        cache.fetch(&client, &list, Size::Medium),
        cache.fetch(&client, &list, Size::Medium)
    );
    assert!(a.is_some());
    assert_eq!(a, b);
    assert_eq!(hits(), 4);
    // The broken addresses aren't asked again for the next reader.
    assert_eq!(cache.fetch(&client, &list, Size::Medium).await, a);
    assert_eq!(hits(), 4);
    // A working first address is the only one contacted.
    assert!(
        cache
            .fetch(&client, &urls(&["/image", "/missing"]), Size::Medium)
            .await
            .is_some()
    );
    assert_eq!(hits(), 5);
    assert!(
        cache
            .fetch(&client, &urls(&["/missing", "/spoof"]), Size::Medium)
            .await
            .is_none()
    );
    assert_eq!(hits(), 7);
    assert!(cache.fetch(&client, &[], Size::Medium).await.is_none());
}

#[tokio::test]
async fn alternatives_are_stored_for_the_server_and_never_sent() {
    let server = mock().await;
    let world = World::new().await;
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let url = page(server.port, "/recipe");
    let id = world.say(&url).await;
    enrich(&world.pool, &bus, &fetcher(true, &[]), &job(id, &url))
        .await
        .unwrap();
    let live = first_preview(&events.try_recv().unwrap());
    let cover = Some("https://cdn.example/cover.jpg");
    assert_eq!(live.image_url.as_deref(), cover);
    let sent = format!("{live:?}");
    assert!(!sent.contains("square.jpg") && !sent.contains("table.jpg"));
    let mut conn = world.pool.read().await.unwrap();
    let stored = link_previews::get(&mut conn, &url).await.unwrap().unwrap();
    // The plain HTTP address is dropped and the repeated one is kept once.
    assert_eq!(stored.image_url.as_deref(), cover);
    assert_eq!(
        stored.alternates,
        [
            "https://cdn.example/square.jpg",
            "https://cdn.example/table.jpg"
        ]
    );
    let message = messages::get(&mut conn, id).await.unwrap().unwrap();
    let history = crate::handlers::messages::to_proto(&mut conn, &message)
        .await
        .unwrap();
    assert_eq!(history.link_previews, [live]);
}

#[tokio::test]
async fn thumbnail_fetches_reject_private_dns_and_host_policy() {
    let client = fetcher(false, &[]);
    let cache = super::Thumbnails::default();
    let url = reqwest::Url::parse("https://preview.test/image").unwrap();
    assert!(cache.fetch(&client, &[url], Size::Medium).await.is_none());
    let server = mock().await;
    let denied = fetcher(true, &["preview.test"]);
    assert!(
        cache
            .fetch(
                &denied,
                &[reqwest::Url::parse(&page(server.port, "/image")).unwrap()],
                Size::Medium,
            )
            .await
            .is_none()
    );
    assert_eq!(server.hits.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn link_removed_during_fetch_never_reappears_in_history_or_events() {
    let (listener, port) = listen().await;
    let world = World::new().await;
    let client = fetcher(true, &[]);
    let url = page(port, "/slow");
    let id = world.say(&url).await;
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let queued = job(id, &url);
    let respond = async {
        let (mut sock, _) = timeout(Duration::from_secs(2), listener.accept())
            .await
            .unwrap()
            .unwrap();
        let mut buf = [0_u8; 4096];
        assert!(sock.read(&mut buf).await.unwrap() > 0);
        messages::edit(
            &mut *world.pool.write().await,
            id,
            "new text",
            &[],
            false,
            ss_core::Timestamp::now(),
        )
        .await
        .unwrap();
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\n\r\n",
            OG.len()
        );
        sock.write_all(header.as_bytes()).await.unwrap();
        sock.write_all(OG).await.unwrap();
    };
    let (result, ()) = tokio::join!(enrich(&world.pool, &bus, &client, &queued), respond);
    result.unwrap();
    assert_eq!(stored_status(&world.pool, &url).await, PreviewStatus::Ready);
    let mut conn = world.pool.read().await.unwrap();
    assert_eq!(link_previews::links(&mut conn, id).await.unwrap(), []);
    assert!(events.try_recv().is_err());
}

#[tokio::test]
async fn a_known_endpoint_describes_a_page_that_turns_the_server_away() {
    let mock = mock().await;
    let client = fetcher(true, &[]);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    let ask = |path: &str| {
        let endpoint = page(mock.port, path);
        let client = &client;
        async move { super::worker::described(client, &endpoint, deadline).await }
    };
    let card = ask("/oembed.json").await.unwrap();
    assert_eq!(card.title.as_deref(), Some("Clip"));
    assert_eq!(card.site_name.as_deref(), Some("Tube"));
    assert_eq!(card.image.as_deref(), Some("https://i.example/t.jpg"));
    // A page, a block and a private address are not answers.
    for path in ["/og", "/missing", "/go"] {
        assert!(ask(path).await.is_none(), "{path}");
    }
}

#[tokio::test]
async fn a_paper_is_described_even_when_its_publisher_refuses() {
    let mock = mock().await;
    let world = World::new().await;
    let client = fetcher(true, &[]);
    for (paper, image, about, author) in [
        ("closed", None, None, Some("Liv Berg")),
        ("notice", None, None, Some("Liv Berg")),
        (
            "open",
            Some("https://cdn.example/tide.png"),
            Some("On tides."),
            Some("Liv Berg"),
        ),
        // No agency knows it, so the page is all there is.
        (
            "unregistered",
            Some("https://cdn.example/tide.png"),
            Some("On tides."),
            None,
        ),
    ] {
        let url = format!("http://doi.org:{}/10.1/{paper}", mock.port);
        let id = world.say(&url).await;
        enrich(&world.pool, &EventBus::new(), &client, &job(id, &url))
            .await
            .unwrap();
        let mut conn = world.pool.read().await.unwrap();
        let row = link_previews::get(&mut conn, &url).await.unwrap().unwrap();
        assert!(row.title.unwrap().starts_with("Low tide"), "{paper}");
        assert_eq!(row.image_url.as_deref(), image, "{paper}");
        assert_eq!(row.description.as_deref(), about, "{paper}");
        assert_eq!(
            row.details.unwrap_or_default().author.as_deref(),
            author,
            "{paper}"
        );
    }
}

#[tokio::test]
async fn calendar_feeds_and_invitations_are_never_requested() {
    let mock = mock().await;
    let client = fetcher(true, &[]);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    assert!(
        client
            .load(&page(mock.port, "/feed.ics"), "text/html", deadline)
            .await
            .is_err()
    );
    assert_eq!(mock.hits.load(Ordering::SeqCst), 0);
    // Only the redirect itself is.
    assert!(
        client
            .load(&page(mock.port, "/to-feed"), "text/html", deadline)
            .await
            .is_err()
    );
    assert_eq!(mock.hits.load(Ordering::SeqCst), 1);
    // One that doesn't look like a calendar is left unread.
    assert!(
        client
            .load(&page(mock.port, "/export"), "text/html", deadline)
            .await
            .is_err()
    );
}

/// Live report on public pages. Run explicitly with --ignored --nocapture.
/// `SIDEBAND_PREVIEW_CASES` replaces the links in `public-links.txt`. Sites
/// change, so this reports what each one gave instead of failing on a miss.
#[tokio::test]
#[ignore = "contacts live providers"]
async fn live_preview_providers() {
    let cases = std::env::var("SIDEBAND_PREVIEW_CASES")
        .unwrap_or_else(|_| include_str!("public-links.txt").to_owned());
    let world = World::new().await;
    let config = crate::config::parse("").unwrap();
    super::configure_relays(&mut *world.pool.write().await, &config.previews)
        .await
        .unwrap();
    let cfg = super::load_config(&world.pool).await;
    let client =
        Fetcher::new(Lookup::System, false, vec![], vec![]).with_relays(cfg.relays, cfg.discovery);
    let cases: Vec<_> = cases
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.split_once(' ').unwrap())
        .collect();
    // One site answers one request at a time, and waiting for a turn counts
    // against the deadline. Ask each site for one link at a time instead.
    let mut sites = std::collections::BTreeMap::<_, Vec<_>>::new();
    for (index, (_, url)) in cases.iter().enumerate() {
        let host = reqwest::Url::parse(url)
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned));
        sites.entry(host).or_default().push((index, *url));
    }
    let checks = sites.into_values().map(|links| async {
        let mut results = Vec::new();
        for (index, url) in links {
            results.push((index, live_result(&world, &client, url).await));
        }
        results
    });
    let mut results: Vec<_> = futures::stream::iter(checks)
        .buffer_unordered(8)
        .collect::<Vec<_>>()
        .await
        .into_iter()
        .flatten()
        .collect();
    results.sort_by_key(|(index, _)| *index);
    let results: Vec<_> = results.into_iter().map(|(_, result)| result).collect();
    for ((label, _), result) in cases.iter().zip(&results) {
        println!("{result:?} {label}");
    }
    let count = |wanted: fn(&Live) -> bool| results.iter().filter(|r| wanted(r)).count();
    println!(
        "{} links · {} cards, {} unreachable, {} without metadata · \
         thumbnails: {} main, {} alternative, {} failed, {} none advertised",
        results.len(),
        count(|r| !matches!(r, Live::Unreachable | Live::NoCard)),
        count(|r| matches!(r, Live::Unreachable)),
        count(|r| matches!(r, Live::NoCard)),
        count(|r| matches!(r, Live::Main(_))),
        count(|r| matches!(r, Live::Alternative(_))),
        count(|r| matches!(r, Live::Failed(_))),
        count(|r| matches!(r, Live::NoImage)),
    );
}

/// What a reader sees for one public link, with the main image's address.
#[derive(Debug)]
#[expect(dead_code, reason = "printed in the live report")]
enum Live {
    /// The page could not be fetched.
    Unreachable,
    /// The page has nothing a card can use.
    NoCard,
    NoImage,
    Main(String),
    Alternative(String),
    Failed(String),
}

async fn live_result(world: &World, client: &Fetcher, url: &str) -> Live {
    // Cards are stored without the fragment of their link.
    let url = &super::preview_urls(url).remove(0);
    let id = world.say(url).await;
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    enrich(&world.pool, &bus, client, &job(id, url))
        .await
        .unwrap();
    let mut conn = world.pool.read().await.unwrap();
    let message = messages::get(&mut conn, id).await.unwrap().unwrap();
    let history = crate::handlers::messages::to_proto(&mut conn, &message)
        .await
        .unwrap();
    let row = link_previews::get(&mut conn, url).await.unwrap().unwrap();
    drop(conn);
    println!("{url}\n  {:?}", history.link_previews.first());
    let Some(card) = history.link_previews.first() else {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let page = client.load(url, "text/html", deadline).await;
        return if page.is_ok() || url.starts_with("nostr:") {
            Live::NoCard
        } else {
            Live::Unreachable
        };
    };
    assert_eq!(&first_preview(&events.try_recv().unwrap()), card);
    let Some(image) = row.image_url else {
        return Live::NoImage;
    };
    let mut images = vec![image.clone()];
    let thumbs = super::Thumbnails::default();
    if thumbs
        .get(&world.pool, url, &images, Size::Large)
        .await
        .is_some()
    {
        return Live::Main(image);
    }
    images.extend(row.alternates);
    images.extend(row.details.unwrap_or_default().images);
    if thumbs
        .get(&world.pool, url, &images, Size::Large)
        .await
        .is_some()
    {
        Live::Alternative(image)
    } else {
        Live::Failed(image)
    }
}

#[tokio::test]
async fn adding_a_relay_retries_misses_but_preserves_ready_and_unrelated_cards() {
    let world = World::new().await;
    let mut config = crate::config::PreviewsConfig::default();
    config.nostr_relays.push("wss://one.example/".into());
    let mut conn = world.pool.write().await;
    super::configure_relays(&mut conn, &config).await.unwrap();
    let now = ss_core::Timestamp::now();
    let expires = ss_core::Timestamp::from_millis(now.as_millis() + 60_000);
    let cases = [
        ("nostr:note1missing", PreviewStatus::Failed),
        ("https://njump.me/note1missing", PreviewStatus::Failed),
        ("nostr:note1ready", PreviewStatus::Ready),
        ("https://example.org/other", PreviewStatus::Failed),
    ];
    for (url, status) in cases {
        link_previews::upsert(
            &mut conn,
            db::NewLinkPreview {
                url: url.to_owned(),
                status,
                title: (status == PreviewStatus::Ready).then(|| "Cached note".into()),
                description: None,
                image_url: None,
                alternates: Vec::new(),
                site_name: None,
                details: None,
                expires_at: expires,
            },
        )
        .await
        .unwrap();
    }
    super::configure_relays(&mut conn, &config).await.unwrap();
    assert_eq!(
        link_previews::get(&mut conn, "nostr:note1missing")
            .await
            .unwrap()
            .unwrap()
            .expires_at,
        expires
    );
    config.nostr_relays.push("wss://two.example/Path".into());
    super::configure_relays(&mut conn, &config).await.unwrap();
    for (url, status) in cases {
        let row = link_previews::get(&mut conn, url).await.unwrap().unwrap();
        let retry = status == PreviewStatus::Failed && !url.contains("example.org");
        assert_eq!(row.expires_at <= now, retry, "{url}");
    }
    drop(conn);
    let loaded = super::load_config(&world.pool).await;
    assert_eq!(
        loaded
            .relays
            .into_iter()
            .map(String::from)
            .collect::<Vec<_>>(),
        config.nostr_relays
    );
}
