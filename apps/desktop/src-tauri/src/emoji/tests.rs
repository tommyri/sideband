//! The emoji address parser, the disk cache, the scheme handler against a
//! scripted source, and the whole path against a real server.
use super::{
    scheme::{self, Address, Images, Queues, Refusal, Source},
    store::{Key, Store},
    *,
};
use std::sync::atomic::{AtomicUsize, Ordering};
use tauri::http::Uri;

fn server_id() -> ServerId {
    ServerId::new("chat.example.com", 5781).unwrap()
}

fn png(width: u32, height: u32, shade: u8) -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(width, height, image::Rgba([shade, 40, 90, 255]));
    let mut out = std::io::Cursor::new(Vec::new());
    image.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

/// A 32 x 32 GIF of `frames` frames, red then blue.
fn gif(frames: usize) -> Vec<u8> {
    use image::{Delay, Frame, codecs::gif::GifEncoder};
    let mut out = Vec::new();
    {
        let mut encoder = GifEncoder::new(&mut out);
        encoder
            .set_repeat(image::codecs::gif::Repeat::Infinite)
            .unwrap();
        for n in 0..frames {
            let colour = if n == 0 {
                [255, 0, 0, 255]
            } else {
                [0, 0, 255, 255]
            };
            let buffer = image::RgbaImage::from_pixel(32, 32, image::Rgba(colour));
            encoder
                .encode_frame(Frame::from_parts(
                    buffer,
                    0,
                    0,
                    Delay::from_numer_denom_ms(100, 1),
                ))
                .unwrap();
        }
    }
    out
}

fn emoji(name: &str, mime: &str, size: usize, animated: bool) -> CustomEmoji {
    CustomEmoji {
        id: Id::generate(),
        name: name.into(),
        attachment_id: Id::generate(),
        created_by: Id::generate(),
        created_at: 1,
        mime: mime.into(),
        size: size as u64,
        width: 32,
        height: 32,
        animated,
    }
}

fn set_of(emoji: &[&CustomEmoji]) -> Arc<EmojiSet> {
    Arc::new(EmojiSet {
        revision: vec![1; 16],
        emoji: emoji.iter().map(|e| (*e).clone()).collect(),
        limits: EmojiLimits::default(),
        ceilings: EmojiLimits::default(),
    })
}

fn address(server: &ServerId, attachment: Id, still: bool) -> Address {
    Address {
        server: server.clone(),
        attachment,
        still,
    }
}

// --- Addresses ---

fn parsed(uri: &str) -> Option<Address> {
    scheme::parse(&uri.parse::<Uri>().unwrap())
}

#[test]
fn addresses_round_trip_and_name_the_variant() {
    let server = server_id();
    let id = Id::generate();
    let made = scheme::url(&server, id, false);
    assert!(made.ends_with(&format!("/%5Bchat.example.com%5D%3A5781/{id}")));
    assert_eq!(parsed(&made), Some(address(&server, id, false)));
    assert_eq!(
        parsed(&scheme::url(&server, id, true)),
        Some(address(&server, id, true))
    );
    // Both platform forms reach the same handler.
    let windows = format!("http://sideband-emoji.localhost/%5Bchat.example.com%5D%3A5781/{id}");
    assert_eq!(parsed(&windows), Some(address(&server, id, false)));
    let ipv6 = ServerId::new("::1", 5781).unwrap();
    assert_eq!(
        parsed(&scheme::url(&ipv6, id, false)),
        Some(address(&ipv6, id, false))
    );
}

#[test]
fn addresses_refuse_path_tricks_and_aliases() {
    let id = Id::generate();
    let server = "%5Bchat.example.com%5D%3A5781";
    for bad in [
        // Another host.
        format!("sideband-emoji://example.com/{server}/{id}"),
        format!("http://evil.localhost/{server}/{id}"),
        // Parent segments, before or after the webview normalises them.
        format!("sideband-emoji://localhost/{server}/../{id}"),
        format!("sideband-emoji://localhost/{server}/%2E%2E/{id}"),
        format!("sideband-emoji://localhost/../{server}/{id}"),
        // An encoded slash stays in the server segment and is no server.
        format!("sideband-emoji://localhost/{server}%2F{id}/{id}"),
        format!("sideband-emoji://localhost/%5Bchat.example.com%5D%3A5781%2F..%2F/{id}"),
        // Extra or missing segments, queries, other variants.
        format!("sideband-emoji://localhost/{server}/{id}/still/more"),
        format!("sideband-emoji://localhost/{server}/{id}/animated"),
        format!("sideband-emoji://localhost/{server}/{id}?still"),
        format!("sideband-emoji://localhost/{server}//{id}"),
        format!("sideband-emoji://localhost/{server}"),
        format!("sideband-emoji://localhost/{id}"),
        // A server id not written as the app writes it.
        format!("sideband-emoji://localhost/chat.example.com%3A5781/{id}"),
        format!("sideband-emoji://localhost/%5BCHAT.example.com%5D%3A5781/{id}"),
        format!("sideband-emoji://localhost/%5Bchat.example.com%5D%3A05781/{id}"),
        format!("sideband-emoji://localhost/%5Bchat.example.com%5D%3A5781%/{id}"),
        format!("sideband-emoji://localhost/%5Bchat.example.com%5D%3A5781%zz/{id}"),
        // An attachment id that is not canonical (lowercase, I for 1).
        format!(
            "sideband-emoji://localhost/{server}/{}",
            id.to_string().to_lowercase()
        ),
        format!("sideband-emoji://localhost/{server}/not-an-id"),
        format!("sideband-emoji://localhost/{server}/{id}.png"),
    ] {
        assert_eq!(parsed(&bad), None, "{bad}");
    }
}

