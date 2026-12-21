//! Local profile slots and the profile-scoped, causal choices carried by encrypted sync.
use super::{Record, catalog, record, storage_error};
use crate::{commands::parse_server_id, state::AppState, types::ApiError};
use serde::Serialize;
use ss_net::pins::ServerId;
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};
use tauri::State;
use ts_rs::TS;

pub(crate) use ss_client_core::profile::selection::server_name;
pub(super) use ss_client_core::profile::selection::{
    Names, Preferences, actor, merge, merge_names, validate, validate_names,
};
use ss_client_core::profile::{
    ProfileState,
    selection::{self, DeviceChoices, SelectionIndex},
};

fn primary(path: &Path) -> &Path {
    let dir = path.parent().unwrap_or(path);
    if dir
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|v| v == "profile-slots")
    {
        dir.parent().unwrap().parent().unwrap()
    } else {
        dir
    }
}

fn load(path: &Path) -> Result<DeviceChoices, ApiError> {
    match fs::File::open(primary(path).join("profile-defaults.json")) {
        Ok(file) => serde_json::from_reader(file).map_err(storage_error),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(DeviceChoices::new()),
        Err(e) => Err(storage_error(e)),
    }
}
fn save(path: &Path, data: &DeviceChoices) -> Result<(), ApiError> {
    let dir = primary(path);
    let mut file = tempfile::NamedTempFile::new_in(dir).map_err(storage_error)?;
    serde_json::to_writer(file.as_file_mut(), data).map_err(storage_error)?;
    file.as_file().sync_all().map_err(storage_error)?;
    file.persist(dir.join("profile-defaults.json"))
        .map_err(storage_error)?;
    Ok(())
}
pub(super) fn effective(path: &Path, rec: &Record) -> Result<Preferences, ApiError> {
    Ok(selection::effective(&load(path)?, &rec.profile)?)
}
pub(super) fn effective_names(path: &Path, rec: &Record) -> Result<Names, ApiError> {
    Ok(selection::effective_names(&load(path)?, &rec.profile)?)
}

// Callers hold AppState::operations for read-modify-write operations.
pub(super) fn receive(path: &Path, prefs: &Preferences, names: &Names) -> Result<(), ApiError> {
    let rec = record(path)?.ok_or_else(catalog::missing)?;
    let mut all = load(path)?;
    if selection::receive(&mut all, &rec.profile, prefs, names)? {
        save(path, &all)?;
    }
    Ok(())
}

pub(crate) fn paths(path: &Path) -> Result<Vec<(String, PathBuf)>, ApiError> {
    let mut slots = vec![("primary".into(), path.to_owned())];
    match fs::read_dir(primary(path).join("profile-slots")) {
        Ok(entries) => {
            for entry in entries {
                let entry = entry.map_err(storage_error)?;
                let id = entry.file_name().to_string_lossy().into_owned();
                if id.parse::<ss_core::Id>().is_ok()
                    && entry.file_type().map_err(storage_error)?.is_dir()
                {
                    slots.push((id, entry.path().join("profile.json")));
                }
            }
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(storage_error(e)),
    }
    slots[1..].sort();
    Ok(slots)
}
// Keep stable slot IDs for active clients, remembered sessions and pending tasks.
// An empty primary slot doesn't mean this computer has no profiles.
pub(crate) fn default_path(path: &Path) -> Result<PathBuf, ApiError> {
    for (_, slot) in paths(path)? {
        if slot.try_exists().map_err(storage_error)? {
            return Ok(slot);
        }
    }
    Ok(path.to_owned())
}

pub(super) fn forget(path: &Path, rec: &Record) -> Result<(), ApiError> {
    let mut choices = load(path)?;
    if choices.remove(rec.profile.choice_key()).is_some() {
        save(path, &choices)?;
    }
    Ok(())
}

pub(crate) fn path_for(primary: &Path, id: &str) -> Result<PathBuf, ApiError> {
    paths(primary)?
        .into_iter()
        .find(|(slot, _)| slot == id)
        .map(|(_, path)| path)
        .ok_or_else(catalog::missing)
}
pub(super) fn import_path(
    primary_path: &Path,
    root: &[u8; 32],
    vault: &impl super::Vault,
) -> Result<PathBuf, ApiError> {
    let identity = super::local_identity(root);
    for (_, path) in paths(primary_path)? {
        let Some(rec) = record(&path)? else { continue };
        let same = match rec.profile.identity {
            Some(existing) => existing == identity,
            None => &*super::read_membership_root(&rec.profile.key_id, vault)? == root,
        };
        if same {
            return Err(ApiError::new(
                "profile_exists",
                "This profile is already on this computer.",
            ));
        }
    }
    if !primary_path.exists() {
        return Ok(primary_path.to_owned());
    }
    Ok(new_slot(primary_path).1)
}

pub(super) fn new_slot(path: &Path) -> (String, PathBuf) {
    let id = ss_core::Id::generate().to_string();
    let file = primary(path)
        .join("profile-slots")
        .join(&id)
        .join("profile.json");
    (id, file)
}

#[derive(Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ProfileChoice {
    pub id: String,
    pub name: String,
    pub photo: Option<String>,
    pub username: Option<String>,
}
#[derive(Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ProfileChoices {
    pub profiles: Vec<ProfileChoice>,
    pub default_id: Option<String>,
    pub conflict: bool,
    pub unavailable: bool,
    pub unavailable_name: Option<String>,
    // Guard selections against remote updates while the chooser is open.
    pub revision: String,
}

