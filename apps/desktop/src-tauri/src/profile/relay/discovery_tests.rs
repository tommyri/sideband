use super::*;
use crate::profile::{self, loopback_relay::LoopbackRelay, tests::MemoryVault};
use ss_net::pins::PinStore;
use std::sync::{
    Mutex,
    atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
};
use zeroize::Zeroizing;

#[derive(Default)]
struct TestKeys {
    store: Mutex<MemoryVault>,
    reads: AtomicUsize,
    deny: AtomicBool,
}

impl Vault for Arc<TestKeys> {
    fn read(&self, id: &str) -> Result<Zeroizing<Vec<u8>>, ApiError> {
        self.reads.fetch_add(1, SeqCst);
        if self.deny.load(SeqCst) {
            return Err(profile::locked());
        }
        self.store.lock().unwrap().read(id)
    }

    fn put(&self, id: &str, secret: &[u8]) -> Result<(), ApiError> {
        self.store.lock().unwrap().put(id, secret)
    }

    fn remove(&self, id: &str) -> Result<(), ApiError> {
        self.store.lock().unwrap().remove(id)
    }
}

async fn enroll(state: &AppState, keys: &Arc<TestKeys>, relay: &LoopbackRelay) {
    let id = relay.address.id().unwrap();
    let probe = onboarding::probe(relay.target.clone(), state.pins.clone())
        .await
        .unwrap();
    state
        .pins
        .set(&id, probe.fingerprint.try_into().unwrap())
        .unwrap();
    let credentials = profile::profile_credentials(
        &state.profile_path,
        &id,
        profile::SignIn::WithUsername {
            username: "sam".into(),
            invite: relay.invite.clone(),
        },
        keys,
    )
    .unwrap();
    let client = Client::connect_with_storage(
        relay.address.clone(),
        credentials,
        state.pins.clone(),
        state.storage.clone(),
    )
    .await
    .unwrap();
    let mut settings = client.server_settings().await.unwrap().settings;
    settings.profile_sync = true;
    client.save_server_settings(&settings).await.unwrap();
    catalog::remember_at(&state.profile_path, &client)
        .await
        .unwrap();
    state.clients().insert(client).unwrap();
}

#[tokio::test]
async fn browsing_needs_only_metadata_and_each_explicit_action_unlocks_once() {
    let dir = tempfile::tempdir().unwrap();
    let state = AppState::open(dir.path()).unwrap();
    let keys = Arc::new(TestKeys::default());
    assert_eq!(
        discover(&state, "primary").await.unwrap().available,
        Vec::new()
    );
    profile::create(&state.profile_path, "Sam", &keys).unwrap();
    assert_eq!(
        discover(&state, "primary").await.unwrap().available,
        Vec::new()
    );

    assert_eq!(keys.reads.load(SeqCst), 0);

    let relay = LoopbackRelay::new().await;
    let id = relay.address.id().unwrap();
    enroll(&state, &keys, &relay).await;
    keys.deny.store(true, SeqCst);
    keys.reads.store(0, SeqCst);
    for _ in 0..2 {
        let list = discover(&state, "primary").await.unwrap();
        assert_eq!(list.available.len(), 1);
        assert_eq!(list.available[0].id, id.as_str());
        assert!(list.chosen.is_none());
    }
    assert_eq!(keys.reads.load(SeqCst), 0);
    assert_eq!(
        save_copy(&state, &state.profile_path, id.clone(), false, keys.clone())
            .await
            .unwrap_err()
            .code,
        "profile_locked"
    );
    assert_eq!(keys.reads.load(SeqCst), 1);
    assert!(discover(&state, "primary").await.unwrap().chosen.is_none());
    keys.deny.store(false, SeqCst);
    save_copy(&state, &state.profile_path, id.clone(), false, keys.clone())
        .await
        .unwrap();
    assert_eq!(keys.reads.load(SeqCst), 2);
    keys.deny.store(true, SeqCst);
    assert_eq!(
        discover(&state, "primary")
            .await
            .unwrap()
            .chosen
            .unwrap()
            .id,
        id.as_str()
    );
    assert_eq!(
        verify_copy(&state, &state.profile_path, keys.clone())
            .await
            .unwrap_err()
            .code,
        "profile_locked"
    );
    assert_eq!(keys.reads.load(SeqCst), 3);
    keys.deny.store(false, SeqCst);
    verify_copy(&state, &state.profile_path, keys.clone())
        .await
        .unwrap();
    assert_eq!(keys.reads.load(SeqCst), 4);

    check_other_accounts(&state, &keys, id).await;
}

