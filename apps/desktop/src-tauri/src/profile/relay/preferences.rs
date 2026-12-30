//! Exchange this profile's choices and membership history. Preserve remote names
//! and merge explicit photo decisions independently. Conditional writes, a short retry and the next poll handle
//! racing writers. Local edits are recorded in the profile file before any
//! request, so a failed or interrupted sync resumes after a restart.
use super::{
    ApiError, AppState, Path, RelayKey, RelayReach, RelaySet, ServerId, api_error, catalog,
    parse_server_id, record, servers, storage_error, unlock_relay_key, vault, verified_copy,
};
use crate::{
    profile::{Vault, backup, devices, latest_clear, roster, selection, server_password},
    state::lock,
    stats::sync as stats,
};
use ss_client_core::{ServerAddr, profile_sync::RelayAccess};
use ss_net::pins::PinStore;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
use tauri::{Emitter, Manager};

/// Whether the last background sync of the primary profile reached its
/// servers, and whether changes are still pending. Kept apart from each
/// community's connection state.
#[derive(Default)]
pub(crate) struct ProfileSync {
    nudge: tokio::sync::Notify,
    last: Mutex<Option<(bool, bool)>>,
    // A community can hold separate copies for different profiles.
    relays: Mutex<BTreeMap<(std::path::PathBuf, String), RelayReach>>,
    // The credential store refused to sign a grant.
    locked: AtomicBool,
    // The credential store refused to delete a removed server's password.
    passwords_refused: AtomicBool,
}
impl ProfileSync {
    /// Sync soon after a local membership change instead of at the next poll.
    /// The change followed an unlock, so signing may be retried.
    pub(crate) fn nudge(&self) {
        self.locked.store(false, Ordering::Relaxed);
        self.passwords_refused.store(false, Ordering::Relaxed);
        self.nudge.notify_one();
    }
    pub(crate) fn passwords_refused(&self) -> bool {
        self.passwords_refused.load(Ordering::Relaxed)
    }
    /// Do not ask the credential store again until the next local change.
    pub(crate) fn refuse_passwords(&self) {
        self.passwords_refused.store(true, Ordering::Relaxed);
    }
    pub(crate) fn reached(&self) -> Option<bool> {
        lock(&self.last).map(|(reached, _)| reached)
    }
    pub(crate) fn reach(&self, path: &Path, relay: &str) -> RelayReach {
        lock(&self.relays)
            .get(&(path.to_owned(), relay.to_owned()))
            .copied()
            .unwrap_or(RelayReach::Available)
    }
    fn record_reach(&self, path: &Path, relay: &str, reach: RelayReach) {
        lock(&self.relays).insert((path.to_owned(), relay.into()), reach);
    }
    // Whether the status shown to the user changed.
    fn attempted(&self, reached: bool, pending: bool) -> bool {
        lock(&self.last).replace((reached, pending)) != Some((reached, pending))
    }
}

/// What a sync changed on this device.
#[derive(Debug, Default)]
pub(crate) struct Synced {
    /// The sync server holds this device's history.
    pub reached: bool,
    /// The sync servers that hold it.
    pub servers: BTreeSet<String>,
    pub changed: bool,
    pub photo_revision: Option<i64>,
    /// Memberships another device removed.
    pub removed: Vec<ServerId>,
    /// Another device changed the sync servers.
    pub relays_changed: bool,
}