impl From<selection::ProfileChoices> for ProfileChoices {
    fn from(value: selection::ProfileChoices) -> Self {
        Self {
            profiles: value
                .profiles
                .into_iter()
                .map(|p| ProfileChoice {
                    id: p.id,
                    name: p.name,
                    photo: p.photo,
                    username: p.username,
                })
                .collect(),
            default_id: value.default_id,
            conflict: value.conflict,
            unavailable: value.unavailable,
            unavailable_name: value.unavailable_name,
            revision: value.revision,
        }
    }
}

fn records(path: &Path) -> Result<Vec<(String, ProfileState)>, ApiError> {
    paths(path)?
        .into_iter()
        .filter_map(|(id, p)| record(&p).transpose().map(|r| r.map(|v| (id, v.profile))))
        .collect()
}

pub(crate) fn read(path: &Path) -> Result<SelectionIndex, ApiError> {
    Ok(SelectionIndex::new(records(path)?, load(path)?)?)
}
pub(crate) fn memberships(path: &Path) -> Result<Vec<catalog::Membership>, ApiError> {
    Ok(read(path)?.memberships())
}
pub(crate) fn choices(
    path: &Path,
    server: &ServerId,
) -> Result<selection::ProfileChoices, ApiError> {
    Ok(read(path)?.choices(server, true)?)
}

pub(crate) fn record_success(path: &Path, change: selection::Remember<'_>) -> Result<(), ApiError> {
    let updated = change.record_success(read(path)?)?;
    save(path, &updated)
}

pub(crate) fn choose(
    path: &Path,
    server: &ServerId,
    choice: Option<&str>,
    revision: &str,
) -> Result<(), ApiError> {
    let updated = read(path)?.choose(server, choice, revision)?;
    save(path, &updated)
}

pub(crate) fn rename(path: &Path, server: &ServerId, name: Option<&str>) -> Result<bool, ApiError> {
    let mut all = load(path)?;
    let synced = selection::rename(&records(path)?, &mut all, server, name)?;
    if synced {
        save(path, &all)?;
    }
    Ok(synced)
}

#[tauri::command]
pub async fn server_profile_choices(
    state: State<'_, AppState>,
    host: String,
    port: u16,
) -> Result<ProfileChoices, ApiError> {
    let server =
        ServerId::new(&host, port).map_err(|e| ApiError::new("invalid_server", e.to_string()))?;
    choices(&state.profile_path, &server).map(Into::into)
}
#[tauri::command]
pub async fn set_server_default(
    state: State<'_, AppState>,
    server_id: String,
    profile_id: Option<String>,
    revision: String,
) -> Result<(), ApiError> {
    let _write = state.operations.lock().await;
    choose(
        &state.profile_path,
        &parse_server_id(&server_id)?,
        profile_id.as_deref(),
        &revision,
    )
    .inspect(|()| state.directory_changed())
}
