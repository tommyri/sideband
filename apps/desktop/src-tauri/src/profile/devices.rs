//! The computers that use this profile, and removing a lost one.
//!
//! Each installation describes itself in the encrypted sync copy under its
//! actor (see [`super::selection::actor`]): a name, its platform and its public
//! device key for each server it holds. Only that installation writes its own
//! entry, at a higher revision each time. Any device may mark another entry
//! removed. Merging never clears the mark, so a late copy, a replayed copy or a
//! restored backup can't list a removed computer again.
//!
//! The removing computer keeps a queue of the servers that haven't applied
//! the removal yet. It retries them on every sync pass, after a restart and
//! when asked, starting with the sync server: a server that applies the
//! removal cancels outstanding recovery grants, and surviving devices then
//! publish new ones in the copy.
use super::{Record, catalog, record, relay, selection::actor};
use crate::{
    commands::{api_error, parse_server_id},
    state::AppState,
    types::ApiError,
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use ss_client_core::{ServerAddr, profile::devices::ProfileDevices};
use ss_net::pins::{PinStore, ServerId};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use tauri::State;
use ts_rs::TS;

/// Far beyond any real number of writes; a copy can't exhaust the counter.
const MAX_REVISION: u64 = 1 << 48;

/// Entries by installation actor.
pub(crate) type Directory = BTreeMap<String, DeviceEntry>;

/// Servers yet to apply one removal, each with the key to remove there.
/// `None` only cancels outstanding recovery grants on that server.
pub(crate) type Queue = BTreeMap<String, Option<String>>;

/// One installation's self-description in the sync copy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct DeviceEntry {
    /// The writer's own counter. A higher revision replaces the entry.
    pub revision: u64,
    /// The computer's name, up to 64 characters.
    pub name: String,
    /// `macOS`, `Windows` or `Linux`.
    pub platform: String,
    /// Unpadded base64url Ed25519 device public key by canonical server address.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub keys: BTreeMap<String, String>,
    /// Unix milliseconds when another device removed this one. Permanent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed: Option<u64>,
}

fn invalid() -> ApiError {
    ApiError::new(
        "invalid_profile",
        "The profile contains invalid device details.",
    )
}

/// Merge `other` into `into`. Commutative and idempotent.
pub(super) fn merge(into: &mut Directory, other: &Directory) {
    for (writer, theirs) in other {
        let Some(ours) = into.get_mut(writer) else {
            into.insert(writer.clone(), theirs.clone());
            continue;
        };
        let removed = match (ours.removed, theirs.removed) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        if theirs.revision > ours.revision || (theirs.revision == ours.revision && theirs > ours) {
            *ours = theirs.clone();
        }
        ours.removed = removed;
    }
}

impl PartialOrd for DeviceEntry {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
// Breaks ties between damaged replicas that reuse a revision.
impl Ord for DeviceEntry {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (&self.name, &self.platform, &self.keys).cmp(&(&other.name, &other.platform, &other.keys))
    }
}

pub(super) fn validate(directory: &Directory) -> Result<(), ApiError> {
    if directory.len() > 4096 {
        return Err(invalid());
    }
    for (writer, entry) in directory {
        if writer.len() != 64
            || !writer.bytes().all(|b| b.is_ascii_hexdigit())
            || !catalog::valid_name(&entry.name, 64)
            || entry.platform.is_empty()
            || entry.platform.chars().count() > 32
            || entry.keys.len() > 4096
            || entry.revision > MAX_REVISION
        {
            return Err(invalid());
        }
        for (server, key) in &entry.keys {
            let canonical = parse_server_id(server).map_err(|_| invalid())?;
            let decoded = URL_SAFE_NO_PAD.decode(key).map_err(|_| invalid())?;
            if canonical.as_str() != server || decoded.len() != 32 {
                return Err(invalid());
            }
        }
    }
    Ok(())
}

fn platform() -> &'static str {
    match std::env::consts::OS {
        "macos" => "macOS",
        "windows" => "Windows",
        _ => "Linux",
    }
}

