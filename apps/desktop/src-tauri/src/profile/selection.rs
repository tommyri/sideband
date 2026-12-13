//! Local profile slots and the profile-scoped, causal choices carried by encrypted sync.
use super::{Record, catalog, record, storage_error};
use crate::{commands::parse_server_id, state::AppState, types::ApiError};
use serde::{Deserialize, Serialize};
use ss_net::pins::ServerId;
use std::{
    collections::BTreeMap,
    fmt::Write,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};
use tauri::State;
use ts_rs::TS;

pub(super) type Preferences = BTreeMap<String, Register>;
/// The member's own name for each server, keyed like [`Preferences`]. A
/// register's values are names; `None` means "use the server's name".
pub(super) type Names = BTreeMap<String, Register>;
#[derive(Default, Serialize, Deserialize)]
struct LocalChoices {
    name: String,
    writer: String,
    preferences: Preferences,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    names: Names,
}
type DeviceChoices = BTreeMap<String, LocalChoices>;
fn entry<'a>(all: &'a mut DeviceChoices, rec: &Record) -> &'a mut LocalChoices {
    let local = all.entry(rec.choice_key().into()).or_default();
    local.name.clone_from(&rec.name);
    local.writer = actor(&rec.key_id);
    local
}

/// The longest server name a member can choose.
pub(crate) const NAME_LIMIT: usize = 64;

/// A server name as entered: trimmed, with empty meaning the server's own name.
pub(crate) fn server_name(value: Option<&str>) -> Result<Option<String>, ApiError> {
    match value.map(str::trim).filter(|v| !v.is_empty()) {
        None => Ok(None),
        Some(v) if catalog::valid_name(v, NAME_LIMIT) => Ok(Some(v.to_owned())),
        Some(_) => Err(ApiError::new(
            "invalid_server_name",
            "Enter a name up to 64 characters.",
        )),
    }
}

// Each actor is unique to one installation of this profile. Live entries use
// their actor's latest counter; a missing entry with a clock supersedes it.
#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Register {
    clock: BTreeMap<String, u64>,
    live: BTreeMap<String, Option<String>>,
}

impl Register {
    fn set(&mut self, actor: &str, member: Option<String>) -> Result<(), ApiError> {
        let counter = self.clock.entry(actor.into()).or_default();
        *counter = counter.checked_add(1).ok_or_else(invalid)?;
        self.live = BTreeMap::from([(actor.into(), member)]);
        Ok(())
    }

    fn merge(&mut self, other: &Self) -> Result<(), ApiError> {
        for (actor, &n) in &other.clock {
            match n.cmp(self.clock.get(actor).unwrap_or(&0)) {
                std::cmp::Ordering::Greater => {
                    self.clock.insert(actor.clone(), n);
                    self.live.remove(actor);
                    if let Some(value) = other.live.get(actor) {
                        self.live.insert(actor.clone(), value.clone());
                    }
                }
                std::cmp::Ordering::Equal => {
                    if let (Some(a), Some(b)) = (self.live.get(actor), other.live.get(actor))
                        && a != b
                    {
                        return Err(invalid());
                    }
                    if !other.live.contains_key(actor) {
                        self.live.remove(actor);
                    }
                }
                std::cmp::Ordering::Less => {}
            }
        }
        Ok(())
    }

    /// The value every device settles on: a name beats a clear, and among
    /// concurrent names the highest actor wins.
    fn resolved(&self) -> Option<&str> {
        self.live
            .iter()
            .filter_map(|(actor, value)| Some((actor, value.as_deref()?)))
            .max()
            .map(|(_, value)| value)
    }
}

fn invalid() -> ApiError {
    ApiError::new(
        "invalid_preference",
        "Could not read the saved profile choice.",
    )
}

fn check(registers: &BTreeMap<String, Register>, valid: fn(&str) -> bool) -> Result<(), ApiError> {
    if registers.len() > 4096 {
        return Err(invalid());
    }
    for (server, r) in registers {
        if parse_server_id(server)?.as_str() != server
            || r.clock.len() > 4096
            || r.live.is_empty()
            || r.clock
                .iter()
                .any(|(a, n)| a.len() != 64 || !a.bytes().all(|b| b.is_ascii_hexdigit()) || *n == 0)
            || r.live
                .iter()
                .any(|(a, v)| !r.clock.contains_key(a) || v.as_deref().is_some_and(|v| !valid(v)))
        {
            return Err(invalid());
        }
    }
    Ok(())
}
pub(super) fn validate(prefs: &Preferences) -> Result<(), ApiError> {
    check(prefs, |v| v.parse::<ss_core::Id>().is_ok())
}
pub(super) fn validate_names(names: &Names) -> Result<(), ApiError> {
    check(names, |v| {
        v.trim() == v && catalog::valid_name(v, NAME_LIMIT)
    })
}
fn combine(
    into: &mut BTreeMap<String, Register>,
    other: &BTreeMap<String, Register>,
) -> Result<(), ApiError> {
    for (server, remote) in other {
        into.entry(server.clone()).or_default().merge(remote)?;
    }
    Ok(())
}
pub(super) fn merge(into: &mut Preferences, other: &Preferences) -> Result<(), ApiError> {
    combine(into, other)?;
    validate(into)
}
pub(super) fn merge_names(into: &mut Names, other: &Names) -> Result<(), ApiError> {
    combine(into, other)?;
    validate_names(into)
}

