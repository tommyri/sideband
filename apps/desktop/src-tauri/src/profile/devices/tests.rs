use super::*;
use crate::profile::catalog::Membership;
use ss_net::{pins::TrustPolicy, tls::Fingerprint};

fn record(key_id: &str) -> Record {
    serde_json::from_value(serde_json::json!({"name": "Tommy", "key_id": key_id})).unwrap()
}
fn member(host: &str) -> Membership {
    Membership {
        host: host.into(),
        port: 443,
        https_port: 443,
        name: host.into(),
        username: "tommy".into(),
        user_id: ss_core::Id::generate().to_string(),
        trust: TrustPolicy::PinnedCertificate {
            fingerprint: Fingerprint::try_from("ab".repeat(32)).unwrap(),
        },
    }
}
fn roots(device: u8) -> Vec<u8> {
    [[1; 32], [device; 32]].concat()
}

#[test]
fn each_computer_lists_its_own_keys_and_a_removal_outlives_later_writes() {
    let (mut mac, mut pc) = (record("mac"), record("pc"));
    let north = member("north.example");
    let tape = member("tape.example");
    mac.profile.memberships = vec![north.clone(), tape.clone()];
    pc.profile.memberships = vec![north.clone()];
    mac.device_name = Some("MacBook".into());
    pc.device_name = Some("Gaming PC".into());
    assert!(needs_roots(&mac));
    // Without the device root, the entry exists but has no keys yet.
    assert!(refresh_own(&mut mac, None).unwrap());
    assert!(needs_roots(&mac));
    assert!(refresh_own(&mut mac, Some(&roots(2))).unwrap());
    assert!(!needs_roots(&mac));
    assert!(
        !refresh_own(&mut mac, Some(&roots(2))).unwrap(),
        "unchanged"
    );
    refresh_own(&mut pc, Some(&roots(3))).unwrap();

    let mut copy = Directory::new();
    merge(&mut copy, &mac.devices);
    merge(&mut copy, &pc.devices);
    validate(&copy).unwrap();
    let mac_entry = &copy[&actor("mac")];
    assert_eq!(mac_entry.name, "MacBook");
    assert_eq!(mac_entry.keys.len(), 2);
    let north_id = north.server_id().unwrap();
    let expected = ss_client_core::profile::ProfileCredentials::new(
        &[1; 32],
        &[2; 32],
        &north_id,
        String::new(),
        String::new(),
    )
    .unwrap()
    .device_key();
    assert_eq!(
        mac_entry.keys[north_id.as_str()],
        URL_SAFE_NO_PAD.encode(expected)
    );
    let stale = copy.clone();

    // The PC removes the lost Mac on every server it shares.
    pc.devices = copy.clone();
    start_removal(&mut pc, &actor("mac"), 1_000).unwrap();
    assert_eq!(
        pc.removing[&actor("mac")],
        Queue::from([(
            north_id.as_str().to_owned(),
            Some(URL_SAFE_NO_PAD.encode(expected))
        )])
    );
    assert!(pc.backup_after_removal);
    assert!(start_removal(&mut pc, &actor("pc"), 1_000).is_err());
    merge(&mut copy, &pc.devices);

    // The Mac writes again (a late copy) and an old replica comes back.
    mac.profile.memberships.pop();
    refresh_own(&mut mac, Some(&roots(2))).unwrap();
    for late in [&mac.devices, &stale] {
        merge(&mut copy, late);
    }
    assert_eq!(copy[&actor("mac")].removed, Some(1_000));
    assert_eq!(
        copy[&actor("mac")].keys.len(),
        1,
        "its later write still merges"
    );
    let listed = view(&pc, &BTreeMap::new());
    assert!(listed.devices.iter().all(|d| d.name != "MacBook"));
    assert_eq!(listed.removals[0].pending[0].name, "north.example");
    // Merging is order-independent.
    let mut other = stale;
    merge(&mut other, &mac.devices);
    merge(&mut other, &pc.devices);
    assert_eq!(other, copy);
}

#[test]
fn a_copy_without_devices_decodes_and_bad_entries_are_refused() {
    let copy: catalog::PortableProfile =
        serde_json::from_value(serde_json::json!({"name": "Tommy", "memberships": []})).unwrap();
    assert!(copy.devices.is_empty());
    copy.validate().unwrap();
    let encoded = serde_json::to_value(&copy).unwrap();
    assert!(encoded.get("devices").is_none());

    let mut bad = Directory::new();
    bad.insert(
        actor("pc"),
        DeviceEntry {
            revision: 1,
            name: "PC".into(),
            platform: "Windows".into(),
            keys: BTreeMap::from([("north.example:443".into(), "short".into())]),
            removed: None,
        },
    );
    assert!(validate(&bad).is_err());
    bad.get_mut(&actor("pc")).unwrap().keys.clear();
    validate(&bad).unwrap();
    bad.insert("not-an-actor".into(), bad[&actor("pc")].clone());
    assert!(validate(&bad).is_err());
}