// A join carries this device's grant once the server has enrolled it, so this
// reads the device root only for such joins. If the credential store refuses,
// the edits stay pending without asking again until the next local change.
pub(super) async fn stage(
    state: &AppState,
    path: &Path,
    vault: impl Vault + Send + 'static,
) -> Result<(), ApiError> {
    let _write = state.profile_writes.lock().await;
    let path = path.to_owned();
    let locked = state.profile_sync.locked.load(Ordering::Relaxed);
    let refused = tokio::task::spawn_blocking(move || {
        let mut rec = record(&path)?.ok_or_else(catalog::missing)?;
        rec.profile.hold_grants = devices::sync_server_pending(&rec, &path);
        let edits = roster::edits(&rec.profile)?;
        let enrolled = |id: &ServerId| !rec.profile.recovery_grants.contains_key(id.as_str());
        let signs = edits.iter().any(|(id, m)| m.is_some() && enrolled(id));
        // This computer's device-list entry needs its key for a new server.
        let describes = devices::needs_roots(&rec);
        let reads = signs || describes;
        if reads && locked {
            return Ok(false);
        }
        let Ok(roots) = reads.then(|| vault.read(&rec.profile.key_id)).transpose() else {
            return Ok(true);
        };
        let mut grants = BTreeMap::new();
        for (id, member) in &edits {
            if let (Some(member), Some(roots)) = (member, &roots)
                && enrolled(id)
            {
                let generation = rec.profile.grant_generation(id);
                grants.insert(
                    id.clone(),
                    backup::sign_grant(roots, id, &member.user_id, generation)?,
                );
            }
        }
        let staged = roster::stage(&mut rec.profile, |id, _| Ok(grants.remove(id)))?;
        let entry_changed = devices::refresh_own(&mut rec, roots.as_deref().map(Vec::as_slice))?;
        if staged || entry_changed {
            catalog::persist(&path, &rec)?;
        }
        Ok::<_, ApiError>(false)
    })
    .await
    .map_err(storage_error)??;
    if refused {
        state.profile_sync.locked.store(true, Ordering::Relaxed);
    }
    Ok(())
}

/// Keep the refusals that say what the user can do about a relay.
pub(super) fn relay_failure(error: ss_client_core::Error) -> ApiError {
    use ss_client_core::{Error, profile_sync};
    match error {
        Error::Http(_) | Error::Timeout => ApiError::new(
            "relay_offline",
            "The sync server could not be reached. Sideband will try again.",
        ),
        Error::Protocol(m) if m == profile_sync::SIGN_IN => ApiError::new("relay_sign_in", m),
        Error::Protocol(m) if m == profile_sync::SYNC_OFF => ApiError::new("relay_off", m),
        other => api_error(other),
    }
}

fn reach_after(error: &ApiError) -> RelayReach {
    match error.code.as_str() {
        "relay_offline" => RelayReach::Offline,
        "relay_sign_in" => RelayReach::SignIn,
        "relay_off" => RelayReach::SyncOff,
        _ => RelayReach::Available,
    }
}

/// What one relay holds after an exchange.
pub(super) struct Exchanged {
    photo_revision: Option<i64>,
    photo: Option<String>,
    profile_name: String,
    preferences: selection::Preferences,
    names: selection::Names,
    pub(super) roster: roster::Roster,
    relays: Option<RelaySet>,
    devices: devices::Directory,
    stats_cleared: Option<i64>,
}

