//! Choose up to two relays from this profile's authenticated, joined communities.
mod preferences;
pub(crate) mod removal;
pub(crate) mod replace;
mod servers;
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
use servers::Choice;
pub(crate) use servers::RelaySet;
use ss_client_core::{Client, profile_sync::RelayKey};
use ss_net::pins::{JsonPinStore, ServerId};
use std::{path::Path, sync::Arc};
use tauri::State;
use tokio::task::JoinSet;
use ts_rs::TS;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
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
    /// The first sync server, for single-server views.
    chosen: Option<SyncServer>,
    /// Every sync server this profile uses, at most two.
    servers: Vec<SyncServer>,
    profile_id: String,
    profile_name: String,
    this_device: Option<String>,
    other_devices: Vec<String>,
    stopped: bool,
    stored: Vec<SyncServer>,
    available: Vec<SyncServer>,
    unchecked: usize,
}

/// The first sync server. Backups and pairing carry only this one.
pub(super) fn chosen(path: &Path, key_id: &str) -> Result<Option<SyncServer>, ApiError> {
    Ok(servers::load(path, key_id)?.map(|c| c.first().clone()))
}

/// Every sync server this profile uses.
pub(super) fn chosen_all(path: &Path, key_id: &str) -> Result<Vec<SyncServer>, ApiError> {
    Ok(servers::load(path, key_id)?
        .map(|c| c.servers())
        .unwrap_or_default())
}

fn unavailable() -> ApiError {
    ApiError::new(
        "relay_unavailable",
        "Reconnect to the server with your profile and check again.",
    )
}

