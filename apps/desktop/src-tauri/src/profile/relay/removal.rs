//! Stopping sync and erasing an encrypted copy are independent decisions.
//! Neither operation changes a membership, grant, backup, or server setting.
use super::{
    ApiError, AppState, Client, Path, RelayKey, ServerId, State, Vault, api_error, catalog,
    connected_member, parse_server_id, preferences, prepare_copy, profile_path, record, replace,
    servers, unavailable, unlock_relay_key, vault, verified_copy,
};
use std::sync::Arc;

fn changed() -> ApiError {
    ApiError::new(
        "relay_changed",
        "Your profile or sync servers changed. Review them again.",
    )
}

#[tauri::command]
pub async fn remove_sync_server(
    state: State<'_, AppState>,
    profile_id: String,
    server_id: String,
    retained: Option<String>,
) -> Result<(), ApiError> {
    let path = profile_path(&state, Some(&profile_id))?;
    remove(
        &state,
        &path,
        &server_id,
        retained.as_deref(),
        vault::System,
    )
    .await
}

pub(super) async fn remove(
    state: &AppState,
    path: &Path,
    server: &str,
    retained: Option<&str>,
    vault: impl Vault + Clone + Send + 'static,
) -> Result<(), ApiError> {
    let _selection = state.relay_selection.lock().await;
    let (key_id, choice, keep) = {
        let _write = state.profile_writes.lock().await;
        let rec = record(path)?.ok_or_else(catalog::missing)?;
        let key_id = rec.profile.key_id;
        let mut local = servers::local(path, &key_id)?;
        let choice = local.choice.as_ref().ok_or_else(changed)?;
        let other = choice.servers().into_iter().find(|s| s.id != server);
        // A stale confirmation must never turn off the last server by mistake.
        if !choice.contains(server) || other.as_ref().map(|s| s.id.as_str()) != retained {
            return Err(changed());
        }
        let Some(keep) = other else {
            local.select(path, None)?;
            state.profile_sync.nudge();
            return Ok(());
        };
        (key_id, choice.clone(), keep)
    };
    // The removed server may be offline. Save outstanding edits and publish
    // the new set through the retained server only, then read it back.
    let id = parse_server_id(&keep.id)?;
    let (client, key) = session(state, path, &key_id, &id, vault.clone()).await?;
    preferences::stage(state, path, vault).await?;
    let mut profile = catalog::snapshot(path)?;
    let rec = record(path)?
        .filter(|r| r.profile.key_id == key_id)
        .ok_or_else(changed)?;
    if !super::super::roster::edits(&rec.profile)?.is_empty() {
        return Err(ApiError::new(
            "relay_pending",
            "Some changes still need to sync. Try again after they’re saved.",
        ));
    }
    let set = choice.edited(&key_id, vec![keep.clone()]);
    profile.relays = Some(set.clone());
    if prepare_copy(
        &client,
        &key,
        &profile,
        rec.previous_appearance.as_deref(),
        false,
    )
    .await?
    .as_ref()
        != Some(&set)
    {
        return Err(changed());
    }
    let access = client.relay_access().map_err(api_error)?;
    let covered = replace::confirm(path, &access, &key, &set).await?;
    let _write = state.profile_writes.lock().await;
    profile.relays = None;
    if record(path)?.is_none_or(|r| r.profile.key_id != key_id)
        || catalog::snapshot(path)? != profile
    {
        return Err(changed());
    }
    replace::commit(path, &choice.set(), set, &keep.id, &covered)?;
    state.relay_keys.remember(key_id, id, key);
    state.profile_sync.nudge();
    Ok(())
}

async fn session(
    state: &AppState,
    path: &Path,
    key_id: &str,
    id: &ServerId,
    vault: impl Vault + Send + 'static,
) -> Result<(Arc<Client>, RelayKey), ApiError> {
    let rec = record(path)?
        .filter(|r| r.profile.key_id == key_id)
        .ok_or_else(changed)?;
    let member = rec
        .profile
        .memberships
        .iter()
        .find(|m| m.server_id().as_ref().ok() == Some(id))
        .ok_or_else(unavailable)?;
    let client = connected_member(state, id, member).ok_or_else(unavailable)?;
    let key = unlock_relay_key(key_id.to_owned(), id.clone(), vault).await?;
    Ok((client, key))
}

#[tauri::command]
pub async fn review_sync_copy(
    state: State<'_, AppState>,
    profile_id: String,
    server_id: String,
) -> Result<Option<String>, ApiError> {
    let path = profile_path(&state, Some(&profile_id))?;
    stored_copy(
        &state,
        &path,
        parse_server_id(&server_id)?,
        None,
        vault::System,
    )
    .await
}

#[tauri::command]
pub async fn delete_sync_copy(
    state: State<'_, AppState>,
    profile_id: String,
    server_id: String,
    revision: String,
) -> Result<(), ApiError> {
    let path = profile_path(&state, Some(&profile_id))?;
    stored_copy(
        &state,
        &path,
        parse_server_id(&server_id)?,
        Some(&revision),
        vault::System,
    )
    .await?;
    Ok(())
}

fn stored(path: &Path, key_id: &str, server: &str) -> Result<servers::Local, ApiError> {
    if record(path)?.is_none_or(|r| r.profile.key_id != key_id) {
        return Err(changed());
    }
    let local = servers::local(path, key_id)?;
    if local.choice.as_ref().is_some_and(|c| c.contains(server))
        || !local.stored.iter().any(|s| s.id == server)
    {
        return Err(changed());
    }
    Ok(local)
}

// A review returns the revision of an authenticated copy. A deletion never
// substitutes a more recent revision, even if another device wrote meanwhile.
pub(super) async fn stored_copy(
    state: &AppState,
    path: &Path,
    id: ServerId,
    revision: Option<&str>,
    vault: impl Vault + Send + 'static,
) -> Result<Option<String>, ApiError> {
    let _selection = state.relay_selection.lock().await;
    let key_id = record(path)?.ok_or_else(catalog::missing)?.profile.key_id;
    stored(path, &key_id, id.as_str())?;
    let (client, key) = session(state, path, &key_id, &id, vault).await?;
    let access = client.relay_access().map_err(api_error)?;
    let copy = access.read(&key).await.map_err(api_error)?;
    if let Some(mut copy) = copy {
        verified_copy(&key, &mut copy.ciphertext)?;
        let Some(reviewed) = revision else {
            return Ok(Some(copy.etag));
        };
        if reviewed != copy.etag {
            return Err(ApiError::new(
                "copy_changed",
                "The stored copy changed. Review it again before deleting.",
            ));
        }
        stored(path, &key_id, id.as_str())?;
        access
            .delete_copy(&key, reviewed)
            .await
            .map_err(api_error)?;
    }
    // A successful DELETE or authenticated empty GET confirms absence.
    let _write = state.profile_writes.lock().await;
    stored(path, &key_id, id.as_str())?.forget_copy(path, id.as_str())?;
    Ok(None)
}