pub(super) async fn exchange(
    path: &Path,
    access: &RelayAccess,
    key: &RelayKey,
    proposed: Option<&RelaySet>,
    owner: &str,
) -> Result<Exchanged, ApiError> {
    let mut attempt = 0;
    loop {
        let copy = access.read(key).await.map_err(relay_failure)?;
        let local = catalog::snapshot(path)?;
        let key_id = record(path)?.ok_or_else(catalog::missing)?.profile.key_id;
        if key_id != owner {
            return Err(super::unavailable());
        }
        let choice = servers::load(path, &key_id)?;
        if proposed.is_none()
            && !choice
                .as_ref()
                .is_some_and(|c| c.contains(key.server().as_str()))
        {
            return Err(super::unavailable());
        }
        let local_set = choice.map(|c| c.set()).filter(RelaySet::published);
        let local_set = RelaySet::newest(local_set.as_ref(), proposed);
        // A relay in the set that lost its copy receives this device's.
        let (etag, mut remote) = match copy {
            Some(mut copy) => {
                let remote = verified_copy(key, &mut copy.ciphertext)?;
                (Some(copy.etag), remote)
            }
            None => (None, local.clone()),
        };
        // Always move bytes and consent together. A private photo can only
        // carry a dismissal to another copy of the exact same private photo.
        let update_photo = newer_photo(
            local.photo_revision,
            local.photo.as_deref(),
            remote.photo_revision,
            remote.photo.as_deref(),
        );
        if update_photo {
            remote.photo_revision = local.photo_revision;
            remote.photo = local.photo;
        }
        let mut preferences = local.preferences;
        selection::merge(&mut preferences, &remote.preferences)?;
        let mut names = local.names;
        selection::merge_names(&mut names, &remote.names)?;
        // The copy keeps grants this device has already moved out of its history.
        let mut members = remote.roster.clone();
        roster::merge(&mut members, &local.roster);
        roster::validate(&members)?;
        let relays = RelaySet::newest(remote.relays.as_ref(), local_set.as_ref());
        let mut directory = remote.devices.clone();
        devices::merge(&mut directory, &local.devices);
        devices::validate(&directory)?;
        let stats_cleared = latest_clear(remote.stats_cleared, local.stats_cleared);
        let held = Exchanged {
            photo_revision: remote.photo_revision,
            photo: remote.photo.clone(),
            profile_name: remote.name.clone(),
            preferences: preferences.clone(),
            names: names.clone(),
            roster: members.clone(),
            relays: relays.clone(),
            devices: directory.clone(),
            stats_cleared,
        };
        if etag.is_some()
            && !update_photo
            && remote.preferences == preferences
            && remote.names == names
            && remote.roster == members
            && remote.relays == relays
            && remote.devices == directory
            && remote.stats_cleared == stats_cleared
        {
            return Ok(held);
        }
        remote.preferences = preferences;
        remote.names = names;
        if !members.is_empty() {
            // Readers without the history still find the current list.
            remote.memberships = roster::memberships(&members);
        }
        remote.roster = members;
        remote.relays = relays;
        remote.devices = directory;
        remote.stats_cleared = stats_cleared;
        let ciphertext = key
            .seal(&serde_json::to_vec(&remote).map_err(storage_error)?)
            .map_err(api_error)?;
        match access.write(key, etag.as_deref(), ciphertext).await {
            Ok(()) => return Ok(held),
            // Another device wrote first. Merge its copy as well.
            Err(_) if attempt < 2 => attempt += 1,
            Err(error) => return Err(relay_failure(error)),
        }
    }
}

fn newer_photo(
    next: Option<i64>,
    photo: Option<&str>,
    previous: Option<i64>,
    current: Option<&str>,
) -> bool {
    next > previous && (next.is_some_and(|n| n > 0) || photo == current)
}

