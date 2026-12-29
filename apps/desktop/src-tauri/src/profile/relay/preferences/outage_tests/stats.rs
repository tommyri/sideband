//! Stats between two computers and two sync servers.
use super::*;
use crate::{
    profile::clear_stats,
    stats::text::{count, sources},
};
use ss_client_core::{
    stats::{Entry, Month, Names, PartId, Record, Share, Shared, Span, TextCounts, TextMonth},
    v1,
};
use ss_core::{Id, UserKind};
use ss_server::db::{
    reactions,
    users::{self, NewUser},
};
use std::{fs, path::PathBuf};

const HOUR: i64 = 60 * 60 * 1000;

fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn computer(dev: &AppState) -> String {
    selection::actor(&key_id(dev))
}

/// Where `dev` keeps this month of the computer `from`.
fn month_file(dev: &AppState, from: &AppState) -> PathBuf {
    let folder = dev.profile_path.with_file_name("stats");
    let folder = if std::ptr::eq(dev, from) {
        folder
    } else {
        folder.join("computers").join(computer(from))
    };
    folder.join("2027-01.json")
}

fn month(dev: &AppState, from: &AppState) -> Option<Month> {
    let bytes = fs::read(month_file(dev, from)).ok()?;
    Some(Month::parse(&bytes).unwrap())
}

/// The start of every record `dev` has from `from`.
fn starts(dev: &AppState, from: &AppState) -> Vec<i64> {
    let records = month(dev, from).map(|m| m.records).unwrap_or_default();
    let mut starts: Vec<_> = records.values().map(|r| r.span().start).collect();
    starts.sort_unstable();
    starts
}

/// Record a share on `dev` that began at `start`.
fn record_share(dev: &AppState, start: i64) {
    let mut saved = month(dev, dev).unwrap_or_default();
    saved.save(Entry {
        profile: "primary".into(),
        names: Names::default(),
        record: Record::Share(Share {
            span: Span {
                id: Id::generate(),
                server: "one.example:443".into(),
                room: Id::generate(),
                start,
                end: start + HOUR,
                offset: 60,
                length: 3_600_000,
            },
            source: Shared::Screen,
            most_viewers: 2,
        }),
    });
    // A server's answer about the time since then goes wherever the share does.
    let text = TextMonth {
        from: start,
        read: start + HOUR,
        counts: TextCounts::default(),
    };
    saved.save_text("one.example:443", text, Names::default());
    let file = month_file(dev, dev);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, saved.to_bytes().unwrap()).unwrap();
}

/// One background poll long after the last one.
async fn poll_stats(dev: &AppState, vault: &MemoryVault, down: &[&LoopbackRelay]) {
    dev.stats.exchange_soon(&dev.profile_path);
    poll_again(dev, vault, down).await;
}

async fn poll_again(dev: &AppState, vault: &MemoryVault, down: &[&LoopbackRelay]) {
    let synced = poll(dev, vault, down).await;
    let endpoints = reach(dev, down).await;
    sync_stats(
        dev,
        "primary",
        &dev.profile_path,
        &endpoints,
        &synced.servers,
    )
    .await;
}

/// The parts `world` lists for `dev`'s profile.
async fn listed(world: &LoopbackRelay, dev: &AppState) -> usize {
    for endpoint in reach(dev, &[]).await {
        if endpoint.id == id(world) {
            let (access, key) = endpoint.link.unwrap();
            return access.stats_parts(&key).await.unwrap().len();
        }
    }
    panic!("not a sync server")
}

#[tokio::test(flavor = "multi_thread")]
async fn every_computer_and_server_ends_up_with_all_stats() {
    let studio = Studio::new().await;
    let Studio {
        vault,
        mac,
        pc,
        friday,
        north,
        ..
    } = &studio;
    let start = now() - 9 * HOUR;
    record_share(mac, start);
    record_share(pc, start + HOUR);
    // Friday Games is offline while the Mac is on, and the Mac then goes away.
    poll_stats(mac, vault, &[friday]).await;
    assert_eq!(listed(north, mac).await, 1);
    poll_stats(pc, vault, &[]).await;
    assert_eq!(starts(pc, mac), [start]);
    // Windows brings it to Friday Games on the next poll.
    poll_again(pc, vault, &[]).await;
    assert_eq!(listed(friday, pc).await, 2);
    poll_stats(mac, vault, &[]).await;
    assert_eq!(starts(mac, pc), [start + HOUR]);
    assert_eq!(month(mac, mac), month(pc, mac));

    // A new record waits for the next exchange.
    poll_again(mac, vault, &[]).await;
    record_share(mac, start + 2 * HOUR);
    poll_again(mac, vault, &[]).await;
    poll_stats(pc, vault, &[]).await;
    assert_eq!(starts(pc, mac).len(), 1);
    poll_stats(mac, vault, &[]).await;
    poll_stats(pc, vault, &[]).await;
    assert_eq!(month(pc, mac), month(mac, mac));

    // The Mac's own file is damaged and comes back with what it had.
    let before = starts(mac, mac);
    fs::write(month_file(mac, mac), "{").unwrap();
    poll_stats(mac, vault, &[]).await;
    assert_eq!(starts(mac, mac), before);
    poll_stats(pc, vault, &[]).await;
    assert_eq!(month(pc, mac), month(mac, mac));
}

