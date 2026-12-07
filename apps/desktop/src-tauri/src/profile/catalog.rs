//! The portable subset of a profile. Only record an account after the server
//! has authenticated this profile or acknowledged linking the existing account.
use super::{Record, record, storage_error};
use crate::{persistence::SavedServer, types::ApiError};
use serde::{Deserialize, Serialize};
use ss_client_core::Client;
use ss_net::pins::{PinStore, ServerId, TrustPolicy};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Membership {
    pub host: String,
    pub port: u16,
    pub https_port: u16,
    pub name: String,
    pub username: String,
    pub user_id: String,
    pub trust: TrustPolicy,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PortableProfile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo: Option<String>,
    pub name: String,
    pub memberships: Vec<Membership>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) preferences: super::selection::Preferences,
    // The member's own server names. Older readers reject the field and keep
    // their copy; backups that carry it use format 3.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) names: super::selection::Names,
    // Relay copies only. Older readers reject the field and keep their copy.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) roster: super::roster::Roster,
    // Relay copies only: the sync servers every linked device uses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) relays: Option<super::relay::RelaySet>,
    // Relay copies only: each computer's name, platform and device keys. A
    // copy without it decodes as an empty list.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) devices: super::devices::Directory,
}

pub(crate) fn missing() -> ApiError {
    ApiError::new("profile_missing", "Create a local profile first.")
}

fn invalid() -> ApiError {
    ApiError::new(
        "invalid_profile",
        "The profile contains invalid membership details.",
    )
}

pub(crate) fn valid_name(value: &str, limit: usize) -> bool {
    !value.trim().is_empty()
        && value.chars().count() <= limit
        && !value.chars().any(char::is_control)
}

pub(super) fn valid_photo(photo: Option<&str>) -> bool {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    let Some(photo) = photo else {
        return true;
    };
    let Some(encoded) = photo.strip_prefix("data:image/jpeg;base64,") else {
        return false;
    };
    if encoded.len() > 64 * 1024 {
        return false;
    }
    let Ok(bytes) = STANDARD.decode(encoded) else {
        return false;
    };
    let reader =
        image::ImageReader::with_format(std::io::Cursor::new(&bytes), image::ImageFormat::Jpeg);
    matches!(reader.into_dimensions(), Ok((w, h)) if w == h && (1..=128).contains(&w))
        && image::load_from_memory_with_format(&bytes, image::ImageFormat::Jpeg).is_ok()
}

impl Membership {
    pub(crate) fn server_id(&self) -> Result<ServerId, ApiError> {
        ServerId::new(&self.host, self.port).map_err(|_| invalid())
    }
    pub(super) fn validate(&self) -> Result<ServerId, ApiError> {
        if self.port == 0
            || self.https_port == 0
            || self.host.len() > 255
            || !valid_name(&self.name, 256)
            || !valid_name(&self.username, 32)
            || self.user_id.parse::<ss_core::Id>().is_err()
        {
            return Err(invalid());
        }
        self.server_id()
    }
}

impl PortableProfile {
    pub(crate) fn validate(&self) -> Result<(), ApiError> {
        if !valid_name(&self.name, 64)
            || !valid_photo(self.photo.as_deref())
            || self.memberships.len() > 4096
        {
            return Err(invalid());
        }
        super::selection::validate(&self.preferences)?;
        super::selection::validate_names(&self.names)?;
        super::roster::validate(&self.roster)?;
        if let Some(relays) = &self.relays {
            relays.validate()?;
        }
        super::devices::validate(&self.devices)?;
        let mut seen = BTreeSet::new();
        for membership in &self.memberships {
            if !seen.insert(membership.validate()?) {
                return Err(invalid());
            }
        }
        Ok(())
    }
}

pub(crate) fn snapshot(path: &Path) -> Result<PortableProfile, ApiError> {
    let current = record(path)?.ok_or_else(missing)?;
    let result = PortableProfile {
        preferences: super::selection::effective(path, &current)?,
        names: super::selection::effective_names(path, &current)?,
        name: current.name,
        photo: current.photo,
        memberships: current.memberships,
        roster: current.roster,
        relays: None,
        devices: current.devices,
    };
    result.validate()?;
    Ok(result)
}

pub(crate) fn memberships(path: &Path) -> Result<Vec<Membership>, ApiError> {
    Ok(record(path)?.map(|p| p.memberships).unwrap_or_default())
}

