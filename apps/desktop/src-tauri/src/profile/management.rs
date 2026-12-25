//! Local profile administration. A slot stays stable for its lifetime, even if
//! another slot is removed while one of its servers is connected.
use super::{
    ApiError, AppState, Record, Vault, catalog, record, roster, selection, storage_error, vault,
};
use crate::persistence::DesktopStorage;
use base64::Engine as _;
use serde::Serialize;
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};
use tauri::State;
use ts_rs::TS;

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct LocalMembership {
    server_id: String,
    name: String,
    username: String,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct LocalProfile {
    id: String,
    name: String,
    photo: Option<String>,
    devices: Vec<String>,
    memberships: Vec<LocalMembership>,
    connected: Vec<String>,
    unsynced: bool,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct LocalProfiles {
    profiles: Vec<LocalProfile>,
    revision: String,
}

fn list(state: &AppState) -> Result<LocalProfiles, ApiError> {
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    let mut profiles = vec![];
    for (id, path) in selection::paths(&state.profile_path)? {
        let Some(rec) = record(&path)? else { continue };
        digest.update(id.as_bytes());
        digest.update(&serde_json::to_vec(&rec).map_err(storage_error)?);
        if let Some(bytes) = optional_bytes(&path.with_file_name("profile-relay.json"))? {
            digest.update(&bytes);
        }
        let profile = rec.profile;
        let unsynced = rec.previous_appearance.is_some()
            || !rec.removing.is_empty()
            || roster::pending(&profile)?;
        let mut devices = rec
            .devices
            .values()
            .filter(|entry| entry.removed.is_none())
            .map(|entry| entry.name.clone())
            .collect::<Vec<_>>();
        if let Some(name) = rec.device_name
            && !devices.contains(&name)
        {
            devices.insert(0, name);
        }
        let memberships = profile
            .memberships
            .into_iter()
            .map(|m| {
                Ok(LocalMembership {
                    server_id: m.server_id()?.as_str().into(),
                    name: m.name,
                    username: m.username,
                })
            })
            .collect::<Result<Vec<_>, ApiError>>()?;
        let clients = state.clients();
        let connected = clients
            .iter()
            .filter(|(server, _)| {
                clients
                    .session(server)
                    .is_some_and(|s| s.profile_id.as_ref() == Some(&id))
            })
            .map(|(server, _)| server.as_str().to_owned())
            .collect::<Vec<_>>();
        for server in &connected {
            digest.update(server.as_bytes());
        }
        profiles.push(LocalProfile {
            id,
            name: profile.name,
            photo: profile.photo,
            devices,
            memberships,
            connected,
            unsynced,
        });
    }
    if let Some(bytes) =
        optional_bytes(&state.profile_path.with_file_name("profile-defaults.json"))?
    {
        digest.update(&bytes);
    }
    Ok(LocalProfiles {
        profiles,
        revision: super::URL_SAFE_NO_PAD.encode(digest.finish().as_ref()),
    })
}

fn optional_bytes(path: &Path) -> Result<Option<Vec<u8>>, ApiError> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(storage_error(e)),
    }
}

pub(super) fn pending(path: &Path) -> PathBuf {
    path.with_file_name("profile-removing.json")
}

pub(super) fn unfinished() -> ApiError {
    ApiError::new(
        "profile_cleanup",
        "Local removal hasn’t finished. Unlock your credential store and retry in Profile and devices.",
    )
}

// The renamed descriptor is the journal. It retains the key ID required for
// retries but is no longer a sign-in candidate. Only remove it after all other
// steps have succeeded. Never walk or recursively remove the app directory.
fn finish(
    storage: &DesktopStorage,
    path: &Path,
    id: &str,
    rec: &Record,
    vault: &impl Vault,
) -> Result<(), ApiError> {
    let key = &rec.profile.key_id;
    let prefix = format!("{}{key}/", super::server_password::PREFIX);
    for item in storage.profile_passwords(id) {
        if item.starts_with(&prefix) {
            vault.remove(&item)?;
        }
    }
    vault.remove(key)?;
    storage.forget_profile(id, key).map_err(storage_error)?;
    selection::forget(path, rec)?;
    match fs::remove_file(path.with_file_name("profile-relay.json")) {
        Ok(()) => (),
        Err(e) if e.kind() == ErrorKind::NotFound => (),
        Err(e) => return Err(storage_error(e)),
    }
    fs::remove_file(pending(path)).map_err(storage_error)
}