/// The operating system's name for this computer, or a generic one.
fn default_name() -> String {
    #[cfg(target_os = "macos")]
    let found = std::process::Command::new("/usr/sbin/scutil")
        .args(["--get", "ComputerName"])
        .output()
        .ok()
        .and_then(|out| String::from_utf8(out.stdout).ok());
    #[cfg(target_os = "windows")]
    let found = std::env::var("COMPUTERNAME").ok();
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let found = std::fs::read_to_string("/etc/hostname").ok();
    let name: String = found.unwrap_or_default().trim().chars().take(64).collect();
    if catalog::valid_name(&name, 64) {
        name
    } else {
        match platform() {
            "macOS" => "Mac".into(),
            "Windows" => "Windows PC".into(),
            _ => "Linux computer".into(),
        }
    }
}

fn servers(rec: &Record) -> BTreeSet<String> {
    rec.profile
        .memberships
        .iter()
        .filter_map(|m| m.server_id().ok())
        .map(|id| id.as_str().to_owned())
        .collect()
}

/// Whether this installation's entry lacks a key that needs the device root.
pub(super) fn needs_roots(rec: &Record) -> bool {
    let own = rec.devices.get(&actor(&rec.profile.key_id));
    servers(rec)
        .iter()
        .any(|server| own.is_none_or(|entry| !entry.keys.contains_key(server)))
}

/// Bring this installation's entry up to date. Missing keys are derived only
/// when `roots` is given. Returns whether the entry changed.
pub(super) fn refresh_own(rec: &mut Record, roots: Option<&[u8]>) -> Result<bool, ApiError> {
    let writer = actor(&rec.profile.key_id);
    let wanted = servers(rec);
    let name = rec.device_name.get_or_insert_with(default_name).clone();
    let previous = rec.devices.get(&writer).cloned();
    let mut keys = previous
        .as_ref()
        .map(|entry| entry.keys.clone())
        .unwrap_or_default();
    keys.retain(|server, _| wanted.contains(server));
    if let Some(roots) = roots {
        let (root, device) = roots.split_first_chunk::<32>().ok_or_else(super::locked)?;
        let device: &[u8; 32] = device.try_into().map_err(|_| super::locked())?;
        for server in &wanted {
            // With the root at hand, derive every key again: the copy is no
            // authority over this computer's own keys.
            let id = parse_server_id(server)?;
            let scoped = ss_client_core::profile::ProfileCredentials::new(
                root,
                device,
                &id,
                String::new(),
                String::new(),
            )
            .map_err(api_error)?;
            keys.insert(server.clone(), URL_SAFE_NO_PAD.encode(scoped.device_key()));
        }
    }
    let entry = DeviceEntry {
        revision: previous.as_ref().map_or(0, |e| e.revision),
        name,
        platform: platform().into(),
        keys,
        removed: previous.as_ref().and_then(|e| e.removed),
    };
    if previous.as_ref() == Some(&entry) {
        return Ok(false);
    }
    let entry = DeviceEntry {
        revision: entry.revision.checked_add(1).ok_or_else(invalid)?,
        ..entry
    };
    rec.devices.insert(writer, entry);
    validate(&rec.devices)?;
    Ok(true)
}

/// Merge the directory the sync server acknowledged. Returns whether the
/// local view changed.
pub(super) fn apply(rec: &mut Record, acknowledged: &Directory) -> bool {
    let before = rec.devices.clone();
    merge(&mut rec.devices, acknowledged);
    // Only this computer writes its own name and keys. Keep them over any
    // other writer's, at a revision above it so the next sync replaces it.
    let own = actor(&rec.profile.key_id);
    if let (Some(mine), Some(merged)) = (before.get(&own), rec.devices.get_mut(&own))
        && (merged.name != mine.name
            || merged.platform != mine.platform
            || merged.keys != mine.keys)
    {
        merged.name.clone_from(&mine.name);
        merged.platform.clone_from(&mine.platform);
        merged.keys.clone_from(&mine.keys);
        merged.revision = merged.revision.saturating_add(1).min(MAX_REVISION);
    }
    // A removal another device started may finish here too, but only the
    // device that started it retries it.
    rec.devices != before
}