/// Names and addresses from a restored profile are available immediately,
/// even before a new session can be opened with their server.
pub(crate) fn server_list(
    mut saved: Vec<SavedServer>,
    portable: Vec<Membership>,
) -> Result<Vec<(SavedServer, Option<String>)>, ApiError> {
    let mut known: BTreeSet<_> = saved.iter().map(|s| s.id.clone()).collect();
    let mut usernames = BTreeMap::new();
    for member in portable {
        let id = member.server_id()?.as_str().to_owned();
        usernames.insert(id.clone(), member.username);
        if known.insert(id.clone()) {
            saved.push(SavedServer {
                id,
                host: member.host,
                port: member.port,
                https_port: member.https_port,
                label: member.name,
                local_name: None,
            });
        }
    }
    Ok(saved
        .into_iter()
        .map(|s| {
            let name = usernames.remove(&s.id);
            (s, name)
        })
        .collect())
}

/// Restore pins lazily. A trust decision already made on this installation
/// takes precedence over a backup, including a different pin for this host.
pub(crate) fn seed_trust(path: &Path, pins: &dyn PinStore, id: &ServerId) -> Result<(), ApiError> {
    let trust_error = |err: ss_net::Error| ApiError::new("pin_store", err.to_string());
    if pins.policy(id).map_err(trust_error)?.is_none()
        && let Some(member) = memberships(path)?
            .into_iter()
            .find(|m| m.server_id().ok().as_ref() == Some(id))
    {
        pins.compare_exchange(id, None, member.trust)
            .map_err(trust_error)?;
    }
    Ok(())
}

pub(super) fn persist(path: &Path, current: &Record) -> Result<(), ApiError> {
    let dir = path.parent().ok_or_else(|| storage_error("no directory"))?;
    let mut file = tempfile::NamedTempFile::new_in(dir).map_err(storage_error)?;
    serde_json::to_writer(file.as_file_mut(), current).map_err(storage_error)?;
    file.as_file().sync_all().map_err(storage_error)?;
    file.persist(path).map_err(storage_error)?;
    Ok(())
}

// Profile writes are serialized by AppState::operations, shared with creation,
// server removal and backup restoration.
#[cfg(test)]
pub(super) fn remember(path: &Path, membership: Membership) -> Result<String, ApiError> {
    remember_signed_in(path, membership, None)
}

/// Record a membership the server just confirmed, with the recovery-grant
/// generation it reported. A newer generation means a device was removed:
/// the next sync re-signs this device's grant (see `roster::edits`).
pub(super) fn remember_signed_in(
    path: &Path,
    membership: Membership,
    generation: Option<u64>,
) -> Result<String, ApiError> {
    let id = membership.validate()?;
    let mut current = record(path)?.ok_or_else(missing)?;
    let mut changed = current.recovery_grants.remove(id.as_str()).is_some();
    if let Some(generation) = generation
        && current.grant_generations.get(id.as_str()) != Some(&generation)
    {
        current
            .grant_generations
            .insert(id.as_str().to_owned(), generation);
        changed = true;
    }
    if let Some(existing) = current
        .memberships
        .iter_mut()
        .find(|m| m.server_id().ok().as_ref() == Some(&id))
    {
        if existing.user_id != membership.user_id {
            return Err(ApiError::new(
                "membership_changed",
                "This server returned a different member for your profile. Verify the server with its host.",
            ));
        }
        if *existing == membership && !changed {
            return Ok(current.key_id);
        }
        *existing = membership;
    } else {
        if current.memberships.len() >= 4096 {
            return Err(invalid());
        }
        current.memberships.push(membership);
    }
    persist(path, &current)?;
    Ok(current.key_id)
}

pub(crate) fn forget(path: &Path, id: &ServerId) -> Result<(), ApiError> {
    let Some(mut current) = record(path)? else {
        return Ok(());
    };
    let count = current.memberships.len();
    let pending = current.recovery_grants.remove(id.as_str()).is_some()
        | current.grant_generations.remove(id.as_str()).is_some()
        | current.synced_grants.remove(id.as_str()).is_some();
    current
        .memberships
        .retain(|m| m.server_id().ok().as_ref() != Some(id));
    if count != current.memberships.len() || pending {
        persist(path, &current)?;
    }
    Ok(())
}

