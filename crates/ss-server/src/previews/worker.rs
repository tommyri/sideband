//! Turns a queued message into cached preview cards.
//!
//! A fresh URL is fetched once. The same URL is reused until its TTL, 24
//! hours after success and 1 hour after failure. Viewers then get
//! `MessageUpdated`, unless the message was deleted meanwhile: a soft delete
//! keeps the content, so publishing it would show a deleted message again.

use std::time::{Duration, Instant};

use ss_core::Timestamp;
use ss_proto::v1::{self, server_envelope};

use crate::{
    db::{self, NewLinkPreview, PreviewStatus, link_previews, messages},
    events::EventBus,
};

use super::{
    PreviewJob,
    extract::preview_urls,
    fetch::{Document, Fetcher},
    parse::{self, Card},
};

const DAY: Duration = Duration::from_hours(24);
const HOUR: Duration = Duration::from_hours(1);
const MAX_ALTERNATES: usize = 2;
const MAX_FACTS: usize = 3;
const FACT_CHARS: usize = 100;
/// The kind of a link to a file the app cannot show.
const FILE: &str = "file";

/// Fetches, caches, and publishes previews for `job`.
pub(crate) async fn enrich(
    pool: &db::Pool,
    bus: &EventBus,
    fetcher: &Fetcher,
    job: &PreviewJob,
) -> Result<(), db::Error> {
    let urls = preview_urls(&job.content);
    if urls.is_empty() {
        return Ok(());
    }
    // Never initiate a request for an already removed or suppressed link.
    let urls = {
        let mut conn = pool.read().await?;
        let Some(message) = messages::get(&mut conn, job.message_id).await? else {
            return Ok(());
        };
        // An edit can add a card while the job waits.
        if message.deleted_at.is_some() || !message.card.is_empty() {
            return Ok(());
        }
        let current = preview_urls(&message.content);
        urls.into_iter()
            .filter(|url| current.contains(url))
            .collect::<Vec<_>>()
    };
    let mut ready = Vec::new();
    for url in &urls {
        if url.starts_with("nostr:") && !fetcher.allows(url) {
            continue;
        }
        let preview = resolve(pool, fetcher, url).await?;
        if preview.status == PreviewStatus::Ready {
            ready.push(url);
        }
    }
    if ready.is_empty() {
        return Ok(());
    }
    // Check, link and publish under the writer. A delete needs the writer to
    // commit and publishes after it, so it cannot fall between the check and
    // this event, and its `MessageDeleted` always follows it.
    let mut conn = pool.write().await;
    let Some(message) = messages::get(&mut conn, job.message_id).await? else {
        return Ok(());
    };
    let current = preview_urls(&message.content);
    if message.deleted_at.is_some()
        || !message.card.is_empty()
        || !ready.iter().any(|url| current.contains(url))
    {
        return Ok(());
    }
    for (position, url) in current.iter().enumerate() {
        if !ready.contains(&url) {
            continue;
        }
        link_previews::link(
            &mut conn,
            job.message_id,
            url,
            i64::try_from(position).unwrap_or(i64::MAX),
        )
        .await?;
    }
    let wire = crate::handlers::messages::to_proto(&mut conn, &message).await?;
    bus.publish(
        None,
        server_envelope::Msg::MessageUpdated(v1::MessageUpdated {
            message: Some(wire),
            nonce: None,
        }),
    );
    drop(conn);
    Ok(())
}

async fn resolve(
    pool: &db::Pool,
    fetcher: &Fetcher,
    url: &str,
) -> Result<db::LinkPreview, db::Error> {
    if fetcher.allows(url)
        && let Some(row) = fresh(pool, url).await?
    {
        return Ok(row);
    }
    let preview = fetch_card(fetcher, url)
        .await
        .map_or_else(|| failed(url), |card| stored(url, card));
    let mut conn = pool.write().await;
    link_previews::upsert(&mut conn, preview).await
}

async fn fresh(pool: &db::Pool, url: &str) -> Result<Option<db::LinkPreview>, db::Error> {
    let mut conn = pool.read().await?;
    let Some(row) = link_previews::get(&mut conn, url).await? else {
        return Ok(None);
    };
    if row.expires_at > Timestamp::now() {
        Ok(Some(row))
    } else {
        Ok(None)
    }
}