async fn reconcile(
    state: &AppState,
    path: &Path,
    access: &RelayAccess,
    key: &RelayKey,
    vault: impl Vault + Send + 'static,
) -> Result<Synced, ApiError> {
    let key_id = record(path)?.ok_or_else(catalog::missing)?.profile.key_id;
    if !servers::load(path, &key_id)?.is_some_and(|c| c.contains(key.server().as_str())) {
        return Err(super::unavailable());
    }
    stage(state, path, vault).await?;
    let mut held = exchange(path, access, key, None, &key_id).await?;
    let _write = state.profile_writes.lock().await;
    let mut rec = record(path)?.ok_or_else(catalog::missing)?;
    // A response arriving after stopping sync must not apply its roster
    // or start syncing again, even if the slot has since been reused.
    if rec.profile.key_id != key_id
        || !servers::load(path, &key_id)?.is_some_and(|c| c.contains(key.server().as_str()))
    {
        return Err(super::unavailable());
    }
    let (previous, listed, synced) = (
        rec.profile.roster.clone(),
        rec.profile.memberships.clone(),
        rec.profile.synced.clone(),
    );
    let removed = roster::apply(&mut rec.profile, &held.roster)?;
    let listed_devices = devices::apply(&mut rec, &held.devices);
    let photo_changed = newer_photo(
        held.photo_revision,
        held.photo.as_deref(),
        rec.photo_revision,
        rec.profile.photo.as_deref(),
    );
    if photo_changed {
        rec.profile.photo = held.photo.take();
        rec.photo_revision = held.photo_revision;
    }
    let appearance_saved = rec.previous_appearance.is_some()
        && rec.profile.name == held.profile_name
        && rec.photo_revision == held.photo_revision
        && (photo_changed || rec.profile.photo == held.photo);
    if appearance_saved {
        rec.previous_appearance = None;
    }
    let stats_cleared = latest_clear(rec.stats_cleared, held.stats_cleared);
    let deleted_stats = rec.stats_cleared != stats_cleared;
    rec.stats_cleared = stats_cleared;
    let joined = rec.profile.memberships != listed;
    if photo_changed
        || appearance_saved
        || joined
        || listed_devices
        || deleted_stats
        || rec.profile.roster != previous
        || rec.profile.synced != synced
    {
        catalog::persist(path, &rec)?;
        if joined || photo_changed {
            state.directory_changed();
        }
    }
    let relays_changed = acknowledge(path, &rec, key.server(), &held)?;
    let before = selection::effective(path, &rec)?;
    let mut after = before.clone();
    selection::merge(&mut after, &held.preferences)?;
    let names_before = selection::effective_names(path, &rec)?;
    let mut names_after = names_before.clone();
    selection::merge_names(&mut names_after, &held.names)?;
    let received = before != after || names_before != names_after;
    if received {
        selection::receive(path, &after, &names_after)?;
        state.directory_changed();
    }
    Ok(Synced {
        reached: true,
        servers: BTreeSet::new(),
        changed: joined || received || photo_changed,
        photo_revision: held.photo_revision.filter(|_| photo_changed),
        removed,
        relays_changed,
    })
}

/// Record that `relay` holds the local history if it covers it, and adopt a
/// newer set of relays. Returns whether the set changed.
fn acknowledge(
    path: &Path,
    rec: &super::super::Record,
    relay: &ServerId,
    held: &Exchanged,
) -> Result<bool, ApiError> {
    let Some(mut choice) = servers::load(path, &rec.profile.key_id)? else {
        return Ok(false);
    };
    let before = choice.set();
    let mut changed = false;
    if let Some(set) = &held.relays
        && set.cmp_rank(&before) == std::cmp::Ordering::Greater
    {
        choice.adopt(set.clone());
        changed = true;
    }
    let mut covered = held.roster.clone();
    roster::merge(&mut covered, &rec.profile.roster);
    if covered == held.roster {
        changed |= choice.acknowledge(relay.as_str(), &rec.profile.roster)?;
    }
    // Most polls change nothing. Rewrite the file only when they do.
    if changed {
        servers::save(path, &choice)?;
    }
    Ok(choice.set() != before)
}

type CachedKeys = BTreeMap<(String, ServerId), Option<Arc<RelayKey>>>;
#[derive(Default)]
pub(crate) struct RelayKeys(Mutex<CachedKeys>);
impl RelayKeys {
    pub(crate) fn forget(&self, key_id: &str) {
        lock(&self.0).retain(|(owner, _), _| owner != key_id);
    }
    pub(crate) fn remember(&self, profile: String, id: ServerId, key: RelayKey) {
        lock(&self.0).insert((profile, id), Some(Arc::new(key)));
    }
    async fn get(&self, profile: String, id: ServerId) -> Result<Option<Arc<RelayKey>>, ApiError> {
        let cache_id = (profile.clone(), id.clone());
        if let Some(cached) = lock(&self.0).get(&cache_id).cloned() {
            return Ok(cached);
        }
        let unlocked = unlock_relay_key(profile, id, vault::System).await;
        let mut cache = lock(&self.0);
        if let Some(Some(key)) = cache.get(&cache_id) {
            return Ok(Some(key.clone()));
        }
        match unlocked {
            Ok(key) => {
                let key = Arc::new(key);
                cache.insert(cache_id, Some(key.clone()));
                Ok(Some(key))
            }
            Err(err) => {
                cache.insert(cache_id, None);
                Err(err)
            }
        }
    }
}

