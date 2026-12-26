//! Membership metadata lives in the app directory. The long-lived signing
//! secrets stay in the operating system's credential store.

use crate::{safe_write, state::AppState, types::ApiError};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use ss_client_core::{Credentials, profile::ProfileCredentials};
use ss_net::pins::ServerId;
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};
use tauri::State;
use zeroize::Zeroizing;

pub(crate) mod backup;
pub(crate) mod catalog;
pub(crate) mod devices;
#[cfg(test)]
mod loopback_relay;
pub(crate) mod management;
pub(crate) mod pairing;
pub(crate) mod photos;
pub(crate) mod relay;
pub(crate) mod selection;
pub(crate) mod server_password;
mod vault;

pub(crate) use ss_client_core::profile::roster;
use ss_client_core::profile::{PolicyError, ProfileState};

impl From<PolicyError> for ApiError {
    fn from(error: PolicyError) -> Self {
        let code = match &error {
            PolicyError::InvalidProfile => "invalid_profile",
            PolicyError::InvalidPreference => "invalid_preference",
            PolicyError::InvalidServerName => "invalid_server_name",
            PolicyError::ChoiceChanged => "profile_choice_changed",
            PolicyError::MissingProfile => return catalog::missing(),
            PolicyError::MembershipChanged => "membership_changed",
            PolicyError::InvalidServer | PolicyError::Server(_) => "invalid_server",
            PolicyError::InvalidPort(detail) => {
                return ApiError::new("invalid_server", error.to_string())
                    .with_detail(detail.to_string());
            }
            PolicyError::Encoding(detail) => return storage_error(detail),
        };
        ApiError::new(code, error.to_string())
    }
}

#[derive(Serialize, Deserialize)]
struct Record {
    // Keep existing profile.json keys at the top level.
    #[serde(flatten)]
    profile: ProfileState,
    // Local comparison point for an explicit sync after editing this device's profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    previous_appearance: Option<String>,
    // None for legacy private photos, zero after declining, positive for a
    // published photo or an explicit removal. Never infer consent from bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    photo_revision: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    paired_relay: Option<relay::SyncServer>,
    // This computer's name in the device list. Chosen once from the system.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    device_name: Option<String>,
    // The device list as last merged with the sync copy, this computer included.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    devices: devices::Directory,
    // Removals this computer started: for each server yet to apply one, the
    // device key to remove there, as listed when the removal started.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    removing: std::collections::BTreeMap<String, devices::Queue>,
    // A removal cancelled earlier backups; cleared by saving a new one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    backup_after_removal: bool,
    // Stats from before this Unix millisecond are deleted on every computer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stats_cleared: Option<i64>,
}

/// The later of two marks. A computer with its clock set ahead must not keep
/// deleting everyone's new stats, so one from the future is dropped.
fn latest_clear(a: Option<i64>, b: Option<i64>) -> Option<i64> {
    const DAY: i64 = 24 * 60 * 60 * 1000;
    let limit = chrono::Utc::now().timestamp_millis().saturating_add(DAY);
    a.max(b)
        .filter(|&at| at <= limit)
        .or_else(|| a.min(b).filter(|&at| at <= limit))
}

/// What the stats need to know about their profile.
pub(crate) struct StatsOwner {
    pub(crate) key_id: String,
    /// Names this installation of the profile in its parts.
    pub(crate) computer: String,
    /// The member deleted every record from before this.
    pub(crate) cleared: Option<i64>,
    /// The profile has sync servers.
    pub(crate) synced: bool,
}

pub(crate) fn stats_owner(path: &Path) -> Result<Option<StatsOwner>, ApiError> {
    let Some(record) = record(path)? else {
        return Ok(None);
    };
    Ok(Some(StatsOwner {
        synced: relay::chosen(path, &record.profile.key_id)?.is_some(),
        cleared: latest_clear(record.stats_cleared, None),
        computer: selection::actor(&record.profile.key_id),
        key_id: record.profile.key_id,
    }))
}

