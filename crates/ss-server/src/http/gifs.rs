//! Server-side Gifbox integration. A member can request a public catalog
//! item by ID, never supply an upstream URL. The server keeps only short-lived
//! metadata from searches to avoid another API call for each visible tile.
use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::Engine;
use parking_lot::Mutex;
use reqwest::{Client, Url};
use serde::Deserialize;
use ss_core::{
    Id,
    gifs::{Gif, max_bytes, valid_id},
};
use tokio::sync::Semaphore;
use zeroize::Zeroizing;

use super::member::{HttpError, caller};
use crate::{
    auth::Auth,
    limits::{KeyedLimiter, quota},
};

const API: &str = "https://compat.gifbox.me/v2";
const MAX_RESULTS: usize = 12;
const MAX_METADATA: usize = 512 * 1024;
const MAX_CACHED: usize = 256;
const TTL: Duration = Duration::from_secs(120);
const UPSTREAM: HttpError = HttpError::Upstream;
/// Wait stated when Gifbox limits this server and does not say for how long,
/// and the longest wait of its own that is passed on.
const PROVIDER_RETRY: Duration = Duration::from_secs(30);
const MAX_PROVIDER_RETRY: Duration = Duration::from_hours(1);

struct Catalog {
    auth: Arc<Auth>,
    provider: Option<Arc<Provider>>,
    searches: KeyedLimiter<Id>,
    downloads: KeyedLimiter<Id>,
    slots: Semaphore,
}

pub(crate) struct Provider {
    key: Zeroizing<String>,
    client: Client,
    recent: Mutex<HashMap<String, (Instant, Arc<Post>)>>,
}

impl Provider {
    pub(crate) fn new(key: String) -> Option<Arc<Self>> {
        if key.trim().is_empty() {
            return None;
        }
        ss_net::tls::install_default_crypto_provider();
        let client = Client::builder()
            .https_only(true)
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(10))
            .connect_timeout(Duration::from_secs(4))
            .build()
            .ok()?;
        Some(Arc::new(Self {
            client,
            key: Zeroizing::new(key),
            recent: Mutex::default(),
        }))
    }
}

pub(crate) fn router(auth: Arc<Auth>, provider: Option<Arc<Provider>>) -> Router {
    Router::new()
        .route("/api/v1/gifs/search", post(search))
        .route("/api/v1/gifs/{variant}/{id}", get(media))
        .layer(DefaultBodyLimit::max(512))
        .with_state(Arc::new(Catalog {
            auth,
            provider,
            searches: KeyedLimiter::new(quota(6, Duration::from_millis(500))),
            downloads: KeyedLimiter::new(quota(24, Duration::from_millis(200))),
            slots: Semaphore::new(16),
        }))
}

impl Catalog {
    async fn authorize(
        &self,
        headers: &HeaderMap,
        limiter: &KeyedLimiter<Id>,
    ) -> Result<&Provider, HttpError> {
        let user = caller(&self.auth, headers).await?.user;
        if user.kind == ss_core::UserKind::Bot {
            return Err(HttpError::Forbidden);
        }
        limiter.check(&user.id).map_err(HttpError::RateLimited)?;
        self.provider
            .as_deref()
            .ok_or(HttpError::Unavailable("GIF sharing is not set up"))
    }
}

#[derive(Deserialize)]
struct Results {
    results: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    id: String,
    #[serde(default)]
    content_description: String,
    #[serde(default)]
    title: String,
    media_formats: HashMap<String, Video>,
}

#[derive(Deserialize)]
struct Video {
    url: String,
    #[serde(default)]
    size: u64,
}

struct Post {
    info: Gif,
    full: Url,
    small: Option<Url>,
}

impl Video {
    fn source(&self, small: bool) -> Option<Url> {
        if self.size > max_bytes(small) as u64 || self.url.len() > 2048 {
            return None;
        }
        let url = Url::parse(&self.url).ok()?;
        let host = url.host_str()?;
        (url.scheme() == "https"
            && url.username().is_empty()
            && url.password().is_none()
            && url.port().is_none()
            && (host == "gifbox.me" || host.ends_with(".gifbox.me")))
        .then_some(url)
    }
}

impl Item {
    fn into_post(self) -> Option<Post> {
        if !valid_id(&self.id) {
            return None;
        }
        let pick = |names: &[&str], small| {
            names
                .iter()
                .find_map(|name| self.media_formats.get(*name)?.source(small))
        };
        let full = pick(&["mp4", "tinymp4", "nanomp4"], false)?;
        let small = pick(&["tinymp4", "nanomp4", "mp4"], true);
        let title = [self.content_description.as_str(), self.title.as_str()]
            .into_iter()
            .map(str::trim)
            .find(|s| !s.is_empty())
            .unwrap_or("GIF")
            .chars()
            .filter(|c| !c.is_control())
            .take(160)
            .collect();
        Some(Post {
            info: Gif { id: self.id, title },
            full,
            small,
        })
    }
}

