//! The profile's sync servers: one or two relays, shared through the copy.
//!
//! The set travels in every encrypted copy as a register ordered by revision,
//! then writer, then contents. Every device adopts the greatest one it sees, so
//! a stale replica cannot bring back a replaced server and two concurrent
//! replacements settle on the same result everywhere. The local file also
//! records which roster each relay last acknowledged.
use super::{ApiError, Path, SyncServer, record, storage_error};
use crate::{
    commands::parse_server_id,
    profile::{Record, catalog::valid_name, roster, selection::actor},
};
use serde::{Deserialize, Serialize};
use std::{cmp::Ordering, collections::BTreeMap, fs, io::ErrorKind};

pub(crate) const MAX_RELAYS: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct RelaySet {
    revision: u64,
    writer: String,
    servers: Vec<SyncServer>,
}

fn invalid() -> ApiError {
    ApiError::new(
        "invalid_profile",
        "The profile contains invalid sync server details.",
    )
}

impl RelaySet {
    fn rank(&self) -> (u64, &str, String) {
        let contents = serde_json::to_string(&self.servers).unwrap_or_default();
        (self.revision, &self.writer, contents)
    }

    /// A total order, so every device settles on the same set.
    pub(super) fn cmp_rank(&self, other: &Self) -> Ordering {
        self.rank().cmp(&other.rank())
    }

    /// The greater of two sets.
    pub(super) fn newest(a: Option<&Self>, b: Option<&Self>) -> Option<Self> {
        match (a, b) {
            (Some(a), Some(b)) if b.cmp_rank(a) == Ordering::Greater => Some(b.clone()),
            (Some(a), _) => Some(a.clone()),
            (None, b) => b.cloned(),
        }
    }

    /// Rank this edit above a set the target server already holds, such as one
    /// left by an interrupted replacement.
    pub(super) fn raise_above(&mut self, held: Option<&Self>) {
        if let Some(held) = held
            && held != self
            && held.revision >= self.revision
        {
            self.revision = held.revision + 1;
        }
    }

    /// Only sets chosen with this version are published.
    pub(super) fn published(&self) -> bool {
        self.revision > 0
    }

    pub(crate) fn validate(&self) -> Result<(), ApiError> {
        if self.revision == 0
            || self.writer.len() != 64
            || !self.writer.bytes().all(|b| b.is_ascii_hexdigit())
            || self.servers.is_empty()
            || self.servers.len() > MAX_RELAYS
        {
            return Err(invalid());
        }
        for (i, server) in self.servers.iter().enumerate() {
            let id = parse_server_id(&server.id).map_err(|_| invalid())?;
            let target = ss_net::pins::ServerId::new(&server.target.host, server.target.port)
                .map_err(|_| invalid())?;
            if id.as_str() != server.id
                || target != id
                || server.target.https_port == 0
                || !valid_name(&server.name, 256)
                || self.servers[..i].iter().any(|s| s.id == server.id)
            {
                return Err(invalid());
            }
        }
        Ok(())
    }
}

/// This device's copy of the set and what each relay acknowledged.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Choice {
    pub(super) key_id: String,
    // The first relay. Earlier versions read only this field.
    server: SyncServer,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    second: Option<SyncServer>,
    // Zero for a choice made before relays were shared.
    #[serde(default, skip_serializing_if = "is_zero")]
    revision: u64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    writer: String,
    // Relay id to the digest of the local roster it was known to hold.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    acknowledged: BTreeMap<String, String>,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // The signature serde calls.
fn is_zero(n: &u64) -> bool {
    *n == 0
}

impl Choice {
    pub(super) fn first(&self) -> &SyncServer {
        &self.server
    }
    pub(super) fn servers(&self) -> Vec<SyncServer> {
        std::iter::once(self.server.clone())
            .chain(self.second.clone())
            .collect()
    }
    pub(super) fn contains(&self, id: &str) -> bool {
        self.server.id == id || self.second.as_ref().is_some_and(|s| s.id == id)
    }
    pub(super) fn set(&self) -> RelaySet {
        RelaySet {
            revision: self.revision,
            writer: self.writer.clone(),
            servers: self.servers(),
        }
    }

    /// The set after this device's edit, ranked above the current one.
    pub(super) fn edited(&self, key_id: &str, servers: Vec<SyncServer>) -> RelaySet {
        RelaySet {
            revision: self.revision + 1,
            writer: actor(key_id),
            servers,
        }
    }

    /// A first choice on this device.
    pub(super) fn first_set(key_id: &str, server: SyncServer) -> RelaySet {
        RelaySet {
            revision: 1,
            writer: actor(key_id),
            servers: vec![server],
        }
    }

    pub(super) fn from_set(key_id: String, set: RelaySet) -> Self {
        let mut servers = set.servers.into_iter();
        let server = servers.next().expect("a validated set names a server");
        Self {
            key_id,
            server,
            second: servers.next(),
            revision: set.revision,
            writer: set.writer,
            acknowledged: BTreeMap::new(),
        }
    }

    /// Replace the set, keeping acknowledgements only for relays still in it.
    pub(super) fn adopt(&mut self, set: RelaySet) {
        let acknowledged = std::mem::take(&mut self.acknowledged);
        *self = Self::from_set(self.key_id.clone(), set);
        self.acknowledged = acknowledged
            .into_iter()
            .filter(|(id, _)| self.contains(id))
            .collect();
    }

    /// Record that `relay` held every change in `roster`. Returns whether this is new.
    pub(super) fn acknowledge(
        &mut self,
        relay: &str,
        roster: &roster::Roster,
    ) -> Result<bool, ApiError> {
        if !self.contains(relay) {
            return Ok(false);
        }
        let digest = roster::digest(roster)?;
        Ok(self.acknowledged.insert(relay.into(), digest.clone()) != Some(digest))
    }

