//! Exchange this profile's choices and membership history. Preserve the remote
//! appearance. Conditional writes, a short retry and the next poll handle
//! racing writers. Local edits are recorded in the profile file before any
//! request, so a failed or interrupted sync resumes after a restart.
use super::{
    ApiError, AppState, Path, RelayKey, ServerId, api_error, catalog, chosen, parse_server_id,
    record, storage_error, unavailable, unlock_relay_key, vault, verified_copy,
};
use crate::{
    profile::{Vault, backup, roster, selection},
    state::lock,
};
use ss_client_core::{ServerAddr, profile_sync::RelayAccess};
use ss_net::pins::PinStore;
use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
use tauri::{Emitter, Manager};

/// Whether the last background sync of the primary profile reached its
/// server, and whether changes are still pending. Kept apart from each
/// community's connection state.
#[derive(Default)]
pub(crate) struct ProfileSync {
    nudge: tokio::sync::Notify,
    last: Mutex<Option<(bool, bool)>>,
    // The credential store refused to sign a grant.
    locked: AtomicBool,
}
impl ProfileSync {
    /// Sync soon after a local membership change instead of at the next poll.
    /// The change followed an unlock, so signing may be retried.
    pub(crate) fn nudge(&self) {
        self.locked.store(false, Ordering::Relaxed);
        self.nudge.notify_one();
    }
    pub(crate) fn reached(&self) -> Option<bool> {
        lock(&self.last).map(|(reached, _)| reached)
    }
    // Whether the status shown to the user changed.
    fn attempted(&self, reached: bool, pending: bool) -> bool {
        lock(&self.last).replace((reached, pending)) != Some((reached, pending))
    }
}

/// What a sync changed on this device.
#[derive(Debug, Default)]
pub(crate) struct Synced {
    /// The sync server holds this device's history.
    pub reached: bool,
    pub changed: bool,
    /// Memberships another device removed.
    pub removed: Vec<ServerId>,
}

// A join carries this device's grant once the server has enrolled it, so this
// reads the device root only for such joins. If the credential store refuses,
// the edits stay pending without asking again until the next local change.
async fn stage(
    state: &AppState,
    path: &Path,
    vault: impl Vault + Send + 'static,
) -> Result<(), ApiError> {
    let _write = state.operations.lock().await;
    let path = path.to_owned();
    let locked = state.profile_sync.locked.load(Ordering::Relaxed);
    let refused = tokio::task::spawn_blocking(move || {
        let mut rec = record(&path)?.ok_or_else(catalog::missing)?;
        let edits = roster::edits(&rec)?;
        let enrolled = |id: &ServerId| !rec.recovery_grants.contains_key(id.as_str());
        let signs = edits.iter().any(|(id, m)| m.is_some() && enrolled(id));
        if edits.is_empty() || (signs && locked) {
            return Ok(false);
        }
        let Ok(roots) = signs.then(|| vault.read(&rec.key_id)).transpose() else {
            return Ok(true);
        };
        let mut grants = BTreeMap::new();
        for (id, member) in &edits {
            if let (Some(member), Some(roots)) = (member, &roots)
                && enrolled(id)
            {
                grants.insert(id.clone(), backup::Grant::sign(roots, id, &member.user_id)?);
            }
        }
        roster::stage(&mut rec, |id, _| Ok(grants.remove(id)))?;
        catalog::persist(&path, &rec)?;
        Ok::<_, ApiError>(false)
    })
    .await
    .map_err(storage_error)??;
    if refused {
        state.profile_sync.locked.store(true, Ordering::Relaxed);
    }
    Ok(())
}

async fn exchange(
    path: &Path,
    access: &RelayAccess,
    key: &RelayKey,
) -> Result<(selection::Preferences, roster::Roster), ApiError> {
    let mut attempt = 0;
    loop {
        let mut copy = access
            .read(key)
            .await
            .map_err(api_error)?
            .ok_or_else(unavailable)?;
        let mut remote = verified_copy(key, &mut copy.ciphertext)?;
        let local = catalog::snapshot(path)?;
        let mut preferences = local.preferences;
        selection::merge(&mut preferences, &remote.preferences)?;
        // The copy keeps grants this device has already moved out of its history.
        let mut members = remote.roster.clone();
        roster::merge(&mut members, &local.roster);
        roster::validate(&members)?;
        if remote.preferences == preferences && remote.roster == members {
            return Ok((preferences, members));
        }
        remote.preferences = preferences.clone();
        if !members.is_empty() {
            // Readers without the history still find the current list.
            remote.memberships = roster::memberships(&members);
        }
        remote.roster = members.clone();
        let ciphertext = key
            .seal(&serde_json::to_vec(&remote).map_err(storage_error)?)
            .map_err(api_error)?;
        match access.write(key, Some(&copy.etag), ciphertext).await {
            Ok(()) => return Ok((preferences, members)),
            // Another device wrote first. Merge its copy as well.
            Err(_) if attempt < 2 => attempt += 1,
            Err(error) => return Err(api_error(error)),
        }
    }
}

