//! Read-only, signed public Nostr previews. Never follow relay hints, issue
//! AUTH, publish events or use an HTTP gateway for a native reference.

use std::time::Duration;

use futures::{SinkExt, StreamExt, stream::FuturesUnordered};
use nostr::prelude::{Event, EventId, Filter, Kind, PublicKey, ToBech32};
use reqwest::Url;
use serde_json::{Value, json};
use tokio::{
    net::TcpStream,
    sync::Mutex,
    time::{Instant, timeout_at},
};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, client_async_tls_with_config,
    tungstenite::{Message, protocol::WebSocketConfig},
};

use super::{fetch::Fetcher, parse::Card};

/// Only recognize exact resource paths. The shared web URL remains the
/// card selector and click destination. No query string goes to the relay.
pub(super) fn web_reference(raw: &str) -> Option<Filter> {
    let page = reqwest::Url::parse(raw).ok()?;
    if page.scheme() != "https"
        || page.port().is_some()
        || !page.username().is_empty()
        || page.password().is_some()
    {
        return None;
    }
    let parts = page.path().trim_matches('/').split('/').collect::<Vec<_>>();
    let (("njump.me" | "nostr.band", [payload])
    | ("primal.net", ["p" | "e" | "a", payload])
    | ("nostrudel.ninja", ["u" | "n" | "l", payload])) = (page.host_str()?, parts.as_slice())
    else {
        return None;
    };
    ss_net::public_nostr_filter(&format!("nostr:{payload}"))
}

/// Connections live only for one preview. Reuse each relay for its later
/// subscriptions without holding a host permit while waiting for other peers.
struct Peer {
    url: Url,
    socket: Mutex<Option<WebSocketStream<MaybeTlsStream<TcpStream>>>>,
}

impl Peer {
    fn new(url: Url) -> Self {
        Self {
            url,
            socket: Mutex::new(None),
        }
    }
}

pub(super) async fn fetch(client: &Fetcher, filter: Filter, deadline: Instant) -> Option<Card> {
    let mut relays = client
        .relays()
        .iter()
        .cloned()
        .map(Peer::new)
        .collect::<Vec<_>>();
    // Only a public author supplied by the reference can identify an outbox.
    // Reserve time for discovery even if one of the seed relays stalls.
    let author = filter
        .authors
        .as_ref()
        .and_then(|a| a.first())
        .filter(|_| client.discovery);
    let until = if author.is_some() {
        deadline.min(Instant::now() + Duration::from_millis(2400))
    } else {
        deadline
    };
    let event = if let Some(event) = lookup(client, &relays, "main", &filter, until).await {
        event
    } else {
        let list = Filter::new()
            .author(*author?)
            .kind(Kind::RelayList)
            .limit(1);
        let until = deadline.min(Instant::now() + Duration::from_millis(1300));
        let metadata = lookup(client, &relays, "list", &list, until).await?;
        let extra = write_relays(client, &metadata)
            .into_iter()
            .map(Peer::new)
            .collect::<Vec<_>>();
        let event = lookup(client, &extra, "main", &filter, deadline).await?;
        relays.extend(extra);
        event
    };
    let mut card = public_card(&event)?;
    if event.kind != Kind::Metadata {
        let until = deadline.min(Instant::now() + Duration::from_millis(1600));
        enrich(client, &relays, &event, &mut card, until).await;
    }
    Some(card)
}

/// One hop, restricted to public WSS on port 443. Signed lists are still
/// untrusted input. DNS and the per-host limit apply at connection time.
fn write_relays(client: &Fetcher, metadata: &Event) -> Vec<Url> {
    let mut extra = Vec::new();
    for tag in metadata.tags.iter() {
        let [name, raw, rest @ ..] = tag.as_slice() else {
            continue;
        };
        if name != "r" || !(rest.is_empty() || matches!(rest, [m] if m == "write")) {
            continue;
        }
        if let Some(url) = super::relay_url(raw)
            && url.port().is_none()
            && client.relay_allowed(&url)
            && !client.relays().contains(&url)
            && !extra.contains(&url)
        {
            extra.push(url);
            if extra.len() == 3 {
                break;
            }
        }
    }
    extra
}