/// Mark `id` removed and queue its removal on every server of the profile.
fn start_removal(rec: &mut Record, id: &str, now: u64) -> Result<(), ApiError> {
    if id == actor(&rec.profile.key_id) {
        return Err(ApiError::new(
            "device_current",
            "This computer can’t remove itself. Use another linked computer.",
        ));
    }
    let entry = rec.devices.get_mut(id).ok_or_else(|| {
        ApiError::new(
            "device_missing",
            "This computer is no longer listed. Check the device list again.",
        )
    })?;
    entry.removed.get_or_insert(now);
    let target = entry.keys.clone();
    // Copy the keys now, so a later write to the removed entry can't change
    // what is removed. A key any other entry claims, removed or not, is never
    // sent: a lost computer could have listed a surviving one's key and marked
    // that computer removed.
    let mut queue = Queue::new();
    for server in servers(rec) {
        let key = target.get(&server).filter(|key| {
            !rec.devices
                .iter()
                .any(|(other, entry)| other != id && entry.keys.get(&server) == Some(key))
        });
        queue.insert(server, key.cloned());
    }
    rec.removing.insert(id.to_owned(), queue);
    rec.backup_after_removal = true;
    Ok(())
}

/// Whether a removal this computer started still waits for the sync server.
/// Until it applies, the removed computer can read the copy.
pub(super) fn sync_server_pending(rec: &Record, path: &Path) -> bool {
    let Ok(Some(relay)) = relay::chosen(path, &rec.profile.key_id) else {
        return false;
    };
    rec.removing
        .values()
        .any(|queue| queue.contains_key(&relay.id))
}

/// Sync servers first: their copy is how surviving devices hand out grants.
fn order(rec: &Record, path: &Path, pending: &Queue) -> Vec<String> {
    let first = relay::chosen(path, &rec.profile.key_id)
        .ok()
        .flatten()
        .map(|relay| relay.id);
    let mut ordered: Vec<String> = pending.keys().cloned().collect();
    ordered.sort_by_key(|server| Some(server) != first.as_ref());
    ordered
}

fn access(state: &AppState, rec: &Record, server: &ServerId) -> Option<ProfileDevices> {
    let member = rec
        .profile
        .memberships
        .iter()
        .find(|m| m.server_id().ok().as_ref() == Some(server))?;
    if let Some(client) = relay::connected_member(state, server, member) {
        return client.profile_device_access().ok();
    }
    let token = state
        .storage
        .profile_session(server, &rec.profile.key_id, &member.user_id)?;
    let policy = state.pins.policy(server).ok()??;
    let address = ServerAddr {
        host: member.host.clone(),
        port: member.port,
        https_port: member.https_port,
    };
    ProfileDevices::new(&address, policy, token).ok()
}

/// Try every pending removal once. Returns whether any server applied one.
pub(crate) async fn retry_removals(state: &AppState, path: &Path) -> Result<bool, ApiError> {
    let Some(rec) = record(path)? else {
        return Ok(false);
    };
    let mut applied = Vec::new();
    for (id, pending) in &rec.removing {
        for server in order(&rec, path, pending) {
            let Ok(server_id) = parse_server_id(&server) else {
                continue;
            };
            let Some(access) = access(state, &rec, &server_id) else {
                continue;
            };
            let key: Option<[u8; 32]> = pending
                .get(&server)
                .cloned()
                .flatten()
                .and_then(|key| URL_SAFE_NO_PAD.decode(key).ok())
                .and_then(|key| key.try_into().ok());
            if let Ok(generation) = access.remove(key.as_ref()).await {
                applied.push((id.clone(), server, generation));
            }
        }
    }
    let _write = state.profile_writes.lock().await;
    let mut rec = record(path)?.ok_or_else(catalog::missing)?;
    let memberships = servers(&rec);
    let mut changed = false;
    for (id, server, generation) in &applied {
        if let Some(pending) = rec.removing.get_mut(id) {
            changed |= pending.remove(server).is_some();
        }
        // Re-sign this device's grant at the new generation on the next sync.
        let known = rec
            .profile
            .grant_generations
            .entry(server.clone())
            .or_default();
        *known = (*known).max(*generation);
    }
    for pending in rec.removing.values_mut() {
        let before = pending.len();
        pending.retain(|server, _| memberships.contains(server));
        changed |= pending.len() != before;
    }
    rec.removing.retain(|_, pending| !pending.is_empty());
    if changed {
        catalog::persist(path, &rec)?;
    }
    Ok(!applied.is_empty())
}

