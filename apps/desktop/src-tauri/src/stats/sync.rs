//! Exchange encrypted parts with a member's sync servers. The profile copy
//! goes first: it says what the member has deleted, so an old part never
//! comes back from a computer or server that was offline.
use super::{Stats, folder, month_file, parts, read_month, storage};
use crate::{
    profile::{StatsOwner, stats_owner},
    safe_write,
    state::lock,
    types::ApiError,
};
use serde::{Deserialize, Serialize};
use ss_client_core::{
    Error,
    profile_sync::{ListedPart, RelayAccess, RelayKey, STATS_FULL},
    stats::{Month, MonthError, PartId},
};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

/// A stay changes its month every minute. Sending it less often costs at most
/// this much if the computer is lost.
const EXCHANGE_EVERY: Duration = Duration::from_secs(600);
pub(super) const VERSIONS: &str = "sync.json";

/// When each profile last exchanged parts with each server.
#[derive(Default)]
pub(super) struct Exchanges(BTreeMap<(PathBuf, String), Exchange>);

struct Exchange {
    at: Instant,
    failed: bool,
}

/// The version of a part that a server is known to hold.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Version {
    etag: String,
    /// `None` for a part this Sideband cannot read. Leave that one alone.
    revision: Option<u64>,
}

/// By part name.
type Versions = BTreeMap<String, Version>;

/// What a downloaded part was good for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Received {
    /// The server's version is this revision.
    Current(u64),
    /// Replace it with the part on this computer.
    Outdated,
    /// Everything in it has been deleted, and there is nothing newer here.
    Deleted,
    /// This computer has a newer version it cannot read.
    Unreadable,
}

/// Every server's versions. Losing them only costs downloading the parts again.
fn versions(path: &Path) -> BTreeMap<String, Versions> {
    fs::read(folder(path).join(VERSIONS))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

impl Stats {
    /// Whether it is time to exchange with `relay` again. Counts as started.
    fn exchange_due(&self, path: &Path, relay: &str, now: Instant) -> bool {
        let mut exchanges = lock(&self.exchanges);
        let key = (path.to_owned(), relay.to_owned());
        let last = exchanges.0.get(&key);
        if last.is_some_and(|last| now.duration_since(last.at) < EXCHANGE_EVERY) {
            return false;
        }
        let failed = last.is_some_and(|last| last.failed);
        exchanges.0.insert(key, Exchange { at: now, failed });
        true
    }

    /// Exchange with every server at the next chance.
    pub(crate) fn exchange_soon(&self, path: &Path) {
        lock(&self.exchanges).0.retain(|(p, _), _| p != path);
    }

    /// Returns whether exchanging with this server starts to fail.
    fn exchanged(&self, path: &Path, relay: &str, failed: bool) -> bool {
        let mut exchanges = lock(&self.exchanges);
        exchanges
            .0
            .get_mut(&(path.to_owned(), relay.to_owned()))
            .is_some_and(|last| !std::mem::replace(&mut last.failed, failed) && failed)
    }

    /// The parts on this computer that this Sideband can read.
    fn local(
        &self,
        path: &Path,
        owner: &str,
        key: &RelayKey,
    ) -> Result<BTreeMap<String, (PartId, u64)>, ApiError> {
        let _writer = lock(&self.writer);
        let computer = current(path, owner)?.computer;
        let mut local = BTreeMap::new();
        for (id, file) in parts(path, &computer).map_err(storage)? {
            if let Ok(Some(month)) = read_month(&file).map_err(storage)? {
                local.insert(key.part_name(&id), (id, month.revision));
            }
        }
        Ok(local)
    }

    fn load(&self, path: &Path, owner: &str, id: &PartId) -> Result<Option<Month>, ApiError> {
        let _writer = lock(&self.writer);
        let file = month_file(path, &current(path, owner)?.computer, id);
        Ok(read_month(&file).map_err(storage)?.ok().flatten())
    }

    /// Take in a part from a server.
    pub(crate) fn receive(
        &self,
        path: &Path,
        owner: &str,
        id: &PartId,
        mut month: Month,
    ) -> Result<Received, ApiError> {
        let _writer = lock(&self.writer);
        // Read what was deleted here and now: the member can delete their
        // stats while a part is on its way.
        let StatsOwner {
            computer, cleared, ..
        } = current(path, owner)?;
        let revision = month.revision;
        let outdated = cleared.is_some_and(|at| month.clear(at));
        let file = month_file(path, &computer, id);
        let local = match read_month(&file).map_err(storage)? {
            Ok(local) => local,
            Err(MonthError::Newer) => return Ok(Received::Unreadable),
            Err(MonthError::Damaged) => {
                safe_write::set_aside(&file).map_err(storage)?;
                None
            }
        };
        let kept = local.is_some();
        let deleted = month.records.is_empty();
        let changed = if id.computer() == computer {
            // Only this computer adds to its own part, so anything unknown in
            // it was lost here.
            match local {
                None if deleted => None,
                local => {
                    let mut local = local.unwrap_or_default();
                    local.restore(month).then_some(local)
                }
            }
        } else {
            let newer = local.is_none_or(|local| local.revision < revision);
            (newer && !deleted).then_some(month)
        };
        if let Some(changed) = changed {
            let bytes = changed.to_bytes().map_err(storage)?;
            fs::create_dir_all(file.parent().unwrap_or(path)).map_err(storage)?;
            safe_write::replace(&file, &bytes).map_err(storage)?;
            // The profile's other server may lack it, so do not wait there.
            self.exchange_soon(path);
        }
        Ok(if deleted && !kept {
            Received::Deleted
        } else if outdated || deleted {
            Received::Outdated
        } else {
            Received::Current(revision)
        })
    }

    fn save_versions(
        &self,
        path: &Path,
        owner: &str,
        relay: &str,
        held: Versions,
    ) -> Result<(), ApiError> {
        let _writer = lock(&self.writer);
        current(path, owner)?;
        let mut all = versions(path);
        if all.get(relay).unwrap_or(&Versions::new()) == &held {
            return Ok(());
        }
        all.insert(relay.to_owned(), held);
        let folder = folder(path);
        fs::create_dir_all(&folder).map_err(storage)?;
        let bytes = serde_json::to_vec(&all).map_err(storage)?;
        safe_write::replace(&folder.join(VERSIONS), &bytes).map_err(storage)
    }
}

/// The profile's own details, as long as it is still the one being synced. A
/// removed profile's place can be taken by another.
fn current(path: &Path, owner: &str) -> Result<StatsOwner, ApiError> {
    stats_owner(path)?
        .filter(|found| found.key_id == owner)
        .ok_or_else(|| storage("the profile was removed"))
}

/// One server, for one profile.
pub(crate) struct Relay<'a> {
    pub(crate) path: &'a Path,
    /// The profile's key ID.
    pub(crate) owner: &'a str,
    pub(crate) id: &'a str,
    pub(crate) access: &'a RelayAccess,
    pub(crate) key: &'a Arc<RelayKey>,
}