/// An ID identifies immutable content. For a profile, address or relay list
/// compare verified versions across responders using NIP-01 ordering.
async fn lookup(
    client: &Fetcher,
    relays: &[Peer],
    id: &str,
    filter: &Filter,
    deadline: Instant,
) -> Option<Event> {
    let mut requests: FuturesUnordered<_> = relays
        .iter()
        .map(|peer| request(client, peer, id, filter))
        .collect();
    let mut best: Option<Event> = None;
    let mut until = deadline;
    while Instant::now() < until {
        let Ok(Some(result)) = timeout_at(until, requests.next()).await else {
            break;
        };
        let Some(event) = result else { continue };
        if filter.ids.is_some() {
            return Some(event);
        }
        if best.is_none() {
            // Keep a valid result even if a peer stalls indefinitely.
            until = until.min(Instant::now() + Duration::from_millis(900));
        }
        if best.as_ref().is_none_or(|current| {
            event.created_at > current.created_at
                || (event.created_at == current.created_at && event.id < current.id)
        }) {
            best = Some(event);
        }
    }
    best
}

async fn request(client: &Fetcher, peer: &Peer, id: &str, filter: &Filter) -> Option<Event> {
    let _permit = client.relay_permit(&peer.url).await?;
    let mut session = peer.socket.lock().await;
    // Dropping a pending request also drops its unfinished subscription.
    let mut ws = if let Some(ws) = session.take() {
        ws
    } else {
        let socket = client.relay_socket(&peer.url).await?;
        ss_net::tls::install_default_crypto_provider();
        let limits = WebSocketConfig::default()
            .max_frame_size(Some(128 * 1024))
            .max_message_size(Some(128 * 1024));
        client_async_tls_with_config(peer.url.as_str(), socket, Some(limits), None)
            .await
            .ok()?
            .0
    };
    ws.send(Message::text(json!(["REQ", id, filter]).to_string()))
        .await
        .ok()?;
    let mut result = None;
    for _ in 0..8 {
        let message = ws.next().await?.ok()?;
        let Message::Text(body) = message else {
            continue;
        };
        let frame: Value = serde_json::from_str(body.as_str()).ok()?;
        if frame.get(1)?.as_str() != Some(id) {
            continue;
        }
        match frame.get(0)?.as_str()? {
            "EVENT" => {
                let event: Event = serde_json::from_value(frame.get(2)?.clone()).ok()?;
                if verified(filter, &event) {
                    result = Some(event);
                    break;
                }
            }
            "EOSE" => break,
            "CLOSED" => return None,
            _ => {}
        }
    }
    if ws
        .send(Message::text(json!(["CLOSE", id]).to_string()))
        .await
        .is_ok()
    {
        *session = Some(ws);
    }
    result
}

fn verified(filter: &Filter, event: &Event) -> bool {
    filter.match_event(event, nostr::filter::MatchEventOptions::default())
        && matches!(
            event.kind,
            Kind::TextNote | Kind::LongFormTextNote | Kind::Metadata | Kind::RelayList
        )
        && !event.tags.iter().any(|t| {
            matches!(
                t.as_slice().first().map(String::as_str),
                Some("-" | "content-warning" | "expiration")
            )
        })
        && event.verify().is_ok()
}

fn tag<'a>(event: &'a Event, name: &str) -> Option<&'a str> {
    event
        .tags
        .iter()
        .find(|tag| tag.as_slice().first().is_some_and(|s| s == name))?
        .as_slice()
        .get(1)
        .map(String::as_str)
}

fn text(raw: &str, max: usize) -> Option<String> {
    let value = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    (!value.is_empty()).then(|| value.chars().take(max).collect())
}

fn handle(key: PublicKey) -> Option<String> {
    let encoded = key.to_bech32().ok()?;
    Some(format!(
        "{}…{}",
        encoded.get(..10)?,
        encoded.get(encoded.len().checked_sub(5)?..)?
    ))
}

fn profile(card: &mut Card, event: &Event) -> Option<()> {
    let meta: Value = serde_json::from_str(&event.content).ok()?;
    let field = |k: &str| {
        meta.get(k)
            .and_then(Value::as_str)
            .filter(|v| !v.trim().is_empty())
    };
    if let Some(name) = field("display_name").or_else(|| field("name")) {
        card.details.author = text(name, 100);
    }
    card.details.avatar = field("picture").and_then(image);
    if event.kind == Kind::Metadata && card.details.kind.as_deref() == Some("profile") {
        card.description = field("about").and_then(|v| text(v, 500));
    }
    Some(())
}