/// A named computer in the device list.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct DeviceView {
    id: String,
    name: String,
    platform: String,
    current: bool,
    /// Earliest enrollment a connected server reports, Unix milliseconds.
    #[ts(type = "number | null")]
    linked_at: Option<u64>,
}

/// A device key a connected server lists that no computer names.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct UnrecognizedDevice {
    server_id: String,
    server_name: String,
    key: String,
    #[ts(type = "number")]
    linked_at: u64,
}

/// One server in a removal's progress.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct RemovalServer {
    id: String,
    name: String,
}

/// A removal that some servers haven't applied yet.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct PendingRemoval {
    id: String,
    name: String,
    pending: Vec<RemovalServer>,
    removed: Vec<RemovalServer>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct DevicesView {
    profile: String,
    devices: Vec<DeviceView>,
    unrecognized: Vec<UnrecognizedDevice>,
    removals: Vec<PendingRemoval>,
    /// Every server of the profile, for naming the ones a removal waits for.
    servers: Vec<RemovalServer>,
    /// A removal cancelled earlier backups and no backup was saved since.
    backup_notice: bool,
}

fn server_name(rec: &Record, server: &str) -> String {
    rec.profile
        .memberships
        .iter()
        .find(|m| m.server_id().is_ok_and(|id| id.as_str() == server))
        .map_or_else(|| server.to_owned(), |m| m.name.clone())
}

/// What connected servers list for this membership, by server.
async fn listings(
    state: &AppState,
    rec: &Record,
) -> BTreeMap<String, Vec<ss_core::profile_devices::MemberDevice>> {
    let mut found = BTreeMap::new();
    for server in servers(rec) {
        let Ok(id) = parse_server_id(&server) else {
            continue;
        };
        let Some(client) = state.client(&id) else {
            continue;
        };
        let supported = client
            .state()
            .read()
            .server
            .as_ref()
            .is_some_and(|s| s.features.iter().any(|f| f == "profileDevices"));
        if !supported {
            continue;
        }
        if let Ok(list) = client.profile_devices().await {
            found.insert(server, list);
        }
    }
    found
}

fn view(
    rec: &Record,
    listed: &BTreeMap<String, Vec<ss_core::profile_devices::MemberDevice>>,
) -> DevicesView {
    let own = actor(&rec.profile.key_id);
    // A removed computer's key that a server still lists stays visible as an
    // Unrecognized device, unless this computer's own queue is removing it.
    let mut claimed: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for entry in rec.devices.values().filter(|e| e.removed.is_none()) {
        for (server, key) in &entry.keys {
            claimed
                .entry(server.as_str())
                .or_default()
                .insert(key.clone());
        }
    }
    for queue in rec.removing.values() {
        for (server, key) in queue {
            if let Some(key) = key {
                claimed
                    .entry(server.as_str())
                    .or_default()
                    .insert(key.clone());
            }
        }
    }
    let enrolled = |entry: &DeviceEntry| {
        entry
            .keys
            .iter()
            .filter_map(|(server, key)| {
                listed
                    .get(server)?
                    .iter()
                    .find(|d| URL_SAFE_NO_PAD.encode(&d.key) == *key)
                    .map(|d| d.enrolled_at)
            })
            .min()
    };
    let mut devices: Vec<DeviceView> = rec
        .devices
        .iter()
        .filter(|(_, entry)| entry.removed.is_none())
        .map(|(id, entry)| DeviceView {
            id: id.clone(),
            name: entry.name.clone(),
            platform: entry.platform.clone(),
            current: *id == own,
            linked_at: enrolled(entry),
        })
        .collect();
    devices.sort_by(|a, b| b.current.cmp(&a.current).then(a.name.cmp(&b.name)));
    let mut unrecognized = Vec::new();
    for (server, list) in listed {
        for device in list {
            let key = URL_SAFE_NO_PAD.encode(&device.key);
            if device.current
                || claimed
                    .get(server.as_str())
                    .is_some_and(|k| k.contains(&key))
            {
                continue;
            }
            unrecognized.push(UnrecognizedDevice {
                server_id: server.clone(),
                server_name: server_name(rec, server),
                key,
                linked_at: device.enrolled_at,
            });
        }
    }
    let removals = pending_removals(rec);
    DevicesView {
        profile: rec.profile.name.clone(),
        devices,
        unrecognized,
        removals,
        servers: servers(rec)
            .iter()
            .map(|s| RemovalServer {
                id: s.clone(),
                name: server_name(rec, s),
            })
            .collect(),
        backup_notice: rec.backup_after_removal,
    }
}

