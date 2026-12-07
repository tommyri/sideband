//! The sync rules: markers, gaps, events during a fetch and paging races.
use super::*;
use crate::StateStore;
use ss_proto::v1::server_envelope::Msg as Event;
use std::collections::VecDeque;

fn marker(n: u8) -> Bytes {
    Bytes::from(vec![n; 16])
}

fn wire(id: Id) -> Bytes {
    id.as_bytes().to_vec().into()
}

fn emoji(name: &str) -> v1::CustomEmoji {
    v1::CustomEmoji {
        id: wire(Id::generate()),
        name: name.into(),
        attachment_id: wire(Id::generate()),
        created_by: wire(Id::generate()),
        created_at: 1,
        mime: "image/png".into(),
        size: 100,
        width: 32,
        height: 32,
        animated: false,
    }
}

fn limits(n: u32) -> v1::EmojiLimits {
    v1::EmojiLimits {
        image_bytes: u64::from(n) * 1024,
        frames: n,
        emoji: n,
        adds_per_10_minutes: n,
    }
}

fn welcome(store: &StateStore, supported: bool, revision: Option<Bytes>) {
    store
        .install(
            &v1::Welcome {
                user: Some(v1::User {
                    id: wire(Id::generate()),
                    ..Default::default()
                }),
                server_info: Some(v1::ServerInfo {
                    features: if supported {
                        vec![FEATURE.into()]
                    } else {
                        Vec::new()
                    },
                    ..Default::default()
                }),
                snapshot: Some(v1::Snapshot {
                    emoji_revision: revision,
                    ..Default::default()
                }),
                ..Default::default()
            },
            crate::ConnectionState::Connected,
        )
        .unwrap();
}

fn created(item: &v1::CustomEmoji, previous: u8, revision: u8) -> Event {
    Event::EmojiCreated(v1::EmojiCreated {
        emoji: Some(item.clone()),
        revision: marker(revision),
        previous_revision: marker(previous),
    })
}

fn deleted(item: &v1::CustomEmoji, previous: u8, revision: u8) -> Event {
    Event::EmojiDeleted(v1::EmojiDeleted {
        emoji: Some(item.clone()),
        revision: marker(revision),
        previous_revision: marker(previous),
    })
}

fn limits_changed(n: u32, previous: u8, revision: u8) -> Event {
    Event::EmojiLimitsChanged(v1::EmojiLimitsChanged {
        limits: Some(limits(n)),
        ceilings: Some(limits(100)),
        revision: marker(revision),
        previous_revision: marker(previous),
    })
}

fn change(store: &StateStore, event: Event) -> EmojiChange {
    match store.apply(event).unwrap() {
        ClientEvent::EmojiChanged(change) => change,
        other => panic!("unexpected {other:?}"),
    }
}

fn set_at(revision: u8, items: &[&v1::CustomEmoji]) -> EmojiSet {
    EmojiSet {
        revision: marker(revision).to_vec(),
        emoji: items
            .iter()
            .map(|item| CustomEmoji::try_from(*item).unwrap())
            .collect(),
        limits: (&limits(10)).into(),
        ceilings: (&limits(100)).into(),
    }
}

fn names(store: &StateStore) -> Vec<String> {
    store
        .read()
        .emoji
        .set()
        .map(|set| set.emoji.iter().map(|e| e.name.clone()).collect())
        .unwrap_or_default()
}

fn held(store: &StateStore) -> Option<Vec<u8>> {
    store.read().emoji.set().map(|set| set.revision.clone())
}

/// A store holding `items` at marker `revision`, current with the server.
fn synced(revision: u8, items: &[&v1::CustomEmoji]) -> StateStore {
    let store = StateStore::default();
    welcome(&store, true, Some(marker(revision)));
    assert!(store.seed_emoji(set_at(revision, items)));
    assert!(!store.read().emoji.stale());
    store
}

fn page(revision: u8, items: &[&v1::CustomEmoji], next: Option<&str>) -> v1::EmojiPage {
    v1::EmojiPage {
        emoji: items.iter().map(|item| (*item).clone()).collect(),
        next: next.map(|n| Bytes::from(n.to_owned())),
        revision: marker(revision),
        limits: Some(limits(10)),
        ceilings: Some(limits(100)),
        total: u32::try_from(items.len()).unwrap(),
    }
}