fn image(raw: &str) -> Option<String> {
    let url = reqwest::Url::parse(raw).ok()?;
    super::thumbnail::valid_url(&url).then(|| url.to_string())
}

/// A picture the author attached to a note.
struct Picture {
    url: String,
    /// Copies of the same file on other hosts.
    copies: Vec<String>,
}

/// NIP-92 describes a file by type, so its address needs no extension.
fn attachment(fields: &[String]) -> Option<Picture> {
    let field = |name: &'static str| {
        fields
            .iter()
            .filter_map(move |field| field.split_once(' ').filter(|(key, _)| *key == name))
            .map(|(_, value)| value.trim())
    };
    let url = field("url").next()?;
    match field("m").next().map(str::to_ascii_lowercase).as_deref() {
        Some("image/jpeg" | "image/png" | "image/webp" | "image/gif") => {}
        // A video can come with a still.
        Some(kind) if kind.starts_with("video/") => {
            let still = field("image").chain(field("thumb")).find_map(image)?;
            return Some(Picture {
                url: still,
                copies: Vec::new(),
            });
        }
        Some(kind) if kind.contains('/') => return None,
        _ if has_image_extension(url) => {}
        _ => return None,
    }
    Some(Picture {
        url: image(url)?,
        copies: field("fallback").filter_map(image).take(2).collect(),
    })
}

fn has_image_extension(url: &str) -> bool {
    let path = url.split(['?', '#']).next().unwrap_or_default();
    let path = path.to_ascii_lowercase();
    [".jpg", ".jpeg", ".png", ".webp", ".gif"]
        .iter()
        .any(|extension| path.ends_with(extension))
}

fn post_images(event: &Event) -> Vec<Picture> {
    let mut images: Vec<Picture> = Vec::new();
    let tagged = event.tags.iter().filter_map(|t| match t.as_slice() {
        [key, fields @ ..] if key == "imeta" => attachment(fields),
        _ => None,
    });
    let written = event
        .content
        .split_whitespace()
        .filter(|v| v.starts_with("https://") && has_image_extension(v))
        .filter_map(|v| {
            Some(Picture {
                url: image(v)?,
                copies: Vec::new(),
            })
        });
    for picture in tagged.chain(written) {
        if images.iter().all(|known| known.url != picture.url) {
            images.push(picture);
            if images.len() == 2 {
                break;
            }
        }
    }
    images
}

fn public_card(event: &Event) -> Option<Card> {
    let mut card = Card {
        site_name: Some("Nostr".into()),
        ..Card::default()
    };
    card.details.handle = handle(event.pubkey);
    card.details.published = i64::try_from(event.created_at.as_secs())
        .ok()
        .and_then(|s| chrono::DateTime::from_timestamp(s, 0))
        .map(|d| d.to_rfc3339());
    match event.kind {
        Kind::Metadata => {
            card.details.kind = Some("profile".into());
            profile(&mut card, event)?;
        }
        Kind::LongFormTextNote => {
            card.details.kind = Some("article".into());
            card.title = tag(event, "title").and_then(|v| text(v, 300));
            let summary = tag(event, "summary").unwrap_or_else(|| {
                event
                    .content
                    .trim_start()
                    .strip_prefix("# ")
                    .and_then(|s| s.split_once('\n'))
                    .map_or(&*event.content, |(_, body)| body)
            });
            let first = summary.trim().split("\n\n").next().unwrap_or_default();
            card.description = text(first, 240);
            card.image = tag(event, "image").and_then(image);
        }
        Kind::TextNote => {
            card.details.kind = Some("note".into());
            let images = post_images(event);
            let body = event
                .content
                .split_whitespace()
                .filter(|s| {
                    !image(s).is_some_and(|url| images.iter().any(|picture| picture.url == url))
                })
                .collect::<Vec<_>>()
                .join(" ");
            card.description = text(&body, 500);
            let mut images = images.into_iter();
            if let Some(main) = images.next() {
                card.image = Some(main.url);
                card.alternates = main.copies;
            }
            card.details.images = images.map(|picture| picture.url).collect();
            if card.image.is_none() && card.description.is_none() {
                return None;
            }
        }
        _ => return None,
    }
    card.title = card
        .title
        .or_else(|| card.details.author.clone())
        .or_else(|| card.details.handle.clone());
    Some(card)
}