/// Note that the member deleted their stats at `now`. The caller holds
/// `profile_writes`.
pub(crate) fn clear_stats(path: &Path, now: i64) -> Result<(), ApiError> {
    let mut record = record(path)?.ok_or_else(catalog::missing)?;
    record.stats_cleared = record.stats_cleared.max(Some(now));
    catalog::persist(path, &record)
}

// Local-only association for a reinstalled profile. It never leaves in a
// portable snapshot, pairing transfer, server sign-in or encrypted relay copy.
fn local_identity(root: &[u8]) -> String {
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, root);
    URL_SAFE_NO_PAD.encode(ring::hmac::sign(&key, b"Sideband/local-catalog/v1").as_ref())
}

trait Vault {
    fn put(&self, id: &str, secret: &[u8]) -> Result<(), ApiError>;
    fn read(&self, id: &str) -> Result<Zeroizing<Vec<u8>>, ApiError>;
    fn remove(&self, id: &str) -> Result<(), ApiError>;
}

fn locked() -> ApiError {
    ApiError::new(
        "profile_locked",
        "Could not open your profile keys. Check that your system credential store is unlocked.",
    )
}

fn storage_error(_: impl std::fmt::Display) -> ApiError {
    ApiError::new(
        "profile_storage",
        "Could not read or save the local profile.",
    )
}

/// Windows refuses to replace a file that is open, and the server list reads
/// these files while a profile is being saved. Held only for the disk access.
static FILES: std::sync::RwLock<()> = std::sync::RwLock::new(());

fn read_file<T: serde::de::DeserializeOwned>(path: &Path) -> Result<Option<T>, ApiError> {
    let bytes = {
        let _reading = FILES
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        fs::read(path)
    };
    match bytes {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(storage_error),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(storage_error(error)),
    }
}

fn save_file(path: &Path, data: &impl Serialize) -> Result<(), ApiError> {
    let json = serde_json::to_vec(data).map_err(storage_error)?;
    let file = safe_write::prepare(path, &json).map_err(storage_error)?;
    let _writing = FILES
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    file.persist(path).map(drop).map_err(storage_error)
}

fn record(path: &Path) -> Result<Option<Record>, ApiError> {
    read_file(path)
}

/// The profile a connection attempt signs in with. The attempt holds no lock
/// while it waits, so it checks this again before it saves or publishes.
pub(crate) struct Chosen {
    pub id: String,
    pub path: PathBuf,
    key_id: String,
    /// Reconnects a saved membership instead of joining.
    member: bool,
}

impl Chosen {
    pub fn read(id: &str, path: PathBuf, member: bool) -> Result<Self, ApiError> {
        let key_id = record(&path)?.ok_or_else(catalog::missing)?.profile.key_id;
        Ok(Self {
            id: id.to_owned(),
            path,
            key_id,
            member,
        })
    }

    /// Call under `AppState::profile_writes`. The slot must hold the same
    /// profile as before. A saved membership must still be there: another
    /// device can have removed it.
    pub fn check(&self, server: &ServerId, joined: bool) -> Result<(), ApiError> {
        let current = record(&self.path)?
            .filter(|current| current.profile.key_id == self.key_id)
            .ok_or_else(|| {
                ApiError::new(
                    "membership_changed",
                    "This account changed. Review the profiles and try again.",
                )
            })?;
        if (self.member || joined) && current.profile.membership(server).is_none() {
            return Err(membership_missing());
        }
        Ok(())
    }
}

fn membership_missing() -> ApiError {
    ApiError::new(
        "membership_missing",
        "This server membership is no longer saved on this computer. Use Sign-in options to reconnect.",
    )
}

fn existing(record: Record, requested: &str) -> Result<String, ApiError> {
    if record.profile.name == requested {
        Ok(record.profile.name)
    } else {
        Err(ApiError::new(
            "profile_exists",
            "This installation already has a profile.",
        ))
    }
}

