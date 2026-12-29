//! Two sync servers through outages, catch-up, stale replicas and replacement,
//! with real loopback servers. An offline server is a closed port.
use super::{
    super::{RelayStatus, replace, save_copy, sync_status},
    tests::pair_on_relay,
    *,
};
use crate::{
    onboarding,
    persistence::ProfileSession,
    profile::{
        self, SignIn, loopback_relay::LoopbackRelay, read_membership_root, tests::MemoryVault,
    },
};
use ss_client_core::Client;
use ss_net::pins::TrustPolicy;

mod stats;

/// Sign `dev` in to `world` with its profile and keep the profile session.
async fn join(world: &LoopbackRelay, dev: &AppState, vault: &MemoryVault, mode: SignIn) -> Client {
    let id = world.address.id().unwrap();
    catalog::seed_trust(&dev.profile_path, &*dev.pins, &id).unwrap();
    if dev.pins.policy(&id).unwrap().is_none() {
        let probe = onboarding::probe(world.target.clone(), dev.pins.clone())
            .await
            .unwrap();
        dev.pins
            .set(&id, probe.fingerprint.try_into().unwrap())
            .unwrap();
    }
    let credentials = profile::profile_credentials(&dev.profile_path, &id, mode, vault).unwrap();
    let session = Arc::new(ProfileSession::new(dev.storage.clone()));
    let client = Client::connect_with_storage(
        world.address.clone(),
        credentials,
        dev.pins.clone(),
        session.clone(),
    )
    .await
    .unwrap();
    catalog::remember_at(&dev.profile_path, &client)
        .await
        .unwrap();
    let key_id = record(&dev.profile_path).unwrap().unwrap().profile.key_id;
    session
        .bind(&id, &key_id, &member_of(dev, &id).unwrap().user_id)
        .unwrap();
    client
}

fn invited(world: &LoopbackRelay) -> SignIn {
    SignIn::WithUsername {
        username: "riska".into(),
        invite: world.invite.clone(),
    }
}

async fn offer_sync(client: &Client) {
    let mut settings = client.server_settings().await.unwrap().settings;
    settings.profile_sync = true;
    client.save_server_settings(&settings).await.unwrap();
}

fn member_of(dev: &AppState, id: &ServerId) -> Option<catalog::Membership> {
    catalog::memberships(&dev.profile_path)
        .unwrap()
        .into_iter()
        .find(|m| m.server_id().ok().as_ref() == Some(id))
}

fn offline_membership(host: &str) -> catalog::Membership {
    catalog::Membership {
        host: host.into(),
        port: 443,
        https_port: 443,
        name: host.into(),
        username: "riska".into(),
        user_id: ss_core::Id::generate().to_string(),
        trust: TrustPolicy::PublicCertificate,
    }
}

fn key_id(dev: &AppState) -> String {
    record(&dev.profile_path).unwrap().unwrap().profile.key_id
}

/// Unlock each relay key once, as connecting with the profile does.
fn cache_keys(dev: &AppState, vault: &MemoryVault, worlds: &[&LoopbackRelay]) {
    let key_id = key_id(dev);
    let root = read_membership_root(&key_id, vault).unwrap();
    for world in worlds {
        let id = world.address.id().unwrap();
        dev.relay_keys.remember(
            key_id.clone(),
            id.clone(),
            RelayKey::new(&root, id).unwrap(),
        );
    }
}

fn key_for(dev: &AppState, vault: &MemoryVault, world: &LoopbackRelay) -> RelayKey {
    let root = read_membership_root(&key_id(dev), vault).unwrap();
    RelayKey::new(&root, world.address.id().unwrap()).unwrap()
}

/// This device's endpoints, with the servers in `down` unreachable.
async fn reach(dev: &AppState, down: &[&LoopbackRelay]) -> Vec<Endpoint> {
    let mut endpoints = endpoints(dev, &dev.profile_path).await.unwrap();
    for endpoint in &mut endpoints {
        let Some(world) = down
            .iter()
            .find(|w| w.address.id().unwrap().as_str() == endpoint.id)
        else {
            continue;
        };
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let mut address = world.address.clone();
        address.https_port = closed.local_addr().unwrap().port();
        drop(closed);
        let key = endpoint.link.as_ref().unwrap().1.clone();
        let access =
            RelayAccess::new(&address, TrustPolicy::PublicCertificate, "t".into()).unwrap();
        endpoint.link = Ok((access, key));
    }
    endpoints
}