/// How this device reaches one relay, or why it cannot try.
pub(super) struct Endpoint {
    owner: String,
    pub(super) id: String,
    pub(super) link: Result<(RelayAccess, Arc<RelayKey>), RelayReach>,
}

// A protected relay requires the grant from the matching live connection.
// A standalone saved bearer works only where the server still permits it.
fn relay_session(
    state: &AppState,
    profile: &ss_client_core::profile::ProfileState,
    id: &ServerId,
) -> Result<Option<RelayAccess>, ApiError> {
    let Some(member) = profile
        .memberships
        .iter()
        .find(|m| m.server_id().ok().as_ref() == Some(id))
    else {
        return Ok(None);
    };
    if let Some(client) = super::connected_member(state, id, member) {
        return client.relay_access().map(Some).map_err(api_error);
    }
    let Some(token) = state
        .storage
        .profile_session(id, &profile.key_id, &member.user_id)
    else {
        return Ok(None);
    };
    let Some(policy) = state.pins.policy(id).map_err(storage_error)? else {
        return Ok(None);
    };
    let address = ServerAddr {
        host: member.host.clone(),
        port: member.port,
        https_port: member.https_port,
    };
    RelayAccess::new(&address, policy, token)
        .map(Some)
        .map_err(api_error)
}

async fn endpoints(state: &AppState, path: &Path) -> Result<Vec<Endpoint>, ApiError> {
    let Some(rec) = record(path)? else {
        return Ok(Vec::new());
    };
    let Some(choice) = servers::load(path, &rec.profile.key_id)? else {
        return Ok(Vec::new());
    };
    let mut endpoints = Vec::new();
    for relay in choice.servers() {
        let id = parse_server_id(&relay.id)?;
        let access = relay_session(state, &rec.profile, &id)?;
        let link = match access {
            Some(access) => match state.relay_keys.get(rec.profile.key_id.clone(), id).await {
                Ok(Some(key)) => Ok((access, key)),
                // The credential store is locked. Try again on the next poll.
                _ => Err(RelayReach::Available),
            },
            None => Err(RelayReach::SignIn),
        };
        endpoints.push(Endpoint {
            owner: rec.profile.key_id.clone(),
            id: relay.id,
            link,
        });
    }
    Ok(endpoints)
}

/// Exchange with every relay, then once more with any relay a later one left
/// behind, so each holds what the others delivered. `report` hears about each
/// relay as soon as its attempt ends.
pub(super) async fn sync_relays(
    state: &AppState,
    path: &Path,
    endpoints: &[Endpoint],
    vault: impl Vault + Clone + Send + 'static,
    mut report: impl FnMut(&str, RelayReach),
) -> Result<Synced, ApiError> {
    let mut total = Synced::default();
    let mut reached = vec![false; endpoints.len()];
    for pass in 0..2 {
        let Some(rec) = record(path)? else {
            break;
        };
        let Some(choice) = servers::load(path, &rec.profile.key_id)? else {
            break;
        };
        for (i, endpoint) in endpoints.iter().enumerate() {
            // Skip a relay another device replaced, and on the second pass,
            // any relay that was not reached or already holds everything.
            if rec.profile.key_id != endpoint.owner
                || !choice.contains(&endpoint.id)
                || (pass == 1 && (!reached[i] || choice.current(&endpoint.id, &rec)?))
            {
                continue;
            }
            let (access, key) = match &endpoint.link {
                Ok(link) => link,
                Err(reach) => {
                    report(&endpoint.id, *reach);
                    continue;
                }
            };
            match reconcile(state, path, access, key, vault.clone()).await {
                Ok(synced) => {
                    reached[i] = true;
                    total.reached = true;
                    total.servers.insert(endpoint.id.clone());
                    total.changed |= synced.changed;
                    total.photo_revision = total.photo_revision.max(synced.photo_revision);
                    total.relays_changed |= synced.relays_changed;
                    total.removed.extend(synced.removed);
                    report(&endpoint.id, RelayReach::Available);
                }
                Err(error) => {
                    let reach = reach_after(&error);
                    // Reached, but its copy could not be confirmed.
                    if reach == RelayReach::Available {
                        let _write = state.profile_writes.lock().await;
                        if let Some(mut choice) = servers::load(path, &rec.profile.key_id)?
                            && choice.forget(&endpoint.id)
                        {
                            servers::save(path, &choice)?;
                        }
                    }
                    report(&endpoint.id, reach);
                }
            }
        }
    }
    Ok(total)
}

