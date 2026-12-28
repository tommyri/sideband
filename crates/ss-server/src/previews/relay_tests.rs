//! Real socket tests with independent, signed event stores. Only this
//! fixture injects plain WebSockets and a loopback resolver.

use std::{collections::HashMap, net::Ipv4Addr, sync::Arc};

use nostr::prelude::{EventBuilder, FinalizeEvent, Keys, Tag, Timestamp};
use tokio::net::TcpListener;
use tokio_tungstenite::accept_async;

use super::*;
use crate::previews::fetch::Lookup;

async fn fixture(host: &str, events: Option<Vec<Event>>) -> Url {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let store = Arc::new(events);
    tokio::spawn(async move {
        while let Ok((socket, _)) = listener.accept().await {
            let store = Arc::clone(&store);
            tokio::spawn(async move {
                let Ok(mut ws) = accept_async(socket).await else {
                    return;
                };
                while let Some(Ok(Message::Text(body))) = ws.next().await {
                    let msg: Value = serde_json::from_str(&body).unwrap();
                    if msg[0] == "CLOSE" {
                        continue;
                    }
                    assert_eq!(msg[0], "REQ");
                    let Some(events) = store.as_ref() else {
                        continue;
                    };
                    let filter: Filter = serde_json::from_value(msg[2].clone()).unwrap();
                    let matching = events.iter().find(|e| {
                        filter.match_event(e, nostr::filter::MatchEventOptions::default())
                    });
                    if let Some(event) = matching {
                        let answer = json!(["EVENT", msg[1], event]);
                        if ws.send(Message::text(answer.to_string())).await.is_err() {
                            break;
                        }
                    }
                    if ws
                        .send(Message::text(json!(["EOSE", msg[1]]).to_string()))
                        .await
                        .is_err()
                    {
                        break;
                    }
                }
            });
        }
    });
    Url::parse(&format!("ws://{host}:{port}")).unwrap()
}

fn pool(relays: Vec<Url>) -> Fetcher {
    let hosts = relays
        .iter()
        .map(|url| {
            (
                url.host_str().unwrap().to_owned(),
                vec![Ipv4Addr::LOCALHOST.into()],
            )
        })
        .collect::<HashMap<_, _>>();
    Fetcher::new(Lookup::Fixed(hosts), true, vec![], vec![]).with_relays(relays, false)
}

fn profile_event(keys: &Keys, name: &str, time: u64) -> Event {
    EventBuilder::new(Kind::Metadata, json!({"name":name}).to_string())
        .custom_created_at(Timestamp::from_secs(time))
        .finalize(keys)
        .unwrap()
}

#[tokio::test]
async fn note_author_and_quote_can_live_on_three_different_relays() {
    let keys = Keys::generate();
    let quote = EventBuilder::new(Kind::TextNote, "The original https://quoted.test/photo.jpg")
        .finalize(&Keys::generate())
        .unwrap();
    let note = EventBuilder::new(Kind::TextNote, "Interesting")
        .tag(Tag::parse(["q", &quote.id.to_hex()]).unwrap())
        .finalize(&keys)
        .unwrap();
    let query = Filter::new().id(note.id).kind(Kind::TextNote).limit(1);
    let mut forged = note.clone();
    forged.content = "Unverified".into();
    let client = pool(vec![
        fixture("stalled.test", None).await,
        fixture("empty.test", Some(vec![])).await,
        fixture("forged.test", Some(vec![forged])).await,
        fixture("author.test", Some(vec![profile_event(&keys, "Ada", 10)])).await,
        fixture("quoted.test", Some(vec![quote])).await,
        fixture("notes.test", Some(vec![note])).await,
    ]);
    let deadline = Instant::now() + Duration::from_secs(2);
    let card = fetch(&client, query, deadline).await.unwrap();
    assert_eq!(card.description.as_deref(), Some("Interesting"));
    assert_eq!(card.details.author.as_deref(), Some("Ada"));
    assert_eq!(
        card.details.quote.as_deref(),
        Some("The original https://quoted.test/photo.jpg")
    );
    // A picture in the quoted post is not a picture of this one.
    assert_eq!((card.image, card.details.images), (None, vec![]));
}

#[tokio::test]
async fn replaceable_records_use_newest_timestamp_then_lowest_id() {
    let keys = Keys::generate();
    let a = profile_event(&keys, "first", 20);
    let b = profile_event(&keys, "second", 20);
    let expected = if a.id < b.id { "first" } else { "second" };
    let client = pool(vec![
        fixture("old.test", Some(vec![profile_event(&keys, "old", 10)])).await,
        fixture("a.test", Some(vec![a])).await,
        fixture("b.test", Some(vec![b])).await,
    ]);
    let query = Filter::new()
        .author(keys.public_key())
        .kind(Kind::Metadata)
        .limit(1);
    let card = fetch(&client, query, Instant::now() + Duration::from_secs(2))
        .await
        .unwrap();
    assert_eq!(card.details.author.as_deref(), Some(expected));
}

#[test]
fn discovery_only_follows_bounded_signed_write_relays() {
    let keys = Keys::generate();
    let list = EventBuilder::new(Kind::RelayList, "")
        .tag(Tag::parse(["r", "wss://read.example", "read"]).unwrap())
        .tag(Tag::parse(["r", "ws://insecure.example"]).unwrap())
        .tag(Tag::parse(["r", "wss://blocked.example"]).unwrap())
        .tag(Tag::parse(["r", "wss://port.example:8443"]).unwrap())
        .tag(Tag::parse(["r", "wss://seed.example"]).unwrap())
        .tag(Tag::parse(["r", "wss://a.example", "write"]).unwrap())
        .tag(Tag::parse(["r", "wss://a.example/"]).unwrap())
        .tag(Tag::parse(["r", "wss://b.example"]).unwrap())
        .tag(Tag::parse(["r", "wss://c.example"]).unwrap())
        .tag(Tag::parse(["r", "wss://d.example"]).unwrap())
        .finalize(&keys)
        .unwrap();
    let query = Filter::new()
        .author(keys.public_key())
        .kind(Kind::RelayList);
    assert!(verified(&query, &list));
    assert!(!verified(
        &Filter::new().author(Keys::generate().public_key()),
        &list
    ));
    let client = Fetcher::new(
        Lookup::System,
        false,
        vec![],
        vec!["blocked.example".into()],
    )
    .with_relays(vec![Url::parse("wss://seed.example").unwrap()], true);
    let extra = write_relays(&client, &list);
    assert_eq!(
        extra.iter().map(Url::as_str).collect::<Vec<_>>(),
        ["wss://a.example/", "wss://b.example/", "wss://c.example/"]
    );
}
