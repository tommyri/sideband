use super::{
    Vault,
    catalog::{self, PortableProfile},
    install, locked, record, storage_error, vault,
};
use crate::{
    state::{AppState, lock},
    types::ApiError,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use ss_client_core::{
    profile::ProfileCredentials,
    stats::{Month, PartId, unpack},
};
use ss_core::Id;
use ss_net::pins::ServerId;
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::State;
use zeroize::Zeroizing;
mod format;

pub(crate) use ss_client_core::profile::{Grant, Grants};

/// Sign a recovery grant for `user` with this installation's device key,
/// at the server's latest grant generation as this device knows it.
pub(super) fn sign_grant(
    roots: &[u8],
    server: &ServerId,
    user: &str,
    generation: u64,
) -> Result<Grant, ApiError> {
    let (root, device) = roots.split_first_chunk::<32>().ok_or_else(locked)?;
    let device = device.try_into().map_err(|_| locked())?;
    let user = user.parse().map_err(storage_error)?;
    let keys = ProfileCredentials::new(root, device, server, String::new(), String::new())
        .map_err(crate::commands::api_error)?;
    let proof = keys.recovery_grant(user, generation);
    Ok(Grant {
        source: proof.source.to_vec(),
        authorization: proof.authorization.to_vec(),
        generation,
    })
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Body {
    profile: PortableProfile,
    grants: Grants,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    relay: Option<super::relay::SyncServer>,
    /// The member's stats, one compressed part for each computer and month.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    stats: Vec<String>,
}

impl Body {
    fn validate(&self) -> Result<(), ApiError> {
        self.profile.validate().map_err(|_| damaged())?;
        if self.profile.memberships.len() != self.grants.len() {
            return Err(damaged());
        }
        for member in &self.profile.memberships {
            let id = member.server_id().map_err(|_| damaged())?;
            let grant = self.grants.get(id.as_str()).ok_or_else(damaged)?;
            if !grant.is_well_formed() {
                return Err(damaged());
            }
        }
        self.parts().map(drop)
    }

    fn parts(&self) -> Result<Vec<(PartId, Month)>, ApiError> {
        let read = |part: &String| unpack(&STANDARD.decode(part).ok()?).ok();
        self.stats
            .iter()
            .map(|part| read(part).ok_or_else(damaged))
            .collect()
    }
}

fn damaged() -> ApiError {
    ApiError::new(
        "backup_damaged",
        "This backup file is incomplete or damaged. Choose another copy from your drive, USB drive or password manager.",
    )
}
fn wrong_key() -> ApiError {
    ApiError::new(
        "backup_key",
        "These words didn’t open this file. Check all 12 words and their order, or choose the file saved with this key.",
    )
}
pub(super) fn already_exists() -> ApiError {
    ApiError::new(
        "profile_exists",
        "This computer already has a profile. Restore on a fresh installation to keep that profile safe.",
    )
}
fn file_error(_: impl std::fmt::Display) -> ApiError {
    ApiError::new(
        "backup_file",
        "Sideband couldn’t open or save that file. Choose another location or check your access.",
    )
}

fn portable(path: &Path, vault: &impl Vault) -> Result<(Zeroizing<[u8; 32]>, Body), ApiError> {
    let record = record(path)?.ok_or_else(catalog::missing)?;
    let roots = vault.read(&record.profile.key_id)?;
    let root: &[u8; 32] = roots.first_chunk().ok_or_else(locked)?;
    let mut grants = BTreeMap::new();
    for member in &record.profile.memberships {
        let server = member.server_id()?;
        let grant = current_grant(&record, &roots, &server, member)?;
        grants.insert(server.as_str().to_owned(), grant);
    }
    let body = Body {
        relay: super::relay::chosen(path, &record.profile.key_id)?,
        profile: PortableProfile {
            preferences: super::selection::effective(path, &record)?,
            names: super::selection::effective_names(path, &record)?,
            name: record.profile.name,
            photo: record.profile.photo,
            photo_revision: record.photo_revision,
            memberships: record.profile.memberships,
            // Membership history stays with the sync server. A restored or
            // paired installation starts its own from these memberships.
            roster: BTreeMap::default(),
            relays: None,
            devices: BTreeMap::default(),
            stats_cleared: record.stats_cleared,
        },
        grants,
        stats: Vec::new(),
    };
    body.validate()?;
    Ok((Zeroizing::new(*root), body))
}

/// The grant another installation can use for this membership. A device that
/// may not have reached the server yet keeps the prior source until the server
/// confirms its own enrollment.
pub(super) fn current_grant(
    record: &super::Record,
    roots: &[u8],
    server: &ServerId,
    member: &catalog::Membership,
) -> Result<Grant, ApiError> {
    match record.profile.recovery_grants.get(server.as_str()) {
        Some(pending) => Ok(pending.clone()),
        None => sign_grant(
            roots,
            server,
            &member.user_id,
            record.profile.grant_generation(server),
        ),
    }
}

pub(super) fn export(path: &Path, vault: &impl Vault) -> Result<(Vec<u8>, String), ApiError> {
    let (root, mut body) = portable(path, vault)?;
    body.stats = crate::stats::packed(path)
        .map_err(storage_error)?
        .iter()
        .map(|part| STANDARD.encode(part))
        .collect();
    format::seal(root.as_ref(), &body)
}

pub(super) fn transfer(path: &Path, vault: &impl Vault) -> Result<Zeroizing<Vec<u8>>, ApiError> {
    let (root, body) = portable(path, vault)?;
    let mut bytes = Zeroizing::new(root.to_vec());
    serde_json::to_writer(&mut *bytes, &body).map_err(storage_error)?;
    Ok(bytes)
}

pub(super) fn restore(
    path: &Path,
    file: &[u8],
    words: &str,
    vault: &impl Vault,
) -> Result<String, ApiError> {
    let (root, body) = format::open(file, words)?;
    let destination = super::selection::import_path(path, &root, vault)?;
    let parts = body.parts()?;
    let name = install_portable(&destination, &root, body, vault)?;
    // The profile is back and cannot be restored twice, so a full disk here
    // must not look like a failed restore.
    let _ = crate::stats::restore(&destination, parts);
    Ok(name)
}

pub(super) fn install_transfer(
    path: &Path,
    bytes: &[u8],
    vault: &impl Vault,
) -> Result<String, ApiError> {
    let (root, json) = bytes.split_first_chunk::<32>().ok_or_else(damaged)?;
    let body: Body = serde_json::from_slice(json).map_err(|_| damaged())?;
    body.validate()?;
    let destination = super::selection::import_path(path, root, vault)?;
    install_portable(&destination, root, body, vault)
}

fn install_portable(
    path: &Path,
    root: &[u8; 32],
    body: Body,
    vault: &impl Vault,
) -> Result<String, ApiError> {
    let mut roots = Zeroizing::new([0u8; 64]);
    roots[..32].copy_from_slice(root);
    getrandom::fill(&mut roots[32..]).map_err(storage_error)?;
    install(path, body.profile, body.grants, body.relay, &roots, vault)
}

fn save_new(path: &Path, bytes: &[u8]) -> Result<(), ApiError> {
    crate::safe_write::create_new(path, bytes).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            ApiError::new("backup_exists", "There is already a file with that name. Choose a new name to keep your earlier backup and its words.")
        } else {
            file_error(e)
        }
    })
}

