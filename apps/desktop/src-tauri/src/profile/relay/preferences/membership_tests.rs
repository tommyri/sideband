//! Membership sync between paired computers through a real loopback server.
use super::{tests::pair_on_relay, *};
use crate::{
    onboarding,
    persistence::ProfileSession,
    profile::{self, SignIn, loopback_relay::LoopbackRelay, tests::MemoryVault},
};
use ss_client_core::Client;
use ss_net::pins::TrustPolicy;

struct Pair {
    _folder: tempfile::TempDir,
    folder: std::path::PathBuf,
    vault: MemoryVault,
    mac: AppState,
    pc: AppState,
    relay: Vec<(RelayAccess, RelayKey)>,
}

impl Pair {
    /// A paired Mac and PC that have both exchanged their history once.
    async fn on(world: &LoopbackRelay) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let mac = AppState::open(&folder.path().join("mac")).unwrap();
        let pc = AppState::open(&folder.path().join("pc")).unwrap();
        let vault = MemoryVault::default();
        profile::create(&mac.profile_path, "Tommy", &vault).unwrap();
        let relay = pair_on_relay(world, &mac, &pc, &vault).await;
        let pair = Self {
            folder: folder.path().to_owned(),
            _folder: folder,
            vault,
            mac,
            pc,
            relay,
        };
        pair.sync_mac().await.unwrap();
        pair.sync_pc().await.unwrap();
        assert!(!pending(&pair.mac) && !pending(&pair.pc));
        pair
    }
    async fn sync_mac(&self) -> Result<Synced, ApiError> {
        let (access, key) = &self.relay[0];
        reconcile(
            &self.mac,
            &self.mac.profile_path,
            access,
            key,
            self.vault.clone(),
        )
        .await
    }
    async fn sync_pc(&self) -> Result<Synced, ApiError> {
        let (access, key) = &self.relay[1];
        reconcile(
            &self.pc,
            &self.pc.profile_path,
            access,
            key,
            self.vault.clone(),
        )
        .await
    }
}