// --- The disk cache ---

fn key(attachment: Id) -> Key {
    Key {
        attachment,
        still: false,
    }
}

#[test]
fn the_cache_misses_then_hits_and_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let server = server_id();
    let store = Store::new(dir.path().to_path_buf(), store::CAP);
    let wave = emoji("wave", "image/png", 5, false);
    let id = wave.attachment_id;
    let set = set_of(&[&wave]);
    store.save_set(&server, set.clone()).unwrap();
    assert_eq!(store.image(&server, key(id)), None);
    store.put_image(&server, key(id), b"image").unwrap();
    assert_eq!(
        store.image(&server, key(id)).as_deref(),
        Some(&b"image"[..])
    );
    let folder = store.folder(&server);
    // Only the server component is encoded. The cache root can include a drive letter.
    let encoded = data_encoding::HEXLOWER.encode(server.as_str().as_bytes());
    assert_eq!(folder, dir.path().join(encoded));
    // A stray file from an interrupted write is cleared on the next start.
    std::fs::write(folder.join("images").join(".tmpXYZ"), b"partial").unwrap();

    let restarted = Store::new(dir.path().to_path_buf(), store::CAP);
    assert_eq!(restarted.set(&server), Some(set));
    assert_eq!(
        restarted.image(&server, key(id)).as_deref(),
        Some(&b"image"[..])
    );
    assert_eq!(restarted.cached_bytes(&server), 5);
    assert!(!folder.join("images").join(".tmpXYZ").exists());
}

#[test]
fn the_cache_evicts_the_least_recently_used_past_its_cap() {
    let dir = tempfile::tempdir().unwrap();
    let server = server_id();
    let store = Store::new(dir.path().to_path_buf(), 30);
    let items = ["aa", "bb", "cc", "dd", "large"].map(|name| emoji(name, "image/png", 10, false));
    store.save_set(&server, set_of(&items.each_ref())).unwrap();
    let [a, b, c, d, large] = items.map(|item| item.attachment_id);
    store.put_image(&server, key(a), &[1; 10]).unwrap();
    store.put_image(&server, key(b), &[2; 10]).unwrap();
    store.put_image(&server, key(c), &[3; 10]).unwrap();
    // Using `a` makes `b` the least recently used.
    assert!(store.image(&server, key(a)).is_some());
    store.put_image(&server, key(d), &[4; 10]).unwrap();
    assert!(store.cached_bytes(&server) <= 30);
    assert!(
        !store.has_image(&server, key(b)),
        "least recently used went"
    );
    for kept in [a, c, d] {
        assert!(store.has_image(&server, key(kept)));
    }
    // An image larger than the whole cap is never kept.
    store.put_image(&server, key(large), &[5; 31]).unwrap();
    assert!(store.cached_bytes(&server) <= 30);
    assert!(store.has_image(&server, key(a)));
    // Another server has its own cap.
    let other = ServerId::new("other.example.com", 5781).unwrap();
    let other_emoji = emoji("elsewhere", "image/png", 30, false);
    store.save_set(&other, set_of(&[&other_emoji])).unwrap();
    assert!(
        store
            .put_image(&other, key(other_emoji.attachment_id), &[6; 30])
            .unwrap()
    );
    assert!(store.has_image(&server, key(a)));
}

#[test]
fn removed_emoji_and_removed_servers_lose_their_files() {
    let dir = tempfile::tempdir().unwrap();
    let server = server_id();
    let store = Store::new(dir.path().to_path_buf(), store::CAP);
    let items = ["kept", "removed", "gone"].map(|name| emoji(name, "image/gif", 1, true));
    store.save_set(&server, set_of(&items.each_ref())).unwrap();
    let [kept, removed, gone] = items.each_ref().map(|item| item.attachment_id);
    for id in [kept, removed, gone] {
        assert!(store.put_image(&server, key(id), b"x").unwrap());
    }
    let still = Key {
        attachment: removed,
        still: true,
    };
    assert!(store.put_image(&server, still, b"still").unwrap());
    store.save_set(&server, set_of(&[&items[0]])).unwrap();
    assert!(!store.has_image(&server, key(removed)));
    assert!(!store.has_image(&server, still));
    assert!(store.has_image(&server, key(kept)));
    assert!(!store.has_image(&server, key(gone)));
    store.forget(&server).unwrap();
    assert!(!store.folder(&server).exists());
    assert_eq!(store.set(&server), None);
    assert!(store.image(&server, key(kept)).is_none());
}