/// One background poll on `dev`, with the servers in `down` unreachable.
async fn poll(dev: &AppState, vault: &MemoryVault, down: &[&LoopbackRelay]) -> Synced {
    let endpoints = reach(dev, down).await;
    sync_relays(
        dev,
        &dev.profile_path,
        &endpoints,
        vault.clone(),
        |id, r| {
            dev.profile_sync.record_reach(&dev.profile_path, id, r);
        },
    )
    .await
    .unwrap()
}

/// The heading the Sync activity page shows.
async fn heading(dev: &AppState) -> String {
    let status = sync_status(dev, &dev.profile_path).await.unwrap();
    let current = status.servers.iter().filter(|s| s.current).count();
    if status.pending {
        "Saved on this device".into()
    } else {
        format!("Synced to {current} of {} servers", status.servers.len())
    }
}

/// Each server's id, whether it was reachable and whether it holds the latest change.
async fn rows(dev: &AppState) -> Vec<(String, RelayReach, bool)> {
    let status = sync_status(dev, &dev.profile_path).await.unwrap();
    status
        .servers
        .into_iter()
        .map(
            |RelayStatus {
                 server,
                 reach,
                 current,
             }| (server.id, reach, current),
        )
        .collect()
}

fn id(world: &LoopbackRelay) -> String {
    world.address.id().unwrap().as_str().into()
}

/// Every membership the server's copy lists.
async fn copy_hosts(world: &LoopbackRelay, dev: &AppState, vault: &MemoryVault) -> Vec<String> {
    let key = key_for(dev, vault, world);
    let token = dev
        .storage
        .profile_session(
            &world.address.id().unwrap(),
            &key_id(dev),
            &member_of(dev, &world.address.id().unwrap())
                .unwrap()
                .user_id,
        )
        .unwrap();
    let trust = member_of(dev, &world.address.id().unwrap()).unwrap().trust;
    let access = RelayAccess::new(&world.address, trust, token).unwrap();
    let mut copy = access.read(&key).await.unwrap().unwrap();
    let profile = verified_copy(&key, &mut copy.ciphertext).unwrap();
    let mut hosts: Vec<_> = roster::memberships(&profile.roster)
        .into_iter()
        .map(|m| format!("{}:{}", m.host, m.port))
        .collect();
    hosts.sort();
    hosts
}

fn host(world: &LoopbackRelay) -> String {
    format!("{}:{}", world.address.host, world.address.port)
}

fn relay_ids(dev: &AppState) -> Vec<String> {
    servers::load(&dev.profile_path, &key_id(dev))
        .unwrap()
        .unwrap()
        .servers()
        .into_iter()
        .map(|s| s.id)
        .collect()
}

/// A Mac and a Windows PC that sync through Friday Games and North Studio.
struct Studio {
    folder: tempfile::TempDir,
    vault: MemoryVault,
    mac: AppState,
    pc: AppState,
    friday: LoopbackRelay,
    north: LoopbackRelay,
}