    /// Forget an acknowledgement the relay can no longer back up.
    pub(super) fn forget(&mut self, relay: &str) -> bool {
        self.acknowledged.remove(relay).is_some()
    }

    /// Whether `relay` holds this device's latest membership history.
    pub(super) fn current(&self, relay: &str, rec: &Record) -> Result<bool, ApiError> {
        Ok(roster::edits(&rec.profile)?.is_empty()
            && self.acknowledged.get(relay).map(String::as_str)
                == Some(&*roster::digest(&rec.profile.roster)?))
    }
}

fn file(path: &Path) -> std::path::PathBuf {
    path.with_file_name("profile-relay.json")
}

// Active and removed destinations share one atomic file. An explicit empty
// choice overrides the paired relay, including after a restart or restore.
#[derive(Default, Serialize, Deserialize)]
pub(super) struct Local {
    key_id: String,
    pub(super) choice: Option<Choice>,
    pub(super) stored: Vec<SyncServer>,
    pub(super) stopped: bool,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Saved {
    Current(Local),
    Original(Choice),
}

pub(super) fn local(path: &Path, key_id: &str) -> Result<Local, ApiError> {
    let mut local = Local {
        key_id: key_id.into(),
        ..Local::default()
    };
    match fs::File::open(file(path)) {
        Ok(f) => match serde_json::from_reader(f).map_err(storage_error)? {
            Saved::Current(data) if data.key_id == key_id => {
                if data
                    .choice
                    .as_ref()
                    .is_some_and(|choice| choice.key_id != key_id)
                {
                    return Err(invalid());
                }
                local = data;
            }
            Saved::Original(choice) if choice.key_id == key_id => local.choice = Some(choice),
            _ => {}
        },
        Err(e) if e.kind() == ErrorKind::NotFound => {
            local.choice = record(path)?
                .filter(|r| r.profile.key_id == key_id)
                .and_then(|r| r.paired_relay)
                .map(|server| Choice {
                    key_id: key_id.into(),
                    server,
                    second: None,
                    revision: 0,
                    writer: String::new(),
                    acknowledged: BTreeMap::new(),
                });
        }
        Err(e) => return Err(storage_error(e)),
    }
    Ok(local)
}

pub(super) fn load(path: &Path, key_id: &str) -> Result<Option<Choice>, ApiError> {
    Ok(local(path, key_id)?.choice)
}

pub(super) fn save(path: &Path, choice: &Choice) -> Result<(), ApiError> {
    let mut local = local(path, &choice.key_id)?;
    local.select(path, Some(choice.clone()))
}

impl Local {
    pub(super) fn select(&mut self, path: &Path, next: Option<Choice>) -> Result<(), ApiError> {
        if let Some(previous) = self.choice.take() {
            self.stored.extend(previous.servers());
        }
        self.stopped = next.is_none();
        self.choice = next;
        self.stored
            .retain(|s| !self.choice.as_ref().is_some_and(|c| c.contains(&s.id)));
        persist(path, self)
    }

    pub(super) fn forget_copy(&mut self, path: &Path, server: &str) -> Result<(), ApiError> {
        self.stored.retain(|s| s.id != server);
        persist(path, self)
    }
}

fn persist(path: &Path, local: &Local) -> Result<(), ApiError> {
    let parent = path.parent().ok_or_else(|| storage_error("profile path"))?;
    let mut f = tempfile::NamedTempFile::new_in(parent).map_err(storage_error)?;
    serde_json::to_writer(f.as_file_mut(), local).map_err(storage_error)?;
    f.as_file().sync_all().map_err(storage_error)?;
    f.persist(file(path)).map_err(storage_error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::ProbeInput;

    pub(crate) fn server(host: &str) -> SyncServer {
        SyncServer {
            id: ss_net::pins::ServerId::new(host, 443)
                .unwrap()
                .as_str()
                .into(),
            name: host.into(),
            target: ProbeInput {
                host: host.into(),
                port: 443,
                https_port: 443,
            },
            has_public_icon: false,
        }
    }

    #[test]
    fn the_greatest_set_wins_in_any_order_and_a_legacy_choice_still_reads() {
        let friday = Choice::first_set("mac", server("friday.example"));
        friday.validate().unwrap();
        let mut choice = Choice::from_set("mac".into(), friday.clone());
        let both = choice.edited(
            "mac",
            vec![server("friday.example"), server("north.example")],
        );
        choice.adopt(both.clone());
        // Two devices replace Friday Games at the same revision.
        let mac = choice.edited(
            "mac",
            vec![server("north.example"), server("sound.example")],
        );
        let pc = choice.edited(
            "pc",
            vec![server("chorus.example"), server("north.example")],
        );
        for set in [&both, &mac, &pc] {
            set.validate().unwrap();
        }
        let winner = RelaySet::newest(Some(&mac), Some(&pc)).unwrap();
        assert_eq!(RelaySet::newest(Some(&pc), Some(&mac)).unwrap(), winner);
        for stale in [&friday, &both] {
            assert_eq!(
                RelaySet::newest(Some(&winner), Some(stale)).unwrap(),
                winner
            );
            assert_eq!(
                RelaySet::newest(Some(stale), Some(&winner)).unwrap(),
                winner
            );
        }
        let dup = choice.edited(
            "mac",
            vec![server("north.example"), server("north.example")],
        );
        assert!(dup.validate().is_err());
        let legacy: Choice = serde_json::from_value(serde_json::json!({
            "key_id": "mac",
            "server": server("friday.example"),
        }))
        .unwrap();
        assert!(!legacy.set().published());
        assert_eq!(
            RelaySet::newest(Some(&legacy.set()), Some(&both)),
            Some(both)
        );
    }
}