#[test]
fn long_server_names_can_cache_images_and_restart() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path().into(), store::CAP);
    let host = format!("{}.{}.example.com", "a".repeat(60), "b".repeat(60));
    let server = ServerId::new(&host, 5781).unwrap();
    let other_port = ServerId::new(&host, 5782).unwrap();
    assert!(server.as_str().len() >= 128);
    assert_ne!(store.folder(&server), store.folder(&other_port));
    let wave = emoji("wave", "image/png", 4, false);
    store.save_set(&server, set_of(&[&wave])).unwrap();
    assert!(
        store
            .put_image(&server, key(wave.attachment_id), b"wave")
            .unwrap()
    );
    let restarted = Store::new(dir.path().into(), store::CAP);
    assert_eq!(
        restarted.image(&server, key(wave.attachment_id)).unwrap(),
        b"wave"
    );
    assert!(restarted.set(&other_port).is_none());
}

#[test]
fn failed_save_updates_membership_prunes_files_and_retries_the_latest_set() {
    let (old, new) = (
        emoji("old", "image/png", 3, false),
        emoji("new", "image/png", 3, false),
    );
    let rig = Rig::new(&[&old]);
    let store = &rig.store;
    let server = &rig.server;
    assert!(
        store
            .put_image(server, key(old.attachment_id), b"old")
            .unwrap()
    );
    // Make only the atomic replacement fail, including when run as root.
    let json = store.folder(server).join("set.json");
    std::fs::remove_file(&json).unwrap();
    std::fs::create_dir(&json).unwrap();
    assert!(store.save_set(server, set_of(&[])).is_err());
    let latest = set_of(&[&new]);
    assert!(store.save_set(server, latest.clone()).is_err());
    assert_eq!(store.set(server), Some(latest.clone()));
    assert!(!store.has_image(server, key(old.attachment_id)));
    assert!(
        !store
            .put_image(server, key(old.attachment_id), b"old")
            .unwrap()
    );
    assert!(
        store
            .put_image(server, key(new.attachment_id), b"new")
            .unwrap()
    );

    std::fs::remove_dir(&json).unwrap();
    store.flush(server).unwrap();
    let restarted = Store::new(rig.dir.path().into(), store::CAP);
    assert_eq!(restarted.set(server), Some(latest));
}

#[tokio::test]
async fn a_still_finishing_after_invalidation_cannot_restore_files_or_serve_bytes() {
    let animated = gif(2);
    let item = emoji("party", "image/gif", animated.len(), true);
    for forget_server in [false, true] {
        let rig = Rig::new(&[&item]);
        let original = rig
            .images(&Scripted::new(animated.clone()))
            .serve(&address(&rig.server, item.attachment_id, false))
            .await
            .unwrap();
        // Removal wins between the original download and the blocking
        // first-frame job. Run the same completion path as a /still request.
        if forget_server {
            rig.store.forget(&rig.server).unwrap();
        } else {
            rig.store.save_set(&rig.server, set_of(&[])).unwrap();
        }
        let still = Key {
            attachment: item.attachment_id,
            still: true,
        };
        assert_eq!(
            scheme::cache_still(&rig.store, &rig.server, still, &original.bytes),
            Err(Refusal::NotFound)
        );
        assert!(!rig.store.has_image(&rig.server, still));
        assert!(!rig.store.has_image(&rig.server, key(item.attachment_id)));
        rig.store.flush(&rig.server).unwrap();
        assert_eq!(rig.store.folder(&rig.server).exists(), !forget_server);
    }
}

#[tokio::test(start_paused = true)]
async fn unrelated_events_do_not_postpone_a_sync_retry() {
    let (sender, mut events) = broadcast::channel(8);
    let deadline = Instant::now() + Duration::from_secs(4);
    for _ in 0..4 {
        sender.send(ClientEvent::ChannelsChanged).unwrap();
        assert!(matches!(
            next_event(&mut events, Some(deadline)).await,
            Some(Ok(ClientEvent::ChannelsChanged))
        ));
        tokio::time::advance(Duration::from_secs(1)).await;
    }
    sender.send(ClientEvent::ChannelsChanged).unwrap();
    assert!(next_event(&mut events, Some(deadline)).await.is_none());
}

// --- The handler ---

/// Answers from a script: each call takes the next answer, or `image` once
/// the script is empty. Counts calls.
struct Scripted {
    image: Vec<u8>,
    answers: std::sync::Mutex<Vec<Result<Vec<u8>, ImageError>>>,
    calls: AtomicUsize,
    gate: Option<Arc<tokio::sync::Notify>>,
}

impl Scripted {
    fn new(image: Vec<u8>) -> Self {
        Self {
            image,
            answers: std::sync::Mutex::default(),
            calls: AtomicUsize::new(0),
            gate: None,
        }
    }
    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl Source for Scripted {
    fn fetch<'a>(
        &'a self,
        _server: &'a ServerId,
        _attachment: Id,
        _limit: usize,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<u8>, ImageError>> + Send + 'a>> {
        Box::pin(async move {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if let Some(gate) = &self.gate {
                gate.notified().await;
            }
            let next = {
                let mut answers = lock(&self.answers);
                (!answers.is_empty()).then(|| answers.remove(0))
            };
            next.unwrap_or_else(|| Ok(self.image.clone()))
        })
    }
}

