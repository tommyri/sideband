//! Exchange only this profile's choices. Preserve all other fields of the
//! remote snapshot. Conditional writes and the next poll handle racing writers.
use super::{
    ApiError, AppState, Path, RelayKey, ServerId, api_error, catalog, chosen, parse_server_id,
    record, storage_error, unavailable, unlock_relay_key, vault, verified_copy,
};
use crate::profile::selection;
use crate::state::lock;
use ss_client_core::{ServerAddr, profile_sync::RelayAccess};
use ss_net::pins::PinStore;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};
use tauri::{Emitter, Manager};

async fn reconcile(
    state: &AppState,
    path: &Path,
    access: &RelayAccess,
    key: &RelayKey,
) -> Result<bool, ApiError> {
    let mut copy = access
        .read(key)
        .await
        .map_err(api_error)?
        .ok_or_else(unavailable)?;
    let mut remote = verified_copy(key, &mut copy.ciphertext)?;
    let local = catalog::snapshot(path)?;
    let mut merged = local.preferences;
    selection::merge(&mut merged, &remote.preferences)?;
    if remote.preferences != merged {
        remote.preferences = merged.clone();
        let ciphertext = key
            .seal(&serde_json::to_vec(&remote).map_err(storage_error)?)
            .map_err(api_error)?;
        access
            .write(key, Some(&copy.etag), ciphertext)
            .await
            .map_err(api_error)?;
    }
    let _write = state.operations.lock().await;
    let rec = record(path)?.ok_or_else(catalog::missing)?;
    let before = selection::effective(path, &rec)?;
    let mut after = before.clone();
    selection::merge(&mut after, &merged)?;
    if before != after {
        selection::receive(path, &after)?;
    }
    Ok(before != after)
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

async fn sync_slot(state: &AppState, path: &Path) -> Result<bool, ApiError> {
    let Some(rec) = record(path)? else {
        return Ok(false);
    };
    let Some(relay) = chosen(path, &rec.key_id)? else {
        return Ok(false);
    };
    let id = parse_server_id(&relay.id)?;
    let Some(member) = rec
        .memberships
        .iter()
        .find(|m| m.server_id().ok().as_ref() == Some(&id))
    else {
        return Ok(false);
    };
    let Some(token) = state
        .storage
        .profile_session(&id, &rec.key_id, &member.user_id)
    else {
        return Ok(false);
    };
    let Some(policy) = state.pins.policy(&id).map_err(storage_error)? else {
        return Ok(false);
    };
    let Some(key) = state.relay_keys.get(rec.key_id, id).await? else {
        return Ok(false);
    };
    let address = ServerAddr {
        host: member.host.clone(),
        port: member.port,
        https_port: member.https_port,
    };
    let access = RelayAccess::new(&address, policy, token).map_err(api_error)?;
    reconcile(state, path, &access, &key).await
}

pub(crate) async fn watch(app: tauri::AppHandle) {
    loop {
        let state = app.state::<AppState>();
        if let Ok(slots) = selection::paths(&state.profile_path) {
            for (_, path) in slots {
                if matches!(sync_slot(&state, &path).await, Ok(true)) {
                    let _ = app.emit("ss://profile-defaults", ());
                }
            }
        }
        tokio::time::sleep(std::time::Duration::from_secs(15)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        Choice, candidate, onboarding, prepare_copy, read_membership_root, save_choice,
    };
    use super::*;
    use crate::{
        persistence::ProfileSession,
        profile::{self, backup, loopback_relay::LoopbackRelay, tests::MemoryVault},
    };
    use ss_client_core::Client;
    use ss_client_core::storage::Storage;

    async fn pair_on_relay(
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
        reconcile(&mac, &mac.profile_path, left, left_key)
            .await
            .unwrap();
        assert!(
            reconcile(&pc, &pc.profile_path, right, right_key)
                .await
                .unwrap()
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
        reconcile(&pc, &pc.profile_path, right, right_key)
            .await
            .unwrap();
        reconcile(&mac, &mac.profile_path, left, left_key)
            .await
            .unwrap();
        reconcile(&pc, &pc.profile_path, right, right_key)
            .await
            .unwrap();
        assert!(selection::choices(&pc.profile_path, &id).unwrap().conflict);
        set(&pc, None);
        reconcile(&pc, &pc.profile_path, right, right_key)
            .await
            .unwrap();
        reconcile(&mac, &mac.profile_path, left, left_key)
            .await
            .unwrap();
        let result = selection::choices(&mac.profile_path, &id).unwrap();
        assert!(!result.conflict && result.default_id.is_none());
        assert!(mac.client(&id).is_none() && pc.client(&id).is_none());
    }
}
