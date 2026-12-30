//! Link-preview jobs.
//!
//! [`PreviewQueue`] keeps two workers. A full queue drops the job. Each host
//! is fetched by one worker at a time. Settings `link_previews=off` disables
//! fetching; `link_preview_allow` and `link_preview_deny` are comma-separated
//! host lists (`*.example.com` matches a suffix).

mod apple_maps;
mod bluesky;
mod code;
mod disk;
mod documents;
mod events;
mod extract;
mod feeds;
mod fetch;
mod files;
mod games;
mod guard;
mod maps;
mod media;
mod openstreetmap;
mod papers;
mod parse;
mod relay;
mod structured;
mod text;
mod thumbnail;
mod worker;

pub(crate) use thumbnail::{Size, Still, Thumbnails};

/// Bound per-message fan-out and collapse equivalent endpoints before connecting.
pub(crate) fn relay_urls(values: &[String]) -> Option<Vec<reqwest::Url>> {
    let mut urls = Vec::new();
    for raw in values {
        let url = relay_url(raw)?;
        if !urls.contains(&url) {
            urls.push(url);
            if urls.len() > 8 {
                return None;
            }
        }
    }
    Some(urls)
}

fn relay_url(raw: &str) -> Option<reqwest::Url> {
    if raw.len() > 2048 || raw.contains(char::is_whitespace) {
        return None;
    }
    let url = reqwest::Url::parse(raw).ok()?;
    (url.scheme() == "wss"
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none())
    .then_some(url)
}

pub(crate) use documents::without_key;
pub(crate) use extract::preview_urls;
pub(crate) use feeds::read as read_feed;
pub(crate) use parse::{merge_oembed, parse_html};

use std::sync::Arc;

use ss_core::Id;
use tokio::sync::mpsc;

use crate::{
    db::{self, settings},
    events::EventBus,
};

use fetch::{Fetcher, Lookup};

/// A current link must be both attached and still present in unsuppressed
/// text. This also covers rows stored by versions that left links after edits.
pub(crate) async fn current_cards(
    conn: &mut sqlx::SqliteConnection,
    message: &db::Message,
) -> Result<Vec<db::LinkPreview>, db::Error> {
    // The card is shown instead of the text its links are in.
    if !message.card.is_empty() {
        return Ok(Vec::new());
    }
    let mut cards = db::link_previews::ready_for_message(conn, message.id).await?;
    if !cards.is_empty() {
        let urls = preview_urls(&message.content);
        cards.retain(|card| {
            urls.contains(&card.url) && parse::shows(card.title.as_deref(), card.details.as_ref())
        });
        cards.sort_by_key(|card| urls.iter().position(|url| *url == card.url));
    }
    Ok(cards)
}

/// One message whose body may contain URLs.
#[derive(Debug)]
pub struct PreviewJob {
    /// Stored message.
    pub message_id: Id,
    /// Raw markdown body.
    pub content: String,
}

/// How preview fetches are chosen. `allow_loopback` is for tests only.
pub(crate) struct PreviewConfig {
    /// When false, jobs are discarded.
    pub enabled: bool,
    /// Empty means every host that is not denied.
    pub allow: Vec<String>,
    /// Hosts that are never fetched.
    pub deny: Vec<String>,
    /// Lets a test mock answer on 127.0.0.1. Settings cannot turn this on.
    pub allow_loopback: bool,
    /// Resolver. Production uses the system resolver.
    pub lookup: Lookup,
    /// Operator-selected native Nostr endpoints.
    pub relays: Vec<reqwest::Url>,
    pub discovery: bool,
}

impl Default for PreviewConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            allow: Vec::new(),
            deny: Vec::new(),
            allow_loopback: false,
            lookup: Lookup::System,
            relays: Vec::new(),
            discovery: false,
        }
    }
}

/// Bounded queue. A full queue drops the job instead of waiting on a worker.
#[derive(Clone)]
pub struct PreviewQueue {
    tx: mpsc::Sender<PreviewJob>,
}