struct Rig {
    dir: tempfile::TempDir,
    store: Arc<Store>,
    queues: Queues,
    server: ServerId,
}

impl Rig {
    fn new(emoji: &[&CustomEmoji]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let store = Arc::new(Store::new(dir.path().to_path_buf(), store::CAP));
        let server = server_id();
        store.save_set(&server, set_of(emoji)).unwrap();
        Self {
            dir,
            store,
            queues: Queues::default(),
            server,
        }
    }
    fn images<'a>(&'a self, source: &'a dyn Source) -> Images<'a> {
        Images {
            store: &self.store,
            queues: &self.queues,
            source,
        }
    }
}

#[tokio::test]
async fn a_miss_downloads_once_and_a_hit_needs_no_network() {
    let bytes = png(32, 32, 7);
    let wave = emoji("wave", "image/png", bytes.len(), false);
    let rig = Rig::new(&[&wave]);
    let source = Scripted::new(bytes.clone());
    let at = address(&rig.server, wave.attachment_id, false);
    let first = rig.images(&source).serve(&at).await.unwrap();
    assert_eq!((first.mime, &first.bytes), ("image/png", &bytes));
    assert_eq!(source.calls(), 1);
    // Later views, and a source that can no longer reach the server.
    let offline = Scripted::new(Vec::new());
    *lock(&offline.answers) = vec![Err(ImageError::Unavailable)];
    let again = rig.images(&offline).serve(&at).await.unwrap();
    assert_eq!(again.bytes, bytes);
    assert_eq!(offline.calls(), 0);

    // The full response for the webview.
    let request = tauri::http::Request::builder()
        .uri(scheme::url(&rig.server, wave.attachment_id, false))
        .body(Vec::new())
        .unwrap();
    let response = rig.images(&offline).respond(&request).await;
    assert_eq!(response.status(), 200);
    assert_eq!(response.headers()["content-type"], "image/png");
    assert_eq!(response.headers()["x-content-type-options"], "nosniff");
    assert!(
        response.headers()["cache-control"]
            .to_str()
            .unwrap()
            .contains("immutable")
    );
}

#[tokio::test]
async fn only_images_of_the_servers_current_set_are_served() {
    let wave = emoji("wave", "image/png", 10, false);
    let rig = Rig::new(&[&wave]);
    let other = ServerId::new("other.example.com", 5781).unwrap();
    let cat = emoji("cat", "image/png", 10, false);
    rig.store.save_set(&other, set_of(&[&cat])).unwrap();
    let source = Scripted::new(png(32, 32, 1));
    let images = rig.images(&source);
    // An id the set does not hold, or another server's emoji.
    for at in [
        address(&rig.server, Id::generate(), false),
        address(&rig.server, cat.attachment_id, false),
        address(
            &ServerId::new("unknown.example.com", 1).unwrap(),
            wave.attachment_id,
            false,
        ),
    ] {
        assert_eq!(images.serve(&at).await, Err(Refusal::NotFound));
    }
    assert_eq!(source.calls(), 0, "nothing is asked of the server");

    let refuse = |uri: String| {
        tauri::http::Request::builder()
            .uri(uri)
            .body(Vec::new())
            .unwrap()
    };
    let bad = images
        .respond(&refuse(format!(
            "sideband-emoji://localhost/%5Bchat.example.com%5D%3A5781/{}",
            cat.attachment_id
        )))
        .await;
    assert_eq!(bad.status(), 404);
    assert_eq!(bad.headers()["cache-control"], "no-store");
    let tricked = images
        .respond(&refuse(format!(
            "sideband-emoji://localhost/%5Bchat.example.com%5D%3A5781%2F..%2F%5Bother.example.com%5D%3A5781/{}",
            cat.attachment_id
        )))
        .await;
    assert_eq!(tricked.status(), 400);
    assert_eq!(source.calls(), 0);
}

#[tokio::test]
async fn bytes_that_are_not_the_emojis_image_are_refused_and_not_kept() {
    let wave = emoji("wave", "image/png", 64, false);
    let rig = Rig::new(&[&wave]);
    let at = address(&rig.server, wave.attachment_id, false);
    for answer in [b"<svg onload=alert(1)>".to_vec(), gif(1)] {
        let source = Scripted::new(answer);
        assert_eq!(rig.images(&source).serve(&at).await, Err(Refusal::BadImage));
    }
    assert!(!rig.store.has_image(&rig.server, key(wave.attachment_id)));
    // An image the server no longer has.
    let source = Scripted::new(Vec::new());
    *lock(&source.answers) = vec![Err(ImageError::NotFound)];
    assert_eq!(rig.images(&source).serve(&at).await, Err(Refusal::NotFound));
    // Offline with nothing cached.
    let source = Scripted::new(Vec::new());
    *lock(&source.answers) = vec![Err(ImageError::Unavailable)];
    assert_eq!(
        rig.images(&source).serve(&at).await,
        Err(Refusal::Unavailable)
    );
}

