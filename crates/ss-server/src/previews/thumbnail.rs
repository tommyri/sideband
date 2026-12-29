//! Message-authorized thumbnails. Cache only normalized still images, in
//! memory and on [`disk`], shared across readers of this server. Never store
//! credentials.
use std::{
    collections::HashMap,
    io::Cursor,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use bytes::Bytes;
use image::{
    DynamicImage, ImageDecoder, ImageFormat, Rgba,
    codecs::{jpeg::JpegEncoder, webp::WebPEncoder},
};
use parking_lot::Mutex;
use reqwest::Url;
use serde::Deserialize;
use tokio::sync::{OnceCell, OwnedSemaphorePermit, Semaphore};

use super::{
    Fetcher, PreviewConfig,
    disk::{self, Disk},
    load_config,
};
use crate::{
    db,
    image_header::{self, ImageHeader},
};

/// Counted from the download, wherever the image is kept.
const TTL: Duration = Duration::from_hours(24);
/// How often expired images are removed from the disk.
const SWEEP: Duration = Duration::from_hours(1);
const FETCH_TIMEOUT: Duration = Duration::from_secs(10);
/// The most addresses tried for one picture.
const MAX_ATTEMPTS: usize = 4;
/// How often a picture over its byte limit is made smaller before giving up.
const MAX_ENCODES: usize = 6;

/// How much room the app has for a thumbnail, in the pixels of its screen.
/// Fixed steps keep a picture from being fetched for every window width.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Size {
    /// The site's own icon, beside its name.
    Icon,
    /// A portrait or the small picture beside a compact card's text.
    Small,
    /// The width of a card on an ordinary screen.
    #[default]
    Medium,
    /// The width of a card on a high-density screen.
    Large,
    /// The image viewer. Requested only when a reader opens a picture.
    Viewer,
}

impl Size {
    /// The widest card is 520 points. The height leaves room for a 2:3 photo,
    /// which a card fills by width.
    const fn bounds(self) -> (u32, u32) {
        match self {
            Self::Icon => (64, 64),
            Self::Small => (320, 480),
            Self::Medium => (640, 960),
            Self::Large => (1040, 1560),
            Self::Viewer => (1600, 1200),
        }
    }

    /// Tells the sizes of a picture apart on disk.
    const fn name(self) -> &'static str {
        match self {
            Self::Icon => "icon",
            Self::Small => "small",
            Self::Medium => "medium",
            Self::Large => "large",
            Self::Viewer => "viewer",
        }
    }

    /// The most bytes in a picture of this size. The app refuses more.
    const fn max_bytes(self) -> usize {
        match self {
            Self::Viewer => 1024 * 1024,
            Self::Icon => 32 * 1024,
            _ => 512 * 1024,
        }
    }

    /// How many pictures are kept. Viewer pictures and icons have their own
    /// room, so they never push out what the cards show.
    const fn max_entries(self) -> usize {
        match self {
            Self::Viewer => 16,
            _ => 96,
        }
    }

    /// Whether both sizes share the room for kept pictures.
    fn shares_room(self, other: Self) -> bool {
        let room = |size| match size {
            Self::Icon => 0,
            Self::Viewer => 1,
            _ => 2,
        };
        room(self) == room(other)
    }
}

/// A normalized picture that is safe to pass on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Still {
    pub(crate) mime: &'static str,
    pub(crate) bytes: Bytes,
}

#[derive(Default)]
struct Entry {
    // A single download for concurrent readers. Cancellation leaves the cell
    // uninitialized, so a subsequent reader can take over. The time is when
    // the result expires.
    value: OnceCell<(Instant, Option<Still>)>,
}

impl Entry {
    fn fresh(&self) -> bool {
        self.value
            .get()
            .is_some_and(|(until, _)| Instant::now() < *until)
    }
}

pub(crate) struct Thumbnails {
    entries: Mutex<HashMap<(Size, String), Arc<Entry>>>,
    slots: Arc<Semaphore>,
    timeout: Duration,
    client: OnceCell<Option<Fetcher>>,
    disk: Option<Arc<Disk>>,
}