fn create(path: &Path, name: &str, vault: &impl Vault) -> Result<String, ApiError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
        return Err(ApiError::new(
            "invalid_name",
            "Enter a profile name between 1 and 64 characters.",
        ));
    }
    if let Some(current) = record(path)? {
        return existing(current, name);
    }
    let mut roots = Zeroizing::new([0_u8; 64]);
    getrandom::fill(roots.as_mut()).map_err(storage_error)?;
    match install(
        path,
        catalog::PortableProfile {
            name: name.to_owned(),
            photo: None,
            photo_revision: None,
            preferences: std::collections::BTreeMap::new(),
            names: std::collections::BTreeMap::new(),
            memberships: Vec::new(),
            roster: std::collections::BTreeMap::new(),
            relays: None,
            devices: std::collections::BTreeMap::new(),
            stats_cleared: None,
        },
        backup::Grants::new(),
        None,
        &roots,
        vault,
    ) {
        Err(error) if error.code == "profile_exists" => {
            existing(record(path)?.ok_or_else(catalog::missing)?, name)
        }
        result => result,
    }
}

// Publish the descriptor last. A failed import cannot replace the current profile
// or partially publish its restored memberships, pins or credential-store item.
fn install(
    path: &Path,
    portable: catalog::PortableProfile,
    recovery_grants: backup::Grants,
    paired_relay: Option<relay::SyncServer>,
    roots: &[u8; 64],
    vault: &impl Vault,
) -> Result<String, ApiError> {
    if management::pending(path)
        .try_exists()
        .map_err(storage_error)?
    {
        return Err(management::unfinished());
    }
    let parent = path
        .parent()
        .ok_or_else(|| storage_error("missing directory"))?;
    fs::create_dir_all(parent).map_err(storage_error)?;
    let mut id = [0; 16];
    getrandom::fill(&mut id).map_err(storage_error)?;
    let descriptor = Record {
        profile: ProfileState {
            name: portable.name,
            photo: portable.photo,
            key_id: URL_SAFE_NO_PAD.encode(id),
            identity: Some(local_identity(&roots[..32])),
            memberships: portable.memberships,
            preferences: portable.preferences,
            names: portable.names,
            recovery_grants,
            grant_generations: std::collections::BTreeMap::new(),
            synced_grants: std::collections::BTreeMap::new(),
            hold_grants: false,
            roster: portable.roster,
            synced: None,
        },
        previous_appearance: None,
        photo_revision: portable.photo_revision,
        paired_relay,
        device_name: None,
        devices: portable.devices,
        removing: std::collections::BTreeMap::new(),
        backup_after_removal: false,
        stats_cleared: portable.stats_cleared,
    };
    let json = serde_json::to_vec(&descriptor).map_err(storage_error)?;
    let file = safe_write::prepare(path, &json).map_err(storage_error)?;
    vault.put(&descriptor.profile.key_id, roots)?;
    match file.persist_noclobber(path) {
        Ok(_) => Ok(descriptor.profile.name),
        Err(error) => {
            vault.remove(&descriptor.profile.key_id)?;
            if error.error.kind() == ErrorKind::AlreadyExists {
                return Err(backup::already_exists());
            }
            Err(storage_error(error))
        }
    }
}

pub(crate) enum SignIn {
    WithUsername { username: String, invite: String },
    SavedMembership,
    Startup { user_id: String },
}

#[cfg(test)]
fn profile_credentials(
    path: &Path,
    server: &ServerId,
    sign_in: SignIn,
    vault: &impl Vault,
) -> Result<Credentials, ApiError> {
    unlock_credentials(path, server, sign_in, vault, None)
}