#[tokio::test]
async fn a_429_pauses_the_servers_queue_for_the_stated_time() {
    let bytes = png(32, 32, 3);
    let [a, b, c, d] =
        ["aa", "bb", "cc", "dd"].map(|name| emoji(name, "image/png", bytes.len(), false));
    let rig = Rig::new(&[&a, &b, &c, &d]);
    let source = Scripted::new(bytes.clone());
    *lock(&source.answers) = vec![Err(ImageError::RetryAfter(Duration::from_millis(400)))];
    let images = rig.images(&source);
    let started = tokio::time::Instant::now();
    let first = images
        .serve(&address(&rig.server, a.attachment_id, false))
        .await
        .unwrap();
    assert_eq!(first.bytes, bytes);
    assert!(
        started.elapsed() >= Duration::from_millis(400),
        "waited it out"
    );
    assert_eq!(source.calls(), 2);

    // A second image asked for during a pause waits for the same pause.
    *lock(&source.answers) = vec![Err(ImageError::RetryAfter(Duration::from_millis(300)))];
    let started = tokio::time::Instant::now();
    let (first_at, second_at) = (
        address(&rig.server, b.attachment_id, false),
        address(&rig.server, c.attachment_id, false),
    );
    let (one, two) = tokio::join!(images.serve(&first_at), images.serve(&second_at));
    assert!(one.is_ok() && two.is_ok());
    assert!(started.elapsed() >= Duration::from_millis(300));
    assert_eq!(source.calls(), 5, "one refused, then one each");

    // A server that keeps refusing fails the image after a few tries.
    *lock(&source.answers) = (0..10)
        .map(|_| Err(ImageError::RetryAfter(Duration::from_millis(50))))
        .collect();
    assert_eq!(
        images
            .serve(&address(&rig.server, d.attachment_id, false))
            .await,
        Err(Refusal::Unavailable)
    );
}

#[tokio::test]
async fn many_views_of_one_image_download_it_once() {
    let bytes = png(32, 32, 9);
    let wave = emoji("wave", "image/png", bytes.len(), false);
    let rig = Rig::new(&[&wave]);
    let gate = Arc::new(tokio::sync::Notify::new());
    let source = Scripted {
        gate: Some(gate.clone()),
        ..Scripted::new(bytes)
    };
    let images = rig.images(&source);
    let at = address(&rig.server, wave.attachment_id, false);
    let views = futures_join(&images, &at, &gate).await;
    assert!(views.iter().all(Result::is_ok));
    assert_eq!(source.calls(), 1);
}

async fn futures_join(
    images: &Images<'_>,
    at: &Address,
    gate: &tokio::sync::Notify,
) -> Vec<Result<scheme::Image, Refusal>> {
    let release = async {
        tokio::time::sleep(Duration::from_millis(50)).await;
        gate.notify_waiters();
    };
    let (a, b, c, ()) = tokio::join!(
        images.serve(at),
        images.serve(at),
        images.serve(at),
        release
    );
    vec![a, b, c]
}

#[tokio::test]
async fn an_emoji_removed_during_its_download_is_not_kept() {
    let bytes = png(32, 32, 9);
    let wave = emoji("wave", "image/png", bytes.len(), false);
    let rig = Rig::new(&[&wave]);
    let gate = Arc::new(tokio::sync::Notify::new());
    let source = Scripted {
        gate: Some(gate.clone()),
        ..Scripted::new(bytes)
    };
    let images = rig.images(&source);
    let at = address(&rig.server, wave.attachment_id, false);
    let remove = async {
        tokio::time::sleep(Duration::from_millis(50)).await;
        rig.store.save_set(&rig.server, set_of(&[])).unwrap();
        gate.notify_waiters();
    };
    let (served, ()) = tokio::join!(images.serve(&at), remove);
    assert_eq!(served, Err(Refusal::NotFound));
    assert!(!rig.store.has_image(&rig.server, key(wave.attachment_id)));
}

#[tokio::test]
async fn reduced_motion_gets_the_first_frame_of_an_animated_emoji() {
    let animated = gif(3);
    let party = emoji("party", "image/gif", animated.len(), true);
    let still_png = png(32, 32, 5);
    let calm = emoji("calm", "image/png", still_png.len(), false);
    let rig = Rig::new(&[&party, &calm]);
    let source = Scripted::new(animated.clone());
    let still = rig
        .images(&source)
        .serve(&address(&rig.server, party.attachment_id, true))
        .await
        .unwrap();
    assert_eq!(still.mime, "image/png");
    let decoded = image::load_from_memory(&still.bytes).unwrap().to_rgba8();
    assert_eq!(decoded.dimensions(), (32, 32));
    assert_eq!(decoded.get_pixel(16, 16).0, [255, 0, 0, 255], "first frame");
    assert!(rig.store.has_image(
        &rig.server,
        Key {
            attachment: party.attachment_id,
            still: true
        }
    ));
    // Served from the cache next time, and the animation stays available.
    let again = rig
        .images(&source)
        .serve(&address(&rig.server, party.attachment_id, true))
        .await
        .unwrap();
    assert_eq!(again.bytes, still.bytes);
    let moving = rig
        .images(&source)
        .serve(&address(&rig.server, party.attachment_id, false))
        .await
        .unwrap();
    assert_eq!((moving.mime, moving.bytes), ("image/gif", animated));
    assert_eq!(source.calls(), 1);
    // A still emoji's still address is the image itself.
    let source = Scripted::new(still_png.clone());
    let same = rig
        .images(&source)
        .serve(&address(&rig.server, calm.attachment_id, true))
        .await
        .unwrap();
    assert_eq!(same.bytes, still_png);
}