impl PreviewQueue {
    /// Loads settings, then starts two workers.
    #[must_use]
    #[allow(clippy::new_without_default)]
    pub fn new(pool: Arc<db::Pool>, bus: EventBus) -> Self {
        let (tx, rx) = mpsc::channel::<PreviewJob>(32);
        tokio::spawn(async move {
            let config = load_config(&pool).await;
            serve(rx, pool, bus, config).await;
        });
        Self { tx }
    }

    /// Queues `job` when there is room.
    pub fn enqueue(&self, job: PreviewJob) {
        let _ = self.tx.try_send(job);
    }
}

async fn serve(
    rx: mpsc::Receiver<PreviewJob>,
    pool: Arc<db::Pool>,
    bus: EventBus,
    config: PreviewConfig,
) {
    let enabled = config.enabled;
    let fetcher = Arc::new(
        Fetcher::new(
            config.lookup,
            config.allow_loopback,
            config.allow,
            config.deny,
        )
        .with_relays(config.relays, config.discovery),
    );
    let incoming = Arc::new(tokio::sync::Mutex::new(rx));
    let mut workers = tokio::task::JoinSet::new();
    for _ in 0..2 {
        let incoming = Arc::clone(&incoming);
        let pool = Arc::clone(&pool);
        let bus = bus.clone();
        let fetcher = Arc::clone(&fetcher);
        workers.spawn(async move {
            loop {
                let job = {
                    let mut incoming = incoming.lock().await;
                    incoming.recv().await
                };
                let Some(job) = job else { break };
                if !enabled {
                    continue;
                }
                if let Err(error) = worker::enrich(&pool, &bus, &fetcher, &job).await {
                    tracing::debug!(%error, message_id = %job.message_id, "link preview failed");
                }
            }
        });
    }
    while workers.join_next().await.is_some() {}
}

const RELAYS: &str = "link_preview_nostr_relays";
const DISCOVERY: &str = "link_preview_nostr_discovery";

/// Persist atomically with the other server settings. After adding relays,
/// a fresh share should retry a previous miss without invalidating good cards.
pub(crate) async fn configure_relays(
    conn: &mut sqlx::SqliteConnection,
    config: &crate::config::PreviewsConfig,
) -> Result<(), db::Error> {
    let urls = config.nostr_relays.join("\n");
    let discovery = if config.nostr_discovery { "on" } else { "off" };
    let changed = settings::get(conn, RELAYS)
        .await?
        .is_none_or(|s| s.value != urls)
        || settings::get(conn, DISCOVERY)
            .await?
            .is_none_or(|s| s.value != discovery);
    if changed && !urls.is_empty() {
        db::link_previews::expire_nostr_misses(conn).await?;
    }
    settings::set(conn, RELAYS, &urls).await?;
    settings::set(conn, DISCOVERY, discovery).await?;
    Ok(())
}

async fn load_config(pool: &db::Pool) -> PreviewConfig {
    let mut config = PreviewConfig {
        enabled: false,
        ..PreviewConfig::default()
    };
    let Ok(mut conn) = pool.read().await else {
        return config;
    };
    let (Ok(enabled), Ok(allow), Ok(deny)) = (
        settings::get(&mut conn, "link_previews").await,
        settings::get(&mut conn, "link_preview_allow").await,
        settings::get(&mut conn, "link_preview_deny").await,
    ) else {
        return config;
    };
    config.relays = settings::get(&mut conn, RELAYS)
        .await
        .ok()
        .flatten()
        .and_then(|s| relay_urls(&s.value.lines().map(str::to_owned).collect::<Vec<_>>()))
        .unwrap_or_default();
    config.discovery = settings::get(&mut conn, DISCOVERY)
        .await
        .ok()
        .flatten()
        .is_some_and(|s| s.value == "on");
    config.enabled = enabled.is_none_or(|s| s.value != "off");
    config.allow = allow.map_or_else(Vec::new, |s| split_hosts(&s.value));
    config.deny = deny.map_or_else(Vec::new, |s| split_hosts(&s.value));
    config
}

fn split_hosts(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|host| !host.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

#[cfg(test)]
mod cache_tests;
#[cfg(test)]
mod tests;