fn unlock_credentials(
    path: &Path,
    server: &ServerId,
    sign_in: SignIn,
    vault: &impl Vault,
    cache: Option<&relay::RelayKeys>,
) -> Result<Credentials, ApiError> {
    let record = record(path)?
        .ok_or_else(|| ApiError::new("profile_missing", "Create a local profile first."))?;
    let member = record.profile.membership(server);
    let (username, invite) = match sign_in {
        SignIn::WithUsername { username, invite } => (username, invite),
        SignIn::SavedMembership | SignIn::Startup { .. } => {
            let member = member.ok_or_else(membership_missing)?;
            if let SignIn::Startup { user_id } = sign_in
                && member.user_id != user_id
            {
                return Err(PolicyError::MembershipChanged.into());
            }
            (member.username.clone(), String::new())
        }
    };
    let roots = vault.read(&record.profile.key_id)?;
    let (membership, device) = roots.split_first_chunk::<32>().ok_or_else(locked)?;
    let device = device.try_into().map_err(|_| locked())?;
    let mut scoped = ProfileCredentials::new(membership, device, server, username, invite)
        .map_err(crate::commands::api_error)?;
    if let Some(member) = member {
        let user = member.user_id.parse().map_err(storage_error)?;
        scoped = if let Some(grants) = record.profile.recovery_grants.get(server.as_str()) {
            scoped.recovering(user, grants.to_wire())
        } else {
            scoped.existing_member(user)
        };
    }
    if let Some(cache) = cache {
        for chosen in relay::chosen_all(path, &record.profile.key_id).unwrap_or_default() {
            if let Ok(id) = crate::commands::parse_server_id(&chosen.id)
                && let Ok(key) = ss_client_core::profile_sync::RelayKey::new(membership, id.clone())
            {
                cache.remember(record.profile.key_id.clone(), id, key);
            }
        }
    }
    Ok(Credentials::Profile(Box::new(scoped)))
}

/// Read only the recoverable half. The device root remains installation-local.
pub(crate) fn membership_root(path: &Path) -> Result<Zeroizing<[u8; 32]>, ApiError> {
    let rec = record(path)?.ok_or_else(catalog::missing)?;
    read_membership_root(&rec.profile.key_id, &vault::System)
}

fn read_membership_root(key_id: &str, vault: &impl Vault) -> Result<Zeroizing<[u8; 32]>, ApiError> {
    let roots = vault.read(key_id)?;
    let roots: &[u8; 64] = roots.as_slice().try_into().map_err(|_| locked())?;
    Ok(Zeroizing::new(
        roots[..32].try_into().map_err(|_| locked())?,
    ))
}

#[tauri::command]
pub async fn get_local_profile(state: State<'_, AppState>) -> Result<Option<String>, ApiError> {
    let path = state.profile_path.clone();
    tokio::task::spawn_blocking(move || {
        let profile = record(&selection::default_path(&path)?)?;
        vault::available(profile.as_ref().map(|p| p.profile.key_id.as_str()))?;
        Ok(profile.map(|p| p.profile.name))
    })
    .await
    .map_err(storage_error)?
}