/// Keeps images in memory only.
impl Default for Thumbnails {
    fn default() -> Self {
        Self {
            entries: Mutex::default(),
            slots: Arc::new(Semaphore::new(2)),
            timeout: FETCH_TIMEOUT,
            client: OnceCell::new(),
            disk: None,
        }
    }
}

impl Thumbnails {
    /// Also keeps images in `folder`, in at most `bytes`. With previews off or
    /// no bytes, removes what an earlier run kept there.
    pub(crate) async fn open(pool: &db::Pool, folder: PathBuf, bytes: u64) -> Self {
        Self::with_config(load_config(pool).await, folder, bytes).await
    }

    pub(super) async fn with_config(cfg: PreviewConfig, folder: PathBuf, bytes: u64) -> Self {
        let policy = (cfg.enabled && bytes > 0).then(|| disk::policy(&cfg.allow, &cfg.deny));
        let disk = tokio::task::spawn_blocking(move || {
            let Some(policy) = policy else {
                disk::clear(&folder, None);
                return None;
            };
            Some(Arc::new(Disk::open(&folder, &policy, bytes, TTL, now())))
        })
        .await
        .ok()
        .flatten();
        if let Some(disk) = &disk {
            let disk = Arc::downgrade(disk);
            tokio::spawn(async move {
                loop {
                    tokio::time::sleep(SWEEP).await;
                    let Some(disk) = disk.upgrade() else { break };
                    let _ = tokio::task::spawn_blocking(move || disk.sweep(now())).await;
                }
            });
        }
        Self {
            client: OnceCell::from(client(cfg)),
            disk,
            ..Self::default()
        }
    }

    /// The caller must check the message, current URL and visibility before
    /// and after awaiting this method. Never pass a client-provided image URL,
    /// except from a webhook post its manager is previewing. `images` are
    /// addresses for one picture, best first.
    pub(crate) async fn get(
        &self,
        pool: &db::Pool,
        page: &str,
        images: &[String],
        size: Size,
    ) -> Option<Still> {
        let client = self
            .client
            .get_or_init(|| async { client(load_config(pool).await) })
            .await
            .as_ref()?;
        if !client.allows(page) {
            return None;
        }
        let urls: Vec<_> = images
            .iter()
            .filter(|image| client.allows(image))
            .filter_map(|image| Url::parse(image).ok())
            .filter(|url| client.image_url(url))
            .take(MAX_ATTEMPTS)
            .collect();
        self.fetch(client, &urls, size).await
    }

    /// The first of `urls` that gives a picture. The result is kept for the
    /// whole list, so a broken first address isn't asked again for each reader.
    /// `client` must have the host rules the disk cache was opened with.
    pub(super) async fn fetch(&self, client: &Fetcher, urls: &[Url], size: Size) -> Option<Still> {
        if urls.is_empty() {
            return None;
        }
        // An address never contains a space.
        let key = urls.iter().map(Url::as_str).collect::<Vec<_>>().join(" ");
        let name = disk::name(size.name(), &key);
        let entry = self.entry((size, key))?;
        entry
            .value
            .get_or_init(|| async {
                if let Some((still, left)) = self.recall(&name, size).await {
                    return (Instant::now() + left, Some(still));
                }
                let deadline = Instant::now() + self.timeout;
                let mut result = None;
                for (index, url) in urls.iter().enumerate() {
                    // Cap concurrent downloads and decoders together. Waiting
                    // here says nothing about this address, so it isn't
                    // counted against it.
                    let waiting = self.slots.clone().acquire_owned();
                    let Ok(Ok(permit)) = tokio::time::timeout_at(deadline.into(), waiting).await
                    else {
                        break;
                    };
                    // All attempts share one deadline. Leave half of what is
                    // left for the others, so a silent host can't use it up.
                    let left = deadline.saturating_duration_since(Instant::now());
                    let last = index + 1 == urls.len();
                    let until = Instant::now() + if last { left } else { left / 2 };
                    let attempt = attempt(client, url, size, until, permit);
                    result = tokio::time::timeout_at(until.into(), attempt)
                        .await
                        .ok()
                        .flatten();
                    if result.is_some() {
                        break;
                    }
                }
                let Some(still) = result else {
                    return (Instant::now() + Duration::from_secs(1), None);
                };
                self.remember(name, still.clone()).await;
                (Instant::now() + TTL, Some(still))
            })
            .await
            .1
            .clone()
    }