pub(crate) async fn remember_at(
    path: &Path,
    client: &Client,
) -> Result<(String, String), ApiError> {
    let address = client.address();
    let (membership, generation) = {
        let store = client.state();
        let snapshot = store.read();
        let user = snapshot.own_user.as_ref().ok_or_else(invalid)?;
        let id = ss_core::Id::from_bytes(user.id.as_ref().try_into().map_err(|_| invalid())?);
        let membership = Membership {
            host: address.host.clone(),
            port: address.port,
            https_port: address.https_port,
            name: snapshot
                .server
                .as_ref()
                .map_or_else(|| address.host.clone(), |s| s.name.clone()),
            username: user.username.clone(),
            user_id: id.to_string(),
            trust: client.verified_trust().ok_or_else(invalid)?,
        };
        (membership, snapshot.profile_grant_generation)
    };
    let path = path.to_owned();
    tokio::task::spawn_blocking(move || {
        let user = membership.user_id.clone();
        let owner = remember_signed_in(&path, membership, generation)?;
        Ok((owner, user))
    })
    .await
    .map_err(storage_error)?
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_net::{pins::MemoryPinStore, tls::Fingerprint};

    fn member() -> Membership {
        Membership {
            host: "games.example".into(),
            name: "Friday Games".into(),
            port: 443,
            https_port: 8443,
            username: "sam".into(),
            user_id: ss_core::Id::generate().to_string(),
            trust: TrustPolicy::PinnedCertificate {
                fingerprint: Fingerprint::try_from("ab".repeat(32)).unwrap(),
            },
        }
    }

    #[test]
    fn old_profile_records_gain_only_confirmed_memberships() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("profile.json");
        std::fs::write(&path, r#"{"name":"Sam","key_id":"local-item"}"#).unwrap();
        let m = member();
        assert_eq!(
            snapshot(&path).unwrap().memberships,
            Vec::<Membership>::new()
        );
        remember(&path, m.clone()).unwrap();
        remember(&path, m.clone()).unwrap();
        let other = Membership {
            user_id: ss_core::Id::generate().to_string(),
            ..m.clone()
        };
        assert_eq!(
            remember(&path, other).unwrap_err().code,
            "membership_changed"
        );
        let portable = snapshot(&path).unwrap();
        assert_eq!(portable.memberships.as_slice(), std::slice::from_ref(&m));
        let json = serde_json::to_string(&portable).unwrap();
        assert!(!json.contains("local-item"));
        let listed = server_list(Vec::new(), portable.memberships).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].1.as_deref(), Some("sam"));
        assert_eq!(listed[0].0.https_port, 8443);
        let id = m.server_id().unwrap();
        let restored = MemoryPinStore::default();
        seed_trust(&path, &restored, &id).unwrap();
        assert_eq!(restored.policy(&id).unwrap(), Some(m.trust));
        restored
            .compare_exchange(&id, Some(m.trust), TrustPolicy::PublicCertificate)
            .unwrap();
        seed_trust(&path, &restored, &id).unwrap();
        assert_eq!(
            restored.policy(&id).unwrap(),
            Some(TrustPolicy::PublicCertificate)
        );
        forget(&path, &id).unwrap();
        assert_eq!(
            snapshot(&path).unwrap().memberships,
            Vec::<Membership>::new()
        );
    }

    /// An operator can delete a member (`ss-server user delete`). The same
    /// profile then joins again as a new member, once the saved server and
    /// its old membership are removed from this computer.
    #[test]
    fn a_profile_rejoins_as_a_new_member_after_the_saved_server_is_removed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("profile.json");
        std::fs::write(&path, r#"{"name":"Sam","key_id":"local-item"}"#).unwrap();
        let old = member();
        let id = old.server_id().unwrap();
        remember(&path, old.clone()).unwrap();
        let rejoined = Membership {
            user_id: ss_core::Id::generate().to_string(),
            ..old.clone()
        };
        // While the old membership is saved, a different member is refused.
        assert_eq!(
            remember(&path, rejoined.clone()).unwrap_err().code,
            "membership_changed"
        );
        forget(&path, &id).unwrap();
        remember(&path, rejoined.clone()).unwrap();
        assert_eq!(
            snapshot(&path).unwrap().memberships.as_slice(),
            std::slice::from_ref(&rejoined)
        );
    }

    #[test]
    fn portable_memberships_require_unique_valid_server_addresses() {
        let m = member();
        let alias = Membership {
            host: "GAMES.example.".into(),
            ..m.clone()
        };
        let mut p = PortableProfile {
            photo: None,
            name: "Sam".into(),
            preferences: std::collections::BTreeMap::new(),
            names: std::collections::BTreeMap::new(),
            roster: std::collections::BTreeMap::new(),
            relays: None,
            devices: std::collections::BTreeMap::new(),
            memberships: vec![m, alias],
        };
        assert_eq!(p.validate().unwrap_err().code, "invalid_profile");
        p.memberships.pop();
        p.memberships[0].https_port = 0;
        assert!(p.validate().is_err());
    }
}