fn recover(state: &AppState, vault: &impl Vault) -> Result<(), ApiError> {
    for (id, path) in selection::paths(&state.profile_path)? {
        if let Some(rec) = record(&pending(&path))? {
            if path.try_exists().map_err(storage_error)? {
                return Err(unfinished());
            }
            state.relay_keys.forget(&rec.profile.key_id);
            state.stats.forget(&id, &path).map_err(|_| unfinished())?;
            finish(&state.storage, &path, &id, &rec, vault).map_err(|_| unfinished())?;
        }
    }
    Ok(())
}

fn remove(
    state: &AppState,
    id: &str,
    name: &str,
    revision: &str,
    vault: &impl Vault,
) -> Result<(), ApiError> {
    let current = list(state)?;
    let target = current
        .profiles
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(catalog::missing)?;
    if !target.connected.is_empty() {
        return Err(ApiError::new(
            "profile_connected",
            "Disconnect from this profile’s servers first.",
        ));
    }
    if current.revision != revision || target.name != name {
        return Err(ApiError::new(
            "profile_changed",
            "Your profiles changed. Review the profile again before removing it.",
        ));
    }
    let path = selection::path_for(&state.profile_path, id)?;
    let rec = record(&path)?.ok_or_else(catalog::missing)?;
    if pending(&path).try_exists().map_err(storage_error)? {
        return Err(unfinished());
    }
    // A locked vault leaves the profile fully usable for backup and retry.
    super::read_membership_root(&rec.profile.key_id, vault)?;
    fs::rename(&path, pending(&path)).map_err(storage_error)?;
    state.directory_changed();
    state.relay_keys.forget(&rec.profile.key_id);
    // The first profile's folder would otherwise pass to the next one.
    state.stats.forget(id, &path).map_err(|_| unfinished())?;
    finish(&state.storage, &path, id, &rec, vault).map_err(|_| unfinished())
}

fn add_profile(
    state: &AppState,
    name: &str,
    revision: &str,
    vault: &impl Vault,
) -> Result<String, ApiError> {
    let current = list(state)?;
    if current.revision != revision || current.profiles.is_empty() {
        return Err(ApiError::new(
            "profile_changed",
            "Profiles changed. Review them and try again.",
        ));
    }
    let (id, path) = selection::new_slot(&state.profile_path);
    super::create(&path, name, vault)?;
    state.directory_changed();
    Ok(id)
}

// Keep first-join retries idempotent. Only this explicit action allocates another slot.
#[tauri::command]
pub async fn create_additional_profile(
    state: State<'_, AppState>,
    name: String,
    revision: String,
) -> Result<String, ApiError> {
    let _operation = state.profile_writes.lock().await;
    add_profile(&state, &name, &revision, &vault::System)
}

#[tauri::command]
pub async fn local_profiles(state: State<'_, AppState>) -> Result<LocalProfiles, ApiError> {
    let _operation = state.profile_writes.lock().await;
    recover(&state, &vault::System)?;
    list(&state)
}

#[tauri::command]
pub async fn remove_local_profile(
    state: State<'_, AppState>,
    profile_id: String,
    name: String,
    revision: String,
) -> Result<(), ApiError> {
    let _selection = state.relay_selection.lock().await;
    let _operation = state.profile_writes.lock().await;
    remove(&state, &profile_id, &name, &revision, &vault::System)
}

