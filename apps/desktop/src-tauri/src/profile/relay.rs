//! Choose a relay from this profile's authenticated, joined communities.
mod preferences;
use super::{
    Vault,
    catalog::{self, Membership, PortableProfile},
    read_membership_root, record, storage_error, vault,
};
use crate::{
    commands::{api_error, parse_server_id},
    onboarding,
    state::AppState,
    types::{ApiError, ProbeInput},
};
pub(crate) use preferences::{ProfileSync, RelayKeys, watch};
use serde::{Deserialize, Serialize};
use ss_client_core::{Client, profile_sync::RelayKey};
use ss_net::pins::{JsonPinStore, ServerId};
use std::{fs, io::ErrorKind, path::Path, sync::Arc};
use tauri::State;
use tokio::task::JoinSet;
use ts_rs::TS;

#[derive(Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct SyncServer {
    pub(super) id: String,
    name: String,
    target: ProbeInput,
    has_public_icon: bool,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct SyncOptions {
    chosen: Option<SyncServer>,
    available: Vec<SyncServer>,
    unchecked: usize,
}

#[derive(Serialize, Deserialize)]
struct Choice {
    key_id: String,
    server: SyncServer,
}

pub(super) fn chosen(path: &Path, key_id: &str) -> Result<Option<SyncServer>, ApiError> {
    match fs::File::open(path.with_file_name("profile-relay.json")) {
        Ok(file) => {
            let choice: Choice = serde_json::from_reader(file).map_err(storage_error)?;
            Ok((choice.key_id == key_id).then_some(choice.server))
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(record(path)?
            .filter(|r| r.key_id == key_id)
            .and_then(|r| r.paired_relay)),
        Err(e) => Err(storage_error(e)),
    }
}

fn save_choice(path: &Path, choice: &Choice) -> Result<(), ApiError> {
    let parent = path.parent().ok_or_else(|| storage_error("profile path"))?;
    let mut file = tempfile::NamedTempFile::new_in(parent).map_err(storage_error)?;
    serde_json::to_writer(file.as_file_mut(), choice).map_err(storage_error)?;
    file.as_file().sync_all().map_err(storage_error)?;
    file.persist(path.with_file_name("profile-relay.json"))
        .map_err(storage_error)?;
    Ok(())
}

fn unavailable() -> ApiError {
    ApiError::new(
        "relay_unavailable",
        "Reconnect to the server with your profile and check again.",
    )
}

// A joined server can be reconnected under another account. Check public session
// state before advertising it or asking the OS to unlock profile keys.
fn connected_member(state: &AppState, id: &ServerId, member: &Membership) -> Option<Arc<Client>> {
    let user_id = member.user_id.parse::<ss_core::Id>().ok()?;
    state.client(id).filter(|client| {
        let store = client.state();
        let snapshot = store.read();
        snapshot.connection == ss_client_core::ConnectionState::Connected
            && snapshot
                .own_user
                .as_ref()
                .is_some_and(|user| user.id.as_ref() == user_id.as_bytes())
    })
}

async fn unlock_relay_key(
    key_id: String,
    server: ServerId,
    vault: impl Vault + Send + 'static,
) -> Result<RelayKey, ApiError> {
    tokio::task::spawn_blocking(move || {
        RelayKey::new(&*read_membership_root(&key_id, &vault)?, server).map_err(api_error)
    })
    .await
    .map_err(storage_error)?
}

async fn candidate(
    member: Membership,
    id: ServerId,
    pins: Arc<JsonPinStore>,
) -> Result<Option<SyncServer>, ApiError> {
    let target = ProbeInput {
        host: member.host,
        port: member.port,
        https_port: member.https_port,
    };
    let probe = tokio::time::timeout(
        std::time::Duration::from_secs(12),
        onboarding::probe(target.clone(), pins),
    )
    .await
    .map_err(|_| unavailable())??;
    if !probe.trusted || !probe.capabilities.iter().any(|cap| cap == "profileSync") {
        return Ok(None);
    }
    Ok(Some(SyncServer {
        id: id.as_str().into(),
        name: probe.name,
        target,
        has_public_icon: probe.has_public_icon,
    }))
}

#[tauri::command]
pub async fn sync_server_list(state: State<'_, AppState>) -> Result<SyncOptions, ApiError> {
    discover(&state).await
}

async fn discover(state: &AppState) -> Result<SyncOptions, ApiError> {
    let path = state.profile_path.clone();
    let (members, chosen) = tokio::task::spawn_blocking(move || {
        let Some(record) = record(&path)? else {
            return Ok::<_, ApiError>((Vec::new(), None));
        };
        Ok((record.memberships, chosen(&path, &record.key_id)?))
    })
    .await
    .map_err(storage_error)??;
    let mut options = SyncOptions {
        chosen,
        available: vec![],
        unchecked: 0,
    };
    let mut members = members.into_iter();
    let mut running = JoinSet::new();
    loop {
        while running.len() < 4 {
            let Some(member) = members.next() else {
                break;
            };
            let id = member.server_id()?;
            if connected_member(state, &id, &member).is_none() {
                options.unchecked += 1;
                continue;
            }
            let pins = state.pins.clone();
            running.spawn(async move { candidate(member, id, pins).await });
        }
        match running.join_next().await {
            Some(Ok(Ok(Some(server)))) => options.available.push(server),
            Some(Ok(Ok(None))) => {}
            Some(_) => options.unchecked += 1,
            None => break,
        }
    }
    options
        .available
        .sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
    Ok(options)
}

fn selected_membership(profile: &PortableProfile, id: &ServerId) -> Result<Membership, ApiError> {
    profile
        .memberships
        .iter()
        .find(|m| m.server_id().as_ref().ok() == Some(id))
        .cloned()
        .ok_or_else(unavailable)
}

fn verified_copy(key: &RelayKey, ciphertext: &mut [u8]) -> Result<PortableProfile, ApiError> {
    let plaintext = key.open(ciphertext).map_err(api_error)?;
    let profile: PortableProfile = serde_json::from_slice(plaintext).map_err(|_| {
        ApiError::new(
            "invalid_copy",
            "The server's encrypted copy could not be read.",
        )
    })?;
    profile.validate()?;
    Ok(profile)
}

fn can_refresh(
    saved: &PortableProfile,
    local: &PortableProfile,
    previous_appearance: Option<&str>,
) -> bool {
    let same_appearance = saved.name == local.name && saved.photo == local.photo;
    let previous_matches = previous_appearance
        .is_some_and(|id| id == super::appearance_id(&saved.name, saved.photo.as_deref()));
    // Memberships with a history merge. Keep any other remote membership.
    (same_appearance || previous_matches)
        && saved.memberships.iter().all(|member| {
            local.memberships.contains(member)
                || member
                    .server_id()
                    .is_ok_and(|id| saved.roster.contains_key(id.as_str()))
        })
}

async fn prepare_copy(
    client: &Client,
    key: &RelayKey,
    profile: &PortableProfile,
    previous_appearance: Option<&str>,
) -> Result<(), ApiError> {
    let current = client.relay_copy(key).await.map_err(api_error)?;
    if let Some(mut current) = current {
        let saved = verified_copy(key, &mut current.ciphertext)?;
        if &saved == profile {
            return Ok(());
        }
        // An interrupted choice can be retried even if more memberships were
        // joined locally. Preserve a divergent or newer remote copy for reconciliation.
        if !can_refresh(&saved, profile, previous_appearance) {
            return Err(ApiError::new(
                "copy_conflict",
                "This server already holds a different profile update. Its copy has been kept.",
            ));
        }
        let mut merged = profile.clone();
        super::selection::merge(&mut merged.preferences, &saved.preferences)?;
        super::roster::merge(&mut merged.roster, &saved.roster);
        let bytes = key
            .seal(&serde_json::to_vec(&merged).map_err(storage_error)?)
            .map_err(api_error)?;
        return client
            .write_relay_copy(key, Some(&current.etag), bytes)
            .await
            .map_err(api_error);
    }
    let bytes = key
        .seal(&serde_json::to_vec(profile).map_err(storage_error)?)
        .map_err(api_error)?;
    client
        .write_relay_copy(key, None, bytes)
        .await
        .map_err(api_error)
}

#[tauri::command]
pub async fn choose_sync_server(
    state: State<'_, AppState>,
    server_id: String,
) -> Result<(), ApiError> {
    save_copy(&state, parse_server_id(&server_id)?, vault::System).await
}

async fn save_copy(
    state: &AppState,
    id: ServerId,
    vault: impl Vault + Send + 'static,
) -> Result<(), ApiError> {
    let _selection = state.relay_selection.lock().await;
    let path = state.profile_path.clone();
    let server = id.clone();
    let (profile, key_id, previous_appearance) = tokio::task::spawn_blocking(move || {
        let record = record(&path)?.ok_or_else(catalog::missing)?;
        if chosen(&path, &record.key_id)?.is_some_and(|c| c.id != server.as_str()) {
            return Err(ApiError::new(
                "relay_chosen",
                "You already chose a sync server.",
            ));
        }
        Ok::<_, ApiError>((
            catalog::snapshot(&path)?,
            record.key_id,
            record.previous_appearance,
        ))
    })
    .await
    .map_err(storage_error)??;
    let member = selected_membership(&profile, &id)?;
    let client = connected_member(state, &id, &member).ok_or_else(unavailable)?;
    let server = candidate(member, id.clone(), state.pins.clone())
        .await?
        .ok_or_else(unavailable)?;
    let key = unlock_relay_key(key_id.clone(), id.clone(), vault).await?;
    // Discovery uses public metadata. Authorize this membership before the first write.
    if !client.relay_eligible(&key).await.map_err(api_error)? {
        return Err(ApiError::new(
            "relay_ineligible",
            "This account cannot store a profile here. Link your server account or choose another server.",
        ));
    }
    prepare_copy(&client, &key, &profile, previous_appearance.as_deref()).await?;
    state.relay_keys.remember(key_id.clone(), id.clone(), key);
    // Persist success after the relay acknowledges. Reopening and retrying
    // after an interrupted response authenticates the existing copy first.
    let _write = state.operations.lock().await;
    let path = state.profile_path.clone();
    tokio::task::spawn_blocking(move || {
        let mut current = record(&path)?.ok_or_else(catalog::missing)?;
        if current.key_id != key_id
            || !current
                .memberships
                .iter()
                .any(|m| m.server_id().ok() == Some(id.clone()))
        {
            return Err(unavailable());
        }
        if chosen(&path, &key_id)?.is_some_and(|c| c.id != server.id) {
            return Err(ApiError::new(
                "relay_chosen",
                "Another sync server was chosen.",
            ));
        }
        save_choice(&path, &Choice { key_id, server })?;
        if current.previous_appearance.is_some() {
            // A concurrent edit remains a successor to the just-saved snapshot.
            current.previous_appearance = (current.name != profile.name
                || current.photo != profile.photo)
                .then(|| super::appearance_id(&profile.name, profile.photo.as_deref()));
            catalog::persist(&path, &current)?;
        }
        Ok(())
    })
    .await
    .map_err(storage_error)??;
    state.profile_sync.nudge();
    Ok(())
}

/// Profile sync progress, separate from each community's connection state.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ProfileSyncStatus {
    /// Name of the chosen sync server.
    server: Option<String>,
    /// This computer holds membership changes the sync server has not acknowledged.
    pending: bool,
    /// Whether the last background attempt reached the sync server, once one ran.
    reached: Option<bool>,
}