async fn fetch_card(fetcher: &Fetcher, url: &str) -> Option<Card> {
    let deadline = Instant::now() + fetch_timeout();
    if !fetcher.relays().is_empty()
        && fetcher.allows(url)
        && let Some(filter) =
            ss_net::public_nostr_filter(url).or_else(|| super::relay::web_reference(url))
    {
        return super::relay::fetch(fetcher, filter, deadline.into()).await;
    }
    if url.starts_with("https://nostrudel.ninja/u/") && super::relay::web_reference(url).is_some() {
        return None;
    }
    let shared = reqwest::Url::parse(url).ok()?;
    if let Some(card) = super::events::offered(&shared) {
        return fetcher.allows(url).then_some(card);
    }
    if super::papers::is_doi(&shared) {
        let (page, paper) = tokio::join!(
            page_card(fetcher, &shared, deadline),
            fetcher.load(
                url,
                super::papers::CITATION,
                Instant::now() + super::papers::PATIENCE,
            ),
        );
        let paper = paper.ok().filter(json_body);
        return match paper.and_then(|paper| super::papers::cited(&paper.body)) {
            Some(paper) => Some(super::papers::combined(paper, page)),
            None => page,
        };
    }
    page_card(fetcher, &shared, deadline).await
}

/// A card from the page itself, or from the site's oEmbed endpoint.
async fn page_card(fetcher: &Fetcher, shared: &reqwest::Url, deadline: Instant) -> Option<Card> {
    let about = super::papers::about(shared);
    let page = fetcher
        .load(
            about.as_deref().unwrap_or(shared.as_str()),
            "text/html,application/xhtml+xml",
            deadline,
        )
        .await;
    let page = match page {
        Ok(page) if !login_wall(shared, &page.url) => page,
        // Some sites turn servers away and still describe a public page to them.
        _ => {
            let endpoint = fallback(fetcher, shared)?;
            let mut card = described(fetcher, &endpoint, deadline).await?;
            super::media::apply(&mut card, shared);
            return Some(card);
        }
    };
    if page.json {
        return None;
    }
    if super::games::gone(shared, &page.url) {
        return None;
    }
    let landed = landed(shared, &page.url);
    if let Some(file) = page.file {
        return Some(Card {
            title: Some(file.name),
            image: (file.shown == "image").then(|| page.url.to_string()),
            details: v1::LinkDetails {
                kind: Some(match file.shown {
                    "file" => FILE.to_owned(),
                    media => format!("direct-{media}"),
                }),
                facts: vec![file.about.to_owned()],
                format: Some(file.format),
                size: file.size,
                landed,
                ..Default::default()
            },
            ..Card::default()
        });
    }
    if let Some(mut card) = super::feeds::read(&page.body, &page.url, shared) {
        card.details.landed = landed;
        return Some(card);
    }
    let mut card = parse::parse_html(&page.body, &page.url);
    if card.oembed.is_none() {
        card.oembed = provider_endpoint(&page.url);
    }
    if let Some(oembed) = card.oembed.clone()
        && let Ok(doc) = fetcher.load(&oembed, "application/json", deadline).await
        && json_body(&doc)
    {
        parse::merge_oembed(&mut card, &doc.body, &doc.url);
    }
    provider_labels(&mut card, &page.url, &page.body);
    super::papers::apply(&mut card, &page.url, shared);
    card.details.landed = landed;
    card.oembed = None;
    Some(card)
}

/// The site a link ends on, when a redirect left the one that was shared.
/// Another part of the same site, such as `www`, is not worth a mention.
fn landed(shared: &reqwest::Url, page: &reqwest::Url) -> Option<String> {
    let host = |url: &reqwest::Url| Some(url.host_str()?.trim_start_matches("www.").to_owned());
    let (from, to) = (host(shared)?, host(page)?);
    let within = |a: &str, b: &str| {
        a.strip_suffix(b)
            .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
    };
    let same = within(&from, &to) || within(&to, &from) || super::documents::stores(&from, &to);
    (!same).then_some(to)
}

/// Who else to ask about a page. A site the owner blocked is not asked about,
/// even when its endpoint is on a host that isn't blocked.
fn fallback(fetcher: &Fetcher, shared: &reqwest::Url) -> Option<String> {
    provider_endpoint(shared).filter(|_| fetcher.allows(shared.as_str()))
}