impl Provider {
    async fn posts(
        &self,
        endpoint: &str,
        parameters: &[(&str, &str)],
    ) -> Result<Vec<Arc<Post>>, HttpError> {
        // Never return or log a reqwest error containing the credential or query.
        let request = self
            .client
            .get(format!("{API}/{endpoint}"))
            .query(&[
                ("key", self.key.as_str()),
                ("contentfilter", "high"),
                ("media_filter", "tinymp4,nanomp4,mp4"),
            ])
            .query(parameters);
        let body = download(request, MAX_METADATA).await?;
        let response: Results = serde_json::from_slice(&body).map_err(|_| UPSTREAM)?;
        let mut cache = self.recent.lock();
        cache.retain(|_, (time, _)| time.elapsed() < TTL);
        let mut posts = Vec::new();
        for item in response
            .results
            .into_iter()
            .take(MAX_RESULTS)
            .filter_map(Item::into_post)
        {
            let post = Arc::new(item);
            if cache.len() >= MAX_CACHED {
                cache.clear();
            }
            cache.insert(post.info.id.clone(), (Instant::now(), Arc::clone(&post)));
            posts.push(post);
        }
        Ok(posts)
    }

    async fn resolve(&self, id: &str) -> Result<Arc<Post>, HttpError> {
        if let Some((time, post)) = self.recent.lock().get(id)
            && time.elapsed() < TTL
        {
            return Ok(Arc::clone(post));
        }
        self.posts("posts", &[("ids", id)])
            .await?
            .into_iter()
            .find(|post| post.info.id == id)
            .ok_or(HttpError::Gone)
    }
}

async fn download(request: reqwest::RequestBuilder, limit: usize) -> Result<Vec<u8>, HttpError> {
    let response = request.send().await.map_err(|_| UPSTREAM)?;
    read_limited(response, limit).await
}

/// How long Gifbox asks this server to wait.
fn provider_wait(headers: &HeaderMap) -> Duration {
    headers
        .get(header::RETRY_AFTER)
        .and_then(|value| value.to_str().ok()?.trim().parse().ok())
        .map_or(PROVIDER_RETRY, Duration::from_secs)
        .min(MAX_PROVIDER_RETRY)
}