fn appearance_id(name: &str, photo: Option<&str>, revision: Option<i64>) -> String {
    let mut hash = ring::digest::Context::new(&ring::digest::SHA256);
    hash.update(name.as_bytes());
    hash.update(&[0]);
    hash.update(photo.unwrap_or_default().as_bytes());
    if let Some(revision) = revision {
        hash.update(&revision.to_be_bytes());
    }
    URL_SAFE_NO_PAD.encode(hash.finish().as_ref())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileDetails {
    name: String,
    photo: Option<String>,
    photo_revision: Option<i64>,
    editor_revision: String,
    delivery: Vec<photos::Delivery>,
}

impl ProfileDetails {
    fn read(current: &Record) -> Self {
        let appearance = appearance_id(
            &current.profile.name,
            current.profile.photo.as_deref(),
            current.photo_revision,
        );
        Self {
            name: current.profile.name.clone(),
            photo: current.profile.photo.clone(),
            photo_revision: current.photo_revision,
            // Bind the draft to one installation of this slot as well as its saved contents.
            editor_revision: appearance_id(&current.profile.key_id, Some(&appearance), None),
            delivery: Vec::new(),
        }
    }
}

#[tauri::command]
pub async fn get_profile_details(
    state: State<'_, AppState>,
    profile_id: Option<String>,
) -> Result<Option<ProfileDetails>, ApiError> {
    let path = state.profile_path.clone();
    tokio::task::spawn_blocking(move || {
        let path = match profile_id.as_deref() {
            None => selection::default_path(&path)?,
            Some(slot) => selection::path_for(&path, slot)?,
        };
        Ok(record(&path)?.as_ref().map(ProfileDetails::read))
    })
    .await
    .map_err(storage_error)?
}

#[tauri::command]
pub async fn edit_local_profile(
    state: State<'_, AppState>,
    name: String,
    photo: Option<String>,
    profile_id: String,
    editor_revision: String,
    photo_action: Option<photos::Action>,
) -> Result<ProfileDetails, ApiError> {
    let operation = state.profile_writes.lock().await;
    let path = selection::path_for(&state.profile_path, &profile_id)?;
    let current = tokio::task::spawn_blocking(move || {
        let name = name.trim().to_owned();
        if !catalog::valid_name(&name, 64) {
            return Err(ApiError::new(
                "invalid_name",
                "Enter a profile name between 1 and 64 characters.",
            ));
        }
        if !catalog::valid_photo(photo.as_deref()) {
            return Err(ApiError::new(
                "invalid_photo",
                "Choose a new profile photo and try again.",
            ));
        }
        let mut current = record(&path)?.ok_or_else(catalog::missing)?;
        if ProfileDetails::read(&current).editor_revision != editor_revision {
            return Err(photos::changed());
        }
        let before = appearance_id(
            &current.profile.name,
            current.profile.photo.as_deref(),
            current.photo_revision,
        );
        photos::apply(&mut current, photo, photo_action)?;
        current.profile.name = name;
        if current.previous_appearance.is_none() {
            current.previous_appearance = Some(before);
        }
        catalog::persist(&path, &current)?;
        Ok(current)
    })
    .await
    .map_err(storage_error)??;
    state.directory_changed();
    state.profile_sync.nudge();
    drop(operation);
    let mut result = ProfileDetails::read(&current);
    if matches!(
        photo_action,
        Some(photos::Action::Publish | photos::Action::Remove)
    ) {
        result.delivery = photos::deliver(&state, &profile_id, &current, None).await?;
    }
    Ok(result)
}

#[tauri::command]
pub async fn create_local_profile(
    state: State<'_, AppState>,
    name: String,
) -> Result<String, ApiError> {
    let _operation = state.profile_writes.lock().await;
    let path = state.profile_path.clone();
    tokio::task::spawn_blocking(move || create(&path, &name, &vault::System))
        .await
        .map_err(storage_error)?
}

pub(crate) async fn credentials(
    cache: std::sync::Arc<relay::RelayKeys>,
    path: PathBuf,
    server: ServerId,
    sign_in: SignIn,
) -> Result<Credentials, ApiError> {
    tokio::task::spawn_blocking(move || {
        unlock_credentials(&path, &server, sign_in, &vault::System, Some(&cache))
    })
    .await
    .map_err(storage_error)?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        collections::HashMap,
        sync::{Arc, Mutex},
    };

    pub(super) fn sample_photo() -> String {
        use base64::{Engine as _, engine::general_purpose::STANDARD};
        let mut jpeg = std::io::Cursor::new(Vec::new());
        // As large as the editor saves them, so that sync, pairing and backups
        // are tested with a full-size photo.
        image::RgbImage::from_fn(512, 512, |x, y| {
            image::Rgb([x ^ y, x / 2, y / 2].map(|v| v.to_le_bytes()[0]))
        })
        .write_to(&mut jpeg, image::ImageFormat::Jpeg)
        .unwrap();
        format!(
            "data:image/jpeg;base64,{}",
            STANDARD.encode(jpeg.into_inner())
        )
    }

    // Shared between the simulated devices of a test and the sync task.
    #[derive(Clone, Default)]
    pub(super) struct MemoryVault(Arc<Mutex<HashMap<String, Zeroizing<Vec<u8>>>>>);

    impl Vault for MemoryVault {
        fn put(&self, id: &str, secret: &[u8]) -> Result<(), ApiError> {
            self.0
                .lock()
                .unwrap()
                .insert(id.to_owned(), Zeroizing::new(secret.to_owned()));
            Ok(())
        }
        fn read(&self, id: &str) -> Result<Zeroizing<Vec<u8>>, ApiError> {
            self.0.lock().unwrap().get(id).cloned().ok_or_else(locked)
        }
        fn remove(&self, id: &str) -> Result<(), ApiError> {
            self.0.lock().unwrap().remove(id);
            Ok(())
        }
    }

    #[test]
    fn an_attempt_stops_when_its_profile_or_membership_changed_meanwhile() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("profile.json");
        let vault = MemoryVault::default();
        create(&path, "Alice", &vault).unwrap();
        let server = ServerId::new("games.example", 443).unwrap();
        let member = catalog::Membership {
            host: "games.example".into(),
            name: "Games".into(),
            port: 443,
            https_port: 8443,
            username: "alice".into(),
            user_id: ss_core::Id::generate().to_string(),
            trust: ss_net::pins::TrustPolicy::PublicCertificate,
        };
        let joining = Chosen::read("primary", path.clone(), false).unwrap();
        joining.check(&server, false).unwrap();
        assert!(joining.check(&server, true).is_err());
        catalog::remember(&path, member.clone()).unwrap();
        let returning = Chosen::read("primary", path.clone(), true).unwrap();
        returning.check(&server, false).unwrap();
        returning.check(&server, true).unwrap();
        // Another device removed the membership.
        catalog::forget(&path, &server).unwrap();
        assert_eq!(
            returning.check(&server, false).unwrap_err().code,
            "membership_missing"
        );
        // Another profile took the slot, even as a member of the same server.
        fs::remove_file(&path).unwrap();
        assert!(joining.check(&server, false).is_err());
        create(&path, "Bob", &vault).unwrap();
        catalog::remember(&path, member).unwrap();
        for chosen in [&joining, &returning] {
            assert_eq!(
                chosen.check(&server, true).unwrap_err().code,
                "membership_changed"
            );
        }
    }

    #[test]
    fn existing_flat_profile_metadata_round_trips_with_host_device_fields() {
        let stored = serde_json::json!({
            "name": "Studio", "key_id": "vault-item", "identity": "stable",
            "device_name": "Laptop", "previous_appearance": "previous",
            "backup_after_removal": true,
            "grant_generations": {"friends.example:443": 2},
            "synced_grants": {"friends.example:443": 1},
            "synced": "roster-digest"
        });
        let mut record: Record = serde_json::from_value(stored.clone()).unwrap();
        assert_eq!(record.profile.choice_key(), "stable");
        assert_eq!(record.device_name.as_deref(), Some("Laptop"));
        record.profile.hold_grants = true;
        assert_eq!(serde_json::to_value(record).unwrap(), stored);
    }

    #[test]
    fn reconnect_requires_a_recorded_membership_before_opening_profile_keys() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("profile.json");
        let vault = MemoryVault::default();
        create(&path, "Alice", &vault).unwrap();
        let other = ServerId::new("new.example", 443).unwrap();
        let locked_vault = MemoryVault::default();
        let result = profile_credentials(&path, &other, SignIn::SavedMembership, &locked_vault);
        assert_eq!(result.err().unwrap().code, "membership_missing");
    }

    #[test]
    fn creating_and_reopening_a_profile_preserves_its_secrets() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("profile.json");
        let vault = MemoryVault::default();
        assert!(record(&path).unwrap().is_none());
        assert_eq!(create(&path, "   Alice   ", &vault).unwrap(), "Alice");
        let saved: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let item = saved["key_id"].as_str().unwrap();
        let roots = vault.read(item).unwrap();
        assert_eq!(
            saved,
            serde_json::json!({"name":"Alice","key_id":item,"identity":local_identity(&roots[..32])})
        );
        assert_eq!(roots.len(), 64);
        assert_ne!(roots[..32], roots[32..]);
        create(&path, "Alice", &vault).unwrap();
        assert_eq!(
            create(&path, "Bob", &vault).unwrap_err().code,
            "profile_exists"
        );
        assert_eq!(vault.0.lock().unwrap().len(), 1);
        assert_eq!(vault.read(item).unwrap(), roots);
        let credentials = || {
            profile_credentials(
                &path,
                &ServerId::new("example.org", 443).unwrap(),
                SignIn::WithUsername {
                    username: "alice".into(),
                    invite: String::new(),
                },
                &vault,
            )
        };
        assert!(credentials().is_ok());
        vault.remove(item).unwrap();
        assert_eq!(credentials().err().unwrap().code, "profile_locked");
        assert!(vault.0.lock().unwrap().is_empty());
    }
}