async fn reconcile(
    state: &AppState,
    path: &Path,
    access: &RelayAccess,
    key: &RelayKey,
    vault: impl Vault + Send + 'static,
) -> Result<Synced, ApiError> {
    stage(state, path, vault).await?;
    let (merged, members) = exchange(path, access, key).await?;
    let _write = state.operations.lock().await;
    let mut rec = record(path)?.ok_or_else(catalog::missing)?;
    let (previous, listed, synced) = (
        rec.roster.clone(),
        rec.memberships.clone(),
        rec.synced.clone(),
    );
    let removed = roster::apply(&mut rec, &members)?;
    let joined = rec.memberships != listed;
    if joined || rec.roster != previous || rec.synced != synced {
        catalog::persist(path, &rec)?;
    }
    let before = selection::effective(path, &rec)?;
    let mut after = before.clone();
    selection::merge(&mut after, &merged)?;
    if before != after {
        selection::receive(path, &after)?;
    }
    Ok(Synced {
        reached: true,
        changed: joined || before != after,
        removed,
    })
}

type CachedKeys = BTreeMap<(String, ServerId), Option<Arc<RelayKey>>>;
#[derive(Default)]
pub(crate) struct RelayKeys(Mutex<CachedKeys>);
impl RelayKeys {
    pub(crate) fn remember(&self, profile: String, id: ServerId, key: RelayKey) {
        lock(&self.0).insert((profile, id), Some(Arc::new(key)));
    }
    async fn get(&self, profile: String, id: ServerId) -> Result<Option<Arc<RelayKey>>, ApiError> {
        let cache_id = (profile.clone(), id.clone());
        if let Some(cached) = lock(&self.0).get(&cache_id).cloned() {
            return Ok(cached);
        }
        let unlocked = unlock_relay_key(profile, id, vault::System).await;
        let mut cache = lock(&self.0);
        if let Some(Some(key)) = cache.get(&cache_id) {
            return Ok(Some(key.clone()));
        }
        match unlocked {
            Ok(key) => {
                let key = Arc::new(key);
                cache.insert(cache_id, Some(key.clone()));
                Ok(Some(key))
            }
            Err(err) => {
                cache.insert(cache_id, None);
                Err(err)
            }
        }
    }
}

async fn sync_slot(state: &AppState, path: &Path) -> Result<Synced, ApiError> {
    let unavailable = || Ok(Synced::default());
    let Some(rec) = record(path)? else {
        return unavailable();
    };
    let Some(relay) = chosen(path, &rec.key_id)? else {
        return unavailable();
    };
    let id = parse_server_id(&relay.id)?;
    let Some(member) = rec
        .memberships
        .iter()
        .find(|m| m.server_id().ok().as_ref() == Some(&id))
    else {
        return unavailable();
    };
    let Some(token) = state
        .storage
        .profile_session(&id, &rec.key_id, &member.user_id)
    else {
        return unavailable();
    };
    let Some(policy) = state.pins.policy(&id).map_err(storage_error)? else {
        return unavailable();
    };
    let Some(key) = state.relay_keys.get(rec.key_id, id).await? else {
        return unavailable();
    };
    let address = ServerAddr {
        host: member.host.clone(),
        port: member.port,
        https_port: member.https_port,
    };
    let access = RelayAccess::new(&address, policy, token).map_err(api_error)?;
    reconcile(state, path, &access, &key, vault::System).await
}

pub(crate) async fn watch(app: tauri::AppHandle) {
    loop {
        let state = app.state::<AppState>();
        let mut reached = false;
        if let Ok(slots) = selection::paths(&state.profile_path) {
            for (slot, path) in slots {
                let result = sync_slot(&state, &path).await;
                if slot == "primary" {
                    reached = result.as_ref().is_ok_and(|s| s.reached);
                }
                let Ok(synced) = result else { continue };
                for id in &synced.removed {
                    let _ = crate::onboarding::forget_removed_server(&state, id).await;
                }
                if synced.changed || !synced.removed.is_empty() {
                    let _ = app.emit("ss://profile-defaults", ());
                }
            }
        }
        let pending = record(&state.profile_path)
            .ok()
            .flatten()
            .is_some_and(|rec| roster::pending(&rec).unwrap_or(true));
        if state.profile_sync.attempted(reached, pending) {
            let _ = app.emit("ss://profile-sync", ());
        }
        tokio::select! {
            () = tokio::time::sleep(std::time::Duration::from_secs(15)) => {}
            () = state.profile_sync.nudge.notified() => {}
        }
    }
}

#[cfg(test)]
mod membership_tests;

#[cfg(test)]
mod tests {
    use super::{
        super::{Choice, candidate, onboarding, prepare_copy, read_membership_root, save_choice},
        *,
    };
    use crate::{
        persistence::ProfileSession,
        profile::{self, backup, loopback_relay::LoopbackRelay, tests::MemoryVault},
    };
    use ss_client_core::{Client, storage::Storage};