/// Runs `collect_pages` over scripted pages; `between(n)` runs before page
/// `n` (from 0) is answered, to deliver events mid-fetch.
async fn fetch(
    pages: Vec<v1::EmojiPage>,
    mut between: impl FnMut(usize),
) -> (Result<EmojiSet, Error>, Vec<Option<Bytes>>) {
    let mut pages: VecDeque<_> = pages.into();
    let mut cursors = Vec::new();
    let mut count = 0;
    let result = collect_pages(|cursor| {
        cursors.push(cursor);
        between(count);
        count += 1;
        let next = pages.pop_front().ok_or(Error::Protocol("script ran out"));
        async move { next }
    })
    .await;
    (result, cursors)
}

#[test]
fn a_first_sign_in_fetches_and_a_current_copy_skips_the_fetch() {
    let store = StateStore::default();
    welcome(&store, true, Some(marker(1)));
    assert!(store.read().emoji.stale(), "no set held yet");
    let fetch = store.begin_emoji().unwrap();
    assert!(store.begin_emoji().is_none(), "one fetch at a time");
    let wave = emoji("wave");
    assert_eq!(
        store.finish_emoji(fetch, set_at(1, &[&wave])).unwrap(),
        EmojiChange::Replaced
    );
    assert!(!store.read().emoji.stale());
    assert!(store.begin_emoji().is_none(), "nothing to fetch");

    // A restart with the saved copy at the server's marker does not fetch.
    let restarted = StateStore::default();
    welcome(&restarted, true, Some(marker(1)));
    assert!(restarted.seed_emoji(set_at(1, &[&wave])));
    assert!(!restarted.read().emoji.stale());
    assert!(restarted.begin_emoji().is_none());
    // A saved copy at another marker renders but is fetched again.
    let behind = StateStore::default();
    welcome(&behind, true, Some(marker(2)));
    assert!(behind.seed_emoji(set_at(1, &[&wave])));
    assert_eq!(names(&behind), ["wave"]);
    assert!(behind.read().emoji.stale());
    assert!(behind.begin_emoji().is_some());
}

#[test]
fn chained_events_apply_and_a_gap_makes_the_set_stale() {
    let (wave, cat) = (emoji("wave"), emoji("cat"));
    let store = synced(1, &[&wave]);
    let EmojiChange::Created(added) = change(&store, created(&cat, 1, 2)) else {
        panic!("not applied")
    };
    assert_eq!(added.name, "cat");
    assert_eq!(names(&store), ["wave", "cat"]);
    assert!(matches!(
        change(&store, deleted(&wave, 2, 3)),
        EmojiChange::Deleted(_)
    ));
    assert_eq!(names(&store), ["cat"]);
    assert_eq!(held(&store), Some(marker(3).to_vec()));
    // The same event again is already in the set.
    assert_eq!(change(&store, deleted(&wave, 2, 3)), EmojiChange::Unchanged);
    // An event after a change this client never saw (3 -> 4 is missing).
    let dog = emoji("dog");
    assert_eq!(change(&store, created(&dog, 4, 5)), EmojiChange::Stale);
    assert!(store.read().emoji.stale());
    assert_eq!(names(&store), ["cat"], "the gap is not applied");
    assert_eq!(held(&store), Some(marker(3).to_vec()), "nor its marker");
    assert!(store.begin_emoji().is_some());
}

#[test]
fn a_malformed_event_changes_nothing_and_asks_for_a_fetch() {
    let wave = emoji("wave");
    let store = synced(1, &[&wave]);
    let mut broken = emoji("broken");
    broken.attachment_id = Bytes::from_static(b"short");
    assert_eq!(change(&store, created(&broken, 1, 2)), EmojiChange::Stale);
    assert_eq!(held(&store), Some(marker(1).to_vec()));
    assert_eq!(names(&store), ["wave"]);
}

#[test]
fn limits_change_then_add_then_reconnect_skips_the_fetch_only_when_chained() {
    let wave = emoji("wave");
    let store = synced(1, &[&wave]);
    assert_eq!(
        change(&store, limits_changed(7, 1, 2)),
        EmojiChange::LimitsChanged
    );
    assert_eq!(store.read().emoji.set().unwrap().limits.emoji, 7);
    let cat = emoji("cat");
    assert!(matches!(
        change(&store, created(&cat, 2, 3)),
        EmojiChange::Created(_)
    ));
    // Reconnect: the snapshot's marker is the one reached by chaining.
    welcome(&store, true, Some(marker(3)));
    assert!(!store.read().emoji.stale(), "current copy, no refetch");
    assert_eq!(names(&store), ["wave", "cat"]);
    assert_eq!(store.read().emoji.set().unwrap().limits.emoji, 7);

    // The same sequence with the limits change missed: the add does not
    // chain, and the reconnect marker must not be trusted either.
    let missed = synced(1, &[&wave]);
    assert_eq!(change(&missed, created(&cat, 2, 3)), EmojiChange::Stale);
    welcome(&missed, true, Some(marker(3)));
    assert!(missed.read().emoji.stale(), "old limits would be kept");
    let fetch = missed.begin_emoji().unwrap();
    let mut fetched = set_at(3, &[&wave, &cat]);
    fetched.limits.emoji = 7;
    missed.finish_emoji(fetch, fetched).unwrap();
    assert_eq!(missed.read().emoji.set().unwrap().limits.emoji, 7);
    assert!(!missed.read().emoji.stale());
}

