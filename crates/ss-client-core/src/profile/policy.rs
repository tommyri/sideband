//! Profile metadata and transitions shared by hosts. No secret material,
//! file paths, connection handles or credential-store operations belong here.
use super::{roster, selection};
use serde::{Deserialize, Serialize};
use ss_net::pins::{ServerId, TrustPolicy};
use ss_proto::v1;
use std::collections::BTreeMap;

#[derive(Debug, thiserror::Error)]
pub enum PolicyError {
    #[error("The profile contains invalid membership details.")]
    InvalidProfile,
    #[error("Could not read the saved profile choice.")]
    InvalidPreference,
    #[error("Enter a name up to 64 characters.")]
    InvalidServerName,
    #[error("The profile choice changed. Choose a profile again.")]
    ChoiceChanged,
    #[error("Create a local profile first.")]
    MissingProfile,
    #[error(
        "This server returned a different member for your profile. Verify the server with its host."
    )]
    MembershipChanged,
    #[error("Invalid server identity.")]
    InvalidServer,
    #[error("Invalid server port.")]
    InvalidPort(#[from] std::num::ParseIntError),
    #[error(transparent)]
    Server(#[from] ss_net::Error),
    #[error(transparent)]
    Encoding(#[from] serde_json::Error),
}

/// Parse a stored server key, including bracketed IPv6 addresses.
pub fn parse_server_id(value: &str) -> Result<ServerId, PolicyError> {
    let (host, port) = if let Some(rest) = value.strip_prefix('[') {
        rest.split_once("]:")
    } else {
        value.rsplit_once(':')
    }
    .ok_or(PolicyError::InvalidServer)?;
    Ok(ServerId::new(host, port.parse()?)?)
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Membership {
    pub host: String,
    pub port: u16,
    pub https_port: u16,
    pub name: String,
    pub username: String,
    pub user_id: String,
    pub trust: TrustPolicy,
}

pub fn valid_name(value: &str, limit: usize) -> bool {
    !value.trim().is_empty()
        && value.chars().count() <= limit
        && !value.chars().any(char::is_control)
}

impl Membership {
    pub fn server_id(&self) -> Result<ServerId, PolicyError> {
        ServerId::new(&self.host, self.port).map_err(|_| PolicyError::InvalidProfile)
    }
    pub fn validate(&self) -> Result<ServerId, PolicyError> {
        if self.port == 0
            || self.https_port == 0
            || self.host.len() > 255
            || !valid_name(&self.name, 256)
            || ss_core::username::normalize(&self.username).is_none()
            || self.user_id.parse::<ss_core::Id>().is_err()
        {
            return Err(PolicyError::InvalidProfile);
        }
        self.server_id()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grant {
    pub source: Vec<u8>,
    pub authorization: Vec<u8>,
    // Omitted at 0 so files and copies with older grants keep their shape.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub generation: u64,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // The signature serde requires.
const fn is_zero(value: &u64) -> bool {
    *value == 0
}

impl Grant {
    /// A removal on the server cancels grants from older generations.
    pub const fn generation(&self) -> u64 {
        self.generation
    }
    pub fn is_well_formed(&self) -> bool {
        // The server stores generations as signed 64-bit integers.
        self.source.len() == 32
            && self.authorization.len() == 64
            && i64::try_from(self.generation).is_ok()
    }
    #[cfg(test)]
    pub fn example() -> Self {
        Self {
            source: vec![1; 32],
            authorization: vec![2; 64],
            generation: 0,
        }
    }
    #[cfg(test)]
    pub fn example_at(generation: u64) -> Self {
        Self {
            generation,
            ..Self::example()
        }
    }
    pub fn to_wire(&self) -> v1::RecoveryGrant {
        v1::RecoveryGrant {
            source: self.source.clone().into(),
            authorization: self.authorization.clone().into(),
            generation: self.generation,
        }
    }
}
pub type Grants = BTreeMap<String, Grant>;

/// One installation's local view. The host supplies an opaque key id and
/// optional stable identity. Only explicitly selected fields travel in a
/// backup or relay copy.
#[derive(Serialize, Deserialize)]
pub struct ProfileState {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo: Option<String>,
    pub key_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub preferences: selection::Preferences,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub names: selection::Names,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub memberships: Vec<Membership>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub recovery_grants: Grants,
    // The recovery-grant generation each server last reported for this
    // installation's membership. Grants this device signs carry it, and a
    // removal on that server advances it (see `roster::edits`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub grant_generations: BTreeMap<String, u64>,
    // The generation of the grant the sync copy offered for each membership
    // in the last history the server acknowledged. Local history keeps only
    // this device's grants, so this is how it sees a cancelled one.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub synced_grants: BTreeMap<String, u64>,
    // Not stored: set while this computer's own removal still waits for the
    // sync server, so re-signed grants don't reach a copy the removed
    // computer can still read.
    #[serde(skip)]
    pub hold_grants: bool,
    // Causal membership history shared through the sync server, and a digest
    // of the last history it acknowledged. Local edits stay pending until then.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub roster: roster::Roster,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub synced: Option<String>,
}

impl ProfileState {
    pub fn choice_key(&self) -> &str {
        self.identity.as_deref().unwrap_or(&self.key_id)
    }

    /// Find the account scoped to the canonical address, independent of
    /// the server's display name or the choice of a default profile.
    pub fn membership(&self, server: &ServerId) -> Option<&Membership> {
        self.memberships
            .iter()
            .find(|m| m.server_id().as_ref().ok() == Some(server))
    }

    /// The generation to sign this device's grants at for `server`. Servers
    /// that predate generations, and servers not reached yet, use 0.
    pub fn grant_generation(&self, server: &ServerId) -> u64 {
        self.grant_generations
            .get(server.as_str())
            .copied()
            .unwrap_or_default()
    }

    /// Record the account confirmed by the server. A changed identity must
    /// leave the original membership and its pending enrollment intact.
    pub fn remember_signed_in(
        &mut self,
        membership: Membership,
        generation: Option<u64>,
    ) -> Result<bool, PolicyError> {
        let id = membership.validate()?;
        let mut changed = true;
        if let Some(existing) = self
            .memberships
            .iter_mut()
            .find(|m| m.server_id().as_ref().ok() == Some(&id))
        {
            if existing.user_id != membership.user_id {
                return Err(PolicyError::MembershipChanged);
            }
            changed = *existing != membership;
            *existing = membership;
        } else {
            if self.memberships.len() >= 4096 {
                return Err(PolicyError::InvalidProfile);
            }
            self.memberships.push(membership);
        }
        changed |= self.recovery_grants.remove(id.as_str()).is_some();
        if let Some(generation) = generation {
            changed |= self
                .grant_generations
                .insert(id.as_str().to_owned(), generation)
                != Some(generation);
        }
        Ok(changed)
    }

    /// Forget the local membership and its grants. The roster retains the
    /// previous value until the next sync stages the removal.
    pub fn forget(&mut self, id: &ServerId) -> bool {
        let count = self.memberships.len();
        let pending = self.recovery_grants.remove(id.as_str()).is_some()
            | self.grant_generations.remove(id.as_str()).is_some()
            | self.synced_grants.remove(id.as_str()).is_some();
        self.memberships
            .retain(|m| m.server_id().ok().as_ref() != Some(id));
        count != self.memberships.len() || pending
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_username_counts_whole_emoji() {
        let mut member = Membership {
            host: "friends.example".into(),
            port: 443,
            https_port: 443,
            name: "Friday Games".into(),
            username: "👨‍💻".repeat(32),
            user_id: ss_core::Id::from_bytes([1; 16]).to_string(),
            trust: TrustPolicy::PublicCertificate,
        };
        assert!(member.validate().is_ok());
        member.username.push('a');
        assert!(member.validate().is_err());
    }
}