#[derive(Default)]
pub(crate) struct PendingBackup(Mutex<Option<(Id, Vec<u8>)>>);

#[derive(Serialize)]
pub(crate) struct Selected {
    id: Id,
    filename: String,
}

#[derive(Serialize)]
pub(crate) struct Saved {
    filename: String,
    words: String,
}

async fn pick(window: &tauri::Window, save: bool) -> Result<Option<PathBuf>, ApiError> {
    if window.label() != "main" {
        return Err(file_error("window"));
    }
    crate::file_dialog::FileDialog {
        title: if save {
            "Save profile backup"
        } else {
            "Choose a backup file"
        },
        filter: "Sideband profile backup",
        extensions: &["sideband-backup"],
        save_as: save.then_some("My profile.sideband-backup".into()),
    }
    .pick(window)
    .await
    .map_err(|()| file_error("picker"))
}

#[tauri::command]
pub(crate) async fn save_profile_backup(
    window: tauri::Window,
    state: State<'_, AppState>,
    profile_id: Option<String>,
) -> Result<Option<Saved>, ApiError> {
    let Some(file) = pick(&window, true).await? else {
        return Ok(None);
    };
    let _operation = state.profile_writes.lock().await;
    let path = match profile_id {
        Some(slot) => super::selection::path_for(&state.profile_path, &slot)?,
        None => super::selection::default_path(&state.profile_path)?,
    };
    tokio::task::spawn_blocking(move || {
        let (bytes, words) = export(&path, &vault::System)?;
        save_new(&file, &bytes)?;
        // Grants for a server still applying a removal are cancelled there
        // later, so the notice stays until every removal has finished.
        if let Some(mut rec) = record(&path)?
            && rec.backup_after_removal
            && rec.removing.is_empty()
        {
            rec.backup_after_removal = false;
            catalog::persist(&path, &rec)?;
        }
        Ok(Some(Saved {
            filename: file
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            words,
        }))
    })
    .await
    .map_err(storage_error)?
}

#[tauri::command]
pub(crate) async fn choose_profile_backup(
    window: tauri::Window,
    pending: State<'_, PendingBackup>,
) -> Result<Option<Selected>, ApiError> {
    let Some(path) = pick(&window, false).await? else {
        return Ok(None);
    };
    let (filename, bytes) = tokio::task::spawn_blocking(move || {
        let mut bytes = Vec::new();
        fs::File::open(&path)
            .map_err(file_error)?
            .take(format::MAX_FILE as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(file_error)?;
        format::inspect(&bytes)?;
        Ok::<_, ApiError>((
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            bytes,
        ))
    })
    .await
    .map_err(storage_error)??;
    let id = Id::generate();
    *lock(&pending.0) = Some((id, bytes));
    Ok(Some(Selected { id, filename }))
}

#[tauri::command]
pub(crate) async fn restore_profile_backup(
    window: tauri::Window,
    state: State<'_, AppState>,
    pending: State<'_, PendingBackup>,
    id: Id,
    words: String,
) -> Result<String, ApiError> {
    let words = Zeroizing::new(words);
    if window.label() != "main" {
        return Err(file_error("window"));
    }
    let _operation = state.profile_writes.lock().await;
    let bytes = lock(&pending.0)
        .as_ref()
        .filter(|(selected, _)| *selected == id)
        .map(|(_, bytes)| bytes.clone())
        .ok_or_else(|| {
            ApiError::new("backup_missing", "Choose the backup file you saved first.")
        })?;
    let path = state.profile_path.clone();
    let name = tokio::task::spawn_blocking(move || restore(&path, &bytes, &words, &vault::System))
        .await
        .map_err(storage_error)??;
    state.directory_changed();
    let mut slot = lock(&pending.0);
    if slot.as_ref().is_some_and(|(selected, _)| *selected == id) {
        *slot = None;
    }
    Ok(name)
}

#[cfg(test)]
mod tests;