#[test]
fn add_refusals_keep_their_code_field_and_wait() {
    let error = add_error(AddEmojiError::Refused {
        status: 409,
        code: Some("name_taken".into()),
        field: Some("name".into()),
        message: "an emoji with this name already exists".into(),
        retry_after: None,
    });
    assert_eq!(error.code, EmojiErrorCode::NameTaken);
    assert_eq!(error.field, Some(EmojiField::Name));
    let error = add_error(AddEmojiError::Refused {
        status: 429,
        code: Some("emoji_rate_limited".into()),
        field: None,
        message: String::new(),
        retry_after: Some(Duration::from_secs(90)),
    });
    assert_eq!(error.code, EmojiErrorCode::EmojiRateLimited);
    assert_eq!(error.retry_after_ms, Some(90_000));
    // The listener's own refusals have no code.
    let error = add_error(AddEmojiError::Refused {
        status: 429,
        code: None,
        field: None,
        message: "too many requests".into(),
        retry_after: Some(Duration::from_secs(2)),
    });
    assert_eq!(error.code, EmojiErrorCode::RateLimited);
    // A code this app does not know yet.
    let error = add_error(AddEmojiError::Refused {
        status: 400,
        code: Some("something_new".into()),
        field: Some("file".into()),
        message: "new rule".into(),
        retry_after: None,
    });
    assert_eq!(error.code, EmojiErrorCode::Failed);
    assert_eq!(error.field, Some(EmojiField::File));
    let json = serde_json::to_value(&error).unwrap();
    assert_eq!(json["code"], "failed");
    assert_eq!(json["field"], "file");
}

#[test]
fn the_webview_may_load_this_scheme_and_no_other_new_source() {
    let config: serde_json::Value =
        serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
    let csp = config["app"]["security"]["csp"].as_str().unwrap();
    let img = csp
        .split(';')
        .map(str::trim)
        .find(|directive| directive.starts_with("img-src"))
        .unwrap();
    assert_eq!(
        img,
        "img-src 'self' asset: data: blob: sideband-emoji: http://sideband-emoji.localhost"
    );
    assert!(
        csp.split(';')
            .filter(|directive| !directive.trim().starts_with("img-src"))
            .all(|directive| !directive.contains("sideband-emoji")),
        "only images"
    );
}

// --- A real server ---

mod live {
    use super::*;
    use crate::state::AppState;
    use ss_client_core::{Client, ServerAddr};
    use std::sync::Arc;

    struct World {
        _dir: tempfile::TempDir,
        address: ServerAddr,
        state: Arc<AppState>,
        invite: String,
        tasks: Vec<tokio::task::JoinHandle<()>>,
        changes: tokio::sync::mpsc::UnboundedReceiver<String>,
        notify: tokio::sync::mpsc::UnboundedSender<String>,
    }

    impl World {
        async fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let pool = Arc::new(
                ss_server::db::Pool::open(dir.path().join("server.db"))
                    .await
                    .unwrap(),
            );
            let invite = ss_server::auth::ensure_owner_invite(&pool)
                .await
                .unwrap()
                .unwrap();
            let identity =
                ss_server::tls::prepare(&ss_server::config::Config::default(), dir.path())
                    .await
                    .unwrap();
            let endpoint = ss_net::server::Endpoint::bind_resolver(
                "127.0.0.1:0".parse().unwrap(),
                identity.resolver(),
            )
            .unwrap();
            let server = Arc::new(
                ss_server::connection::Server::open(pool.clone())
                    .await
                    .unwrap(),
            );
            let quic = tokio::spawn(server.clone().run(endpoint.clone()));
            let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = ServerAddr {
                host: "127.0.0.1".into(),
                port: endpoint.local_addr().unwrap().port(),
                https_port: tcp.local_addr().unwrap().port(),
            };
            let https = tokio::spawn(ss_server::http::hardening::serve_tls(
                tcp,
                server.public_routes(),
                identity.https_config(),
                std::future::pending(),
            ));
            let state = Arc::new(AppState::open(&dir.path().join("app")).unwrap());
            let fingerprint = identity.fingerprint_slot().load().unwrap();
            ss_net::pins::PinStore::set(&*state.pins, &address.id().unwrap(), fingerprint).unwrap();
            let (notify, changes) = tokio::sync::mpsc::unbounded_channel();
            Self {
                _dir: dir,
                address,
                state,
                invite,
                tasks: vec![quic, https],
                changes,
                notify,
            }
        }

        fn key(&self) -> ServerId {
            self.address.id().unwrap()
        }