async fn read_limited(mut response: reqwest::Response, limit: usize) -> Result<Vec<u8>, HttpError> {
    match response.status() {
        StatusCode::NOT_FOUND | StatusCode::GONE => return Err(HttpError::Gone),
        StatusCode::TOO_MANY_REQUESTS => {
            return Err(HttpError::RateLimited(provider_wait(response.headers())));
        }
        StatusCode::OK => {}
        _ => return Err(UPSTREAM),
    }
    if response.content_length().is_some_and(|n| n > limit as u64) {
        return Err(UPSTREAM);
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| UPSTREAM)? {
        if body.len().saturating_add(chunk.len()) > limit {
            return Err(UPSTREAM);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

async fn search(
    State(state): State<Arc<Catalog>>,
    headers: HeaderMap,
    query: String,
) -> Result<Response, HttpError> {
    let provider = state.authorize(&headers, &state.searches).await?;
    let q = query.trim();
    if q.chars().count() > 100 || q.chars().any(char::is_control) {
        return Err(HttpError::BadRequest("invalid search"));
    }
    let _slot = state.slots.try_acquire().map_err(|_| HttpError::Busy)?;
    let results = if q.is_empty() {
        provider.posts("featured", &[("limit", "12")]).await?
    } else {
        provider
            .posts("search", &[("q", q), ("limit", "12")])
            .await?
    };
    let gifs = results.iter().map(|post| &post.info).collect::<Vec<_>>();
    Ok(([(header::CACHE_CONTROL, "private, no-store")], Json(gifs)).into_response())
}

async fn media(
    State(state): State<Arc<Catalog>>,
    Path((variant, id)): Path<(String, String)>,
    headers: HeaderMap,
) -> Result<Response, HttpError> {
    let provider = state.authorize(&headers, &state.downloads).await?;
    let small = match variant.as_str() {
        "preview" => true,
        "media" => false,
        _ => return Err(HttpError::BadRequest("unknown GIF size")),
    };
    if !valid_id(&id) {
        return Err(HttpError::BadRequest("invalid GIF id"));
    }
    let _slot = state.slots.try_acquire().map_err(|_| HttpError::Busy)?;
    let post = provider.resolve(&id).await?;
    let url = if small {
        post.small.as_ref().ok_or(UPSTREAM)?
    } else {
        &post.full
    };
    let bytes = download(provider.client.get(url.clone()), max_bytes(small))
        .await
        .inspect_err(|error| {
            if *error == HttpError::Gone {
                provider.recent.lock().remove(&id);
            }
        })?;
    if bytes.get(4..8) != Some(b"ftyp") {
        return Err(UPSTREAM);
    }
    let title = base64::engine::general_purpose::STANDARD.encode(&post.info.title);
    Ok((
        [
            (header::CONTENT_TYPE.as_str(), "video/mp4"),
            (header::CACHE_CONTROL.as_str(), "private, no-store"),
            ("x-sideband-gif-title", title.as_str()),
        ],
        bytes,
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, http::Request};
    use serde_json::json;
    use tower::ServiceExt;

    #[test]
    fn tenor_compatible_entry_separates_the_title_from_the_media_urls() {
        let item: Item = serde_json::from_value(json!({
            "id":"abc_123",
            "title":"unused",
            "content_description":"Bjørn cheers",
            "media_formats":{
                "tinymp4":{"url":"https://media.gifbox.me/preview.mp4","size":12000},
                "mp4":{"url":"https://media.gifbox.me/main.mp4","size":44000},
            }
        }))
        .unwrap();
        let post = item.into_post().unwrap();
        assert_eq!(post.full.path(), "/main.mp4");
        assert_eq!(post.small.unwrap().path(), "/preview.mp4");
        assert_eq!(
            serde_json::to_value(post.info).unwrap(),
            json!({"id":"abc_123","title":"Bjørn cheers"})
        );
    }

    #[test]
    fn no_arbitrary_origins_credentials_or_oversized_video() {
        for url in [
            "https://gifbox.me.example.org/x",
            "https://127.0.0.1/x",
            "http://media.gifbox.me/x",
            "https://user@gifbox.me/x",
            "https://gifbox.me:8443/x",
        ] {
            assert!(
                Video {
                    url: url.into(),
                    size: 12
                }
                .source(false)
                .is_none()
            );
        }
        let mut video = Video {
            url: "https://media.gifbox.me/x".into(),
            size: 3 * 1024 * 1024,
        };
        assert!(video.source(true).is_none());
        assert!(video.source(false).is_some());
        video.size = 6 * 1024 * 1024;
        assert!(video.source(false).is_none());
    }

    #[tokio::test]
    async fn gone_redirect_and_oversize_have_distinct_outcomes() {
        let reply = |code| {
            reqwest::Response::from(
                axum::http::Response::builder()
                    .status(code)
                    .body("video")
                    .unwrap(),
            )
        };
        assert_eq!(read_limited(reply(200), 5).await.unwrap(), b"video");
        assert_eq!(read_limited(reply(200), 4).await, Err(UPSTREAM));
        assert_eq!(read_limited(reply(302), 5).await, Err(UPSTREAM));
        assert_eq!(read_limited(reply(404), 5).await, Err(HttpError::Gone));
    }

    #[tokio::test]
    async fn a_limited_provider_and_full_slots_say_when_to_retry() {
        for (stated, wait) in [
            (Some("7"), 7),
            (None, 30),
            (Some("Fri, 25 Dec 2026 10:00:00 GMT"), 30),
            (Some("999999"), 3600),
        ] {
            let mut reply = axum::http::Response::builder().status(429);
            if let Some(stated) = stated {
                reply = reply.header(header::RETRY_AFTER, stated);
            }
            let reply = reqwest::Response::from(reply.body("").unwrap());
            assert_eq!(
                read_limited(reply, 5).await,
                Err(HttpError::RateLimited(Duration::from_secs(wait)))
            );
        }

        let dir = tempfile::tempdir().unwrap();
        let pool = Arc::new(
            crate::db::Pool::open(dir.path().join("gif-test.db"))
                .await
                .unwrap(),
        );
        {
            let mut conn = pool.write().await;
            let user = crate::db::testing::user(&mut conn, 1).await.id;
            let session = crate::db::NewSession {
                id: Id::generate(),
                user_id: user,
                token_hash: crate::auth::hash_token("session"),
                device_name: "test".into(),
                expires_at: None,
            };
            crate::db::sessions::insert(&mut conn, session)
                .await
                .unwrap();
        }
        let catalog = Arc::new(Catalog {
            auth: Arc::new(Auth::new(pool)),
            provider: Provider::new("key".into()),
            searches: KeyedLimiter::new(quota(1, Duration::from_secs(1))),
            downloads: KeyedLimiter::new(quota(1, Duration::from_secs(1))),
            slots: Semaphore::new(0),
        });
        let mut headers = HeaderMap::new();
        headers.insert(header::AUTHORIZATION, "Bearer session".parse().unwrap());
        let searched = search(State(catalog.clone()), headers.clone(), String::new()).await;
        let path = Path(("preview".to_owned(), "abc".to_owned()));
        let fetched = media(State(catalog), path, headers).await;
        for refused in [searched, fetched] {
            let response = refused.into_response();
            assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
            assert_eq!(response.headers()[header::RETRY_AFTER], "1");
        }
    }

    #[tokio::test]
    async fn all_catalog_endpoints_require_a_member_session() {
        let dir = tempfile::tempdir().unwrap();
        let db = crate::db::Pool::open(dir.path().join("gif-test.db"))
            .await
            .unwrap();
        let app = router(Arc::new(Auth::new(Arc::new(db))), None);
        for (method, url) in [
            ("POST", "/api/v1/gifs/search"),
            ("GET", "/api/v1/gifs/preview/abc"),
            ("GET", "/api/v1/gifs/media/abc"),
        ] {
            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method(method)
                        .uri(url)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        }
    }
}