#[tauri::command]
pub async fn profile_sync_status(
    state: State<'_, AppState>,
) -> Result<ProfileSyncStatus, ApiError> {
    let path = state.profile_path.clone();
    let (server, pending) = tokio::task::spawn_blocking(move || {
        let Some(rec) = record(&path)? else {
            return Ok((None, false));
        };
        Ok::<_, ApiError>((
            chosen(&path, &rec.key_id)?.map(|s| s.name),
            super::roster::pending(&rec)?,
        ))
    })
    .await
    .map_err(storage_error)??;
    Ok(ProfileSyncStatus {
        server,
        pending,
        reached: state.profile_sync.reached(),
    })
}

#[tauri::command]
pub async fn check_sync_copy(state: State<'_, AppState>) -> Result<(), ApiError> {
    verify_copy(&state, vault::System).await
}

async fn verify_copy(state: &AppState, vault: impl Vault + Send + 'static) -> Result<(), ApiError> {
    let path = state.profile_path.clone();
    let (id, member, key_id) = tokio::task::spawn_blocking(move || {
        let record = record(&path)?.ok_or_else(catalog::missing)?;
        let choice = chosen(&path, &record.key_id)?.ok_or_else(unavailable)?;
        let id = parse_server_id(&choice.id)?;
        let member = record
            .memberships
            .into_iter()
            .find(|m| m.server_id().ok().as_ref() == Some(&id))
            .ok_or_else(unavailable)?;
        Ok::<_, ApiError>((id, member, record.key_id))
    })
    .await
    .map_err(storage_error)??;
    let client = connected_member(state, &id, &member).ok_or_else(unavailable)?;
    let key = unlock_relay_key(key_id, id.clone(), vault).await?;
    let mut copy = client
        .relay_copy(&key)
        .await
        .map_err(api_error)?
        .ok_or_else(|| {
            ApiError::new(
                "copy_missing",
                "The sync server has no saved copy. Save a new encrypted copy.",
            )
        })?;
    let profile = verified_copy(&key, &mut copy.ciphertext)?;
    selected_membership(&profile, &id)?;
    Ok(())
}

