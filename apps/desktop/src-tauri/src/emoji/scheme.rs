//! The `sideband-emoji:` scheme: emoji images for the webview without a
//! token or server URL reaching it.
//!
//! `sideband-emoji://localhost/<url-encoded server id>/<attachment id>`
//! serves an image of that server's current set; a trailing `/still` serves
//! the first frame of an animated one as a PNG, for reduced motion. Windows
//! (WebView2) and Android load the same handler as
//! `http://sideband-emoji.localhost/…`. A hit comes from the disk cache with
//! no network; a miss downloads over the server's pinned HTTPS with the
//! session bearer, a few at a time, waiting out `429`s.
use super::store::{Key, Store};
use ss_client_core::emoji::{CustomEmoji, ImageError};
use ss_core::Id;
use ss_net::pins::ServerId;
use std::{
    collections::HashMap,
    fmt::Write as _,
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
    time::Duration,
};
use tauri::http::{Request, Response, StatusCode, Uri, header};
use tokio::{sync::Semaphore, time::Instant};

use crate::state::lock;

/// The scheme's name.
pub const SCHEME: &str = "sideband-emoji";
/// Image downloads at once per server. The server allows 16 open emoji
/// image transfers per account, across every device signed in to it.
const CONCURRENT: usize = 4;
/// Tries per image, each after the wait a `429` stated.
const ATTEMPTS: usize = 4;
/// Largest wait for one `429` honoured before the image fails.
const MAX_PAUSE: Duration = Duration::from_mins(2);
/// Desktop transfer ceiling for one image.
const MAX_IMAGE: u64 = ss_client_core::attachments::MAX_FILE_BYTES as u64;

/// The address of an emoji image for `server`.
pub fn url(server: &ServerId, attachment: Id, still: bool) -> String {
    let base = if cfg!(any(windows, target_os = "android")) {
        format!("http://{SCHEME}.localhost")
    } else {
        format!("{SCHEME}://localhost")
    };
    let suffix = if still { "/still" } else { "" };
    format!("{base}/{}/{attachment}{suffix}", encode(server.as_str()))
}

/// Percent-encodes everything but unreserved characters.
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 3);
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

/// Strict percent-decoding: `%` must start two hex digits.
fn decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' {
            let pair = text.get(at + 1..at + 3)?;
            out.push(u8::from_str_radix(pair, 16).ok()?);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// What an address names.
#[derive(Debug, PartialEq, Eq)]
pub struct Address {
    pub server: ServerId,
    pub attachment: Id,
    pub still: bool,
}

/// Reads an address. The path is split on `/` before anything is decoded,
/// so an encoded slash stays inside the server segment (where no server id
/// can hold it); the server id must be written exactly as the app writes
/// it, and the attachment id in its canonical spelling.
pub fn parse(uri: &Uri) -> Option<Address> {
    if !matches!(uri.host(), Some("localhost" | "sideband-emoji.localhost"))
        || uri.query().is_some()
    {
        return None;
    }
    let mut segments = uri.path().strip_prefix('/')?.split('/');
    let server = segments.next()?;
    let attachment = segments.next()?;
    let still = match segments.next() {
        None => false,
        Some("still") => true,
        Some(_) => return None,
    };
    if segments.next().is_some() {
        return None;
    }
    let decoded = decode(server)?;
    let server = crate::commands::parse_server_id(&decoded).ok()?;
    if server.as_str() != decoded {
        return None;
    }
    let id: Id = attachment.parse().ok()?;
    if id.to_string() != attachment {
        return None;
    }
    Some(Address {
        server,
        attachment: id,
        still,
    })
}

/// Downloads one emoji image from a server.
pub trait Source: Send + Sync {
    fn fetch<'a>(
        &'a self,
        server: &'a ServerId,
        attachment: Id,
        limit: usize,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<u8>, ImageError>> + Send + 'a>>;
}

/// One server's download queue: a few at a time, everyone paused while the
/// server's stated wait runs, one download per image however many ask.
pub struct Queue {
    permits: Semaphore,
    pause: Mutex<Option<(Instant, Duration)>>,
    loading: Mutex<HashMap<Id, Arc<tokio::sync::Mutex<()>>>>,
}

impl Queue {
    fn new() -> Self {
        Self {
            permits: Semaphore::new(CONCURRENT),
            pause: Mutex::default(),
            loading: Mutex::default(),
        }
    }

    fn remaining(pause: Option<(Instant, Duration)>) -> Duration {
        pause.map_or(Duration::ZERO, |(start, duration)| {
            duration.saturating_sub(start.elapsed())
        })
    }

    async fn wait(&self) -> Result<(), ImageError> {
        loop {
            let remaining = Self::remaining(*lock(&self.pause));
            if remaining.is_zero() {
                return Ok(());
            }
            if remaining > MAX_PAUSE {
                return Err(ImageError::Unavailable);
            }
            tokio::time::sleep(remaining).await;
            // Another in-flight download may have extended the pause.
        }
    }