        /// Signs the owner in and starts following its emoji, as `connect`
        /// does.
        async fn sign_in(&mut self) -> Arc<Client> {
            let client = Client::connect_with_storage(
                self.address.clone(),
                crate::test_support::member(&self.address, "owner", &self.invite),
                self.state.pins.clone(),
                self.state.storage.clone(),
            )
            .await
            .unwrap();
            let events = client.subscribe();
            {
                let _publication = self.state.emoji.store.publication(&self.key()).await;
                self.state.clients().insert(client).unwrap();
            }
            let client = self.state.client(&self.key()).unwrap();
            let (state, key, weak, notify) = (
                self.state.clone(),
                self.key(),
                Arc::downgrade(&client),
                self.notify.clone(),
            );
            self.tasks.push(tokio::spawn(async move {
                follow(&state, &key, &weak, events, move |change| {
                    let _ = notify.send(
                        serde_json::to_value(&change).unwrap()["kind"]
                            .as_str()
                            .unwrap()
                            .to_owned(),
                    );
                })
                .await;
            }));
            client
        }

        async fn sign_out(&self) {
            let client = self.state.clients().remove(&self.key()).unwrap();
            crate::state::close(client).await;
        }

        async fn next_change(&mut self, kind: &str) {
            tokio::time::timeout(Duration::from_secs(10), async {
                while let Some(change) = self.changes.recv().await {
                    if change == kind {
                        return;
                    }
                }
            })
            .await
            .unwrap_or_else(|_| panic!("no {kind} change"));
        }

        async fn serve(&self, attachment: Id, still: bool) -> Result<scheme::Image, Refusal> {
            let source = Live { state: &self.state };
            Images {
                store: &self.state.emoji.store,
                queues: &self.state.emoji.queues,
                source: &source,
            }
            .serve(&address(&self.key(), attachment, still))
            .await
        }