#[tokio::test]
async fn an_add_while_paging_restarts_the_fetch_and_ends_current() {
    let (a, b, c) = (emoji("a1"), emoji("b1"), emoji("c1"));
    let store = StateStore::default();
    welcome(&store, true, Some(marker(1)));
    let ticket = store.begin_emoji().unwrap();
    let added = created(&c, 1, 2);
    let pages = vec![
        page(1, &[&a], Some("p2")),
        // `c` was added after the first page: this page is at marker 2.
        page(2, &[&b, &c], None),
        page(2, &[&a], Some("p2")),
        page(2, &[&b, &c], None),
    ];
    let (result, cursors) = fetch(pages, |n| {
        if n == 1 {
            assert_eq!(change(&store, added.clone()), EmojiChange::Unchanged);
        }
    })
    .await;
    let set = result.unwrap();
    assert_eq!(set.revision, marker(2).to_vec());
    assert_eq!(cursors.len(), 4);
    assert_eq!(cursors[2], None, "restarted from the oldest emoji");
    store.finish_emoji(ticket, set).unwrap();
    assert_eq!(names(&store), ["a1", "b1", "c1"]);
    assert!(
        !store.read().emoji.stale(),
        "the held event is in the fetched set"
    );
}

#[tokio::test]
async fn a_remove_published_after_the_last_page_is_applied_after_the_fetch() {
    let (a, b) = (emoji("a1"), emoji("b1"));
    let store = StateStore::default();
    welcome(&store, true, Some(marker(1)));
    let ticket = store.begin_emoji().unwrap();
    let (result, _) = fetch(
        vec![page(1, &[&a], Some("p2")), page(1, &[&b], None)],
        |_| {},
    )
    .await;
    // The event reaches the client after the pages but before the fetch
    // is installed: it is held, then chained onto the fetched marker.
    assert_eq!(change(&store, deleted(&a, 1, 2)), EmojiChange::Unchanged);
    assert_eq!(names(&store), Vec::<String>::new(), "nothing held yet");
    store.finish_emoji(ticket, result.unwrap()).unwrap();
    assert_eq!(names(&store), ["b1"]);
    assert_eq!(held(&store), Some(marker(2).to_vec()));
    assert!(!store.read().emoji.stale());
}

#[test]
fn held_events_in_either_order_end_with_the_server_set() {
    let (a, b, c) = (emoji("a1"), emoji("b1"), emoji("c1"));
    // In order: both events are older than the fetch, which read marker 3.
    let store = StateStore::default();
    welcome(&store, true, Some(marker(1)));
    let ticket = store.begin_emoji().unwrap();
    change(&store, created(&b, 1, 2));
    change(&store, created(&c, 2, 3));
    store
        .finish_emoji(ticket, set_at(3, &[&a, &b, &c]))
        .unwrap();
    assert!(!store.read().emoji.stale(), "no extra fetch");
    assert_eq!(names(&store), ["a1", "b1", "c1"]);

    // Out of order: the newer event (3 -> 4) arrives before the one that
    // produced the fetched marker 3, and must still be applied.
    let store = StateStore::default();
    welcome(&store, true, Some(marker(1)));
    let ticket = store.begin_emoji().unwrap();
    change(&store, deleted(&a, 3, 4));
    change(&store, created(&c, 2, 3));
    store
        .finish_emoji(ticket, set_at(3, &[&a, &b, &c]))
        .unwrap();
    assert_eq!(names(&store), ["b1", "c1"]);
    assert_eq!(held(&store), Some(marker(4).to_vec()));
    assert!(!store.read().emoji.stale());

    // A held event that neither is in the set nor follows it: fetch again.
    let store = StateStore::default();
    welcome(&store, true, Some(marker(1)));
    let ticket = store.begin_emoji().unwrap();
    change(&store, created(&c, 7, 8));
    store.finish_emoji(ticket, set_at(3, &[&a])).unwrap();
    assert!(store.read().emoji.stale());
    assert!(store.begin_emoji().is_some(), "one more fetch, bounded");
}