async fn blocking<T: Send + 'static>(
    stats: &Arc<Stats>,
    relay: &Relay<'_>,
    work: impl FnOnce(&Stats, &Path, &str) -> Result<T, ApiError> + Send + 'static,
) -> Result<T, ApiError> {
    let (stats, path) = (Arc::clone(stats), relay.path.to_owned());
    let owner = relay.owner.to_owned();
    tauri::async_runtime::spawn_blocking(move || work(&stats, &path, &owner))
        .await
        .map_err(storage)?
}

/// Exchange parts with one server, if it is time. The profile copy there must
/// just have been exchanged. Returns what to note in the diagnostics.
pub(crate) async fn exchange(stats: &Arc<Stats>, relay: Relay<'_>) -> Option<&'static str> {
    if !stats.exchange_due(relay.path, relay.id, Instant::now()) {
        return None;
    }
    let error = run(stats, &relay).await.err();
    let new = stats.exchanged(relay.path, relay.id, error.is_some());
    error.filter(|_| new).map(|error| {
        if error.message.contains(STATS_FULL) {
            "A sync server has no room for more stats"
        } else {
            "Couldn’t sync stats"
        }
    })
}

fn failure(error: &Error) -> ApiError {
    storage(error)
}

async fn run(stats: &Arc<Stats>, relay: &Relay<'_>) -> Result<(), ApiError> {
    let listed = relay
        .access
        .stats_parts(relay.key)
        .await
        .map_err(|e| failure(&e))?;
    let id = relay.id.to_owned();
    let mut held = blocking(stats, relay, move |_, path, _| {
        Ok(versions(path).remove(&id).unwrap_or_default())
    })
    .await?;
    held.retain(|name, version| {
        listed
            .iter()
            .any(|part| part.name == *name && part.etag == version.etag)
    });
    let received = receive_all(stats, relay, &listed, &mut held).await;
    let sent = match received {
        Ok(()) => send_all(stats, relay, &listed, &mut held).await,
        Err(error) => Err(error),
    };
    // Keep what went well before a failure.
    let id = relay.id.to_owned();
    blocking(stats, relay, move |stats, path, owner| {
        stats.save_versions(path, owner, &id, held)
    })
    .await?;
    sent
}

async fn local(
    stats: &Arc<Stats>,
    relay: &Relay<'_>,
) -> Result<BTreeMap<String, (PartId, u64)>, ApiError> {
    let key = Arc::clone(relay.key);
    blocking(stats, relay, move |stats, path, owner| {
        stats.local(path, owner, &key)
    })
    .await
}

/// Download every part that is new to this computer. Afterwards `held` has
/// the parts whose version on the server is up to date or unreadable.
async fn receive_all(
    stats: &Arc<Stats>,
    relay: &Relay<'_>,
    listed: &[ListedPart],
    held: &mut Versions,
) -> Result<(), ApiError> {
    let local = local(stats, relay).await?;
    for part in listed {
        let known = held.get(&part.name).is_some_and(|version| {
            version.revision.is_none_or(|revision| {
                // Missing or older here: it was deleted, lost or damaged.
                local
                    .get(&part.name)
                    .is_some_and(|(_, mine)| *mine >= revision)
            })
        });
        if known {
            continue;
        }
        held.remove(&part.name);
        let Some(copy) = relay
            .access
            .read_part(relay.key, &part.name)
            .await
            .map_err(|e| failure(&e))?
        else {
            continue;
        };
        let received = match relay.key.open_part(&part.name, copy.ciphertext) {
            Ok((id, month)) => {
                blocking(stats, relay, move |stats, path, owner| {
                    stats.receive(path, owner, &id, month)
                })
                .await?
            }
            // Replace a damaged part if this computer has it.
            Err(MonthError::Damaged) if local.contains_key(&part.name) => Received::Outdated,
            Err(_) => Received::Unreadable,
        };
        let revision = match received {
            Received::Current(revision) => Some(revision),
            Received::Unreadable => None,
            Received::Outdated => continue,
            Received::Deleted => {
                relay
                    .access
                    .delete_part(relay.key, &part.name, &copy.etag)
                    .await
                    .map_err(|e| failure(&e))?;
                continue;
            }
        };
        let etag = copy.etag;
        held.insert(part.name.clone(), Version { etag, revision });
    }
    Ok(())
}

/// Upload every part the server lacks or has an older version of.
async fn send_all(
    stats: &Arc<Stats>,
    relay: &Relay<'_>,
    listed: &[ListedPart],
    held: &mut Versions,
) -> Result<(), ApiError> {
    let mut result = Ok(());
    for (name, (id, revision)) in local(stats, relay).await? {
        let version = held.get(&name);
        if version.is_some_and(|v| v.revision.is_none_or(|held| held >= revision)) {
            continue;
        }
        let previous = version.map(|v| v.etag.clone()).or_else(|| {
            let part = listed.iter().find(|part| part.name == name)?;
            Some(part.etag.clone())
        });
        let key = Arc::clone(relay.key);
        let sealed = blocking(stats, relay, move |stats, path, owner| {
            let Some(month) = stats.load(path, owner, &id)? else {
                return Ok(None);
            };
            let sealed = key.seal_part(&id, &month).map_err(|e| failure(&e))?;
            Ok(Some((month.revision, sealed)))
        })
        .await;
        let (revision, sealed) = match sealed {
            Ok(Some(sealed)) => sealed,
            Ok(None) => continue,
            Err(error) => {
                result = Err(error);
                continue;
            }
        };
        let sent = relay
            .access
            .write_part(relay.key, &name, previous.as_deref(), sealed)
            .await;
        match sent {
            Ok(etag) => {
                let revision = Some(revision);
                held.insert(name, Version { etag, revision });
            }
            Err(error @ (Error::Http(_) | Error::Timeout)) => return Err(failure(&error)),
            // Another computer wrote first, or there is no room for this one.
            Err(error) => result = Err(failure(&error)),
        }
    }
    result
}

#[cfg(test)]
mod tests;