fn pending(dev: &AppState) -> bool {
    roster::pending(&record(&dev.profile_path).unwrap().unwrap()).unwrap()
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

/// Connect `dev` to `world` with its profile, as the desktop's connect command
/// does: trust a synced membership's certificate before a first-use prompt.
async fn sign_in(
    world: &LoopbackRelay,
    dev: &AppState,
    vault: &MemoryVault,
    mode: SignIn,
) -> Client {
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
    let client = Client::connect_with_storage(
        world.address.clone(),
        credentials,
        dev.pins.clone(),
        Arc::new(ProfileSession::new(dev.storage.clone())),
    )
    .await
    .unwrap();
    catalog::remember_at(&dev.profile_path, &client)
        .await
        .unwrap();
    client
}
fn own_id(client: &Client) -> Vec<u8> {
    client.state().read().own_user.as_ref().unwrap().id.to_vec()
}

#[tokio::test]
async fn a_server_joined_on_windows_reaches_the_mac_after_windows_closes() {
    let relay = LoopbackRelay::new().await;
    let tape = LoopbackRelay::new().await;
    let tape_id = tape.address.id().unwrap();
    let Pair {
        folder: _,
        _folder,
        vault,
        mac,
        pc,
        relay: endpoints,
    } = Pair::on(&relay).await;
    // The Mac sleeps. Windows joins Tape Loop and the sync server acknowledges it.
    let invite = SignIn::WithUsername {
        username: "riska".into(),
        invite: tape.invite.clone(),
    };
    let joined = sign_in(&tape, &pc, &vault, invite).await;
    let member = own_id(&joined);
    joined.close().await;
    assert!(pending(&pc));
    let (access, key) = &endpoints[1];
    reconcile(&pc, &pc.profile_path, access, key, vault.clone())
        .await
        .unwrap();
    assert!(!pending(&pc));
    drop(pc);

    // The Mac wakes, lists its new membership and enters as the same member.
    assert!(member_of(&mac, &tape_id).is_none());
    let (access, key) = &endpoints[0];
    let synced = reconcile(&mac, &mac.profile_path, access, key, vault.clone())
        .await
        .unwrap();
    assert!(synced.changed && synced.removed.is_empty());
    assert_eq!(catalog::memberships(&mac.profile_path).unwrap().len(), 2);
    let listed = member_of(&mac, &tape_id).unwrap();
    assert_eq!(
        listed.user_id.parse::<ss_core::Id>().unwrap().as_bytes(),
        &member[..]
    );
    assert!(mac.pins.policy(&tape_id).unwrap().is_none());
    let entered = sign_in(&tape, &mac, &vault, SignIn::SavedMembership).await;
    assert_eq!(own_id(&entered), member);
    assert!(mac.client(&tape_id).is_none());
    let rec = record(&mac.profile_path).unwrap().unwrap();
    assert!(
        !rec.recovery_grants.contains_key(tape_id.as_str()),
        "the Mac now signs in with its own enrolled device"
    );
    entered.close().await;
}

#[tokio::test]
async fn an_unsent_join_survives_failed_retries_and_a_restart() {
    let relay = LoopbackRelay::new().await;
    let pair = Pair::on(&relay).await;
    let tape = offline_membership("tape.example");
    let tape_id = tape.server_id().unwrap();
    catalog::remember(&pair.pc.profile_path, tape.clone()).unwrap();

    // A refused credential store leaves the join pending without asking again.
    let (access, key) = &pair.relay[1];
    for _ in 0..2 {
        reconcile(
            &pair.pc,
            &pair.pc.profile_path,
            access,
            key,
            MemoryVault::default(),
        )
        .await
        .unwrap();
        let rec = record(&pair.pc.profile_path).unwrap().unwrap();
        assert_eq!(roster::edits(&rec).unwrap().len(), 1);
        assert!(pair.pc.profile_sync.locked.load(Ordering::Relaxed));
    }
    // Joining again follows an unlock, so the next sync may sign.
    pair.pc.profile_sync.nudge();

    // The sync server is unreachable, then refuses an expired session.
    let closed = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut down = relay.address.clone();
    down.https_port = closed.local_addr().unwrap().port();
    drop(closed);
    let trust = member_of(&pair.pc, &relay.address.id().unwrap())
        .unwrap()
        .trust;
    let key = &pair.relay[1].1;
    for access in [
        RelayAccess::new(&down, trust, "token".into()).unwrap(),
        RelayAccess::new(&relay.address, trust, "expired".into()).unwrap(),
    ] {
        reconcile(
            &pair.pc,
            &pair.pc.profile_path,
            &access,
            key,
            pair.vault.clone(),
        )
        .await
        .unwrap_err();
        assert!(pending(&pair.pc));
    }

    // The staged change is already in the profile file when Windows restarts.
    let path = pair.pc.profile_path.clone();
    drop(pair.pc);
    let pc = AppState::open(&pair.folder.join("pc")).unwrap();
    let rec = record(&path).unwrap().unwrap();
    assert!(roster::edits(&rec).unwrap().is_empty() && pending(&pc));
    let (access, key) = &pair.relay[1];
    reconcile(&pc, &pc.profile_path, access, key, pair.vault.clone())
        .await
        .unwrap();
    assert!(!pending(&pc));
    let (access, key) = &pair.relay[0];
    reconcile(
        &pair.mac,
        &pair.mac.profile_path,
        access,
        key,
        pair.vault.clone(),
    )
    .await
    .unwrap();
    assert_eq!(member_of(&pair.mac, &tape_id), Some(tape));
}

#[tokio::test]
async fn concurrent_joins_merge_and_a_replayed_copy_cannot_restore_a_removal() {
    let relay = LoopbackRelay::new().await;
    let pair = Pair::on(&relay).await;
    let (night, tape) = (
        offline_membership("night.example"),
        offline_membership("tape.example"),
    );
    let tape_id = tape.server_id().unwrap();
    let (access, key) = &pair.relay[0];
    let before = access.read(key).await.unwrap().unwrap();

    // Each computer joins a different community, then both sync at once.
    catalog::remember(&pair.mac.profile_path, night.clone()).unwrap();
    catalog::remember(&pair.pc.profile_path, tape.clone()).unwrap();
    let (mac, pc) = tokio::join!(pair.sync_mac(), pair.sync_pc());
    mac.unwrap();
    pc.unwrap();
    pair.sync_mac().await.unwrap();
    pair.sync_pc().await.unwrap();
    for dev in [&pair.mac, &pair.pc] {
        assert_eq!(
            member_of(dev, &night.server_id().unwrap()),
            Some(night.clone())
        );
        assert_eq!(member_of(dev, &tape_id), Some(tape.clone()));
        assert!(!pending(dev));
    }

    // The Mac leaves Tape Loop. The server later replays an older copy twice.
    catalog::forget(&pair.mac.profile_path, &tape_id).unwrap();
    pair.sync_mac().await.unwrap();
    for _ in 0..2 {
        let current = access.read(key).await.unwrap().unwrap();
        access
            .write(key, Some(&current.etag), before.ciphertext.clone())
            .await
            .unwrap();
        let synced = pair.sync_pc().await.unwrap();
        assert_eq!(synced.removed, []);
        pair.sync_mac().await.unwrap();
        assert!(member_of(&pair.mac, &tape_id).is_none());
    }
    let synced = pair.sync_pc().await.unwrap();
    assert_eq!(synced.removed, std::slice::from_ref(&tape_id));
    for dev in [&pair.mac, &pair.pc] {
        assert!(member_of(dev, &tape_id).is_none());
        assert_eq!(catalog::memberships(&dev.profile_path).unwrap().len(), 2);
    }
}