pub(super) fn actor(key_id: &str) -> String {
    let digest = ring::digest::digest(
        &ring::digest::SHA256,
        format!("sideband/defaults/v1/{key_id}").as_bytes(),
    );
    let mut hex = String::with_capacity(64);
    for byte in digest.as_ref() {
        write!(hex, "{byte:02x}").expect("writing to a String");
    }
    hex
}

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
    let mut prefs = rec.preferences.clone();
    if let Some(local) = load(path)?.get(rec.choice_key()) {
        merge(&mut prefs, &local.preferences)?;
    }
    Ok(prefs)
}
pub(super) fn effective_names(path: &Path, rec: &Record) -> Result<Names, ApiError> {
    let mut names = rec.names.clone();
    if let Some(local) = load(path)?.get(rec.choice_key()) {
        merge_names(&mut names, &local.names)?;
    }
    Ok(names)
}

// Callers hold AppState::operations for read-modify-write operations.
pub(super) fn receive(path: &Path, prefs: &Preferences, names: &Names) -> Result<(), ApiError> {
    let rec = record(path)?.ok_or_else(catalog::missing)?;
    let mut all = load(path)?;
    let local = entry(&mut all, &rec);
    let before = (local.preferences.clone(), local.names.clone());
    merge(&mut local.preferences, prefs)?;
    merge_names(&mut local.names, names)?;
    if (&local.preferences, &local.names) != (&before.0, &before.1) {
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
        let same = match rec.identity {
            Some(existing) => existing == identity,
            None => &*super::read_membership_root(&rec.key_id, vault)? == root,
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
    Ok(primary(primary_path)
        .join("profile-slots")
        .join(ss_core::Id::generate().to_string())
        .join("profile.json"))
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

fn records(path: &Path) -> Result<Vec<(String, Record)>, ApiError> {
    paths(path)?
        .into_iter()
        .filter_map(|(id, p)| record(&p).transpose().map(|r| r.map(|v| (id, v))))
        .collect()
}
pub(crate) struct SelectionIndex {
    profiles: Vec<(String, Record)>,
    missing: DeviceChoices,
}
impl SelectionIndex {
    pub fn read(path: &Path) -> Result<Self, ApiError> {
        let mut missing = load(path)?;
        let mut profiles = records(path)?;
        for (_, rec) in &mut profiles {
            if let Some(local) = missing.remove(rec.choice_key()) {
                merge(&mut rec.preferences, &local.preferences)?;
                merge_names(&mut rec.names, &local.names)?;
            }
        }
        Ok(Self { profiles, missing })
    }
    /// The member's name for this server, from the first profile (primary
    /// first) that has named or cleared it, else `unsynced`: the name kept
    /// on this computer for a server outside every profile.
    pub fn server_name(&self, server: &ServerId, unsynced: Option<String>) -> Option<String> {
        match self
            .profiles
            .iter()
            .find_map(|(_, rec)| rec.names.get(server.as_str()))
        {
            Some(register) => register.resolved().map(str::to_owned),
            None => unsynced,
        }
    }
    /// Whether a name for this server travels with a profile.
    pub fn names_sync(&self, server: &ServerId) -> bool {
        self.profiles.iter().any(|(_, rec)| {
            rec.names.contains_key(server.as_str())
                || rec
                    .memberships
                    .iter()
                    .any(|m| m.server_id().ok().as_ref() == Some(server))
        })
    }
    pub fn memberships(&self) -> Vec<catalog::Membership> {
        self.profiles
            .iter()
            .flat_map(|(_, r)| r.memberships.iter().cloned())
            .collect()
    }
    pub fn choices(&self, server: &ServerId, photos: bool) -> Result<ProfileChoices, ApiError> {
        let mut profiles = Vec::new();
        let mut candidates = Vec::new();
        let mut unavailable_name = None;
        let mut conflict = false;
        let mut observed = BTreeMap::new();
        for (id, rec) in &self.profiles {
            let member = rec
                .memberships
                .iter()
                .find(|m| m.server_id().ok().as_ref() == Some(server));
            if let Some(r) = rec.preferences.get(server.as_str()) {
                let values: std::collections::BTreeSet<_> = r.live.values().collect();
                conflict |= values.len() > 1;
                for claim in values.into_iter().flatten() {
                    if member.is_some_and(|m| &m.user_id == claim) {
                        candidates.push(id.clone());
                    } else {
                        unavailable_name = Some(rec.name.clone());
                    }
                }
                observed.insert(rec.choice_key(), r);
            }
            profiles.push(ProfileChoice {
                id: id.clone(),
                name: rec.name.clone(),
                photo: if photos { rec.photo.clone() } else { None },
                username: member.map(|m| m.username.clone()),
            });
        }
        for (key, local) in &self.missing {
            if let Some(r) = local.preferences.get(server.as_str()) {
                if r.live.values().any(Option::is_some) {
                    unavailable_name = Some(local.name.clone());
                }
                observed.insert(key.as_str(), r);
            }
        }
        let unavailable = unavailable_name.is_some();
        conflict |= candidates.len() > 1 || (unavailable && !candidates.is_empty());
        let revision = actor(&serde_json::to_string(&observed).map_err(storage_error)?);
        Ok(ProfileChoices {
            profiles,
            default_id: if conflict || unavailable {
                None
            } else {
                candidates.pop()
            },
            unavailable,
            unavailable_name,
            conflict,
            revision,
        })
    }
}

pub(crate) fn memberships(path: &Path) -> Result<Vec<catalog::Membership>, ApiError> {
    Ok(SelectionIndex::read(path)?.memberships())
}
pub(crate) fn choices(path: &Path, server: &ServerId) -> Result<ProfileChoices, ApiError> {
    SelectionIndex::read(path)?.choices(server, true)
}

pub(crate) fn choose(
    path: &Path,
    server: &ServerId,
    choice: Option<&str>,
    revision: &str,
) -> Result<(), ApiError> {
    let current = choices(path, server)?;
    if current.revision != revision {
        return Err(changed());
    }
    if choice.is_some_and(|id| {
        !current
            .profiles
            .iter()
            .any(|p| p.id == id && p.username.is_some())
    }) {
        return Err(catalog::missing());
    }
    let mut all = load(path)?;
    let mut missing: std::collections::BTreeSet<_> = all.keys().cloned().collect();
    for (id, rec) in records(path)? {
        missing.remove(rec.choice_key());
        let member = rec
            .memberships
            .iter()
            .find(|m| m.server_id().ok().as_ref() == Some(server));
        let prefs = &mut entry(&mut all, &rec).preferences;
        merge(prefs, &rec.preferences)?;
        if member.is_some() || prefs.contains_key(server.as_str()) {
            prefs.entry(server.as_str().into()).or_default().set(
                &actor(&rec.key_id),
                member
                    .filter(|_| Some(id.as_str()) == choice)
                    .map(|m| m.user_id.clone()),
            )?;
        }
    }
    // A locally missing profile cannot upload a release until it is installed again.
    for key in missing {
        if let Some(local) = all.get_mut(&key)
            && let Some(r) = local.preferences.get_mut(server.as_str())
        {
            r.set(&local.writer, None)?;
        }
    }
    for local in all.values() {
        validate(&local.preferences)?;
    }
    save(path, &all)
}

/// Name a server in every local profile that holds its membership or already
/// named it. Returns false when no profile does, so the caller keeps the name
/// on this computer instead. Clearing a name no profile has recorded writes
/// nothing, so the copy stays readable by builds without names.
pub(crate) fn rename(path: &Path, server: &ServerId, name: Option<&str>) -> Result<bool, ApiError> {
    let mut all = load(path)?;
    let mut synced = false;
    for (_, rec) in records(path)? {
        let member = rec
            .memberships
            .iter()
            .any(|m| m.server_id().ok().as_ref() == Some(server));
        let names = &mut entry(&mut all, &rec).names;
        merge_names(names, &rec.names)?;
        if names.contains_key(server.as_str()) || (member && name.is_some()) {
            names
                .entry(server.as_str().into())
                .or_default()
                .set(&actor(&rec.key_id), name.map(str::to_owned))?;
            validate_names(names)?;
            synced = true;
        }
    }
    if synced {
        save(path, &all)?;
    }
    Ok(synced)
}
pub(crate) fn changed() -> ApiError {
    ApiError::new(
        "profile_choice_changed",
        "The profile choice changed. Choose a profile again.",
    )
}

#[tauri::command]
pub async fn server_profile_choices(
    state: State<'_, AppState>,
    host: String,
    port: u16,
) -> Result<ProfileChoices, ApiError> {
    let server =
        ServerId::new(&host, port).map_err(|e| ApiError::new("invalid_server", e.to_string()))?;
    choices(&state.profile_path, &server)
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