/// A card from a known oEmbed endpoint alone.
pub(super) async fn described(
    fetcher: &Fetcher,
    endpoint: &str,
    deadline: Instant,
) -> Option<Card> {
    let answer = fetcher
        .load(endpoint, "application/json", deadline)
        .await
        .ok()?;
    let mut card = Card::default();
    if json_body(&answer) {
        parse::merge_oembed(&mut card, &answer.body, &answer.url);
    }
    card.title.is_some().then_some(card)
}

/// Whether the site sent a visitor without an account somewhere to sign in.
/// A page that was shared at such an address is left to its title.
fn login_wall(shared: &reqwest::Url, page: &reqwest::Url) -> bool {
    let last = |url: &reqwest::Url| {
        let path = url.path().trim_end_matches('/').to_ascii_lowercase();
        path.rsplit('/').next().unwrap_or_default().to_owned()
    };
    let sign_in = |url: &reqwest::Url| url.host_str().is_some_and(super::documents::signs_in);
    if sign_in(page) && !sign_in(shared) {
        return true;
    }
    let end = last(page);
    end != last(shared)
        && matches!(
            end.as_str(),
            "login" | "log-in" | "signin" | "sign-in" | "sign_in" | "authwall" | "servicelogin"
        )
}

fn provider_labels(card: &mut Card, url: &reqwest::Url, body: &str) {
    super::bluesky::apply(card, url, body);
    super::maps::apply(card, url, body);
    super::documents::apply(card, url);
    super::code::apply(card, url, body);
    super::events::apply(card, url, body);
    super::games::apply(card, url, body);
    // Last, because it reads the kind that the others have settled.
    super::media::apply(card, url);
    match url.host_str() {
        Some("www.reddit.com" | "reddit.com" | "old.reddit.com")
            if card.title.as_deref() == Some("Reddit") =>
        {
            let mut parts = url.path().trim_end_matches('/').split('/');
            if let (Some(""), Some("r"), Some(name), None) =
                (parts.next(), parts.next(), parts.next(), parts.next())
                && name.len() <= 32
                && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            {
                card.title = Some(format!("r/{name}"));
            } else {
                card.title = None;
            }
        }
        Some("photos.google.com") => {
            let album = card
                .description
                .as_deref()
                .is_some_and(|v| v.starts_with("Shared album"));
            if !album {
                card.details.kind = Some(
                    if card
                        .title
                        .as_deref()
                        .is_some_and(|s| s.starts_with("New video"))
                    {
                        "shared-video"
                    } else {
                        "shared-photo"
                    }
                    .into(),
                );
            }
        }
        _ => {}
    }
}

// Reconstruct only recognized public resource identifiers. Do not forward share
// tokens, fragments or unrelated query parameters to a provider endpoint.
fn provider_endpoint(url: &reqwest::Url) -> Option<String> {
    if let Some(endpoint) = super::media::endpoint(url).or_else(|| super::games::endpoint(url)) {
        return Some(endpoint);
    }
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    let plain = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.' | b'@'))
    };
    let host = url
        .host_str()?
        .strip_prefix("www.")
        .unwrap_or(url.host_str()?);
    let segments = url.path_segments()?.collect::<Vec<_>>();
    let (endpoint, canonical) = match (host, segments.as_slice()) {
        ("x.com" | "twitter.com", [user, "status", id, ..])
            if digits(id)
                && !user.is_empty()
                && user.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') =>
        {
            (
                "https://publish.x.com/oembed",
                format!("https://x.com/{user}/status/{id}"),
            )
        }
        ("bsky.app", ["profile", user, "post", id]) => (
            "https://embed.bsky.app/oembed",
            format!("https://bsky.app/profile/{user}/post/{id}"),
        ),
        ("youtube.com" | "m.youtube.com" | "youtu.be", _) => {
            let id = match (host, segments.as_slice()) {
                ("youtu.be", [id, ..]) | (_, ["shorts" | "live" | "embed", id, ..]) => {
                    (*id).to_owned()
                }
                (_, ["watch"]) => url.query_pairs().find(|(k, _)| k == "v")?.1.into_owned(),
                _ => return None,
            };
            if id.len() != 11
                || !id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
            {
                return None;
            }
            (
                "https://www.youtube.com/oembed",
                format!("https://www.youtube.com/watch?v={id}"),
            )
        }
        ("tiktok.com", [user, "video" | "photo", id])
            if user.starts_with('@') && plain(user) && digits(id) =>
        {
            (
                "https://www.tiktok.com/oembed",
                format!("https://www.tiktok.com/{user}/video/{id}"),
            )
        }
        ("flickr.com", ["photos", user, id, ..]) if plain(user) && digits(id) => (
            "https://www.flickr.com/services/oembed/",
            format!("https://www.flickr.com/photos/{user}/{id}/"),
        ),
        ("vimeo.com", [id]) if digits(id) => (
            "https://vimeo.com/api/oembed.json",
            format!("https://vimeo.com/{id}"),
        ),
        ("soundcloud.com", [user, track]) if plain(user) && plain(track) => (
            "https://soundcloud.com/oembed",
            format!("https://soundcloud.com/{user}/{track}"),
        ),
        (
            "open.spotify.com",
            [
                kind @ ("track" | "album" | "artist" | "playlist" | "show" | "episode"),
                id,
            ],
        ) if plain(id) => (
            "https://open.spotify.com/oembed",
            format!("https://open.spotify.com/{kind}/{id}"),
        ),
        _ => (
            "https://www.figma.com/api/oembed",
            super::documents::figma_design(host, &segments)?,
        ),
    };
    let mut target = reqwest::Url::parse(endpoint).ok()?;
    target
        .query_pairs_mut()
        .append_pair("url", &canonical)
        .append_pair("format", "json");
    Some(target.to_string())
}