#[test]
fn keys_no_computer_names_are_unrecognized_and_the_current_device_comes_first() {
    let mut pc = record("pc");
    let north = member("north.example");
    let server = north.server_id().unwrap().as_str().to_owned();
    pc.profile.memberships = vec![north];
    pc.device_name = Some("Gaming PC".into());
    refresh_own(&mut pc, Some(&roots(3))).unwrap();
    let own = URL_SAFE_NO_PAD
        .decode(&pc.devices[&actor("pc")].keys[&server])
        .unwrap();
    let listed = BTreeMap::from([(
        server.clone(),
        vec![
            ss_core::profile_devices::MemberDevice {
                key: own,
                name: "Sideband".into(),
                enrolled_at: 5,
                current: true,
            },
            ss_core::profile_devices::MemberDevice {
                key: vec![7; 32],
                name: "Sideband".into(),
                enrolled_at: 9,
                current: false,
            },
        ],
    )]);
    let shown = view(&pc, &listed);
    assert_eq!(shown.devices.len(), 1);
    assert!(shown.devices[0].current);
    assert_eq!(shown.devices[0].linked_at, Some(5));
    assert_eq!(shown.unrecognized.len(), 1);
    assert_eq!(shown.unrecognized[0].key, URL_SAFE_NO_PAD.encode([7; 32]));
    assert_eq!(shown.unrecognized[0].linked_at, 9);
}

#[test]
fn a_key_another_computer_lists_is_never_removed_and_leftovers_stay_visible() {
    let mut pc = record("pc");
    let north = member("north.example");
    let server = north.server_id().unwrap().as_str().to_owned();
    pc.profile.memberships = vec![north];
    pc.device_name = Some("Gaming PC".into());
    refresh_own(&mut pc, Some(&roots(3))).unwrap();
    let pc_key = pc.devices[&actor("pc")].keys[&server].clone();
    // A lost Mac listed the PC's key as its own before it was removed.
    pc.devices.insert(
        actor("mac"),
        DeviceEntry {
            revision: 4,
            name: "MacBook".into(),
            platform: "macOS".into(),
            keys: BTreeMap::from([(server.clone(), pc_key.clone())]),
            removed: None,
        },
    );
    start_removal(&mut pc, &actor("mac"), 7).unwrap();
    assert_eq!(pc.removing[&actor("mac")][&server], None, "grants only");
    // Later writes to the removed entry don't change the queued keys.
    pc.devices.get_mut(&actor("mac")).unwrap().keys.clear();
    assert_eq!(pc.removing[&actor("mac")].len(), 1);

    // Once the queue is done, a key the removed Mac still holds on a server
    // shows as unrecognized so any linked computer can remove it.
    pc.removing.clear();
    pc.devices.get_mut(&actor("mac")).unwrap().keys =
        BTreeMap::from([(server.clone(), URL_SAFE_NO_PAD.encode([8; 32]))]);
    let listed = BTreeMap::from([(
        server.clone(),
        vec![ss_core::profile_devices::MemberDevice {
            key: vec![8; 32],
            name: "Sideband".into(),
            enrolled_at: 1,
            current: false,
        }],
    )]);
    assert_eq!(view(&pc, &listed).unrecognized.len(), 1);
}

#[test]
fn another_writer_cannot_change_this_computers_own_entry() {
    let mut pc = record("pc");
    let north = member("north.example");
    pc.profile.memberships = vec![north];
    pc.device_name = Some("Gaming PC".into());
    refresh_own(&mut pc, Some(&roots(3))).unwrap();
    let mine = pc.devices[&actor("pc")].clone();
    let mut forged = pc.devices.clone();
    let entry = forged.get_mut(&actor("pc")).unwrap();
    entry.revision = 40;
    entry.name = "MacBook".into();
    entry
        .keys
        .values_mut()
        .for_each(|k| *k = URL_SAFE_NO_PAD.encode([9; 32]));
    apply(&mut pc, &forged);
    let kept = &pc.devices[&actor("pc")];
    assert_eq!((&kept.name, &kept.keys), (&mine.name, &mine.keys));
    assert!(
        kept.revision > 40,
        "the next sync replaces the forged entry"
    );
    forged.get_mut(&actor("pc")).unwrap().revision = u64::MAX;
    assert!(validate(&forged).is_err());
    // With the root at hand, a tampered key is derived again.
    pc.devices
        .get_mut(&actor("pc"))
        .unwrap()
        .keys
        .values_mut()
        .for_each(|k| *k = URL_SAFE_NO_PAD.encode([9; 32]));
    refresh_own(&mut pc, Some(&roots(3))).unwrap();
    assert_eq!(pc.devices[&actor("pc")].keys, mine.keys);
}