/// Delete stats the member deleted elsewhere, then exchange them with the
/// servers whose profile copy was just exchanged.
pub(super) async fn sync_stats(
    state: &AppState,
    slot: &str,
    path: &Path,
    endpoints: &[Endpoint],
    servers: &BTreeSet<String>,
) {
    let (recorder, profile) = (Arc::clone(&state.stats), slot.to_owned());
    let caught_up = tokio::task::spawn_blocking(move || recorder.catch_up(&profile)).await;
    if !matches!(caught_up, Ok(Ok(()))) {
        // Never send what should have been deleted.
        return;
    }
    for endpoint in endpoints.iter().filter(|e| servers.contains(&e.id)) {
        let Ok((access, key)) = &endpoint.link else {
            continue;
        };
        let relay = stats::Relay {
            path,
            owner: &endpoint.owner,
            id: &endpoint.id,
            access,
            key,
        };
        if let Some(problem) = stats::exchange(&state.stats, relay).await {
            state.diagnostics.record(problem);
        }
    }
}

/// Forget the servers another device removed, with their saved passwords.
async fn forget_removed(
    state: &AppState,
    removed: &[ServerId],
    vault: impl Vault + Send + 'static,
) {
    for id in removed {
        let _ = crate::onboarding::forget_removed_server(state, id).await;
    }
    server_password::clear_forgotten(state, vault).await;
}

pub(crate) async fn watch(app: tauri::AppHandle) {
    loop {
        let state = app.state::<AppState>();
        // Passwords of servers removed on this computer, and any the
        // credential store kept earlier.
        server_password::clear_forgotten(&state, vault::System).await;
        let mut reached = false;
        let mut again = false;
        if let Ok(slots) = selection::paths(&state.profile_path) {
            for (slot, path) in slots {
                // Revoke pending device grants before publishing replacements.
                if devices::retry_removals(&state, &path)
                    .await
                    .unwrap_or(false)
                {
                    let _ = app.emit("ss://profile-devices", ());
                }
                let primary = slot == "primary";
                let result = match endpoints(&state, &path).await {
                    Ok(mut endpoints) => {
                        // Try a server that was offline last time after the others, so
                        // its timeout does not hold back their acknowledgement.
                        if primary {
                            endpoints.sort_by_key(|e| {
                                state.profile_sync.reach(&path, &e.id) == RelayReach::Offline
                            });
                        }
                        let synced =
                            sync_relays(&state, &path, &endpoints, vault::System, |id, reach| {
                                state.profile_sync.record_reach(&path, id, reach);
                                let _ = app.emit("ss://profile-sync", ());
                            })
                            .await;
                        let servers = synced.as_ref().map(|s| s.servers.clone());
                        let servers = servers.unwrap_or_default();
                        sync_stats(&state, &slot, &path, &endpoints, &servers).await;
                        synced
                    }
                    Err(error) => Err(error),
                };
                if primary {
                    reached = result.as_ref().is_ok_and(|s| s.reached);
                }
                let Ok(synced) = result else { continue };
                again |= synced.relays_changed;
                forget_removed(&state, &synced.removed, vault::System).await;
                if synced.photo_revision.is_some_and(|revision| revision > 0) {
                    let servers: Vec<_> =
                        state.clients().iter().map(|(id, _)| id.clone()).collect();
                    for id in servers {
                        let matches = state
                            .clients()
                            .session(&id)
                            .is_some_and(|s| s.profile_id.as_ref() == Some(&slot));
                        if matches {
                            crate::profile::photos::on_connect(&app, &id);
                        }
                    }
                }
                if synced.changed || !synced.removed.is_empty() {
                    let _ = app.emit("ss://profile-defaults", ());
                }
            }
        }
        let pending = record(&state.profile_path)
            .ok()
            .flatten()
            .is_some_and(|rec| roster::pending(&rec.profile).unwrap_or(true));
        if state.profile_sync.attempted(reached, pending) {
            let _ = app.emit("ss://profile-sync", ());
        }
        if again {
            // Start syncing with a newly adopted relay now.
            continue;
        }
        tokio::select! {
            () = tokio::time::sleep(std::time::Duration::from_secs(15)) => {}
            () = state.profile_sync.nudge.notified() => {}
        }
    }
}

