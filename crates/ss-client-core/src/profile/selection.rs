//! Profile choices and server names. A snapshot is ordered by the host and
//! contains no active connection. Sync only influences future sign-ins.
use super::{Membership, PolicyError, ProfileState, parse_server_id, valid_name};
use serde::{Deserialize, Serialize};
use ss_net::pins::ServerId;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
};

pub type Preferences = BTreeMap<String, Register>;
/// The member's own name for each server, keyed like [`Preferences`]. A
/// register's values are names; `None` means "use the server's name".
pub type Names = BTreeMap<String, Register>;
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct LocalChoices {
    name: String,
    writer: String,
    preferences: Preferences,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    names: Names,
}
pub type DeviceChoices = BTreeMap<String, LocalChoices>;
fn entry<'a>(all: &'a mut DeviceChoices, rec: &ProfileState) -> &'a mut LocalChoices {
    let local = all.entry(rec.choice_key().into()).or_default();
    local.name.clone_from(&rec.name);
    local.writer = actor(&rec.key_id);
    local
}

/// The longest server name a member can choose.
pub const NAME_LIMIT: usize = 64;

/// A server name as entered: trimmed, with empty meaning the server's own name.
pub fn server_name(value: Option<&str>) -> Result<Option<String>, PolicyError> {
    match value.map(str::trim).filter(|v| !v.is_empty()) {
        None => Ok(None),
        Some(v) if valid_name(v, NAME_LIMIT) => Ok(Some(v.to_owned())),
        Some(_) => Err(PolicyError::InvalidServerName),
    }
}

// Each actor is unique to one installation of this profile. Live entries use
// their actor's latest counter; a missing entry with a clock supersedes it.
#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Register {
    clock: BTreeMap<String, u64>,
    live: BTreeMap<String, Option<String>>,
}

impl Register {
    fn set(&mut self, actor: &str, member: Option<String>) -> Result<(), PolicyError> {
        let counter = self.clock.entry(actor.into()).or_default();
        *counter = counter
            .checked_add(1)
            .ok_or(PolicyError::InvalidPreference)?;
        self.live = BTreeMap::from([(actor.into(), member)]);
        Ok(())
    }

    fn merge(&mut self, other: &Self) -> Result<(), PolicyError> {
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
                        return Err(PolicyError::InvalidPreference);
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

fn check(
    registers: &BTreeMap<String, Register>,
    valid: fn(&str) -> bool,
) -> Result<(), PolicyError> {
    if registers.len() > 4096 {
        return Err(PolicyError::InvalidPreference);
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
            return Err(PolicyError::InvalidPreference);
        }
    }
    Ok(())
}
pub fn validate(prefs: &Preferences) -> Result<(), PolicyError> {
    check(prefs, |v| v.parse::<ss_core::Id>().is_ok())
}
pub fn validate_names(names: &Names) -> Result<(), PolicyError> {
    check(names, |v| v.trim() == v && valid_name(v, NAME_LIMIT))
}
fn combine(
    into: &mut BTreeMap<String, Register>,
    other: &BTreeMap<String, Register>,
) -> Result<(), PolicyError> {
    for (server, remote) in other {
        into.entry(server.clone()).or_default().merge(remote)?;
    }
    Ok(())
}
pub fn merge(into: &mut Preferences, other: &Preferences) -> Result<(), PolicyError> {
    combine(into, other)?;
    validate(into)
}
pub fn merge_names(into: &mut Names, other: &Names) -> Result<(), PolicyError> {
    combine(into, other)?;
    validate_names(into)
}

pub fn actor(key_id: &str) -> String {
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

pub fn effective(all: &DeviceChoices, rec: &ProfileState) -> Result<Preferences, PolicyError> {
    let mut prefs = rec.preferences.clone();
    if let Some(local) = all.get(rec.choice_key()) {
        merge(&mut prefs, &local.preferences)?;
    }
    Ok(prefs)
}
pub fn effective_names(all: &DeviceChoices, rec: &ProfileState) -> Result<Names, PolicyError> {
    let mut names = rec.names.clone();
    if let Some(local) = all.get(rec.choice_key()) {
        merge_names(&mut names, &local.names)?;
    }
    Ok(names)
}

/// Accept remote preferences without changing a live session.
pub fn receive(
    all: &mut DeviceChoices,
    rec: &ProfileState,
    prefs: &Preferences,
    names: &Names,
) -> Result<bool, PolicyError> {
    let local = entry(all, rec);
    let before = (local.preferences.clone(), local.names.clone());
    merge(&mut local.preferences, prefs)?;
    merge_names(&mut local.names, names)?;
    Ok((&local.preferences, &local.names) != (&before.0, &before.1))
}

#[derive(Debug, PartialEq, Eq)]
pub struct ProfileChoice {
    pub id: String,
    pub name: String,
    pub photo: Option<String>,
    pub username: Option<String>,
    /// Unlike the local profile slot, a membership cannot be reused by another account.
    pub user_id: Option<String>,
}
#[derive(Debug, PartialEq, Eq)]
pub struct ProfileChoices {
    server: ServerId,
    pub profiles: Vec<ProfileChoice>,
    pub default_id: Option<String>,
    pub conflict: bool,
    pub unavailable: bool,
    pub unavailable_name: Option<String>,
    // Guard selections against remote updates while the chooser is open.
    pub revision: String,
}

/// A requested default change, still pending until authentication succeeds.
pub struct Remember<'a> {
    server: ServerId,
    profile_id: &'a str,
    revision: &'a str,
}

impl Remember<'_> {
    /// Consume the pending choice only after the server confirms the member.
    /// Re-read the slots first so intervening changes cannot be overwritten.
    pub fn record_success(self, current: SelectionIndex) -> Result<DeviceChoices, PolicyError> {
        current.choose(&self.server, Some(self.profile_id), self.revision)
    }
}