    /// Pair the Mac and PC on `world`, which becomes their sync server.
    pub(super) async fn pair_on_relay(
        world: &LoopbackRelay,
        mac: &AppState,
        pc: &AppState,
        vault: &MemoryVault,
    ) -> Vec<(RelayAccess, RelayKey)> {
        let id = world.address.id().unwrap();
        let mut endpoints = Vec::new();
        for (index, dev) in [mac, pc].into_iter().enumerate() {
            let probe = onboarding::probe(world.target.clone(), dev.pins.clone())
                .await
                .unwrap();
            dev.pins
                .set(&id, probe.fingerprint.try_into().unwrap())
                .unwrap();
            let mode = if index == 0 {
                profile::SignIn::WithUsername {
                    username: "riska".into(),
                    invite: world.invite.clone(),
                }
            } else {
                profile::SignIn::SavedMembership
            };
            let credentials =
                profile::profile_credentials(&dev.profile_path, &id, mode, vault).unwrap();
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
            let member = catalog::memberships(&dev.profile_path).unwrap().remove(0);
            let owner = record(&dev.profile_path).unwrap().unwrap().key_id;
            session.bind(&id, &owner, &member.user_id).unwrap();
            assert!(dev.storage.session(&id).unwrap().is_none());
            let rec = record(&dev.profile_path).unwrap().unwrap();
            let key = RelayKey::new(
                &read_membership_root(&rec.key_id, vault).unwrap(),
                id.clone(),
            )
            .unwrap();
            if index == 0 {
                let mut settings = client.server_settings().await.unwrap().settings;
                settings.profile_sync = Some(true);
                client.save_server_settings(&settings).await.unwrap();
                prepare_copy(
                    &client,
                    &key,
                    &catalog::snapshot(&dev.profile_path).unwrap(),
                    None,
                )
                .await
                .unwrap();
                let relay = candidate(member.clone(), id.clone(), dev.pins.clone())
                    .await
                    .unwrap()
                    .unwrap();
                save_choice(
                    &dev.profile_path,
                    &Choice {
                        key_id: rec.key_id,
                        server: relay,
                    },
                )
                .unwrap();
                backup::install_transfer(
                    &pc.profile_path,
                    &backup::transfer(&mac.profile_path, vault).unwrap(),
                    vault,
                )
                .unwrap();
            } else {
                assert_eq!(
                    chosen(&dev.profile_path, &rec.key_id).unwrap().unwrap().id,
                    id.as_str()
                );
            }
            let token = dev
                .storage
                .profile_session(&id, &owner, &member.user_id)
                .unwrap();
            endpoints.push((
                RelayAccess::new(&world.address, member.trust, token).unwrap(),
                key,
            ));
            client.close().await;
        }
        endpoints
    }
    #[tokio::test]
    async fn paired_devices_exchange_choices_over_https_without_an_active_chat() {
        let world = LoopbackRelay::new().await;
        let folder = tempfile::tempdir().unwrap();
        let mac = AppState::open(&folder.path().join("mac")).unwrap();
        let pc = AppState::open(&folder.path().join("pc")).unwrap();
        let id = world.address.id().unwrap();
        let vault = MemoryVault::default();
        profile::create(&mac.profile_path, "Tommy", &vault).unwrap();
        let endpoints = pair_on_relay(&world, &mac, &pc, &vault).await;
        let set = |dev: &AppState, selected: Option<&str>| {
            let view = selection::choices(&dev.profile_path, &id).unwrap();
            selection::choose(&dev.profile_path, &id, selected, &view.revision).unwrap();
        };
        set(&mac, Some("primary"));
        let (left, left_key) = &endpoints[0];
        let (right, right_key) = &endpoints[1];
        reconcile(&mac, &mac.profile_path, left, left_key, vault.clone())
            .await
            .unwrap();
        assert!(
            reconcile(&pc, &pc.profile_path, right, right_key, vault.clone())
                .await
                .unwrap()
                .changed
        );
        assert_eq!(
            selection::choices(&pc.profile_path, &id)
                .unwrap()
                .default_id
                .as_deref(),
            Some("primary")
        );
        set(&mac, Some("primary"));
        set(&pc, None);
        reconcile(&pc, &pc.profile_path, right, right_key, vault.clone())
            .await
            .unwrap();
        reconcile(&mac, &mac.profile_path, left, left_key, vault.clone())
            .await
            .unwrap();
        reconcile(&pc, &pc.profile_path, right, right_key, vault.clone())
            .await
            .unwrap();
        assert!(selection::choices(&pc.profile_path, &id).unwrap().conflict);
        set(&pc, None);
        reconcile(&pc, &pc.profile_path, right, right_key, vault.clone())
            .await
            .unwrap();
        reconcile(&mac, &mac.profile_path, left, left_key, vault.clone())
            .await
            .unwrap();
        let result = selection::choices(&mac.profile_path, &id).unwrap();
        assert!(!result.conflict && result.default_id.is_none());
        assert!(mac.client(&id).is_none() && pc.client(&id).is_none());
    }
}
