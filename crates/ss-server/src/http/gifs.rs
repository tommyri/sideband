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

use crate::{
    auth::Auth,
    limits::{KeyedLimiter, quota},
};

const API: &str = "https://compat.gifbox.me/v2";
const MAX_RESULTS: usize = 12;
const MAX_METADATA: usize = 512 * 1024;
const MAX_CACHED: usize = 256;
const TTL: Duration = Duration::from_secs(120);
const UPSTREAM: StatusCode = StatusCode::BAD_GATEWAY;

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
    ) -> Result<&Provider, StatusCode> {
        let token = super::audit::bearer(headers).ok_or(StatusCode::UNAUTHORIZED)?;
        let user = self
            .auth
            .authenticate_bearer(token)
            .await
            .map_err(|_| StatusCode::UNAUTHORIZED)?
            .user;
        if user.kind == ss_core::UserKind::Bot {
            return Err(StatusCode::FORBIDDEN);
        }
        limiter
            .check(&user.id)
            .map_err(|_| StatusCode::TOO_MANY_REQUESTS)?;
        self.provider
            .as_deref()
            .ok_or(StatusCode::SERVICE_UNAVAILABLE)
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
    ) -> Result<Vec<Arc<Post>>, StatusCode> {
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

    async fn resolve(&self, id: &str) -> Result<Arc<Post>, StatusCode> {
        if let Some((time, post)) = self.recent.lock().get(id)
            && time.elapsed() < TTL
        {
            return Ok(Arc::clone(post));
        }
        self.posts("posts", &[("ids", id)])
            .await?
            .into_iter()
            .find(|post| post.info.id == id)
            .ok_or(StatusCode::GONE)
    }
}

async fn download(request: reqwest::RequestBuilder, limit: usize) -> Result<Vec<u8>, StatusCode> {
    let response = request.send().await.map_err(|_| UPSTREAM)?;
    read_limited(response, limit).await
}

async fn read_limited(
    mut response: reqwest::Response,
    limit: usize,
) -> Result<Vec<u8>, StatusCode> {
    match response.status() {
        StatusCode::NOT_FOUND | StatusCode::GONE => return Err(StatusCode::GONE),
        StatusCode::TOO_MANY_REQUESTS => return Err(StatusCode::TOO_MANY_REQUESTS),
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
) -> Result<Response, StatusCode> {
    let provider = state.authorize(&headers, &state.searches).await?;
    let q = query.trim();
    if q.chars().count() > 100 || q.chars().any(char::is_control) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let _slot = state
        .slots
        .try_acquire()
        .map_err(|_| StatusCode::TOO_MANY_REQUESTS)?;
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
) -> Result<Response, StatusCode> {
    let provider = state.authorize(&headers, &state.downloads).await?;
    let small = match variant.as_str() {
        "preview" => true,
        "media" => false,
        _ => return Err(StatusCode::BAD_REQUEST),
    };
    if !valid_id(&id) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let _slot = state
        .slots
        .try_acquire()
        .map_err(|_| StatusCode::TOO_MANY_REQUESTS)?;
    let post = provider.resolve(&id).await?;
    let url = if small {
        post.small.as_ref().ok_or(UPSTREAM)?
    } else {
        &post.full
    };
    let bytes = download(provider.client.get(url.clone()), max_bytes(small))
        .await
        .inspect_err(|status| {
            if *status == StatusCode::GONE {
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
        assert_eq!(read_limited(reply(404), 5).await, Err(StatusCode::GONE));
        assert_eq!(
            read_limited(reply(429), 5).await,
            Err(StatusCode::TOO_MANY_REQUESTS)
        );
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
