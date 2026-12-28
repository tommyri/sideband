//! Message-authorized thumbnails. Cache only normalized still images, in
//! memory, shared across readers of this server. Never store credentials.
use std::{
    collections::HashMap,
    io::Cursor,
    sync::Arc,
    time::{Duration, Instant},
};

use bytes::Bytes;
use image::{DynamicImage, ImageDecoder, ImageFormat, codecs::jpeg::JpegEncoder};
use parking_lot::Mutex;
use reqwest::Url;
use tokio::sync::{OnceCell, OwnedSemaphorePermit, Semaphore};

use super::{Fetcher, load_config};
use crate::{
    db,
    image_header::{self, ImageHeader},
};

const TTL: Duration = Duration::from_hours(24);
const FETCH_TIMEOUT: Duration = Duration::from_secs(10);
/// The most addresses tried for one picture.
const MAX_ATTEMPTS: usize = 4;
const MAX_ENTRIES: usize = 96;
const MAX_JPEG: usize = 256 * 1024;

#[derive(Default)]
struct Entry {
    // A single download for concurrent readers. Cancellation leaves the cell
    // uninitialized, so a subsequent reader can take over.
    value: OnceCell<(Instant, Option<Bytes>)>,
}

impl Entry {
    fn fresh(&self) -> bool {
        self.value.get().is_some_and(|(at, image)| {
            let ttl = if image.is_some() {
                TTL
            } else {
                Duration::from_secs(1)
            };
            at.elapsed() < ttl
        })
    }
}

pub(crate) struct Thumbnails {
    entries: Mutex<HashMap<String, Arc<Entry>>>,
    slots: Arc<Semaphore>,
    timeout: Duration,
    client: OnceCell<Option<Fetcher>>,
}

impl Default for Thumbnails {
    fn default() -> Self {
        Self {
            entries: Mutex::default(),
            slots: Arc::new(Semaphore::new(2)),
            timeout: FETCH_TIMEOUT,
            client: OnceCell::new(),
        }
    }
}

impl Thumbnails {
    /// The caller must check the message, current URL and visibility before
    /// and after awaiting this method. Never pass a client-provided image URL,
    /// except from a webhook post its manager is previewing. `images` are
    /// addresses for one picture, best first.
    pub(crate) async fn get(
        &self,
        pool: &db::Pool,
        page: &str,
        images: &[String],
    ) -> Option<Bytes> {
        let client = self
            .client
            .get_or_init(|| async {
                let cfg = load_config(pool).await;
                cfg.enabled.then(|| {
                    Fetcher::new(cfg.lookup, cfg.allow_loopback, cfg.allow, cfg.deny)
                        .with_relays(cfg.relays, cfg.discovery)
                })
            })
            .await
            .as_ref()?;
        if !client.allows(page) {
            return None;
        }
        let urls: Vec<_> = images
            .iter()
            .filter(|image| client.allows(image))
            .filter_map(|image| Url::parse(image).ok())
            .filter(valid_url)
            .take(MAX_ATTEMPTS)
            .collect();
        self.fetch(client, &urls).await
    }

    /// The first of `urls` that gives a picture. The result is kept for the
    /// whole list, so a broken first address isn't asked again for each reader.
    pub(super) async fn fetch(&self, client: &Fetcher, urls: &[Url]) -> Option<Bytes> {
        if urls.is_empty() {
            return None;
        }
        // An address never contains a space.
        let key = urls.iter().map(Url::as_str).collect::<Vec<_>>().join(" ");
        let entry = self.entry(&key)?;
        entry
            .value
            .get_or_init(|| async {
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
                    let attempt = attempt(client, url, until, permit);
                    result = tokio::time::timeout_at(until.into(), attempt)
                        .await
                        .ok()
                        .flatten();
                    if result.is_some() {
                        break;
                    }
                }
                (Instant::now(), result)
            })
            .await
            .1
            .clone()
    }

    fn entry(&self, key: &str) -> Option<Arc<Entry>> {
        let mut entries = self.entries.lock();
        // Cancelled initializers leave an empty cell. Reclaim these once
        // there are no other readers, even when the cache is full.
        entries.retain(|_, entry| Arc::strong_count(entry) > 1 || entry.fresh());
        if let Some(entry) = entries.get(key) {
            return Some(entry.clone());
        }
        if entries.len() >= MAX_ENTRIES {
            let oldest = entries
                .iter()
                .filter_map(|(k, v)| Some((k, v.value.get()?.0)))
                .min_by_key(|(_, at)| *at)?
                .0
                .clone();
            entries.remove(&oldest);
        }
        let entry = Arc::new(Entry::default());
        entries.insert(key.to_owned(), entry.clone());
        Some(entry)
    }
}

async fn attempt(
    client: &Fetcher,
    url: &Url,
    deadline: Instant,
    permit: OwnedSemaphorePermit,
) -> Option<Bytes> {
    let (format, bytes) = client.image(url, deadline).await.ok()?;
    // Keep the permit through blocking decode even if a client disconnects.
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        thumbnail(&bytes, format)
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
fn thumbnail(bytes: &[u8], format: ImageFormat) -> Option<Bytes> {
    let ImageHeader {
        width: w,
        height: h,
        ..
    } = ImageHeader::read_as(Cursor::new(bytes), format)?;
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
    let rgb = if w > 640 || h > 480 {
        image.thumbnail(640, 480).into_rgb8()
    } else {
        image.into_rgb8()
    };
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, 82)
        .encode_image(&rgb)
        .ok()?;
    (jpeg.len() <= MAX_JPEG).then(|| Bytes::from(jpeg))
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
            result = thumbnail(&expanding, ImageFormat::Png);
        });
        println!("thumbnail peak {}", used.bytes_max);
        assert!(used.bytes_max < 10 * MIB as u64, "peak {}", used.bytes_max);
        assert!(result.is_some(), "the image itself is fine");

        let photo = fixtures::png(800, 400, fixtures::display_p3());
        let small = thumbnail(&photo, ImageFormat::Png).unwrap();
        let small = image::load_from_memory_with_format(&small, ImageFormat::Jpeg).unwrap();
        assert_eq!((small.width(), small.height()), (640, 320));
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
        assert!(cache.fetch(&client, &urls).await.is_some());
    }

    #[test]
    fn memory_bound_holds_even_when_every_slot_is_in_flight() {
        let cache = Thumbnails::default();
        let held: Vec<_> = (0..MAX_ENTRIES)
            .map(|i| cache.entry(&i.to_string()).unwrap())
            .collect();
        assert!(cache.entry("next").is_none());
        held[0]
            .value
            .set((Instant::now(), Some(Bytes::new())))
            .unwrap();
        assert!(cache.entry("next").is_some());
        assert_eq!(cache.entries.lock().len(), MAX_ENTRIES);
        drop(held);
        assert!(cache.entry("retry").is_some());
        assert_eq!(cache.entries.lock().len(), 1);
    }
}