async fn enrich(
    client: &Fetcher,
    relays: &[Peer],
    event: &Event,
    card: &mut Card,
    deadline: Instant,
) {
    let author = Filter::new()
        .author(event.pubkey)
        .kind(Kind::Metadata)
        .limit(1);
    let quoted = async {
        if event.kind != Kind::TextNote {
            return None;
        }
        let id = EventId::from_hex(tag(event, "q")?).ok()?;
        if id == event.id {
            return None;
        }
        let filter = Filter::new().id(id).kind(Kind::TextNote).limit(1);
        lookup(client, relays, "quote", &filter, deadline).await
    };
    let (meta, quote) = tokio::join!(lookup(client, relays, "author", &author, deadline), quoted);
    if let Some(meta) = meta {
        profile(card, &meta);
        if event.kind == Kind::TextNote && card.details.author.is_some() {
            card.title.clone_from(&card.details.author);
        }
    }
    if let Some(quote) = quote {
        // The inline reference already has a rendered quote. Keep other
        // references intact and never resolve a second level.
        let body = event
            .content
            .split_whitespace()
            .filter(|part| {
                !ss_net::public_nostr_filter(part).is_some_and(|query| {
                    query.match_event(&quote, nostr::filter::MatchEventOptions::default())
                })
            })
            .collect::<Vec<_>>()
            .join(" ");
        card.description = text(&body, 500);
        card.details.quote = text(&quote.content, 280);
        card.details.quote_author = handle(quote.pubkey);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::previews::{fetch::Lookup, preview_urls, relay_url};
    use nostr::prelude::{
        Coordinate, EventBuilder, FinalizeEvent, Keys, Nip19Event, Nip19Profile, RelayUrl, Tag,
    };

    #[test]
    fn public_references_ignore_relay_hints_reject_bad_checksums_and_respect_opt_out() {
        let key = Keys::generate();
        let hint = RelayUrl::parse("wss://127.0.0.1/").unwrap();
        let public = key.public_key();
        let profile = Nip19Profile::new(public, [hint]).to_bech32().unwrap();
        let uri = format!("nostr:{profile}");
        let query = ss_net::public_nostr_filter(&uri).unwrap();
        assert_eq!(
            json!(query),
            json!({"authors":[public],"kinds":[0],"limit":1})
        );
        assert_eq!(
            preview_urls(&format!("<{uri}> {uri} {uri}. https://example.org/a")),
            [uri.clone(), "https://example.org/a".into()]
        );
        assert_eq!(
            preview_urls(&format!("nostr:{profile}0 <{uri}> nostr:nsec1secret")),
            Vec::<String>::new()
        );
        let private = Nip19Event::new(EventId::from_byte_array([0; 32]))
            .kind(Kind::from(4))
            .to_bech32()
            .unwrap();
        assert!(ss_net::public_nostr_filter(&format!("nostr:{private}")).is_none());
        let denied = Fetcher::new(Lookup::System, false, vec![], vec!["relay.example".into()])
            .with_relays(vec![relay_url("wss://relay.example/").unwrap()], false);
        assert!(!denied.allows(&uri));
        for url in [
            "ws://relay.example",
            "wss://user@relay.example",
            "wss://relay.example/?token=1",
            "https://relay.example",
        ] {
            assert!(relay_url(url).is_none());
        }
    }

    #[test]
    fn gateway_links_only_query_the_public_identifier() {
        let key = Keys::generate().public_key().to_bech32().unwrap();
        let wanted = ss_net::public_nostr_filter(&format!("nostr:{key}")).unwrap();
        for host in [
            "nostr.band",
            "nostrudel.ninja/u",
            "primal.net/p",
            "njump.me",
        ] {
            assert_eq!(
                web_reference(&format!("https://{host}/{key}?token=abc")),
                Some(wanted.clone())
            );
        }
        assert_eq!(
            preview_urls(&format!("https://nostrudel.ninja/#/u/{key}")),
            [format!("https://nostrudel.ninja/u/{key}")]
        );
        assert_eq!(
            preview_urls("https://nostrudel.ninja/#/u/nsec1invalid"),
            Vec::<String>::new()
        );
        assert!(web_reference(&format!("https://njump.me.example.com/{key}")).is_none());
        assert!(web_reference(&format!("https://nostr.band/{key}/private")).is_none());
    }

    #[test]
    fn event_signature_author_kind_and_id_must_match() {
        let keys = Keys::generate();
        let mut event = EventBuilder::new(
            Kind::TextNote,
            "Public https://example.org/one.jpg https://example.org/two.webp",
        )
        .finalize(&keys)
        .unwrap();
        let uri = format!("nostr:{}", event.id.to_bech32().unwrap());
        let filter = ss_net::public_nostr_filter(&uri).unwrap();
        assert!(verified(&filter, &event));
        let card = public_card(&event).unwrap();
        assert_eq!(card.description.as_deref(), Some("Public"));
        assert_eq!(card.details.images, ["https://example.org/two.webp"]);
        assert!(!verified(
            &Filter::new().author(Keys::generate().public_key()),
            &event
        ));
        assert!(!verified(
            &Filter::new().kind(Kind::LongFormTextNote),
            &event
        ));
        assert!(!verified(
            &Filter::new().id(EventId::from_byte_array([0; 32])),
            &event
        ));
        event.content.push('!');
        assert!(!verified(&filter, &event));
        let protected = EventBuilder::new(Kind::TextNote, "hidden")
            .tag(Tag::parse(["-"]).unwrap())
            .finalize(&keys)
            .unwrap();
        assert!(!verified(&Filter::new(), &protected));
    }

    #[test]
    fn image_metadata_names_pictures_and_their_copies() {
        let keys = Keys::generate();
        let note = |text: &str, media: &[&[&str]]| {
            let tags = media.iter().map(|fields| {
                Tag::parse(std::iter::once("imeta").chain(fields.iter().copied())).unwrap()
            });
            let event = EventBuilder::new(Kind::TextNote, text)
                .tags(tags)
                .finalize(&keys)
                .unwrap();
            assert!(verified(&Filter::new().id(event.id), &event));
            public_card(&event).unwrap()
        };
        // The type is enough. A blob address often has no extension.
        let card = note(
            "Harbour https://blobs.test/1f2e",
            &[&[
                "url https://blobs.test/1f2e",
                "m image/jpeg",
                "alt Boats",
                "fallback http://plain.test/1f2e",
                "fallback https://copy.test/1f2e.jpg",
            ]],
        );
        assert_eq!(card.description.as_deref(), Some("Harbour"));
        assert_eq!(card.image.as_deref(), Some("https://blobs.test/1f2e"));
        assert_eq!(card.alternates, ["https://copy.test/1f2e.jpg"]);
        assert_eq!(card.details.images, Vec::<String>::new());

        // A video shows its still, or nothing. Other files never do.
        let clip = "url https://blobs.test/clip";
        let still = "image https://blobs.test/still.jpg";
        for (fields, shown) in [
            (
                &[clip, "m video/mp4", still] as &[_],
                Some("https://blobs.test/still.jpg"),
            ),
            (&[clip, "m video/mp4"], None),
            (&["url https://blobs.test/a.svg", "m image/svg+xml"], None),
            (&["url https://blobs.test/a", "x 1f2e"], None),
            (&["url http://blobs.test/a.png", "m image/png"], None),
            (&["m image/png"], None),
        ] {
            assert_eq!(
                note("Post", &[fields]).image.as_deref(),
                shown,
                "{fields:?}"
            );
        }
    }

    #[test]
    fn articles_are_bound_to_the_author_and_identifier() {
        let keys = Keys::generate();
        let article = EventBuilder::new(Kind::LongFormTextNote, "Text")
            .tag(Tag::identifier("trip"))
            .tag(Tag::parse(["title", "By sea"]).unwrap())
            .finalize(&keys)
            .unwrap();
        for name in ["trip", "other"] {
            let coord = Coordinate::new(Kind::LongFormTextNote, keys.public_key()).identifier(name);
            let filter =
                ss_net::public_nostr_filter(&format!("nostr:{}", coord.to_bech32().unwrap()))
                    .unwrap();
            assert_eq!(verified(&filter, &article), name == "trip");
        }
        assert_eq!(
            public_card(&article).unwrap().title.as_deref(),
            Some("By sea")
        );
    }
}

#[cfg(test)]
#[path = "relay_tests.rs"]
mod pool_tests;