pub(crate) fn resume_cleanup(state: &AppState) {
    if recover(state, &vault::System).is_err() {
        eprintln!("Local profile cleanup needs a retry in Profile and devices");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::{backup, create, tests::MemoryVault};
    use ss_net::pins::ServerId;

    #[test]
    fn creating_a_second_profile_is_independent_and_cannot_replay() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::open(&dir.path().join("pc")).unwrap();
        let vault = MemoryVault::default();
        create(&state.profile_path, "Tommy", &vault).unwrap();
        let before = list(&state).unwrap();
        let primary = record(&state.profile_path).unwrap().unwrap().profile.key_id;
        let slot = add_profile(&state, "Studio", &before.revision, &vault).unwrap();
        let path = selection::path_for(&state.profile_path, &slot).unwrap();
        let other = record(&path).unwrap().unwrap().profile;
        assert_ne!(primary, other.key_id);
        assert_eq!(other.memberships, []);
        assert_eq!(other.name, "Studio");
        assert!(add_profile(&state, "Studio", &before.revision, &vault).is_err());
        assert_eq!(list(&state).unwrap().profiles.len(), 2);
        assert_eq!(
            record(&state.profile_path).unwrap().unwrap().profile.key_id,
            primary
        );
    }

    #[test]
    fn identical_names_removal_scopes_credentials_and_preserves_the_other_installations() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::open(&dir.path().join("pc")).unwrap();
        let mac = dir.path().join("mac/profile.json");
        let pc = &state.profile_path;
        let vault = MemoryVault::default();
        create(&mac, "Alex", &vault).unwrap();
        create(pc, "Alex", &vault).unwrap();
        let before_link = list(&state).unwrap();
        let payload = backup::transfer(&mac, &vault).unwrap();
        backup::install_transfer(pc, &payload, &vault).unwrap();
        let both = list(&state).unwrap();
        assert_eq!(both.profiles.len(), 2);
        let slot = &both.profiles[1].id;
        let second = selection::path_for(pc, slot).unwrap();
        let first_key = record(pc).unwrap().unwrap().profile.key_id;
        let server = ServerId::new("test.example", 443).unwrap();
        let password = format!(
            "{}{first_key}/{}",
            super::super::server_password::PREFIX,
            server.as_str()
        );
        vault.put(&password, b"example").unwrap();
        state
            .storage
            .set_password_item(&server, "primary", Some(password.clone()))
            .unwrap();
        state
            .storage
            .set_password_item(&server, slot, Some("other".into()))
            .unwrap();
        assert!(remove(&state, "primary", "Alex", &before_link.revision, &vault).is_err());
        assert!(remove(&state, "primary", "alex", &both.revision, &vault).is_err());
        assert!(
            remove(
                &state,
                "primary",
                "Alex",
                &both.revision,
                &MemoryVault::default()
            )
            .is_err()
        );
        assert!(pc.exists());
        for profile in ["primary", slot] {
            state.stats.set_recording(profile, false).unwrap();
        }
        remove(&state, "primary", "Alex", &both.revision, &vault).unwrap();
        assert!(!pc.with_file_name("stats").exists());
        assert!(!state.stats.settings(slot).unwrap().recording);
        assert!(vault.read(&first_key).is_err());
        assert!(vault.read(&password).is_err());
        assert_eq!(
            state.storage.password_item(&server, slot).as_deref(),
            Some("other")
        );
        assert_eq!(selection::default_path(pc).unwrap(), second);
        backup::transfer(&mac, &vault).unwrap();
        backup::transfer(&second, &vault).unwrap();
        assert_eq!(
            backup::install_transfer(pc, &payload, &vault)
                .unwrap_err()
                .code,
            "profile_exists"
        );
        let remaining = list(&state).unwrap();
        remove(&state, slot, "Alex", &remaining.revision, &vault).unwrap();
        assert!(!second.with_file_name("stats").exists());
        assert!(list(&state).unwrap().profiles.is_empty());
        backup::install_transfer(pc, &payload, &vault).unwrap();
        assert_eq!(selection::default_path(pc).unwrap(), *pc);
    }

    #[test]
    fn interrupted_removal_resumes_after_key_deletion_and_blocks_reuse() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::open(dir.path()).unwrap();
        let pc = &state.profile_path;
        let vault = MemoryVault::default();
        create(pc, "River", &vault).unwrap();
        let key = record(pc).unwrap().unwrap().profile.key_id;
        state.stats.set_recording("primary", false).unwrap();
        fs::rename(pc, pending(pc)).unwrap();
        vault.remove(&key).unwrap();
        assert!(create(pc, "New", &vault).is_err());
        let reopened = AppState::open(dir.path()).unwrap();
        recover(&reopened, &vault).unwrap();
        recover(&reopened, &vault).unwrap();
        create(pc, "New", &vault).unwrap();
        // The next profile starts with its own choice and no old stats.
        assert!(reopened.stats.settings("primary").unwrap().recording);
        assert_eq!(list(&reopened).unwrap().profiles[0].name, "New");
    }
}
