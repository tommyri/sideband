//! Membership sync between paired computers through a real loopback server.
use super::{tests::pair_on_relay, *};
use crate::{
    onboarding,
    persistence::ProfileSession,
    profile::{self, SignIn, loopback_relay::LoopbackRelay, tests::MemoryVault},
};
use ss_client_core::{Client, storage::Storage as _};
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
    roster::pending(&record(&dev.profile_path).unwrap().unwrap().profile).unwrap()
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
    let session = Arc::new(ProfileSession::new(dev.storage.clone()));
    let client = Client::connect_with_storage(
        world.address.clone(),
        credentials,
        dev.pins.clone(),
        session.clone(),
    )
    .await
    .unwrap();
    let (owner, user) = catalog::remember_at(&dev.profile_path, &client)
        .await
        .unwrap();
    // As the connect command does: keep the bearer for background requests.
    session.bind(&id, &owner, &user).unwrap();
    client
}
fn own_id(client: &Client) -> Vec<u8> {
    client.state().read().own_user.as_ref().unwrap().id.to_vec()
}

#[tokio::test(flavor = "multi_thread")]
async fn startup_cancellation_only_closes_its_own_session() {
    let world = LoopbackRelay::new().await;
    let pair = Pair::on(&world).await;
    let id = world.address.id().unwrap();
    let pc = &pair.pc;
    let user_id = member_of(pc, &id).unwrap().user_id;
    let mode = SignIn::Startup { user_id };
    let client = sign_in(&world, pc, &pair.vault, mode).await;
    pc.clients()
        .insert_session(client, Some("primary".into()), Some("first".into()))
        .unwrap();
    let cancel =
        |token: &str| crate::commands::disconnect_session(pc, id.as_str(), Some(token.to_owned()));
    cancel("stale").await.unwrap();
    assert!(pc.client(&id).is_some());
    cancel("first").await.unwrap();
    assert!(pc.client(&id).is_none());

    let client = sign_in(&world, pc, &pair.vault, SignIn::SavedMembership).await;
    pc.clients()
        .insert_session(client, Some("primary".into()), None)
        .unwrap();
    cancel("first").await.unwrap();
    let manual = pc.clients().remove(&id).expect("manual session");
    crate::state::close(manual).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_synced_default_change_leaves_the_connected_account_in_place() {
    let world = LoopbackRelay::new().await;
    let pair = Pair::on(&world).await;
    let id = world.address.id().unwrap();
    let client = sign_in(&world, &pair.pc, &pair.vault, SignIn::SavedMembership).await;
    let user = own_id(&client);
    pair.pc
        .clients()
        .insert_session(client, Some("primary".into()), None)
        .unwrap();
    let original = pair.pc.client(&id).unwrap();
    for choice in [Some("primary"), None] {
        let path = &pair.mac.profile_path;
        let observed = selection::choices(path, &id).unwrap();
        selection::choose(path, &id, choice, &observed.revision).unwrap();
        pair.sync_mac().await.unwrap();
        pair.sync_pc().await.unwrap();
        let next = selection::choices(&pair.pc.profile_path, &id).unwrap();
        assert_eq!(next.default_id.as_deref(), choice);
        let clients = pair.pc.clients();
        let live = clients.session(&id).unwrap();
        assert!(Arc::ptr_eq(&original, &live.client));
        assert_eq!(live.profile_id.as_deref(), Some("primary"));
        assert_eq!(own_id(&live.client), user);
    }
    drop(original);
    let client = pair.pc.clients().remove(&id).unwrap();
    crate::state::close(client).await;
}

#[tokio::test(flavor = "multi_thread")]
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
        !rec.profile.recovery_grants.contains_key(tape_id.as_str()),
        "the Mac now signs in with its own enrolled device"
    );
    entered.close().await;
}

#[tokio::test(flavor = "multi_thread")]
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
        assert_eq!(roster::edits(&rec.profile).unwrap().len(), 1);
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
    assert!(roster::edits(&rec.profile).unwrap().is_empty() && pending(&pc));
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

#[tokio::test(flavor = "multi_thread")]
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

