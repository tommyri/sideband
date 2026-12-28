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
    let page = fetcher
        .load(url, "text/html,application/xhtml+xml", deadline)
        .await
        .ok()?;
    if page.json {
        return None;
    }
    if let Some(kind) = page.media {
        let filename = page
            .url
            .path_segments()?
            .next_back()?
            .chars()
            .take(180)
            .collect::<String>();
        return Some(Card {
            title: Some(if filename.is_empty() {
                kind.to_owned()
            } else {
                filename
            }),
            image: (kind == "image").then(|| page.url.to_string()),
            details: v1::LinkDetails {
                kind: Some(format!("direct-{kind}")),
                ..Default::default()
            },
            ..Card::default()
        });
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
    provider_labels(&mut card, &page.url);
    card.oembed = None;
    Some(card)
}

fn provider_labels(card: &mut Card, url: &reqwest::Url) {
    match url.host_str() {
        Some("bsky.app") => {
            if let (Some(name), Some(handle)) = (&mut card.details.author, &card.details.handle)
                && let Some(display) = name.strip_suffix(&format!(" ({handle})"))
            {
                *name = display.to_owned();
            }
            if card
                .image
                .as_deref()
                .is_some_and(|s| s.starts_with("https://cdn.bsky.app/img/avatar_thumbnail/"))
            {
                // The other addresses are of the portrait too, not the post.
                card.details.avatar = card.image.take();
                card.alternates.clear();
            }
            if !url.path().contains("/post/") {
                card.details.kind = Some("profile".into());
            }
        }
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
        _ => map_labels(card, url),
    }
}

// A directions page may have only a generic title. Read explicit place
// labels from the final Maps URL without geocoding or requesting tiles.
fn map_labels(card: &mut Card, url: &reqwest::Url) {
    let host = url
        .host_str()
        .unwrap_or_default()
        .trim_start_matches("www.");
    if !(host == "maps.google.com"
        || (host == "google.com" && (url.path() == "/maps" || url.path().starts_with("/maps/"))))
    {
        return;
    }
    let param = |key: &str| {
        url.query_pairs()
            .find(|(k, v)| k == key && !v.trim().is_empty())
            .map(|(_, v)| v.chars().take(140).collect::<String>())
    };
    let mut paths = url
        .path_segments()
        .into_iter()
        .flatten()
        .skip(2)
        .take(2)
        .map(|part| {
            percent_encoding::percent_decode_str(&part.replace('+', " "))
                .decode_utf8_lossy()
                .chars()
                .take(140)
                .collect::<String>()
        })
        .filter(|label| {
            !label.is_empty() && !label.starts_with('@') && !label.starts_with("data=")
        });
    let first = paths.next();
    let destination = param("destination").or_else(|| {
        url.path()
            .starts_with("/maps/dir/")
            .then(|| paths.next())
            .flatten()
    });
    let directions = url.path().starts_with("/maps/dir/") || destination.is_some();
    if directions {
        card.details.kind = Some("directions".into());
    }
    if card
        .title
        .as_deref()
        .is_some_and(|t| !t.eq_ignore_ascii_case("Google Maps"))
    {
        return;
    }
    let title = if let Some(end) = destination {
        Some(param("origin").or(first).map_or_else(
            || format!("Directions to {end}"),
            |start| format!("{start} to {end}"),
        ))
    } else {
        param("query").or_else(|| param("q")).or_else(|| {
            if url.path().starts_with("/maps/place/") {
                first
            } else {
                None
            }
        })
    };
    if let Some(title) = title {
        card.title = Some(title);
        card.image = None;
        card.alternates.clear();
        card.description = match param("travelmode").as_deref() {
            Some("walking") => Some("Walking directions".into()),
            Some("driving") => Some("Driving directions".into()),
            Some("bicycling") => Some("Cycling directions".into()),
            Some("transit") => Some("Transit directions".into()),
            _ => None,
        };
    }
}

// Reconstruct only recognized public resource identifiers. Do not forward share
// tokens, fragments or unrelated query parameters to a provider endpoint.
fn provider_endpoint(url: &reqwest::Url) -> Option<String> {
    let host = url
        .host_str()?
        .strip_prefix("www.")
        .unwrap_or(url.host_str()?);
    let segments = url.path_segments()?.collect::<Vec<_>>();
    let (endpoint, canonical) = match (host, segments.as_slice()) {
        ("x.com" | "twitter.com", [user, "status", id, ..])
            if !id.is_empty()
                && id.bytes().all(|c| c.is_ascii_digit())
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
        _ => return None,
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
    if !parse::useful(card.title.as_deref()) {
        return failed(url);
    }
    let allowed = |s: &str| reqwest::Url::parse(s).is_ok_and(|u| super::thumbnail::valid_url(&u));
    card.details.avatar = card.details.avatar.filter(|s| allowed(s));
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
        ] {
            let url = reqwest::Url::parse(&format!("{input}?private=yes#secret")).unwrap();
            let endpoint = super::provider_endpoint(&url).unwrap();
            assert!(!endpoint.contains("private"));
            assert!(!endpoint.contains("secret"));
        }
        for input in [
            "https://x.com.evil.test/liv/status/123",
            "https://youtube.com/watch?v=bad",
        ] {
            assert!(super::provider_endpoint(&reqwest::Url::parse(input).unwrap()).is_none());
        }
    }
    #[test]
    fn map_directions_keep_labels_without_guessing_a_thumbnail() {
        let mut card = super::Card::default();
        let url=reqwest::Url::parse("https://www.google.com/maps/dir/?api=1&origin=Bryggen&destination=Fl%C3%B8ibanen&travelmode=walking").unwrap();
        super::map_labels(&mut card, &url);
        assert_eq!(card.title.as_deref(), Some("Bryggen to Fløibanen"));
        assert_eq!(card.description.as_deref(), Some("Walking directions"));
        assert!(card.image.is_none());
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
    fn a_portrait_or_generic_map_has_no_alternatives() {
        let portrait = "https://cdn.bsky.app/img/avatar_thumbnail/plain/liv";
        let mut card = super::Card {
            title: Some("Liv".into()),
            image: Some(portrait.into()),
            alternates: vec![portrait.replace("_thumbnail", "")],
            ..super::Card::default()
        };
        let url = reqwest::Url::parse("https://bsky.app/profile/liv.test/post/1").unwrap();
        super::provider_labels(&mut card, &url);
        assert_eq!(card.details.avatar.as_deref(), Some(portrait));
        let row = super::stored(url.as_str(), card);
        assert_eq!((row.image_url, row.alternates), (None, vec![]));

        let mut card = super::Card {
            title: Some("Google Maps".into()),
            image: Some("https://maps.example/logo.png".into()),
            alternates: vec!["https://maps.example/small.png".into()],
            ..super::Card::default()
        };
        let url = reqwest::Url::parse("https://www.google.com/maps/place/Bryggen").unwrap();
        super::provider_labels(&mut card, &url);
        let row = super::stored(url.as_str(), card);
        assert_eq!(row.title.as_deref(), Some("Bryggen"));
        assert_eq!((row.image_url, row.alternates), (None, vec![]));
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