// A joined server can be reconnected under another account. Check public session
// state before advertising it or asking the OS to unlock profile keys.
pub(super) fn connected_member(
    state: &AppState,
    id: &ServerId,
    member: &Membership,
) -> Option<Arc<Client>> {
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
pub async fn sync_server_list(
    state: State<'_, AppState>,
    profile_id: Option<String>,
) -> Result<SyncOptions, ApiError> {
    let path = profile_path(&state, profile_id.as_deref())?;
    let (slot, _) = super::selection::paths(&state.profile_path)?
        .into_iter()
        .find(|(_, candidate)| *candidate == path)
        .ok_or_else(catalog::missing)?;
    discover(&state, &slot).await
}

pub(super) fn profile_path(
    state: &AppState,
    profile_id: Option<&str>,
) -> Result<std::path::PathBuf, ApiError> {
    match profile_id {
        Some(id) => super::selection::path_for(&state.profile_path, id),
        None => super::selection::default_path(&state.profile_path),
    }
}

async fn discover(state: &AppState, profile_id: &str) -> Result<SyncOptions, ApiError> {
    let path = profile_path(state, Some(profile_id))?;
    let (rec, local) = tokio::task::spawn_blocking(move || {
        let rec = record(&path)?;
        let local = rec
            .as_ref()
            .map(|r| servers::local(&path, &r.profile.key_id))
            .transpose()?
            .unwrap_or_default();
        Ok::<_, ApiError>((rec, local))
    })
    .await
    .map_err(storage_error)??;
    let chosen = local.choice.map(|c| c.servers()).unwrap_or_default();
    let own = rec
        .as_ref()
        .map(|r| super::selection::actor(&r.profile.key_id));
    let mut options = SyncOptions {
        chosen: chosen.first().cloned(),
        servers: chosen,
        profile_id: profile_id.to_owned(),
        profile_name: rec
            .as_ref()
            .map(|r| r.profile.name.clone())
            .unwrap_or_default(),
        this_device: rec
            .as_ref()
            .and_then(|r| r.devices.get(own.as_ref()?))
            .filter(|d| d.removed.is_none())
            .map(|d| d.name.clone()),
        other_devices: rec
            .as_ref()
            .into_iter()
            .flat_map(|r| r.devices.iter())
            .filter(|(writer, d)| Some(*writer) != own.as_ref() && d.removed.is_none())
            .map(|(_, d)| d.name.clone())
            .collect(),
        stopped: local.stopped,
        stored: local.stored,
        available: vec![],
        unchecked: 0,
    };
    let members = rec.map(|r| r.profile.memberships).unwrap_or_default();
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
    let same_appearance = saved.name == local.name
        && saved.photo == local.photo
        && saved.photo_revision == local.photo_revision;
    let previous_matches = previous_appearance.is_some_and(|id| {
        id == super::appearance_id(&saved.name, saved.photo.as_deref(), saved.photo_revision)
    });
    // Memberships with a history merge. Keep any other remote membership.
    (same_appearance || previous_matches)
        && saved.memberships.iter().all(|member| {
            local.memberships.contains(member)
                || member
                    .server_id()
                    .is_ok_and(|id| saved.roster.contains_key(id.as_str()))
        })
}

/// Save `profile` to a relay. With `claim`, its relay set is ranked above
/// any set the relay already holds. Returns the set the relay now holds.
async fn prepare_copy(
    client: &Client,
    key: &RelayKey,
    profile: &PortableProfile,
    previous_appearance: Option<&str>,
    claim: bool,
) -> Result<Option<RelaySet>, ApiError> {
    let current = client.relay_copy(key).await.map_err(api_error)?;
    if let Some(mut current) = current {
        let saved = verified_copy(key, &mut current.ciphertext)?;
        let mut profile = profile.clone();
        if claim && let Some(set) = &mut profile.relays {
            set.raise_above(saved.relays.as_ref());
        }
        let profile = &profile;
        if &saved == profile {
            return Ok(saved.relays);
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
        super::selection::merge_names(&mut merged.names, &saved.names)?;
        super::roster::merge(&mut merged.roster, &saved.roster);
        super::devices::merge(&mut merged.devices, &saved.devices);
        merged.stats_cleared = super::latest_clear(merged.stats_cleared, saved.stats_cleared);
        merged.relays = RelaySet::newest(profile.relays.as_ref(), saved.relays.as_ref());
        let bytes = key
            .seal(&serde_json::to_vec(&merged).map_err(storage_error)?)
            .map_err(api_error)?;
        client
            .write_relay_copy(key, Some(&current.etag), bytes)
            .await
            .map_err(api_error)?;
        return Ok(merged.relays);
    }
    let bytes = key
        .seal(&serde_json::to_vec(profile).map_err(storage_error)?)
        .map_err(api_error)?;
    client
        .write_relay_copy(key, None, bytes)
        .await
        .map_err(api_error)?;
    Ok(profile.relays.clone())
}

#[tauri::command]
pub async fn choose_sync_server(
    state: State<'_, AppState>,
    server_id: String,
    profile_id: Option<String>,
    refresh_only: bool,
) -> Result<(), ApiError> {
    save_copy(
        &state,
        &profile_path(&state, profile_id.as_deref())?,
        parse_server_id(&server_id)?,
        refresh_only,
        vault::System,
    )
    .await
}

async fn save_copy(
    state: &AppState,
    selected: &Path,
    id: ServerId,
    refresh_only: bool,
    vault: impl Vault + Send + 'static,
) -> Result<(), ApiError> {
    let _selection = state.relay_selection.lock().await;
    let path = selected.to_owned();
    let server = id.clone();
    let (mut profile, key_id, previous_appearance, before) =
        tokio::task::spawn_blocking(move || {
            let record = record(&path)?.ok_or_else(catalog::missing)?;
            let before = servers::load(&path, &record.profile.key_id)?;
            // Saving outstanding changes is never consent to re-enable a
            // destination removed while the activity page was open.
            if refresh_only && !before.as_ref().is_some_and(|c| c.contains(server.as_str())) {
                return Err(ApiError::new(
                    "relay_changed",
                    "Your sync servers changed. Review them again.",
                ));
            }
            if before.as_ref().is_some_and(|c| {
                !c.contains(server.as_str()) && c.servers().len() >= servers::MAX_RELAYS
            }) {
                return Err(ApiError::new(
                    "relay_chosen",
                    "You already use two sync servers. Replace one of them instead.",
                ));
            }
            Ok::<_, ApiError>((
                catalog::snapshot(&path)?,
                record.profile.key_id,
                record.previous_appearance,
                before,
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
    // Saving to a server already in use keeps the set. Adding one publishes a new set.
    let (set, claim) = match &before {
        None => (Choice::first_set(&key_id, server.clone()), true),
        Some(choice) if choice.contains(&server.id) => (choice.set(), false),
        Some(choice) => {
            let mut servers = choice.servers();
            servers.push(server.clone());
            (choice.edited(&key_id, servers), true)
        }
    };
    profile.relays = set.published().then(|| set.clone());
    let held = prepare_copy(
        &client,
        &key,
        &profile,
        previous_appearance.as_deref(),
        claim,
    )
    .await?;
    let set = match held {
        Some(held) if claim => held,
        _ => set,
    };
    state.relay_keys.remember(key_id.clone(), id.clone(), key);
    // Persist success after the relay acknowledges. Reopening and retrying
    // after an interrupted response authenticates the existing copy first.
    let _write = state.profile_writes.lock().await;
    let path = selected.to_owned();
    tokio::task::spawn_blocking(move || {
        record_choice(&path, &key_id, &id, before.as_ref(), set, &server, &profile)
    })
    .await
    .map_err(storage_error)??;
    state.profile_sync.nudge();
    Ok(())
}

// Record an acknowledged save unless another device changed the set meanwhile.
fn record_choice(
    path: &Path,
    key_id: &str,
    id: &ServerId,
    before: Option<&Choice>,
    set: RelaySet,
    server: &SyncServer,
    profile: &PortableProfile,
) -> Result<(), ApiError> {
    let mut current = record(path)?.ok_or_else(catalog::missing)?;
    if current.profile.key_id != key_id
        || !current
            .profile
            .memberships
            .iter()
            .any(|m| m.server_id().ok().as_ref() == Some(id))
    {
        return Err(unavailable());
    }
    let now = servers::load(path, key_id)?;
    let mut choice = match (now, before) {
        (Some(mut now), Some(before)) if now.set() == before.set() => {
            if !now.contains(&server.id) {
                now.adopt(set);
            }
            now
        }
        (None, None) => Choice::from_set(key_id.into(), set),
        _ => {
            return Err(ApiError::new(
                "relay_chosen",
                "Your sync servers changed on another device. Check again.",
            ));
        }
    };
    choice.acknowledge(&server.id, &profile.roster)?;
    servers::save(path, &choice)?;
    if current.previous_appearance.is_some() {
        // A concurrent edit remains a successor to the just-saved snapshot.
        current.previous_appearance = (current.profile.name != profile.name
            || current.profile.photo != profile.photo
            || current.photo_revision != profile.photo_revision)
            .then(|| {
                super::appearance_id(
                    &profile.name,
                    profile.photo.as_deref(),
                    profile.photo_revision,
                )
            });
        catalog::persist(path, &current)?;
    }
    Ok(())
}

/// Whether a sync server could be used on the last attempt. Separate from
/// whether it holds this device's latest change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub enum RelayReach {
    /// Reached, or not tried since Sideband started.
    Available,
    /// The server could not be reached.
    Offline,
    /// This device has no usable profile session there.
    SignIn,
    /// The server stopped offering sync.
    SyncOff,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct RelayStatus {
    server: SyncServer,
    reach: RelayReach,
    /// The server acknowledged this device's latest membership history.
    current: bool,
}

/// Profile sync progress, separate from each community's connection state.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ProfileSyncStatus {
    /// Name of the first sync server.
    server: Option<String>,
    /// No sync server holds this computer's latest membership changes.
    pending: bool,
    /// Whether the last background attempt reached a sync server, once one ran.
    reached: Option<bool>,
    /// Each sync server in order.
    servers: Vec<RelayStatus>,
}

#[tauri::command]
pub async fn profile_sync_status(
    state: State<'_, AppState>,
    profile_id: Option<String>,
) -> Result<ProfileSyncStatus, ApiError> {
    sync_status(&state, &profile_path(&state, profile_id.as_deref())?).await
}

pub(super) async fn sync_status(
    state: &AppState,
    selected: &Path,
) -> Result<ProfileSyncStatus, ApiError> {
    let path = selected.to_owned();
    let (choice, rec) = tokio::task::spawn_blocking(move || {
        let Some(rec) = record(&path)? else {
            return Ok((None, None));
        };
        Ok::<_, ApiError>((servers::load(&path, &rec.profile.key_id)?, Some(rec)))
    })
    .await
    .map_err(storage_error)??;
    let mut status = ProfileSyncStatus {
        server: choice.as_ref().map(|c| c.first().name.clone()),
        pending: false,
        reached: (selected == state.profile_path)
            .then(|| state.profile_sync.reached())
            .flatten(),
        servers: Vec::new(),
    };
    let Some(rec) = rec else {
        return Ok(status);
    };
    for server in choice.iter().flat_map(Choice::servers) {
        let current = choice
            .as_ref()
            .map_or(Ok(false), |c| c.current(&server.id, &rec))?;
        status.servers.push(RelayStatus {
            reach: state.profile_sync.reach(selected, &server.id),
            current,
            server,
        });
    }
    status.pending = if status.servers.is_empty() {
        super::roster::pending(&rec.profile)?
    } else {
        !status.servers.iter().any(|s| s.current)
    };
    Ok(status)
}

/// Sync with every sync server now instead of at the next poll.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)] // Tauri passes managed state by value.
pub fn sync_profile_now(state: State<'_, AppState>) {
    state.profile_sync.nudge();
}

#[tauri::command]
pub async fn check_sync_copy(
    state: State<'_, AppState>,
    profile_id: Option<String>,
) -> Result<(), ApiError> {
    verify_copy(
        &state,
        &profile_path(&state, profile_id.as_deref())?,
        vault::System,
    )
    .await
}

/// Open and check the copy on every sync server this device is connected to.
async fn verify_copy(
    state: &AppState,
    selected: &Path,
    vault: impl Vault + Clone + Send + 'static,
) -> Result<(), ApiError> {
    let path = selected.to_owned();
    let (relays, key_id) = tokio::task::spawn_blocking(move || {
        let record = record(&path)?.ok_or_else(catalog::missing)?;
        let mut relays = Vec::new();
        for server in chosen_all(&path, &record.profile.key_id)? {
            let id = parse_server_id(&server.id)?;
            if let Some(member) = record
                .profile
                .memberships
                .iter()
                .find(|m| m.server_id().ok().as_ref() == Some(&id))
            {
                relays.push((id, member.clone()));
            }
        }
        Ok::<_, ApiError>((relays, record.profile.key_id))
    })
    .await
    .map_err(storage_error)??;
    let connected: Vec<_> = relays
        .into_iter()
        .filter_map(|(id, member)| Some((connected_member(state, &id, &member)?, id)))
        .collect();
    if connected.is_empty() {
        return Err(unavailable());
    }
    for (client, id) in connected {
        let key = unlock_relay_key(key_id.clone(), id.clone(), vault.clone()).await?;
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
    }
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
            stats_cleared: None,
            preferences: std::collections::BTreeMap::new(),
            names: std::collections::BTreeMap::new(),
            name: "Jules".into(),
            photo: None,
            photo_revision: None,
            memberships: Vec::new(),
            roster: std::collections::BTreeMap::new(),
            relays: None,
            devices: std::collections::BTreeMap::new(),
        };
        let baseline = super::super::appearance_id(&last_synced.name, None, None);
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
        servers::save(
            &path,
            &Choice::from_set("vault-a".into(), Choice::first_set("vault-a", server)),
        )
        .unwrap();
        let selected = chosen(&path, "vault-a").unwrap().unwrap();
        assert_eq!(selected.target.https_port, 8443);
        assert_eq!(selected.name, "Friday Games");
        assert!(chosen(&path, "vault-b").unwrap().is_none());
    }
}