#[tokio::test(flavor = "multi_thread")]
async fn a_server_removed_on_the_mac_loses_its_saved_password_on_windows() {
    let relay = LoopbackRelay::new().await;
    let pair = Pair::on(&relay).await;
    let tape = offline_membership("tape.example");
    let tape_id = tape.server_id().unwrap();
    catalog::remember(&pair.mac.profile_path, tape).unwrap();
    pair.sync_mac().await.unwrap();
    pair.sync_pc().await.unwrap();
    // Windows enters both servers and remembers their passwords.
    let pc = &pair.pc;
    let relay_id = relay.address.id().unwrap();
    let address = ServerAddr::new("tape.example", 443).unwrap();
    pc.storage.save_last_server(&address).unwrap();
    let remember =
        |id| profile::server_password::remember(pc, "primary", id, "windows only", &pair.vault);
    let removed_item = remember(&tape_id).unwrap();
    let kept_item = remember(&relay_id).unwrap();

    // Leaving and joining again between two syncs is not a removal.
    let member = member_of(&pair.mac, &tape_id).unwrap();
    catalog::forget(&pair.mac.profile_path, &tape_id).unwrap();
    catalog::remember(&pair.mac.profile_path, member).unwrap();
    pair.sync_mac().await.unwrap();
    let synced = pair.sync_pc().await.unwrap();
    assert_eq!(synced.removed, []);
    forget_removed(pc, &synced.removed, pair.vault.clone()).await;
    assert!(pair.vault.read(&removed_item).is_ok());

    catalog::forget(&pair.mac.profile_path, &tape_id).unwrap();
    pair.sync_mac().await.unwrap();
    let synced = pair.sync_pc().await.unwrap();
    assert_eq!(synced.removed, std::slice::from_ref(&tape_id));
    forget_removed(pc, &synced.removed, pair.vault.clone()).await;

    assert!(
        !pc.storage
            .servers()
            .iter()
            .any(|s| s.id == tape_id.as_str())
    );
    assert!(pc.storage.password_item(&tape_id, "primary").is_none());
    assert!(pair.vault.read(&removed_item).is_err());
    assert_eq!(&**pair.vault.read(&kept_item).unwrap(), b"windows only");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_computer_offline_during_a_removal_joins_with_the_reissued_grant() {
    let relay = LoopbackRelay::new().await;
    let tape = LoopbackRelay::new().await;
    let tape_id = tape.address.id().unwrap();
    let pair = Pair::on(&relay).await;
    let invite = SignIn::WithUsername {
        username: "riska".into(),
        invite: tape.invite.clone(),
    };
    let joined = sign_in(&tape, &pair.pc, &pair.vault, invite).await;
    let member = own_id(&joined);
    joined.close().await;
    pair.sync_pc().await.unwrap();
    // The Mac receives the membership with the PC's grant, then goes offline.
    pair.sync_mac().await.unwrap();
    let pending_grant = |dev: &AppState| {
        record(&dev.profile_path)
            .unwrap()
            .unwrap()
            .profile
            .recovery_grants[tape_id.as_str()]
        .generation()
    };
    assert_eq!(pending_grant(&pair.mac), 0);

    // A lost computer read the same grant from the copy and enrolled a key.
    let lost = AppState::open(&pair.folder.join("lost")).unwrap();
    let pc = record(&pair.pc.profile_path).unwrap().unwrap();
    let roots = pair.vault.read(&pc.profile.key_id).unwrap();
    let user: ss_core::Id = member_of(&pair.pc, &tape_id)
        .unwrap()
        .user_id
        .parse()
        .unwrap();
    let kept = backup::sign_grant(&roots, &tape_id, &user.to_string(), 0).unwrap();
    let credentials = ss_client_core::profile::ProfileCredentials::new(
        roots[..32].try_into().unwrap(),
        &[9; 32],
        &tape_id,
        String::new(),
        String::new(),
    )
    .unwrap()
    .recovering(user, kept.to_wire());
    let probe = onboarding::probe(tape.target.clone(), lost.pins.clone())
        .await
        .unwrap();
    lost.pins
        .set(&tape_id, probe.fingerprint.try_into().unwrap())
        .unwrap();
    Client::connect_with_storage(
        tape.address.clone(),
        ss_client_core::Credentials::Profile(Box::new(credentials)),
        lost.pins.clone(),
        Arc::new(ProfileSession::new(lost.storage.clone())),
    )
    .await
    .unwrap()
    .close()
    .await;
    let devices = ss_server::auth::list_profile_devices(&tape.pool, "riska")
        .await
        .unwrap();
    ss_server::auth::revoke_profile_device(&tape.pool, "riska", devices.last().unwrap().id)
        .await
        .unwrap();

    // The PC signs in, learns the new generation and re-signs its grant.
    let online = sign_in(&tape, &pair.pc, &pair.vault, SignIn::SavedMembership).await;
    online.close().await;
    assert!(pending(&pair.pc), "the cancelled grant is rewritten");
    pair.sync_pc().await.unwrap();
    assert!(!pending(&pair.pc));

    // The Mac first tries its cancelled grant. The server refuses it, and the
    // Mac keeps the membership and the grant until the next sync.
    let credentials = profile::profile_credentials(
        &pair.mac.profile_path,
        &tape_id,
        SignIn::SavedMembership,
        &pair.vault,
    )
    .unwrap();
    let refused = Client::connect_with_storage(
        tape.address.clone(),
        credentials,
        pair.mac.pins.clone(),
        Arc::new(ProfileSession::new(pair.mac.storage.clone())),
    )
    .await;
    assert!(refused.is_err());
    assert!(member_of(&pair.mac, &tape_id).is_some());
    assert_eq!(pending_grant(&pair.mac), 0);

    // The Mac comes back, replaces its cancelled grant and enrolls.
    pair.sync_mac().await.unwrap();
    assert_eq!(pending_grant(&pair.mac), 1);
    let entered = sign_in(&tape, &pair.mac, &pair.vault, SignIn::SavedMembership).await;
    assert_eq!(own_id(&entered), member);
    entered.close().await;
    let rec = record(&pair.mac.profile_path).unwrap().unwrap();
    assert!(!rec.profile.recovery_grants.contains_key(tape_id.as_str()));
    assert_eq!(rec.profile.grant_generations[tape_id.as_str()], 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn removing_the_lost_mac_applies_now_and_on_an_unreachable_server_after_it_returns() {
    let relay = LoopbackRelay::new().await;
    let mut tape = LoopbackRelay::new().await;
    let tape_id = tape.address.id().unwrap();
    let relay_id = relay.address.id().unwrap();
    let pair = Pair::on(&relay).await;
    let invite = SignIn::WithUsername {
        username: "riska".into(),
        invite: tape.invite.clone(),
    };
    let joined = sign_in(&tape, &pair.pc, &pair.vault, invite).await;
    joined.close().await;
    pair.sync_pc().await.unwrap();
    pair.sync_mac().await.unwrap();
    // The Mac enrolls on Tape Loop and lists its key there too.
    let entered = sign_in(&tape, &pair.mac, &pair.vault, SignIn::SavedMembership).await;
    entered.close().await;
    pair.sync_mac().await.unwrap();
    pair.sync_pc().await.unwrap();
    let pc = record(&pair.pc.profile_path).unwrap().unwrap();
    let mac_id = selection::actor(
        &record(&pair.mac.profile_path)
            .unwrap()
            .unwrap()
            .profile
            .key_id,
    );
    let mac_entry = &pc.devices[&mac_id];
    assert!(mac_entry.keys.contains_key(tape_id.as_str()));
    assert!(mac_entry.keys.contains_key(relay_id.as_str()));
    assert_eq!(pc.devices.len(), 2);

    // Tape Loop is unreachable when the PC removes the Mac.
    tape.pause_https();
    devices::remove(&pair.pc, &pair.pc.profile_path, &mac_id)
        .await
        .unwrap();
    let pc = record(&pair.pc.profile_path).unwrap().unwrap();
    assert_eq!(
        pc.removing[&mac_id].keys().collect::<Vec<_>>(),
        [tape_id.as_str()],
        "the sync server applied it at once"
    );
    // The Mac can no longer read the sync copy, and the mark reaches it.
    assert!(pair.sync_mac().await.is_err());
    pair.sync_pc().await.unwrap();
    let mac_credentials = |vault: &MemoryVault| {
        profile::profile_credentials(
            &pair.mac.profile_path,
            &tape_id,
            SignIn::SavedMembership,
            vault,
        )
        .unwrap()
    };
    // Until Tape Loop applies the removal, the Mac still signs in there.
    tape.resume_https().await;
    let still = Client::connect_with_storage(
        tape.address.clone(),
        mac_credentials(&pair.vault),
        pair.mac.pins.clone(),
        Arc::new(ProfileSession::new(pair.mac.storage.clone())),
    )
    .await
    .unwrap();
    still.close().await;
    // A restart doesn't lose the queue; the next pass finishes it.
    let restarted = AppState::open(&pair.folder.join("pc")).unwrap();
    assert!(
        devices::retry_removals(&restarted, &restarted.profile_path)
            .await
            .unwrap()
    );
    let pc = record(&pair.pc.profile_path).unwrap().unwrap();
    assert!(pc.removing.is_empty());
    assert!(pc.backup_after_removal);
    assert!(pc.profile.grant_generations[tape_id.as_str()] >= 1);
    let refused = Client::connect_with_storage(
        tape.address.clone(),
        mac_credentials(&pair.vault),
        pair.mac.pins.clone(),
        Arc::new(ProfileSession::new(pair.mac.storage.clone())),
    )
    .await;
    assert!(refused.is_err(), "Tape Loop now refuses the Mac");
}

#[tokio::test(flavor = "multi_thread")]
async fn protected_relay_uses_live_member_grant_and_pauses_after_disconnect() {
    let world = LoopbackRelay::new().await;
    let pair = Pair::on(&world).await;
    let id = world.address.id().unwrap();
    let pc = &pair.pc;
    let client = sign_in(&world, pc, &pair.vault, SignIn::SavedMembership).await;
    let mut settings = client.server_settings().await.unwrap().settings;
    settings.registration_mode = "open".into();
    let probe = || onboarding::probe(world.target.clone(), pc.pins.clone());
    let mut settings = client
        .save_server_settings(&settings)
        .await
        .unwrap()
        .settings;
    let opened = probe().await.unwrap();
    assert_eq!(opened.registration_mode, "open");
    assert!(!opened.server_password_required);
    settings.server_password_required = true;
    settings.server_password = Some("local test only".into());
    client.save_server_settings(&settings).await.unwrap();
    assert!(probe().await.unwrap().server_password_required);
    pc.clients().insert(client).unwrap();

    let profile = record(&pc.profile_path).unwrap().unwrap().profile;
    let (_, key) = &pair.relay[1];
    let live = relay_session(pc, &profile, &id).unwrap().unwrap();
    assert!(live.read(key).await.unwrap().is_some());

    let client = pc.clients().remove(&id).unwrap();
    crate::state::close(client).await;
    let saved = relay_session(pc, &profile, &id).unwrap().unwrap();
    let rejected = saved.read(key).await.err().expect("requires a live grant");
    assert_eq!(relay_failure(rejected).code, "relay_sign_in");
}

#[tokio::test(flavor = "multi_thread")]
async fn photo_updates_follow_linked_profiles_and_do_not_overwrite_a_newer_removal() {
    use crate::profile::photos::{Action, apply, deliver};
    let world = LoopbackRelay::new().await;
    let pair = Pair::on(&world).await;
    let id = world.address.id().unwrap();
    let left = &pair.mac;
    let right = &pair.pc;
    let photo = Some(profile::tests::sample_photo());

    let mut local = record(&left.profile_path).unwrap().unwrap();
    local.profile.photo.clone_from(&photo);
    assert!(
        deliver(left, "primary", &local, None)
            .await
            .unwrap()
            .is_empty()
    );
    apply(&mut local, photo.clone(), Some(Action::KeepPrivate)).unwrap();
    apply(&mut local, photo.clone(), None).unwrap();
    catalog::persist(&left.profile_path, &local).unwrap();
    pair.sync_mac().await.unwrap();
    pair.sync_pc().await.unwrap();
    assert!(
        catalog::snapshot(&right.profile_path)
            .unwrap()
            .photo
            .is_none()
    );

    apply(&mut local, photo.clone(), Some(Action::Publish)).unwrap();
    catalog::persist(&left.profile_path, &local).unwrap();
    assert_eq!(
        deliver(left, "primary", &local, None).await.unwrap()[0].status,
        "offline"
    );
    pair.sync_mac().await.unwrap();
    pair.sync_pc().await.unwrap();
    let mut synced = record(&right.profile_path).unwrap().unwrap();
    assert_eq!(synced.profile.photo, photo);
    assert_eq!(synced.photo_revision, local.photo_revision);

    let connect = async |dev: &AppState| {
        let client = sign_in(&world, dev, &pair.vault, SignIn::SavedMembership).await;
        dev.clients()
            .insert_session(client, Some("primary".into()), None)
            .unwrap();
    };
    connect(left).await;
    connect(right).await;
    let other = selection::paths(&left.profile_path).unwrap()[0]
        .1
        .parent()
        .unwrap()
        .join("profile-slots");
    let second_slot = ss_core::Id::generate().to_string();
    std::fs::create_dir_all(other.join(&second_slot)).unwrap();
    assert_eq!(
        deliver(left, &second_slot, &local, None).await.unwrap()[0].status,
        "offline"
    );
    assert_eq!(
        deliver(left, "primary", &local, None).await.unwrap()[0].status,
        "updated"
    );
    let http = right
        .client(&id)
        .unwrap()
        .attachment_session()
        .await
        .unwrap();
    assert_eq!(
        Some(http.photo_revision().await.unwrap()),
        local.photo_revision
    );
    apply(&mut synced, None, Some(Action::Remove)).unwrap();
    catalog::persist(&right.profile_path, &synced).unwrap();
    assert_eq!(
        deliver(right, "primary", &synced, None).await.unwrap()[0].status,
        "updated"
    );
    assert_eq!(
        deliver(left, "primary", &local, None).await.unwrap()[0].status,
        "failed"
    );
    pair.sync_pc().await.unwrap();
    pair.sync_mac().await.unwrap();
    let removed = catalog::snapshot(&left.profile_path).unwrap();
    assert_eq!(removed.photo_revision, synced.photo_revision);
    assert!(removed.photo.is_none());
}