/// Removals this computer started that some servers haven't applied yet.
fn pending_removals(rec: &Record) -> Vec<PendingRemoval> {
    rec.removing
        .iter()
        .map(|(id, pending)| PendingRemoval {
            id: id.clone(),
            name: rec
                .devices
                .get(id)
                .map_or_else(|| "Removed computer".into(), |e| e.name.clone()),
            pending: pending
                .keys()
                .map(|s| RemovalServer {
                    id: s.clone(),
                    name: server_name(rec, s),
                })
                .collect(),
            removed: servers(rec)
                .iter()
                .filter(|s| !pending.contains_key(*s))
                .map(|s| RemovalServer {
                    id: s.clone(),
                    name: server_name(rec, s),
                })
                .collect(),
        })
        .collect()
}

async fn current_view(state: &AppState, path: &Path) -> Result<DevicesView, ApiError> {
    let rec = record(path)?.ok_or_else(catalog::missing)?;
    let listed = listings(state, &rec).await;
    Ok(view(&rec, &listed))
}

#[tauri::command]
pub async fn profile_devices(
    state: State<'_, AppState>,
    profile_id: Option<String>,
) -> Result<DevicesView, ApiError> {
    current_view(&state, &relay::profile_path(&state, profile_id.as_deref())?).await
}

/// Remove another computer of the selected profile and try each server once.
pub(crate) async fn remove(state: &AppState, path: &Path, id: &str) -> Result<(), ApiError> {
    {
        let _write = state.profile_writes.lock().await;
        let mut rec = record(path)?.ok_or_else(catalog::missing)?;
        let now = u64::try_from(ss_core::Timestamp::now().as_millis()).unwrap_or_default();
        start_removal(&mut rec, id, now)?;
        catalog::persist(path, &rec)?;
    }
    retry_removals(state, path).await?;
    // Publish the removal mark in the sync copy now.
    state.profile_sync.nudge();
    Ok(())
}

#[tauri::command]
pub async fn remove_profile_device(
    state: State<'_, AppState>,
    id: String,
    profile_id: Option<String>,
) -> Result<DevicesView, ApiError> {
    let path = relay::profile_path(&state, profile_id.as_deref())?;
    remove(&state, &path, &id).await?;
    current_view(&state, &path).await
}

#[tauri::command]
pub async fn retry_device_removals(
    state: State<'_, AppState>,
    profile_id: Option<String>,
) -> Result<DevicesView, ApiError> {
    let path = relay::profile_path(&state, profile_id.as_deref())?;
    retry_removals(&state, &path).await?;
    current_view(&state, &path).await
}

#[tauri::command]
pub async fn remove_unrecognized_device(
    state: State<'_, AppState>,
    server_id: String,
    key: String,
    profile_id: Option<String>,
) -> Result<DevicesView, ApiError> {
    let path = relay::profile_path(&state, profile_id.as_deref())?;
    let id = parse_server_id(&server_id)?;
    let key: [u8; 32] = URL_SAFE_NO_PAD
        .decode(&key)
        .ok()
        .and_then(|k| k.try_into().ok())
        .ok_or_else(invalid)?;
    let rec = record(&path)?.ok_or_else(catalog::missing)?;
    let access = access(&state, &rec, &id).ok_or_else(|| {
        ApiError::new(
            "disconnected",
            "Connect to this server to remove the device.",
        )
    })?;
    let generation = access.remove(Some(&key)).await.map_err(api_error)?;
    {
        let _write = state.profile_writes.lock().await;
        let mut rec = record(&path)?
            .filter(|current| current.profile.key_id == rec.profile.key_id)
            .ok_or_else(catalog::missing)?;
        let known = rec
            .profile
            .grant_generations
            .entry(id.as_str().to_owned())
            .or_default();
        *known = (*known).max(generation);
        rec.backup_after_removal = true;
        catalog::persist(&path, &rec)?;
    }
    state.profile_sync.nudge();
    current_view(&state, &path).await
}

#[cfg(test)]
mod tests;