#[test]
fn replay_accounts_for_every_revision_in_any_publication_order() {
    let (old, new) = (emoji("old"), emoji("new"));
    let events = [
        created(&old, 1, 2),
        created(&new, 2, 3),
        deleted(&old, 3, 4),
    ];
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let store = StateStore::default();
        welcome(&store, true, Some(marker(1)));
        let ticket = store.begin_emoji().unwrap();
        for index in order {
            change(&store, events[index].clone());
        }
        store.finish_emoji(ticket, set_at(2, &[&old])).unwrap();
        assert_eq!(held(&store), Some(marker(4).to_vec()), "{order:?}");
        assert_eq!(names(&store), ["new"], "{order:?}");
        assert!(!store.read().emoji.stale());
    }
}

#[test]
fn a_disconnected_revision_before_an_included_event_requires_a_refetch() {
    let store = StateStore::default();
    welcome(&store, true, Some(marker(1)));
    let ticket = store.begin_emoji().unwrap();
    change(&store, limits_changed(9, 3, 4));
    change(&store, limits_changed(7, 1, 2));
    store.finish_emoji(ticket, set_at(2, &[])).unwrap();
    assert!(store.read().emoji.stale());
    assert!(store.begin_emoji().is_some());
}

#[test]
fn events_before_the_saved_copy_is_given_back_are_held_for_it() {
    let (wave, cat) = (emoji("wave"), emoji("cat"));
    let store = StateStore::default();
    welcome(&store, true, Some(marker(1)));
    // An add arrives between Welcome and the host loading its saved copy.
    assert_eq!(change(&store, created(&cat, 1, 2)), EmojiChange::Unchanged);
    assert!(store.seed_emoji(set_at(1, &[&wave])));
    assert_eq!(names(&store), ["wave", "cat"]);
    assert!(!store.read().emoji.stale());
    assert!(
        !store.seed_emoji(set_at(1, &[&wave])),
        "a saved copy never replaces a held set"
    );
}

#[test]
fn too_many_held_events_make_the_fetched_set_stale() {
    let store = StateStore::default();
    welcome(&store, true, Some(marker(1)));
    let ticket = store.begin_emoji().unwrap();
    for _ in 0..=MAX_BUFFERED {
        change(&store, limits_changed(5, 9, 9));
    }
    store.finish_emoji(ticket, set_at(1, &[])).unwrap();
    assert!(store.read().emoji.stale());
}

#[test]
fn a_reconnect_voids_a_running_fetch() {
    let store = StateStore::default();
    welcome(&store, true, Some(marker(1)));
    let ticket = store.begin_emoji().unwrap();
    welcome(&store, true, Some(marker(2)));
    assert!(matches!(
        store.finish_emoji(ticket, set_at(1, &[])),
        Err(Error::StateChanged)
    ));
    assert!(store.read().emoji.stale());
    assert!(store.begin_emoji().is_some());
}

#[test]
fn a_dropped_fetch_lets_the_next_one_start() {
    let store = StateStore::default();
    welcome(&store, true, Some(marker(1)));
    let ticket = store.begin_emoji().unwrap();
    drop(FetchGuard {
        store: &store,
        fetch: Some(ticket),
    });
    assert!(!store.read().emoji.fetching());
    assert!(store.begin_emoji().is_some());
}

#[test]
fn a_server_without_custom_emoji_has_no_set_and_never_fetches() {
    let store = StateStore::default();
    welcome(&store, false, None);
    assert!(!store.read().emoji.supported());
    assert!(store.begin_emoji().is_none());
    assert!(!store.seed_emoji(set_at(1, &[])));
    // A server that drops the feature drops the held set.
    let store = synced(1, &[&emoji("wave")]);
    welcome(&store, false, None);
    assert!(store.read().emoji.set().is_none());
}

#[tokio::test]
async fn a_set_that_keeps_changing_fails_the_fetch() {
    let pages = (0..=u8::try_from(MAX_RESTARTS).unwrap())
        .flat_map(|n| [page(n, &[], Some("p2")), page(n + 1, &[], None)])
        .collect();
    let (result, _) = fetch(pages, |_| {}).await;
    assert!(matches!(result, Err(Error::Protocol(_))));
}

#[test]
fn a_saved_set_round_trips_with_its_marker_in_hex() {
    let set = set_at(0xab, &[&emoji("wave")]);
    let json = serde_json::to_string(&set).unwrap();
    assert!(json.contains(&"ab".repeat(16)));
    assert_eq!(serde_json::from_str::<EmojiSet>(&json).unwrap(), set);
    assert!(serde_json::from_str::<EmojiSet>(&json.replace("abab", "zz")).is_err());
}