    fn pause(&self, wait: Duration) {
        let mut pause = lock(&self.pause);
        if wait > Self::remaining(*pause) {
            *pause = Some((Instant::now(), wait));
        }
    }

    async fn download(
        &self,
        source: &dyn Source,
        server: &ServerId,
        attachment: Id,
        limit: usize,
    ) -> Result<Vec<u8>, ImageError> {
        for _ in 0..ATTEMPTS {
            self.wait().await?;
            let _permit = self
                .permits
                .acquire()
                .await
                .map_err(|_| ImageError::Unavailable)?;
            // A pause may have begun while this waited for a permit.
            self.wait().await?;
            match source.fetch(server, attachment, limit).await {
                Err(ImageError::RetryAfter(wait)) => self.pause(wait),
                other => return other,
            }
        }
        Err(ImageError::Unavailable)
    }

    fn slot(&self, attachment: Id) -> Arc<tokio::sync::Mutex<()>> {
        lock(&self.loading).entry(attachment).or_default().clone()
    }

    fn release(&self, attachment: Id) {
        let mut loading = lock(&self.loading);
        if loading
            .get(&attachment)
            .is_some_and(|slot| Arc::strong_count(slot) == 1)
        {
            loading.remove(&attachment);
        }
    }
}

/// Per-server queues.
#[derive(Default)]
pub struct Queues(Mutex<HashMap<String, Arc<Queue>>>);

impl Queues {
    pub fn get(&self, server: &ServerId) -> Arc<Queue> {
        lock(&self.0)
            .entry(server.as_str().to_owned())
            .or_insert_with(|| Arc::new(Queue::new()))
            .clone()
    }
    pub fn forget(&self, server: &ServerId) {
        lock(&self.0).remove(server.as_str());
    }
}

/// The image type by content, or `None` when it is not PNG, JPEG or GIF.
pub fn sniff(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else {
        None
    }
}

/// The first frame of a GIF as a PNG, decoded under fixed memory limits.
pub fn first_frame(gif: &[u8]) -> Option<Vec<u8>> {
    use image::{AnimationDecoder, ImageDecoder, codecs::gif::GifDecoder};
    let mut decoder = GifDecoder::new(std::io::Cursor::new(gif)).ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(1024);
    limits.max_image_height = Some(1024);
    limits.max_alloc = Some(16 * 1024 * 1024);
    decoder.set_limits(limits).ok()?;
    let frame = decoder.into_frames().next()?.ok()?.into_buffer();
    let mut out = std::io::Cursor::new(Vec::new());
    frame.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

/// Why a request got no image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Not an emoji address.
    BadAddress,
    /// Not in the server's current set.
    NotFound,
    /// Not cached, and the server cannot be reached now.
    Unavailable,
    /// The server sent something that is not the emoji's image.
    BadImage,
}

impl Refusal {
    fn status(self) -> StatusCode {
        match self {
            Self::BadAddress => StatusCode::BAD_REQUEST,
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
            Self::BadImage => StatusCode::BAD_GATEWAY,
        }
    }
}

/// An image and its type.
#[derive(Debug, PartialEq, Eq)]
pub struct Image {
    pub mime: &'static str,
    pub bytes: Vec<u8>,
}

/// Everything a request needs: the disk store, the queues and a source.
pub struct Images<'a> {
    pub store: &'a Arc<Store>,
    pub queues: &'a Queues,
    pub source: &'a dyn Source,
}