#[cfg(test)]
mod membership_tests;

#[cfg(test)]
mod outage_tests;

#[cfg(test)]
mod tests {
    use super::{
        super::{Choice, candidate, chosen, onboarding, prepare_copy, read_membership_root},
        *,
    };
    use crate::{
        persistence::ProfileSession,
        profile::{self, backup, loopback_relay::LoopbackRelay, tests::MemoryVault},
    };
    use ss_client_core::{Client, storage::Storage};

    /// Pair the Mac and PC on `world`, which becomes their sync server.
    pub(super) async fn pair_on_relay(
        world: &LoopbackRelay,
        mac: &AppState,
        pc: &AppState,
        vault: &MemoryVault,
    ) -> Vec<(RelayAccess, RelayKey)> {
        let id = world.address.id().unwrap();
        let mut endpoints = Vec::new();
        for (index, dev) in [mac, pc].into_iter().enumerate() {
            let probe = onboarding::probe(world.target.clone(), dev.pins.clone())
                .await
                .unwrap();
            dev.pins
                .set(&id, probe.fingerprint.try_into().unwrap())
                .unwrap();
            let mode = if index == 0 {
                profile::SignIn::WithUsername {
                    username: "riska".into(),
                    invite: world.invite.clone(),
                }
            } else {
                profile::SignIn::SavedMembership
            };
            let credentials =
                profile::profile_credentials(&dev.profile_path, &id, mode, vault).unwrap();
            let session = Arc::new(ProfileSession::new(dev.storage.clone()));
            let client = Client::connect_with_storage(
                world.address.clone(),
                credentials,
                dev.pins.clone(),
                session.clone(),
            )
            .await
            .unwrap();
            catalog::remember_at(&dev.profile_path, &client)
                .await
                .unwrap();
            let member = catalog::memberships(&dev.profile_path).unwrap().remove(0);
            let owner = record(&dev.profile_path).unwrap().unwrap().profile.key_id;
            session.bind(&id, &owner, &member.user_id).unwrap();
            assert!(dev.storage.session(&id).unwrap().is_none());
            let rec = record(&dev.profile_path).unwrap().unwrap();
            let key = RelayKey::new(
                &read_membership_root(&rec.profile.key_id, vault).unwrap(),
                id.clone(),
            )
            .unwrap();
            if index == 0 {
                let mut settings = client.server_settings().await.unwrap().settings;
                settings.profile_sync = true;
                client.save_server_settings(&settings).await.unwrap();
                prepare_copy(
                    &client,
                    &key,
                    &catalog::snapshot(&dev.profile_path).unwrap(),
                    None,
                    false,
                )
                .await
                .unwrap();
                let relay = candidate(member.clone(), id.clone(), dev.pins.clone())
                    .await
                    .unwrap()
                    .unwrap();
                servers::save(
                    &dev.profile_path,
                    &Choice::from_set(
                        rec.profile.key_id.clone(),
                        Choice::first_set(&rec.profile.key_id, relay),
                    ),
                )
                .unwrap();
                backup::install_transfer(
                    &pc.profile_path,
                    &backup::transfer(&mac.profile_path, vault).unwrap(),
                    vault,
                )
                .unwrap();
            } else {
                assert_eq!(
                    chosen(&dev.profile_path, &rec.profile.key_id)
                        .unwrap()
                        .unwrap()
                        .id,
                    id.as_str()
                );
            }
            let token = dev
                .storage
                .profile_session(&id, &owner, &member.user_id)
                .unwrap();
            endpoints.push((
                RelayAccess::new(&world.address, member.trust, token).unwrap(),
                key,
            ));
            client.close().await;
        }
        endpoints
    }
    #[tokio::test(flavor = "multi_thread")]
    async fn paired_devices_exchange_choices_over_https_without_an_active_chat() {
        let world = LoopbackRelay::new().await;
        let folder = tempfile::tempdir().unwrap();
        let mac = AppState::open(&folder.path().join("mac")).unwrap();
        let pc = AppState::open(&folder.path().join("pc")).unwrap();
        let id = world.address.id().unwrap();
        let vault = MemoryVault::default();
        profile::create(&mac.profile_path, "Tommy", &vault).unwrap();
        let endpoints = pair_on_relay(&world, &mac, &pc, &vault).await;
        let set = |dev: &AppState, selected: Option<&str>| {
            let view = selection::choices(&dev.profile_path, &id).unwrap();
            selection::choose(&dev.profile_path, &id, selected, &view.revision).unwrap();
        };
        set(&mac, Some("primary"));
        let (left, left_key) = &endpoints[0];
        let (right, right_key) = &endpoints[1];
        reconcile(&mac, &mac.profile_path, left, left_key, vault.clone())
            .await
            .unwrap();
        assert!(
            reconcile(&pc, &pc.profile_path, right, right_key, vault.clone())
                .await
                .unwrap()
                .changed
        );
        assert_eq!(
            selection::choices(&pc.profile_path, &id)
                .unwrap()
                .default_id
                .as_deref(),
            Some("primary")
        );
        set(&mac, Some("primary"));
        set(&pc, None);
        reconcile(&pc, &pc.profile_path, right, right_key, vault.clone())
            .await
            .unwrap();
        reconcile(&mac, &mac.profile_path, left, left_key, vault.clone())
            .await
            .unwrap();
        reconcile(&pc, &pc.profile_path, right, right_key, vault.clone())
            .await
            .unwrap();
        assert!(selection::choices(&pc.profile_path, &id).unwrap().conflict);
        set(&pc, None);
        reconcile(&pc, &pc.profile_path, right, right_key, vault.clone())
            .await
            .unwrap();
        reconcile(&mac, &mac.profile_path, left, left_key, vault.clone())
            .await
            .unwrap();
        let result = selection::choices(&mac.profile_path, &id).unwrap();
        assert!(!result.conflict && result.default_id.is_none());
        assert!(mac.client(&id).is_none() && pc.client(&id).is_none());

        // A server name alone is a change worth syncing and reporting.
        let name = |dev: &AppState| {
            selection::read(&dev.profile_path)
                .unwrap()
                .server_name(&id, None)
        };
        assert!(selection::rename(&mac.profile_path, &id, Some("Tuesday crew")).unwrap());
        reconcile(&mac, &mac.profile_path, left, left_key, vault.clone())
            .await
            .unwrap();
        assert!(
            reconcile(&pc, &pc.profile_path, right, right_key, vault.clone())
                .await
                .unwrap()
                .changed
        );
        assert_eq!(name(&pc).as_deref(), Some("Tuesday crew"));
        selection::rename(&pc.profile_path, &id, None).unwrap();
        reconcile(&pc, &pc.profile_path, right, right_key, vault.clone())
            .await
            .unwrap();
        reconcile(&mac, &mac.profile_path, left, left_key, vault.clone())
            .await
            .unwrap();
        assert_eq!(name(&mac), None);
    }
}