fn json_body(doc: &Document) -> bool {
    doc.json || doc.body.trim_start().starts_with('{')
}

fn stored(url: &str, mut card: Card) -> NewLinkPreview {
    if !parse::shows(card.title.as_deref(), Some(&card.details)) {
        return failed(url);
    }
    // Providers also read names from the address, which a redirect can make
    // very long.
    let short = |text: &str, max: usize| text.chars().take(max).collect::<String>();
    card.title = card.title.map(|s| short(&s, parse::TITLE_CHARS));
    card.description = card.description.map(|s| short(&s, parse::TEXT_CHARS));
    card.details.facts.truncate(MAX_FACTS);
    for fact in &mut card.details.facts {
        *fact = short(fact, FACT_CHARS);
    }
    let allowed = |s: &str| reqwest::Url::parse(s).is_ok_and(|u| super::thumbnail::valid_url(&u));
    card.details.avatar = card.details.avatar.filter(|s| allowed(s));
    card.details.icon = card.details.icon.filter(|s| allowed(s));
    card.alternates.retain(|s| allowed(s));
    card.details.images.retain(|s| allowed(s));
    // Take the next address of the main image, then another photo, when the
    // first one can never be fetched.
    let image = card.image.filter(|s| allowed(s)).or_else(|| {
        let next = [&mut card.alternates, &mut card.details.images]
            .into_iter()
            .find(|list| !list.is_empty())?;
        Some(next.remove(0))
    });
    let images = &mut card.details.images;
    images.retain(|s| image.as_ref() != Some(s));
    images.truncate(2);
    // A photo with its own place in a gallery never stands in for the main one.
    card.alternates
        .retain(|s| image.as_ref() != Some(s) && !images.contains(s));
    card.alternates.truncate(MAX_ALTERNATES);
    NewLinkPreview {
        url: url.to_owned(),
        details: (card.details != v1::LinkDetails::default()).then_some(card.details),
        status: PreviewStatus::Ready,
        title: card.title,
        description: card.description,
        image_url: image,
        alternates: card.alternates,
        site_name: card.site_name,
        expires_at: expiry(DAY),
    }
}

fn failed(url: &str) -> NewLinkPreview {
    NewLinkPreview {
        url: url.to_owned(),
        status: PreviewStatus::Failed,
        title: None,
        description: None,
        image_url: None,
        alternates: Vec::new(),
        site_name: None,
        details: None,
        expires_at: expiry(HOUR),
    }
}

fn expiry(ttl: Duration) -> Timestamp {
    let extra = i64::try_from(ttl.as_millis()).unwrap_or(i64::MAX);
    Timestamp::from_millis(Timestamp::now().as_millis().saturating_add(extra))
}

