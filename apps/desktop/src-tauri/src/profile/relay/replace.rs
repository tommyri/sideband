//! Replace a sync server without contacting it.
//!
//! The new server first receives a merged copy that names the new set. Sideband
//! reads that copy back and checks that it opens, covers this device's history
//! and names the new set. Only then does the local choice change, in one atomic
//! file write. An interrupted replacement leaves the old pair in place. Trying
//! again merges whatever the new server already holds.
use super::{
    ApiError, AppState, Path, RelayKey, RelaySet, ServerId, State, api_error, candidate, catalog,
    connected_member, parse_server_id, preferences, record, selected_membership, servers,
    storage_error, unavailable, unlock_relay_key, vault, verified_copy,
};
use crate::profile::{Vault, roster};
use ss_client_core::profile_sync::RelayAccess;

#[tauri::command]
pub async fn replace_sync_server(
    state: State<'_, AppState>,
    profile_id: Option<String>,
    replaced: String,
    server_id: String,
) -> Result<(), ApiError> {
    replace(
        &state,
        &super::profile_path(&state, profile_id.as_deref())?,
        &replaced,
        parse_server_id(&server_id)?,
        vault::System,
    )
    .await
}

fn not_confirmed(new: &str, old: &str) -> ApiError {
    ApiError::new(
        "relay_not_confirmed",
        format!(
            "{new} didn’t confirm a current copy. {old} is still one of your sync servers. Try again."
        ),
    )
}

fn changed_elsewhere() -> ApiError {
    ApiError::new(
        "relay_chosen",
        "Your sync servers changed on another device. Check again.",
    )
}

pub(super) async fn replace(
    state: &AppState,
    selected: &Path,
    replaced: &str,
    id: ServerId,
    vault: impl Vault + Clone + Send + 'static,
) -> Result<(), ApiError> {
    let _selection = state.relay_selection.lock().await;
    let path = selected.to_owned();
    let (profile, key_id, choice) = tokio::task::spawn_blocking(move || {
        let rec = record(&path)?.ok_or_else(catalog::missing)?;
        let choice = servers::load(&path, &rec.profile.key_id)?.ok_or_else(unavailable)?;
        Ok::<_, ApiError>((catalog::snapshot(&path)?, rec.profile.key_id, choice))
    })
    .await
    .map_err(storage_error)??;
    let Some(old) = choice.servers().into_iter().find(|s| s.id == replaced) else {
        return Err(ApiError::new(
            "relay_not_chosen",
            "That server is no longer one of your sync servers.",
        ));
    };
    if choice.contains(id.as_str()) {
        return Err(ApiError::new(
            "relay_in_use",
            "This server is already one of your sync servers.",
        ));
    }
    let member = selected_membership(&profile, &id)?;
    let client = connected_member(state, &id, &member).ok_or_else(unavailable)?;
    let server = candidate(member, id.clone(), state.pins.clone())
        .await?
        .ok_or_else(unavailable)?;
    let key = unlock_relay_key(key_id.clone(), id.clone(), vault.clone()).await?;
    if !client.relay_eligible(&key).await.map_err(api_error)? {
        return Err(ApiError::new(
            "relay_ineligible",
            "This account cannot store a profile here. Link your server account or choose another server.",
        ));
    }
    let access = client.relay_access().map_err(api_error)?;
    let servers = choice
        .servers()
        .into_iter()
        .map(|s| if s.id == old.id { server.clone() } else { s })
        .collect();
    let path = selected.to_owned();
    let set = seed(
        state,
        &path,
        &access,
        &key,
        choice.edited(&key_id, servers),
        vault,
    )
    .await?;
    let covered = confirm(&path, &access, &key, &set)
        .await
        .map_err(|_| not_confirmed(&server.name, &old.name))?;
    let _write = state.profile_writes.lock().await;
    commit(&path, &choice.set(), set, &server.id, &covered)?;
    state.relay_keys.remember(key_id, id, key);
    state.profile_sync.nudge();
    Ok(())
}

/// Give the new relay a merged copy that names `set`, ranked above any set it
/// already holds. Returns the set written.
pub(super) async fn seed(
    state: &AppState,
    path: &Path,
    access: &RelayAccess,
    key: &RelayKey,
    mut set: RelaySet,
    vault: impl Vault + Send + 'static,
) -> Result<RelaySet, ApiError> {
    let owner = record(path)?.ok_or_else(catalog::missing)?.profile.key_id;
    if let Some(mut copy) = access.read(key).await.map_err(preferences::relay_failure)? {
        set.raise_above(verified_copy(key, &mut copy.ciphertext)?.relays.as_ref());
    }
    preferences::stage(state, path, vault).await?;
    preferences::exchange(path, access, key, Some(&set), &owner).await?;
    Ok(set)
}

/// Read the new relay's copy back. It must open, name `set` and hold every
/// change this device holds. Returns the history it was checked against.
pub(super) async fn confirm(
    path: &Path,
    access: &RelayAccess,
    key: &RelayKey,
    set: &RelaySet,
) -> Result<roster::Roster, ApiError> {
    let mut copy = access
        .read(key)
        .await
        .map_err(preferences::relay_failure)?
        .ok_or_else(unavailable)?;
    let held = verified_copy(key, &mut copy.ciphertext)?;
    let local = catalog::snapshot(path)?;
    let mut covered = held.roster.clone();
    roster::merge(&mut covered, &local.roster);
    if covered != held.roster || held.relays.as_ref() != Some(set) {
        return Err(unavailable());
    }
    selected_membership(&held, key.server())?;
    Ok(local.roster)
}

/// Switch to `set` unless another device changed the set meanwhile.
pub(super) fn commit(
    path: &Path,
    before: &RelaySet,
    set: RelaySet,
    relay: &str,
    covered: &roster::Roster,
) -> Result<(), ApiError> {
    let rec = record(path)?.ok_or_else(catalog::missing)?;
    let mut choice = servers::load(path, &rec.profile.key_id)?.ok_or_else(unavailable)?;
    if choice.set() != *before {
        return Err(changed_elsewhere());
    }
    choice.adopt(set);
    choice.acknowledge(relay, covered)?;
    servers::save(path, &choice)
}