impl ProfileChoices {
    /// Validate the observed default or explicit picker decision. Selecting
    /// once and using an existing default both leave preferences untouched.
    /// A new membership need only exist when the host records success.
    pub fn resolve_sign_in<'a>(
        &self,
        profile_id: Option<&'a str>,
        default_revision: Option<&str>,
        remember_revision: Option<&'a str>,
    ) -> Result<Option<Remember<'a>>, PolicyError> {
        let Some(expected) = default_revision.or(remember_revision) else {
            return Ok(None);
        };
        let profile_id = profile_id.ok_or(PolicyError::ChoiceChanged)?;
        if expected != self.revision
            || (default_revision.is_some() && self.default_id.as_deref() != Some(profile_id))
        {
            return Err(PolicyError::ChoiceChanged);
        }
        Ok(remember_revision.map(|revision| Remember {
            server: self.server.clone(),
            profile_id,
            revision,
        }))
    }
}

pub struct SelectionIndex {
    profiles: Vec<(String, ProfileState)>,
    local: DeviceChoices,
    missing: BTreeSet<String>,
}
impl SelectionIndex {
    /// The host provides slots in lookup order, with the primary slot first.
    pub fn new(
        mut profiles: Vec<(String, ProfileState)>,
        local: DeviceChoices,
    ) -> Result<Self, PolicyError> {
        let mut missing: BTreeSet<_> = local.keys().cloned().collect();
        for (_, rec) in &mut profiles {
            missing.remove(rec.choice_key());
            if let Some(saved) = local.get(rec.choice_key()) {
                merge(&mut rec.preferences, &saved.preferences)?;
                merge_names(&mut rec.names, &saved.names)?;
            }
        }
        Ok(Self {
            profiles,
            local,
            missing,
        })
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
            rec.names.contains_key(server.as_str()) || rec.membership(server).is_some()
        })
    }
    pub fn memberships(&self) -> Vec<Membership> {
        self.profiles
            .iter()
            .flat_map(|(_, r)| r.memberships.iter().cloned())
            .collect()
    }
    pub fn choices(&self, server: &ServerId, photos: bool) -> Result<ProfileChoices, PolicyError> {
        let mut profiles = Vec::new();
        let mut candidates = Vec::new();
        let mut unavailable_name = None;
        let mut conflict = false;
        let mut observed = BTreeMap::new();
        for (id, rec) in &self.profiles {
            let member = rec.membership(server);
            if let Some(r) = rec.preferences.get(server.as_str()) {
                let values: BTreeSet<_> = r.live.values().collect();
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
                user_id: member.map(|m| m.user_id.clone()),
            });
        }
        for key in &self.missing {
            let local = &self.local[key];
            if let Some(r) = local.preferences.get(server.as_str()) {
                if r.live.values().any(Option::is_some) {
                    unavailable_name = Some(local.name.clone());
                }
                observed.insert(key.as_str(), r);
            }
        }
        let unavailable = unavailable_name.is_some();
        conflict |= candidates.len() > 1 || (unavailable && !candidates.is_empty());
        let revision = actor(&serde_json::to_string(&observed)?);
        Ok(ProfileChoices {
            server: server.clone(),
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

    /// Recheck the revision at commit time. On success the host persists the
    /// returned preferences in one write, including releases for missing slots.
    pub fn choose(
        self,
        server: &ServerId,
        choice: Option<&str>,
        revision: &str,
    ) -> Result<DeviceChoices, PolicyError> {
        let current = self.choices(server, false)?;
        if current.revision != revision {
            return Err(PolicyError::ChoiceChanged);
        }
        if choice.is_some_and(|id| {
            !current
                .profiles
                .iter()
                .any(|p| p.id == id && p.username.is_some())
        }) {
            return Err(PolicyError::MissingProfile);
        }
        let mut all = self.local;
        for (id, rec) in self.profiles {
            let local = entry(&mut all, &rec);
            let member = rec.membership(server);
            let record = member.is_some() || rec.preferences.contains_key(server.as_str());
            let claim = member
                .filter(|_| Some(id.as_str()) == choice)
                .map(|m| m.user_id.clone());
            local.preferences = rec.preferences;
            if record {
                local
                    .preferences
                    .entry(server.as_str().into())
                    .or_default()
                    .set(&local.writer, claim)?;
            }
        }
        // A locally missing profile cannot upload a release until it is installed again.
        for key in self.missing {
            if let Some(local) = all.get_mut(&key)
                && let Some(r) = local.preferences.get_mut(server.as_str())
            {
                r.set(&local.writer, None)?;
            }
        }
        for local in all.values() {
            validate(&local.preferences)?;
        }
        Ok(all)
    }
}

/// Name a server in every local profile that holds its membership or already
/// named it. Returns false when no profile does, so the caller keeps the name
/// on this computer instead. Clearing a name no profile has recorded writes
/// nothing, so the copy stays readable by builds without names.
pub fn rename(
    profiles: &[(String, ProfileState)],
    all: &mut DeviceChoices,
    server: &ServerId,
    name: Option<&str>,
) -> Result<bool, PolicyError> {
    let mut synced = false;
    for (_, rec) in profiles {
        let member = rec.membership(server).is_some();
        let names = &mut entry(all, rec).names;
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
    Ok(synced)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_net::pins::TrustPolicy;

    fn slots(device: &str) -> Vec<(String, ProfileState)> {
        [("primary", 1), ("studio", 2)]
            .into_iter()
            .map(|(name, n)| {
                let mut profile: ProfileState = serde_json::from_value(serde_json::json!({
                    "name": name, "key_id": format!("{device}-{name}"), "identity": name,
                }))
                .unwrap();
                profile
                    .remember_signed_in(
                        Membership {
                            host: "friends.example".into(),
                            port: 443,
                            https_port: 8443,
                            name: "Friday Games".into(),
                            username: name.into(),
                            user_id: ss_core::Id::from_bytes([n; 16]).to_string(),
                            trust: TrustPolicy::PublicCertificate,
                        },
                        None,
                    )
                    .unwrap();
                (name.into(), profile)
            })
            .collect()
    }

    fn index(device: &str, local: &DeviceChoices) -> SelectionIndex {
        SelectionIndex::new(slots(device), local.clone()).unwrap()
    }

    #[test]
    fn a_declined_sign_in_and_a_stale_success_preserve_the_remembered_member() {
        let server = ServerId::new("friends.example", 443).unwrap();
        let initial = index("pc", &DeviceChoices::new());
        let revision = initial.choices(&server, false).unwrap().revision;
        let local = initial.choose(&server, Some("primary"), &revision).unwrap();
        let before = index("pc", &local).choices(&server, false).unwrap();
        assert_eq!(before.default_id.as_deref(), Some("primary"));
        assert!(
            before
                .resolve_sign_in(Some("studio"), Some(&before.revision), None)
                .is_err()
        );
        assert!(
            before
                .resolve_sign_in(Some("primary"), Some(&before.revision), None)
                .unwrap()
                .is_none()
        );
        // A refusal discards the pending choice. No preference write takes place.
        let pending = before
            .resolve_sign_in(Some("studio"), None, Some(&before.revision))
            .unwrap();
        assert!(pending.is_some());
        assert_eq!(index("pc", &local).choices(&server, false).unwrap(), before);

        // A clear while the connection is opening supersedes that request.
        let cleared = index("pc", &local)
            .choose(&server, None, &before.revision)
            .unwrap();
        assert!(matches!(
            pending.unwrap().record_success(index("pc", &cleared)),
            Err(PolicyError::ChoiceChanged)
        ));
        assert!(
            index("pc", &cleared)
                .choices(&server, false)
                .unwrap()
                .default_id
                .is_none()
        );
    }

    #[test]
    fn choosing_once_preserves_a_conflict_and_remembering_supersedes_both_claims() {
        let server = ServerId::new("friends.example", 443).unwrap();
        let offline = |device, slot| {
            let current = index(device, &DeviceChoices::new());
            let revision = current.choices(&server, false).unwrap().revision;
            current.choose(&server, Some(slot), &revision).unwrap()
        };
        let mut pc = offline("pc", "primary");
        let mac = offline("mac", "studio");
        let sync = |local: &mut DeviceChoices| {
            for (id, rec) in slots("pc") {
                receive(local, &rec, &mac[&id].preferences, &Names::new()).unwrap();
            }
        };
        sync(&mut pc);
        let conflict = index("pc", &pc).choices(&server, false).unwrap();
        assert!(conflict.conflict && conflict.default_id.is_none());
        assert!(
            conflict
                .resolve_sign_in(Some("studio"), None, None)
                .unwrap()
                .is_none()
        );
        sync(&mut pc);
        assert_eq!(index("pc", &pc).choices(&server, false).unwrap(), conflict);

        let pending = conflict
            .resolve_sign_in(Some("studio"), None, Some(&conflict.revision))
            .unwrap()
            .unwrap();
        pc = pending.record_success(index("pc", &pc)).unwrap();
        sync(&mut pc);
        let resolved = index("pc", &pc).choices(&server, false).unwrap();
        assert!(!resolved.conflict);
        assert_eq!(resolved.default_id.as_deref(), Some("studio"));
        assert!(
            resolved
                .resolve_sign_in(Some("studio"), None, Some(&conflict.revision))
                .is_err()
        );
    }

    #[test]
    fn a_synced_name_clear_beats_an_old_copy_and_the_local_fallback() {
        let server = ServerId::new("friends.example", 443).unwrap();
        let other = ServerId::new("friends.example", 8443).unwrap();
        let profiles = slots("pc");
        let mut local = DeviceChoices::new();
        assert!(!rename(&profiles, &mut local, &server, None).unwrap());
        assert!(!rename(&profiles, &mut local, &other, Some("Private")).unwrap());
        assert!(local.values().all(|c| c.names.is_empty()));
        assert!(rename(&profiles, &mut local, &server, Some("Friday")).unwrap());
        let old = local.clone();
        assert!(rename(&profiles, &mut local, &server, None).unwrap());
        for copies in [[&old, &local], [&local, &old]] {
            let mut mac = DeviceChoices::new();
            for copy in copies {
                for (id, rec) in slots("mac") {
                    receive(&mut mac, &rec, &Preferences::new(), &copy[&id].names).unwrap();
                }
            }
            let view = index("mac", &mac);
            assert!(view.names_sync(&server));
            assert_eq!(view.server_name(&server, Some("Old".into())), None);
            assert!(!view.names_sync(&other));
            assert_eq!(
                view.server_name(&other, Some("Private".into())).as_deref(),
                Some("Private")
            );
        }
    }
}