async fn check_other_accounts(state: &AppState, keys: &Arc<TestKeys>, id: ServerId) {
    // A catalog entry alone does not authorize the active account.
    let mut record = profile::record(&state.profile_path).unwrap().unwrap();
    let owner_id = std::mem::replace(
        &mut record.profile.memberships[0].user_id,
        ss_core::Id::generate().to_string(),
    );
    catalog::persist(&state.profile_path, &record).unwrap();
    assert_eq!(
        discover(state, "primary").await.unwrap().available,
        Vec::new()
    );
    assert_eq!(
        save_copy(
            state,
            &state.profile_path,
            id.clone(),
            true,
            Arc::clone(keys)
        )
        .await
        .unwrap_err()
        .code,
        "relay_unavailable"
    );
    assert_eq!(
        verify_copy(state, &state.profile_path, Arc::clone(keys))
            .await
            .unwrap_err()
            .code,
        "relay_unavailable"
    );
    let client = state.clients().remove(&id).unwrap();
    crate::state::close(client).await;
    record.profile.memberships[0].user_id = owner_id;
    catalog::persist(&state.profile_path, &record).unwrap();
    let list = discover(state, "primary").await.unwrap();
    assert_eq!(list.available, Vec::new());
    assert_eq!(list.unchecked, 1);
    assert_eq!(list.chosen.unwrap().id, id.as_str());
    assert_eq!(
        save_copy(state, &state.profile_path, id, true, Arc::clone(keys))
            .await
            .unwrap_err()
            .code,
        "relay_unavailable"
    );
    assert_eq!(
        verify_copy(state, &state.profile_path, Arc::clone(keys))
            .await
            .unwrap_err()
            .code,
        "relay_unavailable"
    );
    assert_eq!(keys.reads.load(SeqCst), 4);
}

#[tokio::test]
async fn a_stored_copy_requires_a_separate_fresh_review_and_the_correct_profile() {
    use super::removal::{remove, stored_copy};
    let dir = tempfile::tempdir().unwrap();
    let state = AppState::open(dir.path()).unwrap();
    let path = &state.profile_path;
    let keys = Arc::new(TestKeys::default());
    profile::create(path, "Sam", &keys).unwrap();
    let relay = LoopbackRelay::new().await;
    let id = relay.address.id().unwrap();
    enroll(&state, &keys, &relay).await;
    save_copy(&state, path, id.clone(), false, keys.clone())
        .await
        .unwrap();
    assert!(
        stored_copy(&state, path, id.clone(), None, keys.clone())
            .await
            .is_err()
    );
    remove(&state, path, id.as_str(), None, keys.clone())
        .await
        .unwrap();
    let late_save = save_copy(&state, path, id.clone(), true, keys.clone()).await;
    assert_eq!(late_save.unwrap_err().code, "relay_changed");
    let tag = stored_copy(&state, path, id.clone(), None, keys.clone())
        .await
        .unwrap()
        .unwrap();
    let slot = ss_core::Id::generate().to_string();
    let other = dir.path().join("profile-slots").join(&slot);
    std::fs::create_dir_all(&other).unwrap();
    let other = other.join("profile.json");
    profile::create(&other, "Alex", &keys).unwrap();
    assert_eq!(discover(&state, &slot).await.unwrap().stored, Vec::new());
    assert!(
        stored_copy(&state, &other, id.clone(), Some(&tag), keys.clone())
            .await
            .is_err()
    );
    let key = unlock_relay_key(
        record(path).unwrap().unwrap().profile.key_id,
        id.clone(),
        keys.clone(),
    )
    .await
    .unwrap();
    let access = state.client(&id).unwrap().relay_access().unwrap();
    let copy = catalog::snapshot(path).unwrap();
    access
        .write(
            &key,
            Some(&tag),
            key.seal(&serde_json::to_vec(&copy).unwrap()).unwrap(),
        )
        .await
        .unwrap();
    assert!(
        stored_copy(&state, path, id.clone(), Some(&tag), keys.clone())
            .await
            .is_err()
    );
    let latest = stored_copy(&state, path, id.clone(), None, keys.clone())
        .await
        .unwrap()
        .unwrap();
    stored_copy(&state, path, id.clone(), Some(&latest), keys.clone())
        .await
        .unwrap();
    assert!(access.read(&key).await.unwrap().is_none());
    let stopped = discover(&state, "primary").await.unwrap();
    assert_eq!(stopped.stored, Vec::new());
    assert!(stopped.stopped);
    assert_eq!(catalog::snapshot(path).unwrap(), copy);
}