fn fetch_timeout() -> Duration {
    Duration::from_secs(5)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use ss_core::Timestamp;

    use super::{DAY, enrich, expiry};
    use crate::{
        db::{self, NewLinkPreview, NewMessage, PreviewStatus, link_previews, messages},
        events::EventBus,
        previews::{
            PreviewJob,
            fetch::{Fetcher, Lookup},
        },
    };

    #[test]
    fn provider_endpoints_only_receive_public_resource_ids() {
        for input in [
            "https://x.com/liv/status/123",
            "https://youtu.be/5bGjW7d37oE",
            "https://bsky.app/profile/liv.test/post/abc",
            "https://www.tiktok.com/@liv.test/video/6718335390845095173",
            "https://www.flickr.com/photos/nasa_commons/9457848651/in/album-1",
            "https://vimeo.com/76979871",
            "https://soundcloud.com/liv/low-tide",
            "https://open.spotify.com/track/4cOdK2wGLETKBW3PvgPWqT",
            "https://www.figma.com/design/CIiz6Y4z6ZBFEwwB0RprCm/recipe-app",
        ] {
            let url = reqwest::Url::parse(&format!("{input}?private=yes#secret")).unwrap();
            let endpoint = super::provider_endpoint(&url).unwrap();
            assert!(!endpoint.contains("private"));
            assert!(!endpoint.contains("secret"));
        }
        for input in [
            "https://x.com.evil.test/liv/status/123",
            "https://youtube.com/watch?v=bad",
            // A private share has its key in the path.
            "https://vimeo.com/76979871/a1b2c3d4e5",
            "https://soundcloud.com/liv/low-tide/s-AbCdEf",
            "https://www.tiktok.com/@liv/live",
            "https://open.spotify.com/user/liv",
            "https://www.figma.com/community/file/1442445746225155617",
        ] {
            assert!(super::provider_endpoint(&reqwest::Url::parse(input).unwrap()).is_none());
        }
    }

    #[test]
    fn a_blocked_site_is_not_asked_about_elsewhere() {
        let asks = |url: &str, allow: &[&str], deny: &[&str]| {
            let list = |hosts: &[&str]| hosts.iter().map(|host| (*host).to_owned()).collect();
            let fetcher = super::Fetcher::new(
                super::super::fetch::Lookup::System,
                false,
                list(allow),
                list(deny),
            );
            super::fallback(&fetcher, &reqwest::Url::parse(url).unwrap()).is_some()
        };
        let post = "https://x.com/liv/status/123";
        let video = "https://youtu.be/5bGjW7d37oE";
        assert!(asks(post, &[], &[]));
        assert!(asks(video, &[], &["x.com"]));
        assert!(!asks(post, &[], &["x.com"]));
        assert!(!asks(video, &[], &["youtu.be"]));
        assert!(!asks(post, &["publish.x.com"], &[]));
    }

    #[test]
    fn only_being_sent_to_a_login_page_is_a_wall() {
        let wall = |shared: &str, page: &str| {
            let url = |s: &str| reqwest::Url::parse(&format!("https://site.test/{s}")).unwrap();
            super::login_wall(&url(shared), &url(page))
        };
        assert!(wall("feed", "uas/login?next=feed"));
        assert!(wall("in/liv", "authwall"));
        assert!(!wall("docs/cli/login", "docs/cli/login/"));
        assert!(!wall("old", "blog/login-pages-done-right"));
        let url = |s: &str| reqwest::Url::parse(s).unwrap();
        let google = url("https://accounts.google.com/v3/signin/identifier");
        assert!(super::login_wall(
            &url("https://docs.google.com/document/d/1/edit"),
            &google
        ));
    }

    #[test]
    fn a_short_link_says_where_it_leads() {
        let landed = |shared: &str, page: &str| {
            let url = |s: &str| reqwest::Url::parse(&format!("https://{s}/a")).unwrap();
            super::landed(&url(shared), &url(page))
        };
        assert_eq!(
            landed("tinyurl.com", "www.visitbergen.com").as_deref(),
            Some("visitbergen.com")
        );
        assert_eq!(landed("notbbc.com", "bbc.com").as_deref(), Some("bbc.com"));
        // A name made for one download says nothing.
        assert_eq!(
            landed("www.dropbox.com", "uc0ba3.dl.dropboxusercontent.com"),
            None
        );
        let elsewhere = landed("site.test", "uc0ba3.dl.dropboxusercontent.com");
        assert!(elsewhere.is_some());
        for (shared, page) in [
            ("nrk.no", "www.nrk.no"),
            ("www.nrk.no", "nrk.no"),
            ("wikipedia.org", "en.wikipedia.org"),
            ("m.site.test", "site.test"),
        ] {
            assert_eq!(landed(shared, page), None, "{shared} {page}");
        }
    }

    #[test]
    fn stored_addresses_are_usable_distinct_and_few() {
        let list = |urls: &[&str]| urls.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let card = |image: &str, alternates: &[&str], images: &[&str]| super::Card {
            title: Some("Pancakes".into()),
            image: Some(image.into()),
            alternates: list(alternates),
            details: ss_proto::v1::LinkDetails {
                images: list(images),
                ..Default::default()
            },
            ..super::Card::default()
        };
        let (a, b, c, d) = (
            "https://a.test/",
            "https://b.test/",
            "https://c.test/",
            "https://d.test/",
        );
        let old = "http://old.test/";
        for (card, image, alternates, images) in [
            // Repeats and gallery photos aren't alternatives.
            (card(a, &[a, b, c], &[a, b]), Some(a), vec![c], vec![b]),
            (card(a, &[old, b, c, d], &[]), Some(a), vec![b, c], vec![]),
            // An address that is never fetched gives way to the next one.
            (card(old, &[old, b, c], &[d]), Some(b), vec![c], vec![d]),
            (card(old, &[], &[c, d]), Some(c), vec![], vec![d]),
            (card(old, &[old], &[old]), None, vec![], vec![]),
        ] {
            let row = super::stored("https://example.com/", card);
            assert_eq!(row.image_url.as_deref(), image);
            assert_eq!(row.alternates, alternates);
            assert_eq!(row.details.unwrap_or_default().images, images);
        }
    }

    #[test]
    fn stored_text_is_short_whatever_a_provider_read() {
        let long = "å".repeat(9_000);
        let row = super::stored(
            "https://example.com/",
            super::Card {
                title: Some(long.clone()),
                description: Some(long.clone()),
                details: ss_proto::v1::LinkDetails {
                    facts: vec![long; 9],
                    ..Default::default()
                },
                ..super::Card::default()
            },
        );
        assert_eq!(row.title.unwrap().chars().count(), 300);
        assert_eq!(row.description.unwrap().chars().count(), 500);
        let facts = row.details.unwrap().facts;
        assert_eq!(facts.len(), 3);
        assert!(facts.iter().all(|fact| fact.chars().count() == 100));
    }

    #[tokio::test]
    async fn a_message_deleted_before_its_preview_resolves_is_not_republished() {
        let pool = db::testing::pool().await;
        let url = "https://example.com/page";
        let content = format!("see {url}");
        let message = {
            let mut conn = pool.write().await;
            let author = db::testing::user(&mut conn, 1).await.id;
            let channel = db::testing::text_channel(&mut conn, 2, author).await.id;
            // A cached card, so the worker resolves without a fetch.
            link_previews::upsert(
                &mut conn,
                NewLinkPreview {
                    url: url.to_owned(),
                    status: PreviewStatus::Ready,
                    title: Some("Hello".into()),
                    description: None,
                    image_url: None,
                    alternates: Vec::new(),
                    site_name: None,
                    details: None,
                    expires_at: expiry(DAY),
                },
            )
            .await
            .unwrap();
            let message = messages::insert(
                &mut conn,
                NewMessage {
                    channel_id: channel,
                    author_id: Some(author),
                    webhook_id: None,
                    webhook_name: None,
                    content: content.clone(),
                    reply_to: None,
                    mentions: Vec::new(),
                    mentions_everyone: false,
                },
            )
            .await
            .unwrap();
            // Deleted while its preview job waited in the queue.
            messages::soft_delete(&mut conn, message.id, Timestamp::now())
                .await
                .unwrap();
            message.id
        };
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        let fetcher = Fetcher::new(
            Lookup::Fixed(std::collections::HashMap::new()),
            false,
            Vec::new(),
            Vec::new(),
        );
        enrich(
            &pool,
            &bus,
            &fetcher,
            &PreviewJob {
                message_id: message,
                content,
            },
        )
        .await
        .unwrap();
        let published = tokio::time::timeout(Duration::from_millis(200), events.recv()).await;
        assert!(
            published.is_err(),
            "a deleted message was republished: {published:?}"
        );
        let mut conn = pool.read().await.unwrap();
        assert!(
            link_previews::links(&mut conn, message)
                .await
                .unwrap()
                .is_empty(),
            "a deleted message was linked to a preview"
        );
    }
}

#[cfg(test)]
#[path = "provider_tests.rs"]
mod provider_tests;

#[cfg(test)]
#[path = "resource_tests.rs"]
mod resource_tests;

#[cfg(test)]
#[path = "games_tests.rs"]
mod games_tests;