#[cfg(test)]
mod discovery_tests;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_save_accepts_local_edits_but_preserves_another_devices_changes() {
        let last_synced = PortableProfile {
            preferences: std::collections::BTreeMap::new(),
            name: "Jules".into(),
            photo: None,
            memberships: Vec::new(),
            roster: std::collections::BTreeMap::new(),
        };
        let baseline = super::super::appearance_id(&last_synced.name, None);
        let local = PortableProfile {
            name: "Jules Fields".into(),
            ..last_synced.clone()
        };
        assert!(can_refresh(&last_synced, &local, Some(&baseline)));
        assert!(can_refresh(&local, &local, None));
        let other = PortableProfile {
            name: "Other edit".into(),
            ..last_synced
        };
        assert!(!can_refresh(&other, &local, Some(&baseline)));
    }

    #[test]
    fn acknowledged_choice_reopens_only_with_the_same_local_profile() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("profile.json");
        let server = SyncServer {
            id: "[room.example]:443".into(),
            name: "Friday Games".into(),
            target: ProbeInput {
                host: "room.example".into(),
                port: 443,
                https_port: 8443,
            },
            has_public_icon: false,
        };
        assert!(chosen(&path, "vault-a").unwrap().is_none());
        save_choice(
            &path,
            &Choice {
                key_id: "vault-a".into(),
                server,
            },
        )
        .unwrap();
        let selected = chosen(&path, "vault-a").unwrap().unwrap();
        assert_eq!(selected.target.https_port, 8443);
        assert_eq!(selected.name, "Friday Games");
        assert!(chosen(&path, "vault-b").unwrap().is_none());
    }
}
