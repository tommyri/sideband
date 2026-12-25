//! Stats between two computers and two sync servers.
use super::*;
use crate::profile::clear_stats;
use ss_client_core::stats::{Entry, Month, Names, PartId, Record, Share, Shared, Span};
use ss_core::Id;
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

#[tokio::test]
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

#[tokio::test]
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
    }
    assert_eq!(month(mac, mac), month(pc, mac));
    assert_eq!(
        (listed(friday, mac).await, listed(north, mac).await),
        (2, 2)
    );
}

#[tokio::test]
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

#[tokio::test]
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