        async fn add(&self, name: &str, image: &[u8]) -> Result<EmojiView, EmojiError> {
            add(
                &self.state,
                AddEmojiInput {
                    server_id: self.key().as_str().to_owned(),
                    name: name.into(),
                    data: base64::engine::general_purpose::STANDARD.encode(image),
                },
            )
            .await
        }
    }

    impl Drop for World {
        fn drop(&mut self) {
            for task in &self.tasks {
                task.abort();
            }
        }
    }

    async fn settled(client: &Client) {
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                {
                    let view = client.state();
                    let view = view.read();
                    if view.emoji.set().is_some() && !view.emoji.stale() && !view.emoji.fetching() {
                        return;
                    }
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn the_watcher_retries_a_failed_write_without_another_emoji_change() {
        let mut world = World::new().await;
        let key = world.key();
        let _owner = world.sign_in().await;
        world.next_change("replaced").await;
        let json = world.state.emoji.store.folder(&key).join("set.json");
        std::fs::remove_file(&json).unwrap();
        std::fs::create_dir(&json).unwrap();
        let wave = world.add("retrywave", &png(32, 32, 1)).await.unwrap();
        world.next_change("created").await;
        let id = wave.attachment_id.parse().unwrap();
        assert_eq!(world.serve(id, false).await.unwrap().mime, "image/png");

        std::fs::remove_dir(&json).unwrap();
        tokio::time::timeout(SAVE_RETRY * 3, async {
            loop {
                if let Ok(bytes) = std::fs::read(&json) {
                    let set: EmojiSet = serde_json::from_slice(&bytes).unwrap();
                    assert!(set.by_attachment(id).is_some());
                    break;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .unwrap();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_superseded_watcher_cannot_publish_after_replacement_or_removal() {
        let mut world = World::new().await;
        let key = world.key();
        let old = world.sign_in().await;
        world.next_change("replaced").await;
        world.sign_out().await;
        let current = world.sign_in().await;
        settled(&current).await;
        world.add("newwave", &png(32, 32, 1)).await.unwrap();
        world.next_change("created").await;
        let expected = world.state.emoji.store.set(&key).unwrap();
        assert_ne!(old.state().read().emoji.set(), Some(&expected));
        let unexpected = |_| panic!("notification from a superseded watcher");
        publish(
            &world.state,
            &key,
            &Arc::downgrade(&old),
            EmojiChange::Replaced,
            &unexpected,
        )
        .await;
        assert_eq!(world.state.emoji.store.set(&key), Some(expected));

        // Queue a publish from the current client while removal owns the gate.
        let publication = world.state.emoji.store.publication(&key).await;
        let owner = Arc::downgrade(&current);
        let pending = publish(
            &world.state,
            &key,
            &owner,
            EmojiChange::Replaced,
            &unexpected,
        );
        tokio::pin!(pending);
        tokio::select! {
            biased;
            _ = &mut pending => panic!("publication should wait for removal"),
            () = std::future::ready(()) => {}
        }
        world.sign_out().await;
        drop(world.state.emoji.clear(&key, publication).await);
        pending.await;
        assert!(world.state.emoji.store.set(&key).is_none());
        assert!(!world.state.emoji.store.folder(&key).exists());
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one end-to-end scenario against a real server"
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn sync_cache_and_removal_against_a_real_server() {
        let mut world = World::new().await;
        let key = world.key();
        let owner = world.sign_in().await;
        settled(&owner).await;
        world.next_change("replaced").await;
        assert!(emoji_set(&world.state, &key).await.supported);
        assert!(emoji_set(&world.state, &key).await.emoji.is_empty());

        // Typed refusals, before any image byte would matter.
        let refused = world.add("a", &png(64, 64, 1)).await.unwrap_err();
        assert_eq!(
            (refused.code, refused.field),
            (EmojiErrorCode::NameLength, Some(EmojiField::Name))
        );
        let refused = world.add("bigimage", &png(300, 300, 1)).await.unwrap_err();
        assert_eq!(refused.field, Some(EmojiField::File));
        assert!(matches!(
            refused.code,
            EmojiErrorCode::ImageDimensions | EmojiErrorCode::ImageTooLarge
        ));
        let refused = world.add("html", b"<html></html>").await.unwrap_err();
        assert_eq!(refused.code, EmojiErrorCode::ImageType);

        // Add: the set follows from the event, and is saved.
        let wave = world.add("makerwave", &png(64, 64, 2)).await.unwrap();
        world.next_change("created").await;
        let party = world.add("makerparty", &gif(3)).await.unwrap();
        world.next_change("created").await;
        assert!(party.animated);
        assert_ne!(party.src, party.still_src);
        let view = emoji_set(&world.state, &key).await;
        assert_eq!(
            view.emoji
                .iter()
                .map(|e| e.name.as_str())
                .collect::<Vec<_>>(),
            ["makerwave", "makerparty"]
        );
        assert!(view.current);
        assert_eq!(view.limits.unwrap().emoji, 1000);
        let saved = world.state.emoji.store.set(&key).unwrap();
        assert_eq!(saved.emoji.len(), 2);

        // Nothing is downloaded until shown.
        let wave_id: Id = wave.attachment_id.parse().unwrap();
        let party_id: Id = party.attachment_id.parse().unwrap();
        assert!(!world.state.emoji.store.has_image(&key, key_of(wave_id)));
        let shown = world.serve(wave_id, false).await.unwrap();
        assert_eq!(shown.mime, "image/png");
        assert_eq!(
            image::load_from_memory(&shown.bytes)
                .unwrap()
                .to_rgba8()
                .dimensions(),
            (64, 64)
        );
        assert!(world.state.emoji.store.has_image(&key, key_of(wave_id)));
        let still = world.serve(party_id, true).await.unwrap();
        assert_eq!(still.mime, "image/png");
        let calm = world.add("makercalm", &png(32, 32, 4)).await.unwrap();
        world.next_change("created").await;
        let calm_id: Id = calm.attachment_id.parse().unwrap();
        assert!(!world.state.emoji.store.has_image(&key, key_of(calm_id)));

        // Offline: served from disk, and a fresh app reads the saved set.
        world.sign_out().await;
        assert_eq!(
            world.serve(wave_id, false).await.unwrap().bytes,
            shown.bytes
        );
        // The still image needed the original, which stays cached too.
        assert_eq!(
            world.serve(party_id, false).await.unwrap().mime,
            "image/gif"
        );
        assert_eq!(
            world.serve(calm_id, false).await,
            Err(Refusal::Unavailable),
            "never shown, so never downloaded"
        );
        let view = emoji_set(&world.state, &key).await;
        assert_eq!(view.emoji.len(), 3);
        assert!(!view.current);

        // Reconnecting with a current copy needs no fetch.
        let owner = world.sign_in().await;
        tokio::time::timeout(Duration::from_secs(10), async {
            while owner.state().read().emoji.set().is_none() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap();
        assert!(!owner.state().read().emoji.stale(), "marker matched");
        assert!(!owner.state().read().emoji.fetching());

        // Limits are changed by command and arrive by event.
        let limits = set_emoji_limits_for(&world, 500).await;
        assert_eq!(limits.emoji, 500);
        world.next_change("limits").await;
        assert_eq!(world.state.emoji.store.set(&key).unwrap().limits.emoji, 500);

        // Remove: the image is dropped from the cache and refused at once.
        let wave_emoji: Id = wave.id.parse().unwrap();
        owner.delete_emoji(wave_emoji).await.unwrap();
        world.next_change("deleted").await;
        assert!(!world.state.emoji.store.has_image(&key, key_of(wave_id)));
        assert_eq!(world.serve(wave_id, false).await, Err(Refusal::NotFound));
        assert_eq!(
            emoji_set(&world.state, &key)
                .await
                .emoji
                .iter()
                .map(|e| e.name.as_str())
                .collect::<Vec<_>>(),
            ["makerparty", "makercalm"]
        );

        // Removing the server from the app removes everything emoji.
        let folder = world.state.emoji.store.folder(&key);
        assert!(folder.exists());
        world.state.emoji.forget(&key).await;
        assert!(!folder.exists());
        assert_eq!(world.serve(party_id, true).await, Err(Refusal::NotFound));
    }

    fn key_of(attachment: Id) -> Key {
        Key {
            attachment,
            still: false,
        }
    }

    async fn set_emoji_limits_for(world: &World, emoji: u32) -> EmojiLimitsView {
        world
            .state
            .client(&world.key())
            .unwrap()
            .set_emoji_limits(ss_client_core::v1::SetEmojiLimits {
                emoji: Some(emoji),
                ..Default::default()
            })
            .await
            .map(EmojiLimitsView::from)
            .unwrap()
    }
}