    async fn recall(&self, name: &str, size: Size) -> Option<(Still, Duration)> {
        let (disk, name) = (self.disk.clone()?, name.to_owned());
        tokio::task::spawn_blocking(move || disk.read(&name, size.max_bytes(), now()))
            .await
            .ok()?
    }

    async fn remember(&self, name: String, still: Still) {
        if let Some(disk) = self.disk.clone() {
            let write = move || disk.write(&name, &still, now());
            let _ = tokio::task::spawn_blocking(write).await;
        }
    }

    fn entry(&self, key: (Size, String)) -> Option<Arc<Entry>> {
        let mut entries = self.entries.lock();
        // Cancelled initializers leave an empty cell. Reclaim these once
        // there are no other readers, even when the cache is full.
        entries.retain(|_, entry| Arc::strong_count(entry) > 1 || entry.fresh());
        if let Some(entry) = entries.get(&key) {
            return Some(entry.clone());
        }
        let room = || entries.iter().filter(|(k, _)| k.0.shares_room(key.0));
        if room().count() >= key.0.max_entries() {
            let oldest = room()
                .filter_map(|(k, v)| Some((k, v.value.get()?.0)))
                .min_by_key(|(_, until)| *until)?
                .0
                .clone();
            entries.remove(&oldest);
        }
        let entry = Arc::new(Entry::default());
        entries.insert(key, entry.clone());
        Some(entry)
    }
}

fn client(cfg: PreviewConfig) -> Option<Fetcher> {
    cfg.enabled.then(|| {
        Fetcher::new(cfg.lookup, cfg.allow_loopback, cfg.allow, cfg.deny)
            .with_relays(cfg.relays, cfg.discovery)
    })
}

fn now() -> i64 {
    ss_core::Timestamp::now().as_millis()
}

async fn attempt(
    client: &Fetcher,
    url: &Url,
    size: Size,
    deadline: Instant,
    permit: OwnedSemaphorePermit,
) -> Option<Still> {
    let (format, bytes) = client.image(url, deadline).await.ok()?;
    // Keep the permit through blocking decode even if a client disconnects.
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        thumbnail(&bytes, format, size)
    })
    .await
    .ok()?
}

pub(super) fn valid_url(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port_or_known_default() == Some(443)
        && url.username().is_empty()
        && url.password().is_none()
        && url.as_str().len() <= 8192
}

// Rendering only one frame strips active content, metadata, appended payloads
// and animations. Bound pixel count separately from downloaded bytes.
fn thumbnail(bytes: &[u8], format: ImageFormat, size: Size) -> Option<Still> {
    let header = ImageHeader::read_as(Cursor::new(bytes), format)?;
    let (w, h) = (header.width, header.height);
    if w.checked_mul(h)? > 12_000_000 {
        return None;
    }
    let mut decoder = image_header::decoder(Cursor::new(bytes), format)?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(64 * 1024 * 1024);
    limits.reserve(decoder.total_bytes()).ok()?;
    decoder.set_limits(limits).ok()?;
    let image = DynamicImage::from_decoder(decoder).ok()?;

    let (mut width, mut height) = size.bounds();
    if header.displayed() != (w, h) {
        (width, height) = (height, width);
    }
    let mut image = shrink(image, width, height);
    // The rotation is metadata, which the result doesn't carry.
    image.apply_orientation(header.orientation);
    shrink_to_limit(image, size.max_bytes())
}

fn shrink_to_limit(mut image: DynamicImage, max_bytes: usize) -> Option<Still> {
    for _ in 0..MAX_ENCODES {
        let still = encode(&image)?;
        if still.bytes.len() <= max_bytes {
            return Some(still);
        }
        let (width, height) = (image.width() * 3 / 4, image.height() * 3 / 4);
        image = shrink(image, width.max(1), height.max(1));
    }
    None
}