#[tokio::test(flavor = "multi_thread")]
async fn deleted_stats_go_everywhere_and_never_come_back() {
    let studio = Studio::new().await;
    let Studio {
        vault,
        mac,
        pc,
        friday,
        north,
        ..
    } = &studio;
    let start = now() - 9 * HOUR;
    record_share(mac, start);
    record_share(pc, start);
    for dev in [mac, pc, mac] {
        poll_stats(dev, vault, &[]).await;
    }
    assert_eq!(
        (listed(friday, mac).await, listed(north, mac).await),
        (2, 2)
    );

    // The Mac deletes them while Friday Games is offline.
    clear_stats(&mac.profile_path, now()).unwrap();
    mac.stats.delete("primary").unwrap();
    assert!(mac.stats.settings("primary").unwrap().empty);
    let later = now() + 1;
    record_share(mac, later);
    poll_stats(mac, vault, &[friday]).await;
    // Only what the Mac recorded afterwards is left at North Studio.
    assert_eq!(listed(north, mac).await, 1);
    assert_eq!(listed(friday, mac).await, 2);

    // Windows was off. It kept a record from after the deletion.
    record_share(pc, later);
    poll_stats(pc, vault, &[friday]).await;
    assert_eq!(starts(pc, pc), [later]);
    assert_eq!(starts(pc, mac), [later]);

    // Friday Games returns with the old parts.
    for dev in [pc, mac, pc] {
        poll_stats(dev, vault, &[]).await;
    }
    for dev in [mac, pc] {
        assert_eq!(
            (starts(dev, mac), starts(dev, pc)),
            (vec![later], vec![later])
        );
        for from in [mac, pc] {
            assert_eq!(
                month(dev, from).unwrap().text["one.example:443"].from,
                later
            );
        }
    }
    assert_eq!(month(mac, mac), month(pc, mac));
    assert_eq!(
        (listed(friday, mac).await, listed(north, mac).await),
        (2, 2)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn deleting_everything_leaves_nothing_on_the_servers() {
    let studio = Studio::new().await;
    let Studio {
        vault,
        mac,
        pc,
        friday,
        north,
        ..
    } = &studio;
    record_share(pc, now() - 9 * HOUR);
    for dev in [pc, mac] {
        poll_stats(dev, vault, &[]).await;
    }
    clear_stats(&mac.profile_path, now()).unwrap();
    mac.stats.delete("primary").unwrap();
    // The next poll does not wait ten minutes.
    poll_again(mac, vault, &[]).await;
    assert_eq!(
        (listed(friday, mac).await, listed(north, mac).await),
        (0, 0)
    );
    poll_again(pc, vault, &[]).await;
    for dev in [mac, pc] {
        assert!(dev.stats.settings("primary").unwrap().empty);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_backup_brings_back_every_computers_stats() {
    let studio = Studio::new().await;
    let Studio {
        folder,
        vault,
        mac,
        pc,
        ..
    } = &studio;
    let start = now() - 9 * HOUR;
    record_share(mac, start);
    record_share(pc, start + HOUR);
    for dev in [pc, mac] {
        poll_stats(dev, vault, &[]).await;
    }
    let (file, words) = backup::export(&mac.profile_path, vault).unwrap();
    assert!(file.starts_with(b"Sideband backup\0\x04"));
    let new = AppState::open(&folder.path().join("new")).unwrap();
    backup::restore(&new.profile_path, &file, &words, vault).unwrap();
    assert_eq!(month(&new, mac), month(mac, mac));
    assert_eq!(month(&new, pc), month(pc, pc));
    // It is a new computer, with its own choice still to make.
    assert_eq!(month(&new, &new), None);
    assert!(new.stats.settings("primary").unwrap().notice);
}

#[test]
fn a_replaced_profile_gets_no_stats_from_the_one_before() {
    let dir = tempfile::tempdir().unwrap();
    let dev = AppState::open(dir.path()).unwrap();
    profile::create(&dev.profile_path, "Tommy", &MemoryVault::default()).unwrap();
    let id = PartId::new(&"ab".repeat(32), "2027-01").unwrap();
    let receive = |owner: &str| {
        dev.stats
            .receive(&dev.profile_path, owner, &id, Month::default())
    };
    assert!(receive("the profile before").is_err());
    assert!(receive(&key_id(&dev)).is_ok());
}

/// Every counted month in `dev`'s own files: messages, received reactions and
/// the names of the rooms.
fn counted(dev: &AppState) -> Vec<(String, u32, u32, Vec<String>)> {
    let folder = dev.profile_path.with_file_name("stats");
    let mut months: Vec<_> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|file| {
            let path = file.unwrap().path();
            let month = Month::parse(&fs::read(&path).ok()?).ok()?;
            let [(server, text)] = &month.text.iter().collect::<Vec<_>>()[..] else {
                return None;
            };
            let quarters = text.counts.rooms.values().flat_map(|r| r.quarters.values());
            let name = path.file_stem()?.to_str()?.to_owned();
            Some((
                name,
                quarters.map(|counts| counts[0]).sum(),
                text.counts.received.emoji.values().map(|e| e.count).sum(),
                month.names[*server].rooms.values().cloned().collect(),
            ))
        })
        .collect();
    months.sort();
    months
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_counts_text_from_before_stats_and_only_one_computer_asks() {
    let studio = Studio::new().await;
    let Studio {
        vault,
        mac,
        pc,
        friday,
        ..
    } = &studio;
    let server = friday.address.id().unwrap();
    for dev in [mac, pc] {
        let client = join(friday, dev, vault, SignIn::SavedMembership).await;
        let mut clients = dev.clients();
        clients
            .insert_session(client, Some("primary".into()), None)
            .unwrap();
    }
    let source = |dev: &AppState| {
        let mut sources = sources(dev);
        assert_eq!(sources.len(), 1);
        Arc::new(sources.remove(0))
    };
    let client = mac.client(&server).unwrap();
    let channels = client.state().read().channels.clone();
    let is_text = |c: &v1::Channel| c.kind == v1::ChannelKind::Text as i32;
    let (room, channel) = channels.iter().find(|(_, c)| is_text(c)).unwrap();
    let send = |text: &str| {
        client.send_message(v1::SendMessage {
            channel_id: room.as_bytes().to_vec().into(),
            content: text.into(),
            ..Default::default()
        })
    };
    let message = send("one from today").await.unwrap();
    let joined = now() - 45 * 24 * HOUR;
    {
        // The server also has something from long ago.
        let mut conn = friday.pool.write().await;
        let mina = NewUser {
            id: Id::generate(),
            username: "mina".into(),
            display_name: "Mina".into(),
            kind: UserKind::User,
        };
        let mina = users::insert(&mut conn, mina).await.unwrap().id;
        reactions::insert(&mut conn, message, mina, "👍", joined)
            .await
            .unwrap();
    }

    // Nothing is asked before the notice has been on screen.
    count(mac, &source(mac), joined).await.unwrap();
    assert_eq!(counted(mac), []);
    for dev in [mac, pc] {
        dev.stats.notice("primary", false).unwrap();
    }
    count(mac, &source(mac), joined).await.unwrap();
    let months = counted(mac);
    let names = vec![channel.name.clone()];
    let (first, last) = (months.first().unwrap(), months.last().unwrap());
    assert_eq!((first.1, first.2), (0, 1));
    assert_eq!((last.1, last.2, &last.3), (1, 0, &names));
    assert!(months.len() >= 2);

    // Windows gets the answers from the Mac and has nothing left to ask.
    for dev in [mac, pc] {
        poll_stats(dev, vault, &[]).await;
    }
    count(pc, &source(pc), joined).await.unwrap();
    assert_eq!(counted(pc), []);

    // After deleting, only what comes later counts, on both.
    clear_stats(&mac.profile_path, now()).unwrap();
    mac.stats.delete("primary").unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    let _ = send("a new start").await.unwrap();
    count(mac, &source(mac), joined).await.unwrap();
    let months = counted(mac);
    assert_eq!(months.len(), 1);
    assert_eq!((months[0].1, months[0].2), (1, 0));
    for dev in [mac, pc] {
        poll_stats(dev, vault, &[]).await;
    }
    count(pc, &source(pc), joined).await.unwrap();
    assert_eq!(counted(pc), []);

    // Nothing is asked while recording is off.
    mac.stats.delete("primary").unwrap();
    mac.stats.set_recording("primary", false).unwrap();
    count(mac, &source(mac), joined).await.unwrap();
    assert_eq!(counted(mac), []);
}