impl Studio {
    async fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let mac = AppState::open(&folder.path().join("mac")).unwrap();
        let pc = AppState::open(&folder.path().join("pc")).unwrap();
        let vault = MemoryVault::default();
        profile::create(&mac.profile_path, "Tommy", &vault).unwrap();
        let (friday, north) = (LoopbackRelay::new().await, LoopbackRelay::new().await);
        pair_on_relay(&friday, &mac, &pc, &vault).await;
        // The Mac joins North Studio and adds it as a second sync server.
        let client = join(&north, &mac, &vault, invited(&north)).await;
        offer_sync(&client).await;
        mac.clients().insert(client).unwrap();
        save_copy(
            &mac,
            &mac.profile_path,
            north.address.id().unwrap(),
            false,
            vault.clone(),
        )
        .await
        .unwrap();
        cache_keys(&mac, &vault, &[&friday, &north]);
        poll(&mac, &vault, &[]).await;
        // Windows learns about both from Friday Games and enrolls at North Studio.
        cache_keys(&pc, &vault, &[&friday, &north]);
        assert!(poll(&pc, &vault, &[]).await.relays_changed);
        join(&north, &pc, &vault, SignIn::SavedMembership)
            .await
            .close()
            .await;
        poll(&pc, &vault, &[]).await;
        poll(&mac, &vault, &[]).await;
        for dev in [&mac, &pc] {
            assert_eq!(relay_ids(dev).len(), 2);
            assert_eq!(heading(dev).await, "Synced to 2 of 2 servers");
        }
        Self {
            folder,
            vault,
            mac,
            pc,
            friday,
            north,
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn north_studio_carries_a_join_to_the_mac_while_friday_games_is_offline() {
    let studio = Studio::new().await;
    let Studio {
        vault,
        mac,
        pc,
        friday,
        north,
        ..
    } = &studio;
    let tape = LoopbackRelay::new().await;
    let tape_id = tape.address.id().unwrap();

    // With Friday Games offline, Windows joins Tape Loop.
    let joined = join(&tape, pc, vault, invited(&tape)).await;
    let member = joined.state().read().own_user.as_ref().unwrap().id.to_vec();
    joined.close().await;
    assert_eq!(heading(pc).await, "Saved on this device");
    let synced = poll(pc, vault, &[friday]).await;
    assert!(synced.reached);
    assert_eq!(
        rows(pc).await,
        [
            (id(friday), RelayReach::Offline, false),
            (id(north), RelayReach::Available, true),
        ]
    );
    assert_eq!(heading(pc).await, "Synced to 1 of 2 servers");
    assert!(copy_hosts(north, pc, vault).await.contains(&host(&tape)));

    // Windows closes. The Mac wakes with Friday Games still offline.
    assert!(member_of(mac, &tape_id).is_none());
    let synced = poll(mac, vault, &[friday]).await;
    assert!(synced.changed);
    assert_eq!(heading(mac).await, "Synced to 1 of 2 servers");
    let entered = join(&tape, mac, vault, SignIn::SavedMembership).await;
    assert_eq!(
        entered
            .state()
            .read()
            .own_user
            .as_ref()
            .unwrap()
            .id
            .to_vec(),
        member
    );
    entered.close().await;

    // Friday Games returns and catches up on the next poll.
    poll(mac, vault, &[]).await;
    assert_eq!(heading(mac).await, "Synced to 2 of 2 servers");
    assert!(copy_hosts(friday, mac, vault).await.contains(&host(&tape)));
}

#[tokio::test(flavor = "multi_thread")]
async fn with_both_servers_offline_a_join_waits_on_this_device_and_catches_up() {
    let studio = Studio::new().await;
    let Studio {
        folder,
        vault,
        mac,
        pc,
        friday,
        north,
    } = studio;
    let (vault, mac, friday, north) = (&vault, &mac, &friday, &north);
    let tape = offline_membership("tape.example");
    catalog::remember(&pc.profile_path, tape).unwrap();
    let synced = poll(&pc, vault, &[friday, north]).await;
    assert!(!synced.reached);
    assert_eq!(heading(&pc).await, "Saved on this device");
    assert!(
        rows(&pc)
            .await
            .iter()
            .all(|(_, r, c)| *r == RelayReach::Offline && !c)
    );

    // A refused session is not an acknowledgement either.
    let mut endpoints = reach(&pc, &[friday]).await;
    let key = endpoints[1].link.as_ref().unwrap().1.clone();
    let trust = member_of(&pc, &north.address.id().unwrap()).unwrap().trust;
    endpoints[1].link = Ok((
        RelayAccess::new(&north.address, trust, "expired".into()).unwrap(),
        key,
    ));
    sync_relays(&pc, &pc.profile_path, &endpoints, vault.clone(), |id, r| {
        pc.profile_sync.record_reach(&pc.profile_path, id, r);
    })
    .await
    .unwrap();
    assert_eq!(rows(&pc).await[1].1, RelayReach::SignIn);
    assert_eq!(heading(&pc).await, "Saved on this device");

    // Windows restarts with the change still queued.
    let path = pc.profile_path.clone();
    drop(pc);
    let reopened = AppState::open(&folder.path().join("pc")).unwrap();
    assert_eq!(reopened.profile_path, path);
    cache_keys(&reopened, vault, &[friday, north]);
    assert_eq!(heading(&reopened).await, "Saved on this device");

    // North Studio returns first, then Friday Games.
    poll(&reopened, vault, &[friday]).await;
    assert_eq!(heading(&reopened).await, "Synced to 1 of 2 servers");
    poll(&reopened, vault, &[]).await;
    assert_eq!(heading(&reopened).await, "Synced to 2 of 2 servers");
    for world in [friday, north] {
        assert!(
            copy_hosts(world, &reopened, vault)
                .await
                .contains(&"tape.example:443".into())
        );
    }

    // A change that reached only North Studio reaches Friday Games in the
    // same poll that pulls it.
    let night = offline_membership("night.example");
    catalog::remember(&mac.profile_path, night.clone()).unwrap();
    poll(mac, vault, &[friday]).await;
    assert!(
        !copy_hosts(friday, mac, vault)
            .await
            .contains(&"night.example:443".into())
    );
    poll(&reopened, vault, &[]).await;
    assert_eq!(
        member_of(&reopened, &night.server_id().unwrap()),
        Some(night)
    );
    assert!(
        copy_hosts(friday, &reopened, vault)
            .await
            .contains(&"night.example:443".into())
    );
    assert_eq!(heading(&reopened).await, "Synced to 2 of 2 servers");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stale_or_forged_replica_cannot_undo_a_newer_join_or_removal() {
    let studio = Studio::new().await;
    let Studio {
        vault,
        mac,
        pc,
        friday,
        north,
        ..
    } = &studio;
    let (night, tape) = (
        offline_membership("night.example"),
        offline_membership("tape.example"),
    );
    let tape_id = tape.server_id().unwrap();
    catalog::remember(&mac.profile_path, tape.clone()).unwrap();
    poll(mac, vault, &[]).await;
    poll(pc, vault, &[]).await;
    assert!(member_of(pc, &tape_id).is_some());

    // Friday Games keeps a copy from before the next changes.
    let key = key_for(mac, vault, friday);
    let friday_access = endpoints(mac, &mac.profile_path)
        .await
        .unwrap()
        .remove(0)
        .link
        .unwrap()
        .0;
    let stale = friday_access.read(&key).await.unwrap().unwrap();

    // While Friday Games is offline, the Mac joins Night Shift and leaves Tape Loop.
    catalog::remember(&mac.profile_path, night.clone()).unwrap();
    catalog::forget(&mac.profile_path, &tape_id).unwrap();
    poll(mac, vault, &[friday]).await;

    // Friday Games comes back with its old copy and is read first.
    let synced = poll(pc, vault, &[]).await;
    assert_eq!(synced.removed, std::slice::from_ref(&tape_id));
    assert!(member_of(pc, &tape_id).is_none());
    assert_eq!(
        member_of(pc, &night.server_id().unwrap()),
        Some(night.clone())
    );
    let hosts = copy_hosts(friday, pc, vault).await;
    assert!(hosts.contains(&"night.example:443".into()));
    assert!(!hosts.contains(&"tape.example:443".into()));

    // Replaying the stale copy again changes nothing.
    let current = friday_access.read(&key).await.unwrap().unwrap();
    friday_access
        .write(&key, Some(&current.etag), stale.ciphertext.clone())
        .await
        .unwrap();
    let synced = poll(pc, vault, &[]).await;
    assert!(synced.removed.is_empty() && member_of(pc, &tape_id).is_none());
    assert!(
        !copy_hosts(friday, pc, vault)
            .await
            .contains(&"tape.example:443".into())
    );

    // A copy this profile did not seal is refused. North Studio still syncs.
    let current = friday_access.read(&key).await.unwrap().unwrap();
    let mut forged = vec![1_u8; 64];
    forged[13..].fill(7);
    friday_access
        .write(&key, Some(&current.etag), forged)
        .await
        .unwrap();
    let synced = poll(pc, vault, &[]).await;
    assert!(synced.reached && synced.removed.is_empty());
    assert!(member_of(pc, &tape_id).is_none());
    assert_eq!(member_of(pc, &night.server_id().unwrap()), Some(night));
    assert_eq!(
        rows(pc).await,
        [
            (id(friday), RelayReach::Available, false),
            (id(north), RelayReach::Available, true),
        ]
    );
    assert_eq!(heading(pc).await, "Synced to 1 of 2 servers");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_offline_server_is_replaced_without_contacting_it() {
    let Studio {
        folder: _folder,
        vault,
        mac,
        pc,
        friday,
        north,
    } = Studio::new().await;
    let friday_id = friday.address.id().unwrap();
    let sound = LoopbackRelay::new().await;
    let sound_id = sound.address.id().unwrap();
    let client = join(&sound, &mac, &vault, invited(&sound)).await;
    offer_sync(&client).await;
    mac.clients().insert(client).unwrap();
    let old_north = endpoints(&mac, &mac.profile_path)
        .await
        .unwrap()
        .remove(1)
        .link
        .unwrap()
        .0;
    let north_key = key_for(&mac, &vault, &north);
    let stale_north = old_north.read(&north_key).await.unwrap().unwrap();

    // Friday Games is gone for good. Nothing can reach it.
    drop(friday);
    replace::replace(
        &mac,
        &mac.profile_path,
        friday_id.as_str(),
        sound_id.clone(),
        vault.clone(),
    )
    .await
    .unwrap();
    assert_eq!(relay_ids(&mac), [id(&sound), id(&north)]);
    let status = rows(&mac).await;
    assert!(status[0].2, "Soundcheck holds a confirmed current copy");
    let hosts = copy_hosts(&sound, &mac, &vault).await;
    assert!(hosts.contains(&host(&north)) && hosts.contains(&host(&sound)));

    // Windows learns the new pair from North Studio, then enrolls at Soundcheck.
    cache_keys(&pc, &vault, &[&north]);
    poll(&mac, &vault, &[]).await;
    let synced = poll(&pc, &vault, &[]).await;
    assert!(synced.relays_changed);
    assert_eq!(relay_ids(&pc), relay_ids(&mac));
    poll(&pc, &vault, &[]).await;
    assert_eq!(rows(&pc).await[0].1, RelayReach::SignIn);
    join(&sound, &pc, &vault, SignIn::SavedMembership)
        .await
        .close()
        .await;
    cache_keys(&pc, &vault, &[&sound]);
    poll(&pc, &vault, &[]).await;
    assert_eq!(heading(&pc).await, "Synced to 2 of 2 servers");

    // North Studio replays a copy that still names Friday Games.
    let current = old_north.read(&north_key).await.unwrap().unwrap();
    old_north
        .write(&north_key, Some(&current.etag), stale_north.ciphertext)
        .await
        .unwrap();
    assert!(!poll(&pc, &vault, &[]).await.relays_changed);
    assert_eq!(relay_ids(&pc), relay_ids(&mac));
    assert!(!poll(&mac, &vault, &[]).await.relays_changed);
    assert_eq!(heading(&mac).await, "Synced to 2 of 2 servers");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_replacement_completes_only_after_a_confirmed_copy_even_across_loss_and_restart() {
    let Studio {
        folder,
        vault,
        mac,
        pc: _pc,
        friday,
        north,
    } = Studio::new().await;
    let friday_id = friday.address.id().unwrap();
    let sound = LoopbackRelay::new().await;
    let sound_id = sound.address.id().unwrap();
    let client = join(&sound, &mac, &vault, invited(&sound)).await;
    offer_sync(&client).await;
    let access = client.relay_access().unwrap();
    mac.clients().insert(client).unwrap();
    let key = key_for(&mac, &vault, &sound);
    let before = servers::load(&mac.profile_path, &key_id(&mac))
        .unwrap()
        .unwrap();
    let set = before.edited(
        &key_id(&mac),
        before
            .servers()
            .into_iter()
            .map(|s| {
                if s.id == friday_id.as_str() {
                    discover_sound(&sound)
                } else {
                    s
                }
            })
            .collect(),
    );

    // The connection drops after the copy is written but before it is confirmed.
    let set = replace::seed(&mac, &mac.profile_path, &access, &key, set, vault.clone())
        .await
        .unwrap();
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let mut down = sound.address.clone();
    down.https_port = closed.local_addr().unwrap().port();
    drop(closed);
    let lost = RelayAccess::new(&down, TrustPolicy::PublicCertificate, "t".into()).unwrap();
    replace::confirm(&mac.profile_path, &lost, &key, &set)
        .await
        .unwrap_err();
    assert_eq!(relay_ids(&mac), [id(&friday), id(&north)]);

    // A copy that misses a newer local change is not current either.
    catalog::remember(&mac.profile_path, offline_membership("night.example")).unwrap();
    stage(&mac, &mac.profile_path, vault.clone()).await.unwrap();
    replace::confirm(&mac.profile_path, &access, &key, &set)
        .await
        .unwrap_err();

    // Sideband restarts. The old pair is still in use and still syncing.
    let client = mac.clients().remove(&sound_id).unwrap();
    crate::state::close(client).await;
    drop(mac);
    let mac = AppState::open(&folder.path().join("mac")).unwrap();
    assert_eq!(relay_ids(&mac), [id(&friday), id(&north)]);
    cache_keys(&mac, &vault, &[&friday, &north]);
    poll(&mac, &vault, &[&friday]).await;
    assert_eq!(heading(&mac).await, "Synced to 1 of 2 servers");

    // Another device changed the set meanwhile: the commit is refused.
    let elsewhere = before.edited(&key_id(&mac), vec![discover_sound(&sound)]);
    assert_eq!(
        replace::commit(
            &mac.profile_path,
            &elsewhere,
            set.clone(),
            sound_id.as_str(),
            &roster::Roster::new()
        )
        .unwrap_err()
        .code,
        "relay_chosen"
    );

    // Trying again merges what Soundcheck already holds and completes.
    let client = join(&sound, &mac, &vault, SignIn::SavedMembership).await;
    mac.clients().insert(client).unwrap();
    replace::replace(
        &mac,
        &mac.profile_path,
        friday_id.as_str(),
        sound_id,
        vault.clone(),
    )
    .await
    .unwrap();
    assert_eq!(relay_ids(&mac), [id(&sound), id(&north)]);
    let hosts = copy_hosts(&sound, &mac, &vault).await;
    assert!(hosts.contains(&"night.example:443".into()));
    assert!(rows(&mac).await[0].2);
}

fn discover_sound(world: &LoopbackRelay) -> super::super::SyncServer {
    super::super::SyncServer {
        id: world.address.id().unwrap().as_str().into(),
        name: world.address.host.clone(),
        target: crate::types::ProbeInput {
            host: world.target.host.clone(),
            port: world.target.port,
            https_port: world.target.https_port,
        },
        has_public_icon: false,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn removing_an_offline_relay_reaches_a_stale_peer_and_last_stop_survives_restart() {
    use super::super::removal::remove;
    let Studio {
        folder,
        vault,
        mac,
        pc,
        friday,
        north,
    } = Studio::new().await;
    let removed = id(&friday);
    let kept = id(&north);
    let stale = endpoints(&mac, &mac.profile_path).await.unwrap();
    drop(friday);
    remove(
        &mac,
        &mac.profile_path,
        &removed,
        Some(&kept),
        vault.clone(),
    )
    .await
    .unwrap();
    assert_eq!(relay_ids(&mac), std::slice::from_ref(&kept));
    assert!(rows(&mac).await[0].2);
    assert!(poll(&pc, &vault, &[]).await.relays_changed);
    assert_eq!(relay_ids(&pc), std::slice::from_ref(&kept));
    assert_eq!(member_count(&mac), 2);
    assert_eq!(member_count(&pc), 2);
    assert!(
        remove(
            &mac,
            &mac.profile_path,
            &kept,
            Some(&removed),
            vault.clone()
        )
        .await
        .is_err()
    );
    drop(north);
    remove(&mac, &mac.profile_path, &kept, None, vault.clone())
        .await
        .unwrap();
    assert!(
        !sync_relays(
            &mac,
            &mac.profile_path,
            &stale,
            vault.clone(),
            |_, _| panic!("stale request")
        )
        .await
        .unwrap()
        .reached
    );
    assert_eq!(relay_ids(&pc), [kept]);
    let path = mac.profile_path.clone();
    let key = key_id(&mac);
    drop(mac);
    let reopened = AppState::open(&folder.path().join("mac")).unwrap();
    let local = servers::local(&path, &key).unwrap();
    assert!(local.choice.is_none());
    assert_eq!(local.stored.len(), 2);
    assert_eq!(member_count(&reopened), 2);
    assert!(endpoints(&reopened, &path).await.unwrap().is_empty());
}

fn member_count(dev: &AppState) -> usize {
    catalog::snapshot(&dev.profile_path)
        .unwrap()
        .memberships
        .len()
}

#[tokio::test(flavor = "multi_thread")]
async fn losing_the_retained_server_keeps_both_choices() {
    use super::super::removal::remove;
    let studio = Studio::new().await;
    let dev = &studio.mac;
    let selected = relay_ids(dev);
    let kept = id(&studio.north);
    drop(studio.north);
    assert!(
        remove(
            dev,
            &dev.profile_path,
            &id(&studio.friday),
            Some(&kept),
            studio.vault.clone()
        )
        .await
        .is_err()
    );
    assert_eq!(relay_ids(dev), selected);
    let local = servers::local(&dev.profile_path, &key_id(dev)).unwrap();
    assert_eq!(local.stored, Vec::new());
}