/// Fits `image` within `width` × `height`. A smaller image stays as it is.
fn shrink(image: DynamicImage, width: u32, height: u32) -> DynamicImage {
    if image.width() <= width && image.height() <= height {
        return image;
    }
    if !image.color().has_alpha() {
        return image.thumbnail(width, height);
    }
    // Weigh each colour by its opacity. A transparent pixel still has a colour,
    // often black or white, which would otherwise show as a halo.
    let mut image = image.into_rgba8();
    for Rgba([r, g, b, a]) in image.pixels_mut() {
        for c in [r, g, b] {
            *c = scale(*c, *a, 255);
        }
    }
    let mut image = DynamicImage::from(image)
        .thumbnail(width, height)
        .into_rgba8();
    for Rgba([r, g, b, a]) in image.pixels_mut() {
        for c in [r, g, b] {
            *c = scale(*c, 255, (*a).max(1));
        }
    }
    image.into()
}

/// `value * by / of`, rounded.
fn scale(value: u8, by: u8, of: u8) -> u8 {
    let (value, by, of) = (u32::from(value), u32::from(by), u32::from(of));
    u8::try_from((value * by + of / 2) / of).unwrap_or(u8::MAX)
}

/// A JPEG, or a lossless WebP when some of the image is see-through.
fn encode(image: &DynamicImage) -> Option<Still> {
    let mut out = Vec::new();
    let clear = image
        .color()
        .has_alpha()
        .then(|| image.to_rgba8())
        .filter(|image| image.pixels().any(|pixel| pixel.0[3] < 255));
    let mime = if let Some(image) = clear {
        image
            .write_with_encoder(WebPEncoder::new_lossless(&mut out))
            .ok()?;
        "image/webp"
    } else {
        JpegEncoder::new_with_quality(&mut out, 82)
            .encode_image(&image.to_rgb8())
            .ok()?;
        "image/jpeg"
    };
    Some(Still {
        mime,
        bytes: out.into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image_header::fixtures;

    #[test]
    fn a_thumbnail_reads_dimensions_within_a_few_mib() {
        const MIB: usize = 1024 * 1024;
        let expanding = fixtures::png(1, 1, vec![0; 48 * MIB]);
        let mut result = None;
        let used = allocation_counter::measure(|| {
            result = thumbnail(&expanding, ImageFormat::Png, Size::Large);
        });
        println!("thumbnail peak {}", used.bytes_max);
        assert!(used.bytes_max < 10 * MIB as u64, "peak {}", used.bytes_max);
        assert!(result.is_some(), "the image itself is fine");

        let photo = fixtures::png(800, 400, fixtures::display_p3());
        let small = thumbnail(&photo, ImageFormat::Png, Size::Medium).unwrap();
        let small = image::load_from_memory_with_format(&small.bytes, ImageFormat::Jpeg).unwrap();
        assert_eq!((small.width(), small.height()), (640, 320));
    }

    fn png(image: impl Into<DynamicImage>) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        image.into().write_to(&mut out, ImageFormat::Png).unwrap();
        out.into_inner()
    }

    fn decoded(still: &Still) -> DynamicImage {
        let format = ImageFormat::from_mime_type(still.mime).unwrap();
        image::load_from_memory_with_format(&still.bytes, format).unwrap()
    }

    #[test]
    fn a_thumbnail_fits_its_size_and_is_never_enlarged() {
        use Size::{Icon, Large, Medium, Small, Viewer};
        for (w, h, size, shown) in [
            // A video still, a portrait photo, an album cover and a small logo.
            (1920, 1080, Small, (320, 180)),
            (1920, 1080, Medium, (640, 360)),
            (1920, 1080, Large, (1040, 585)),
            (1200, 1800, Small, (320, 480)),
            (1200, 1800, Medium, (640, 960)),
            (1200, 1800, Large, (1040, 1560)),
            (1500, 1500, Small, (320, 320)),
            (1500, 1500, Large, (1040, 1040)),
            (200, 80, Small, (200, 80)),
            (200, 80, Large, (200, 80)),
            (4000, 2250, Viewer, (1600, 900)),
            (1200, 1800, Viewer, (800, 1200)),
            (1280, 720, Viewer, (1280, 720)),
            (4000, 1, Small, (320, 1)),
            (180, 180, Icon, (64, 64)),
            (32, 32, Icon, (32, 32)),
        ] {
            let image = png(image::RgbImage::from_pixel(w, h, image::Rgb([90; 3])));
            let still = thumbnail(&image, ImageFormat::Png, size).unwrap();
            assert_eq!(still.mime, "image/jpeg");
            let image = decoded(&still);
            assert_eq!((image.width(), image.height()), shown, "{w} x {h} {size:?}");
        }
    }

    #[test]
    fn transparent_artwork_keeps_its_edges() {
        // A red disc. Everything around it is transparent green, which must
        // not show, not even where the edge is half see-through.
        let disc = image::RgbaImage::from_fn(900, 900, |x, y| {
            let far = (x.abs_diff(450)).pow(2) + (y.abs_diff(450)).pow(2) > 400 * 400;
            Rgba(if far {
                [0, 255, 0, 0]
            } else {
                [255, 0, 0, 255]
            })
        });
        for size in [Size::Small, Size::Medium, Size::Large, Size::Viewer] {
            let still = thumbnail(&png(disc.clone()), ImageFormat::Png, size).unwrap();
            assert_eq!(still.mime, "image/webp");
            let image = decoded(&still).into_rgba8();
            assert_eq!(image.width(), size.bounds().0.min(900));
            assert_eq!(image.get_pixel(0, 0).0[3], 0);
            assert_eq!(
                *image.get_pixel(image.width() / 2, image.height() / 2),
                Rgba([255, 0, 0, 255])
            );
            for Rgba([r, g, _, a]) in image.pixels() {
                assert!(*a < 8 || (*r > 250 && *g < 5), "halo");
            }
        }
    }

    #[test]
    fn an_opaque_image_with_an_alpha_channel_is_a_jpeg() {
        let image = png(image::RgbaImage::from_pixel(900, 600, Rgba([9, 9, 9, 255])));
        let still = thumbnail(&image, ImageFormat::Png, Size::Medium).unwrap();
        assert_eq!(still.mime, "image/jpeg");
    }

    #[test]
    fn a_photo_is_turned_the_way_its_camera_was_held() {
        // Left half white, right half black, to be shown turned clockwise.
        let photo = image::RgbImage::from_fn(1200, 800, |x, _| {
            image::Rgb([if x < 600 { 255 } else { 0 }; 3])
        });
        let mut jpeg = Vec::new();
        let mut encoder = JpegEncoder::new_with_quality(&mut jpeg, 90);
        // One big-endian entry: orientation (0x0112), a short, 6.
        let exif = b"MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
        image::ImageEncoder::set_exif_metadata(&mut encoder, exif.to_vec()).unwrap();
        encoder.encode_image(&photo).unwrap();
        let still = thumbnail(&jpeg, ImageFormat::Jpeg, Size::Medium).unwrap();
        let shown = decoded(&still).into_luma8();
        assert_eq!((shown.width(), shown.height()), (640, 960));
        assert!(shown.get_pixel(320, 100).0[0] > 240, "white on top");
        assert!(shown.get_pixel(320, 860).0[0] < 15, "black below");
    }

    #[test]
    fn a_thumbnail_over_the_byte_limit_is_made_smaller() {
        // Noise is the worst case for both encoders.
        let mut state = 1_u32;
        let mut noise = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            state.to_be_bytes()[0]
        };
        let clear = image::RgbaImage::from_fn(1040, 1040, |_, _| {
            Rgba([noise(), noise(), noise(), noise()])
        });
        let still = encode(&clear.clone().into()).unwrap();
        for (size, least) in [(Size::Large, 300), (Size::Viewer, 430)] {
            assert!(still.bytes.len() > size.max_bytes());
            let still = shrink_to_limit(clear.clone().into(), size.max_bytes()).unwrap();
            assert!(still.bytes.len() <= size.max_bytes());
            assert!(decoded(&still).width() >= least);
        }
    }

    #[test]
    fn thumbnails_require_https_without_credentials_on_the_default_port() {
        for value in [
            "http://example.com/image",
            "file:///etc/passwd",
            "https://user:pass@example.com/image",
            "https://example.com:444/image",
        ] {
            assert!(!valid_url(&Url::parse(value).unwrap()), "{value}");
        }
    }

    #[tokio::test]
    async fn a_silent_host_leaves_time_for_the_next_address() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (_silent, _) = listener.accept().await.unwrap();
            let (mut sock, _) = listener.accept().await.unwrap();
            assert!(sock.read(&mut [0; 2048]).await.unwrap() > 0);
            let body = fixtures::png(4, 4, Vec::new());
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\n\r\n",
                body.len()
            );
            sock.write_all(head.as_bytes()).await.unwrap();
            sock.write_all(&body).await.unwrap();
        });
        let cache = Thumbnails {
            timeout: Duration::from_secs(2),
            ..Thumbnails::default()
        };
        let lookup = crate::previews::fetch::Lookup::System;
        let client = Fetcher::new(lookup, true, vec![], vec![]);
        let urls = ["silent", "picture"]
            .map(|path| Url::parse(&format!("http://127.0.0.1:{port}/{path}")).unwrap());
        assert!(cache.fetch(&client, &urls, Size::Medium).await.is_some());
    }

    #[tokio::test]
    async fn a_picture_from_the_disk_keeps_its_age() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = PreviewConfig::default();
        let policy = disk::policy(&cfg.allow, &cfg.deny);
        let url = Url::parse("https://unreachable.invalid/a.png").unwrap();
        let picture = Still {
            mime: "image/webp",
            bytes: Bytes::from_static(b"picture"),
        };
        let hour = 60 * 60 * 1000;
        for (hours, shown) in [(23, true), (25, false)] {
            let name = disk::name(Size::Medium.name(), url.as_str());
            Disk::open(dir.path(), &policy, 1 << 20, TTL, now()).write(
                &name,
                &picture,
                now() - hours * hour,
            );
            let cfg = PreviewConfig::default();
            let cache = Thumbnails::with_config(cfg, dir.path().into(), 1 << 20).await;
            let client = cache.client.get().unwrap().as_ref().unwrap();
            let urls = std::slice::from_ref(&url);
            let found = cache.recall(&name, Size::Medium).await;
            assert_eq!(found.is_some(), shown, "{hours} hours");
            if shown {
                let found = cache.fetch(client, urls, Size::Medium).await;
                assert_eq!(found.as_ref(), Some(&picture));
                let entries = cache.entries.lock();
                let until = entries.values().next().unwrap().value.get().unwrap().0;
                let left = until.duration_since(Instant::now());
                assert!(left <= Duration::from_hours(1), "{left:?}");
            }
        }
    }

    #[test]
    fn memory_bound_holds_even_when_every_slot_is_in_flight() {
        for size in [Size::Medium, Size::Viewer] {
            let key = |name: &str| (size, name.to_owned());
            let cache = Thumbnails::default();
            let held: Vec<_> = (0..size.max_entries())
                .map(|i| cache.entry(key(&i.to_string())).unwrap())
                .collect();
            assert!(cache.entry(key("next")).is_none());
            held[0].value.set((Instant::now(), None)).unwrap();
            assert!(cache.entry(key("next")).is_some());
            assert_eq!(cache.entries.lock().len(), size.max_entries());
            drop(held);
            assert!(cache.entry(key("retry")).is_some());
            assert_eq!(cache.entries.lock().len(), 1);
        }
    }

    #[test]
    fn opened_pictures_do_not_push_out_what_the_cards_show() {
        let cache = Thumbnails::default();
        let keep = |size: Size, name: usize| {
            let entry = cache.entry((size, name.to_string())).unwrap();
            let picture = Still {
                mime: "image/jpeg",
                bytes: Bytes::new(),
            };
            let _ = entry.value.set((Instant::now() + TTL, Some(picture)));
        };
        for i in 0..Size::Large.max_entries() {
            keep(Size::Large, i);
        }
        for i in 0..2 * Size::Viewer.max_entries() {
            keep(Size::Viewer, i);
        }
        let entries = cache.entries.lock();
        let kept = |size| entries.keys().filter(|(s, _)| *s == size).count();
        assert_eq!(kept(Size::Large), Size::Large.max_entries());
        assert_eq!(kept(Size::Viewer), Size::Viewer.max_entries());
    }
}