impl Images<'_> {
    /// Answers one webview request.
    pub async fn respond(&self, request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
        let result = match parse(request.uri()) {
            Some(address) if request.method() == tauri::http::Method::GET => {
                self.serve(&address).await
            }
            _ => Err(Refusal::BadAddress),
        };
        response(result)
    }

    /// The image `address` names, from the cache or the server.
    pub async fn serve(&self, address: &Address) -> Result<Image, Refusal> {
        let server = &address.server;
        let emoji = self.current(server, address.attachment).await?;
        if address.still && emoji.animated {
            let key = Key {
                attachment: emoji.attachment_id,
                still: true,
            };
            if let Some(bytes) = self.cached(server, key).await {
                return Ok(Image {
                    mime: "image/png",
                    bytes,
                });
            }
            let original = self.original(server, &emoji).await?;
            let store = self.store.clone();
            let owner = server.clone();
            let still = tokio::task::spawn_blocking(move || {
                cache_still(&store, &owner, key, &original.bytes)
            })
            .await
            .map_err(|_| Refusal::Unavailable)??;
            return Ok(Image {
                mime: "image/png",
                bytes: still,
            });
        }
        // A still image is its own first frame.
        self.original(server, &emoji).await
    }

    /// The emoji whose image `attachment` is, in the server's current set.
    async fn current(&self, server: &ServerId, attachment: Id) -> Result<CustomEmoji, Refusal> {
        let store = self.store.clone();
        let server = server.clone();
        tokio::task::spawn_blocking(move || store.set(&server)?.by_attachment(attachment).cloned())
            .await
            .ok()
            .flatten()
            .ok_or(Refusal::NotFound)
    }

    async fn cached(&self, server: &ServerId, key: Key) -> Option<Vec<u8>> {
        let store = self.store.clone();
        let server = server.clone();
        tokio::task::spawn_blocking(move || store.image(&server, key))
            .await
            .ok()
            .flatten()
    }

    async fn original(&self, server: &ServerId, emoji: &CustomEmoji) -> Result<Image, Refusal> {
        let key = Key {
            attachment: emoji.attachment_id,
            still: false,
        };
        let typed = |bytes: Vec<u8>| {
            sniff(&bytes)
                .map(|mime| Image { mime, bytes })
                .ok_or(Refusal::BadImage)
        };
        if let Some(bytes) = self.cached(server, key).await {
            return typed(bytes);
        }
        let queue = self.queues.get(server);
        let slot = queue.slot(key.attachment);
        let result = async {
            let _loading = slot.lock().await;
            // Another request may have loaded it meanwhile.
            if let Some(bytes) = self.cached(server, key).await {
                return typed(bytes);
            }
            let limit = emoji.size.clamp(1, MAX_IMAGE);
            let bytes = queue
                .download(
                    self.source,
                    server,
                    key.attachment,
                    usize::try_from(limit).unwrap_or(usize::MAX),
                )
                .await
                .map_err(|error| match error {
                    ImageError::NotFound => Refusal::NotFound,
                    _ => Refusal::Unavailable,
                })?;
            let image = typed(bytes)?;
            if image.mime != emoji.mime {
                return Err(Refusal::BadImage);
            }
            let store = self.store.clone();
            let owner = server.clone();
            tokio::task::spawn_blocking(move || {
                cache_image(&store, &owner, key, &image.bytes)?;
                Ok(image)
            })
            .await
            .map_err(|_| Refusal::Unavailable)?
        }
        .await;
        drop(slot);
        queue.release(key.attachment);
        result
    }
}

/// Finish a still request after the original image was loaded.
pub(super) fn cache_still(
    store: &Store,
    server: &ServerId,
    key: Key,
    gif: &[u8],
) -> Result<Vec<u8>, Refusal> {
    let still = first_frame(gif).ok_or(Refusal::BadImage)?;
    cache_image(store, server, key, &still)?;
    Ok(still)
}

/// An unavailable disk cache can still serve the downloaded bytes. Membership
/// is checked under the cache lock before any fallible write.
fn cache_image(store: &Store, server: &ServerId, key: Key, bytes: &[u8]) -> Result<(), Refusal> {
    if matches!(store.put_image(server, key, bytes), Ok(false)) {
        return Err(Refusal::NotFound);
    }
    Ok(())
}

fn response(result: Result<Image, Refusal>) -> Response<Vec<u8>> {
    let built = match result {
        Ok(image) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, image.mime)
            // An emoji's image never changes; a removed one is not served.
            .header(
                header::CACHE_CONTROL,
                "private, max-age=31536000, immutable",
            )
            .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
            .body(image.bytes),
        Err(refusal) => Response::builder()
            .status(refusal.status())
            .header(header::CACHE_CONTROL, "no-store")
            .body(Vec::new()),
    };
    built.unwrap_or_else(|_| {
        let mut fallback = Response::new(Vec::new());
        *fallback.status_mut() = StatusCode::INTERNAL_SERVER_ERROR;
        fallback
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_waiter_observes_a_second_transfers_longer_pause() {
        let queue = Queue::new();
        queue.pause(Duration::from_secs(1));
        let wait = queue.wait();
        tokio::pin!(wait);
        tokio::select! {
            biased;
            _ = &mut wait => panic!("the first transfer paused the queue"),
            () = std::future::ready(()) => {}
        }
        tokio::time::advance(Duration::from_millis(500)).await;
        let extended = Instant::now() + Duration::from_secs(3);
        queue.pause(Duration::from_secs(3));
        wait.await.unwrap();
        assert!(Instant::now() >= extended);
    }

    #[tokio::test(start_paused = true)]
    async fn a_pause_over_budget_refuses_all_requests_until_it_can_be_honoured() {
        let queue = Queue::new();
        queue.pause(Duration::from_hours(24));
        assert_eq!(queue.wait().await, Err(ImageError::Unavailable));
        tokio::time::advance(MAX_PAUSE).await;
        assert_eq!(queue.wait().await, Err(ImageError::Unavailable));
        tokio::time::advance(Duration::from_hours(24)).await;
        assert!(queue.wait().await.is_ok());
        queue.pause(Duration::MAX);
        assert_eq!(queue.wait().await, Err(ImageError::Unavailable));
    }
}
