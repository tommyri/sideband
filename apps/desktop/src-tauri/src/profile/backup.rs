use super::{
    Vault,
    catalog::{self, PortableProfile},
    install, locked, record, storage_error, vault,
};
use crate::{
    state::{AppState, lock},
    types::ApiError,
};
use serde::{Deserialize, Serialize};
use ss_client_core::{profile::ProfileCredentials, v1};
use ss_core::Id;
use ss_net::pins::ServerId;
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::State;
use zeroize::Zeroizing;
mod format;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux::pick;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Grant {
    source: Vec<u8>,
    authorization: Vec<u8>,
    // Omitted at 0 so files and copies with older grants keep their shape.
    #[serde(default, skip_serializing_if = "is_zero")]
    generation: u64,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // The signature serde requires.
const fn is_zero(value: &u64) -> bool {
    *value == 0
}

impl Grant {
    /// Sign a recovery grant for `user` with this installation's device key,
    /// at the server's latest grant generation as this device knows it.
    pub(super) fn sign(
        roots: &[u8],
        server: &ServerId,
        user: &str,
        generation: u64,
    ) -> Result<Self, ApiError> {
        let (root, device) = roots.split_first_chunk::<32>().ok_or_else(locked)?;
        let device = device.try_into().map_err(|_| locked())?;
        let user = user.parse().map_err(storage_error)?;
        let keys = ProfileCredentials::new(root, device, server, String::new(), String::new())
            .map_err(crate::commands::api_error)?;
        let proof = keys.recovery_grant(user, generation);
        Ok(Self {
            source: proof.source.to_vec(),
            authorization: proof.authorization.to_vec(),
            generation,
        })
    }
    /// A removal on the server cancels grants from older generations.
    pub(super) const fn generation(&self) -> u64 {
        self.generation
    }
    pub(super) fn is_well_formed(&self) -> bool {
        // The server stores generations as signed 64-bit integers.
        self.source.len() == 32
            && self.authorization.len() == 64
            && i64::try_from(self.generation).is_ok()
    }
    #[cfg(test)]
    pub(super) fn example() -> Self {
        Self {
            source: vec![1; 32],
            authorization: vec![2; 64],
            generation: 0,
        }
    }
    #[cfg(test)]
    pub(super) fn example_at(generation: u64) -> Self {
        Self {
            generation,
            ..Self::example()
        }
    }
    pub(super) fn to_wire(&self) -> v1::RecoveryGrant {
        v1::RecoveryGrant {
            source: self.source.clone().into(),
            authorization: self.authorization.clone().into(),
            generation: self.generation,
        }
    }
}
pub(super) type Grants = BTreeMap<String, Grant>;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Body {
    profile: PortableProfile,
    grants: Grants,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    relay: Option<super::relay::SyncServer>,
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
        Ok(())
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
    let roots = vault.read(&record.key_id)?;
    let root: &[u8; 32] = roots.first_chunk().ok_or_else(locked)?;
    let mut grants = BTreeMap::new();
    for member in &record.memberships {
        let server = member.server_id()?;
        let grant = current_grant(&record, &roots, &server, member)?;
        grants.insert(server.as_str().to_owned(), grant);
    }
    let body = Body {
        relay: super::relay::chosen(path, &record.key_id)?,
        profile: PortableProfile {
            preferences: super::selection::effective(path, &record)?,
            names: super::selection::effective_names(path, &record)?,
            name: record.name,
            photo: record.photo,
            memberships: record.memberships,
            // Membership history stays with the sync server. A restored or
            // paired installation starts its own from these memberships.
            roster: BTreeMap::default(),
            relays: None,
            devices: BTreeMap::default(),
        },
        grants,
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
    match record.recovery_grants.get(server.as_str()) {
        Some(pending) => Ok(pending.clone()),
        None => Grant::sign(
            roots,
            server,
            &member.user_id,
            record.grant_generation(server),
        ),
    }
}

fn export(path: &Path, vault: &impl Vault) -> Result<(Vec<u8>, String), ApiError> {
    let (root, body) = portable(path, vault)?;
    format::seal(root.as_ref(), &body)
}

pub(super) fn transfer(path: &Path, vault: &impl Vault) -> Result<Zeroizing<Vec<u8>>, ApiError> {
    let (root, body) = portable(path, vault)?;
    let mut bytes = Zeroizing::new(root.to_vec());
    serde_json::to_writer(&mut *bytes, &body).map_err(storage_error)?;
    Ok(bytes)
}

fn restore(path: &Path, file: &[u8], words: &str, vault: &impl Vault) -> Result<String, ApiError> {
    if record(path)?.is_some() {
        return Err(already_exists());
    }
    let (root, body) = format::open(file, words)?;
    install_portable(path, &root, body, vault)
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
    let mut file =
        tempfile::NamedTempFile::new_in(path.parent().ok_or_else(|| file_error("path"))?)
            .map_err(file_error)?;
    file.write_all(bytes).map_err(file_error)?;
    file.as_file().sync_all().map_err(file_error)?;
    file.persist_noclobber(path).map_err(|e| if e.error.kind() == std::io::ErrorKind::AlreadyExists {
        ApiError::new("backup_exists","There is already a file with that name. Choose a new name to keep your earlier backup and its words.")
    } else { file_error(e) })?;
    Ok(())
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

#[cfg(any(target_os = "macos", target_os = "windows"))]
async fn pick(window: &tauri::Window, save: bool) -> Result<Option<PathBuf>, ApiError> {
    if window.label() != "main" {
        return Err(file_error("window"));
    }
    let dialog = rfd::AsyncFileDialog::new()
        .set_parent(window)
        .add_filter("Sideband profile backup", &["sideband-backup"]);
    let file = if save {
        dialog
            .set_file_name("My profile.sideband-backup")
            .save_file()
            .await
    } else {
        dialog.pick_file().await
    };
    Ok(file.map(|f| f.path().to_owned()))
}
#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
fn pick(_: &tauri::Window, _: bool) -> std::future::Ready<Result<Option<PathBuf>, ApiError>> {
    std::future::ready(Err(ApiError::new(
        "profile_unavailable",
        "Profile backups are unavailable on this platform.",
    )))
}

#[tauri::command]
pub(crate) async fn save_profile_backup(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<Option<Saved>, ApiError> {
    let Some(file) = pick(&window, true).await? else {
        return Ok(None);
    };
    let _operation = state.operations.lock().await;
    let path = state.profile_path.clone();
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
    let _operation = state.operations.lock().await;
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
