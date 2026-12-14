//! Causal membership history carried in the encrypted relay copy.
//!
//! Each installation writes under its own actor, as profile choices do. A write
//! supersedes everything its writer had merged. Concurrent writes keep every
//! live value, and a concurrent removal wins. Merging is idempotent and
//! commutative, so a repeated, reordered or stale copy cannot bring back a
//! membership that a newer write removed. The local membership list is the
//! source of this device's edits; anything that differs from the history is
//! an unsent change until [`stage`] records it.
//!
//! A join carries the writer's recovery grant when that device is enrolled.
//! A device keeps only its own grants in its history. It moves a grant it
//! receives to its pending recovery grants, used once to enroll. A lost or
//! removed device therefore holds no other device's grant to enroll a new key.
use super::{Grant, Membership, PolicyError, ProfileState, parse_server_id, selection::actor};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use ss_net::pins::ServerId;
use std::{cmp::Ordering, collections::BTreeMap};

pub type Roster = BTreeMap<String, Entry>;

/// A membership and the writer's recovery grant. Another installation of the
/// profile presents the grant once to enroll its own device key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Joined {
    pub membership: Membership,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grant: Option<Grant>,
}

#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    clock: BTreeMap<String, u64>,
    // `None` records a removal.
    live: BTreeMap<String, Option<Joined>>,
}

impl Entry {
    fn set(&mut self, actor: &str, value: Option<Joined>) -> Result<(), PolicyError> {
        let counter = self.clock.entry(actor.into()).or_default();
        *counter = counter.checked_add(1).ok_or(PolicyError::InvalidProfile)?;
        self.live = BTreeMap::from([(actor.into(), value)]);
        Ok(())
    }

    // Total: a copy that reuses a counter with another value keeps ours, and
    // one that contradicts ours at every counter still leaves a value. A
    // damaged replica cannot stop the other servers in the copy from syncing.
    fn merge(&mut self, other: &Self) {
        for (actor, &n) in &other.clock {
            match n.cmp(self.clock.get(actor).unwrap_or(&0)) {
                Ordering::Greater => {
                    self.clock.insert(actor.clone(), n);
                    self.live.remove(actor);
                    if let Some(value) = other.live.get(actor) {
                        self.live.insert(actor.clone(), value.clone());
                    }
                }
                Ordering::Equal if !other.live.contains_key(actor) => {
                    self.live.remove(actor);
                }
                _ => {}
            }
        }
        if self.live.is_empty()
            && let Some((actor, value)) = other.live.iter().next_back()
        {
            self.live.insert(actor.clone(), value.clone());
        }
    }

    /// The membership this history settles on, if it is still joined.
    pub fn winner(&self) -> Option<&Joined> {
        if self.live.values().any(Option::is_none) {
            return None;
        }
        self.live.values().flatten().next_back()
    }

    /// A grant for the winning member, preferring the winner's own.
    fn grant(&self) -> Option<&Grant> {
        let winner = self.winner()?;
        winner.grant.as_ref().or_else(|| {
            self.live
                .values()
                .flatten()
                .rev()
                .filter(|j| j.membership.user_id == winner.membership.user_id)
                .find_map(|j| j.grant.as_ref())
        })
    }
}

pub fn merge(into: &mut Roster, other: &Roster) {
    for (server, remote) in other {
        into.entry(server.clone()).or_default().merge(remote);
    }
}

pub fn validate(roster: &Roster) -> Result<(), PolicyError> {
    if roster.len() > 4096 {
        return Err(PolicyError::InvalidProfile);
    }
    for (server, entry) in roster {
        if parse_server_id(server)
            .map_err(|_| PolicyError::InvalidProfile)?
            .as_str()
            != server
            || entry.clock.len() > 4096
            || entry.live.is_empty()
            || entry
                .clock
                .iter()
                .any(|(a, n)| a.len() != 64 || !a.bytes().all(|b| b.is_ascii_hexdigit()) || *n == 0)
            || entry.live.keys().any(|a| !entry.clock.contains_key(a))
        {
            return Err(PolicyError::InvalidProfile);
        }
        for joined in entry.live.values().flatten() {
            if joined.membership.validate()?.as_str() != server
                || joined.grant.as_ref().is_some_and(|g| !g.is_well_formed())
            {
                return Err(PolicyError::InvalidProfile);
            }
        }
    }
    Ok(())
}

/// Memberships this history keeps, ordered by server.
pub fn memberships(roster: &Roster) -> Vec<Membership> {
    roster
        .values()
        .filter_map(Entry::winner)
        .map(|j| j.membership.clone())
        .collect()
}

fn joined(roster: &Roster, server: &str) -> Option<Membership> {
    roster
        .get(server)
        .and_then(Entry::winner)
        .map(|j| j.membership.clone())
}

fn local(rec: &ProfileState, server: &str) -> Option<Membership> {
    rec.memberships
        .iter()
        .find(|m| m.server_id().is_ok_and(|id| id.as_str() == server))
        .cloned()
}

// Removing a device on a server advances its grant generation and cancels
// every grant in the history. A device enrolled there that has seen the new
// generation writes the membership again with a fresh grant, so a computer
// that was offline can still enroll. A grant from a newer generation than
// this device knows is left alone until it signs in again.
fn stale_grant(rec: &ProfileState, id: &ServerId) -> bool {
    let Some(&current) = rec.grant_generations.get(id.as_str()) else {
        return false;
    };
    !rec.hold_grants
        && !rec.recovery_grants.contains_key(id.as_str())
        && rec
            .synced_grants
            .get(id.as_str())
            .is_some_and(|&offered| offered < current)
}

/// Local joins, updates and removals the history has not recorded yet, and
/// memberships whose grant a device removal cancelled.
pub fn edits(rec: &ProfileState) -> Result<Vec<(ServerId, Option<Membership>)>, PolicyError> {
    let mut edits = Vec::new();
    for member in &rec.memberships {
        let id = member.server_id()?;
        if joined(&rec.roster, id.as_str()).as_ref() != Some(member) || stale_grant(rec, &id) {
            edits.push((id, Some(member.clone())));
        }
    }
    for (server, entry) in &rec.roster {
        if entry.winner().is_some() && local(rec, server).is_none() {
            edits.push((parse_server_id(server)?, None));
        }
    }
    Ok(edits)
}

/// Record local edits under this installation's actor. Each join carries the
/// grant `grant` returns for it, if any.
pub fn stage(
    rec: &mut ProfileState,
    mut grant: impl FnMut(&ServerId, &Membership) -> Result<Option<Grant>, PolicyError>,
) -> Result<bool, PolicyError> {
    let writer = actor(&rec.key_id);
    let edits = edits(rec)?;
    for (id, member) in &edits {
        let value = match member {
            Some(membership) => Some(Joined {
                grant: grant(id, membership)?,
                membership: membership.clone(),
            }),
            None => None,
        };
        rec.roster
            .entry(id.as_str().into())
            .or_default()
            .set(&writer, value)?;
    }
    validate(&rec.roster)?;
    Ok(!edits.is_empty())
}

pub fn digest(roster: &Roster) -> Result<String, PolicyError> {
    let bytes = serde_json::to_vec(roster)?;
    Ok(URL_SAFE_NO_PAD.encode(ring::digest::digest(&ring::digest::SHA256, &bytes).as_ref()))
}

/// Whether this device holds changes the sync server has not acknowledged.
pub fn pending(rec: &ProfileState) -> Result<bool, PolicyError> {
    Ok(!edits(rec)?.is_empty()
        || (!rec.roster.is_empty() && rec.synced.as_deref() != Some(&*digest(&rec.roster)?)))
}

/// Merge the history the sync server acknowledged. Apply each membership it
/// changed unless this device edited that membership meanwhile; the next sync
/// records that edit as a successor. Returns the servers this removed.
pub fn apply(rec: &mut ProfileState, acknowledged: &Roster) -> Result<Vec<ServerId>, PolicyError> {
    let mut removed = Vec::new();
    for (server, remote) in acknowledged {
        let before = joined(&rec.roster, server);
        let entry = rec.roster.entry(server.clone()).or_default();
        entry.merge(remote);
        let after = entry.winner().cloned();
        let grant = entry.grant().cloned();
        match remote.grant() {
            Some(offered) => {
                rec.synced_grants
                    .insert(server.clone(), offered.generation());
                // A device that hasn't enrolled yet replaces a pending grant
                // that a removal cancelled with the one another device re-signed.
                if let Some(pending) = rec.recovery_grants.get_mut(server)
                    && offered.generation() > pending.generation()
                {
                    *pending = offered.clone();
                }
            }
            None => {
                rec.synced_grants.remove(server);
            }
        }
        if before == after.as_ref().map(|j| j.membership.clone()) || local(rec, server) != before {
            continue;
        }
        let id = parse_server_id(server)?;
        let position = rec
            .memberships
            .iter()
            .position(|m| m.server_id().ok().as_ref() == Some(&id));
        match (after, position) {
            (Some(j), Some(i)) => rec.memberships[i] = j.membership,
            (Some(j), None) => {
                if let Some(grant) = grant {
                    rec.recovery_grants.entry(server.clone()).or_insert(grant);
                }
                rec.memberships.push(j.membership);
            }
            (None, Some(_)) => {
                rec.forget(&id);
                removed.push(id);
            }
            (None, None) => {}
        }
    }
    let writer = actor(&rec.key_id);
    for entry in rec.roster.values_mut() {
        for (_, joined) in entry.live.iter_mut().filter(|(a, _)| **a != writer) {
            if let Some(joined) = joined {
                joined.grant = None;
            }
        }
    }
    validate(&rec.roster)?;
    if rec.memberships.len() > 4096 {
        return Err(PolicyError::InvalidProfile);
    }
    // Later local edits stay pending until a server acknowledges them.
    let mut confirmed = acknowledged.clone();
    merge(&mut confirmed, &rec.roster);
    if confirmed == *acknowledged {
        rec.synced = Some(digest(&rec.roster)?);
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_net::{pins::TrustPolicy, tls::Fingerprint};

    fn record(key_id: &str) -> ProfileState {
        serde_json::from_value(serde_json::json!({"name": "Tommy", "key_id": key_id})).unwrap()
    }
    fn member(host: &str) -> Membership {
        Membership {
            host: host.into(),
            port: 443,
            https_port: 443,
            name: host.into(),
            username: "tommy".into(),
            user_id: ss_core::Id::generate().to_string(),
            trust: TrustPolicy::PinnedCertificate {
                fingerprint: Fingerprint::try_from("ab".repeat(32)).unwrap(),
            },
        }
    }
    #[allow(clippy::unnecessary_wraps)] // The signature `stage` takes.
    fn grant(_: &ServerId, _: &Membership) -> Result<Option<Grant>, PolicyError> {
        Ok(Some(Grant::example()))
    }
    // Stage local edits, then exchange histories through a shared copy.
    fn sync(rec: &mut ProfileState, relay: &mut Roster) -> Vec<ServerId> {
        stage(rec, grant).unwrap();
        merge(relay, &rec.roster);
        apply(rec, &relay.clone()).unwrap()
    }
    fn hosts(rec: &ProfileState) -> Vec<&str> {
        let mut v: Vec<_> = rec.memberships.iter().map(|m| m.host.as_str()).collect();
        v.sort_unstable();
        v
    }

    #[test]
    fn concurrent_joins_merge_and_a_removal_survives_replayed_and_stale_copies() {
        let (mut pc, mut mac) = (record("pc"), record("mac"));
        let (shared, tape) = (member("north.example"), member("tape.example"));
        pc.memberships = vec![shared.clone(), tape.clone()];
        mac.memberships = vec![shared.clone(), member("night.example")];
        let mut relay = Roster::new();
        sync(&mut pc, &mut relay);
        let stale = relay.clone();
        sync(&mut mac, &mut relay);
        sync(&mut pc, &mut relay);
        assert_eq!(
            hosts(&pc),
            ["night.example", "north.example", "tape.example"]
        );
        assert_eq!(hosts(&mac), hosts(&pc));
        assert_eq!(
            mac.recovery_grants.len(),
            1,
            "a synced join carries its grant"
        );
        let mac_actor = actor("mac");
        for entry in mac.roster.values() {
            for (writer, joined) in &entry.live {
                let kept = joined.as_ref().and_then(|j| j.grant.as_ref());
                assert_eq!(kept.is_some(), *writer == mac_actor, "only its own grants");
            }
        }
        assert!(relay.values().all(|e| e.grant().is_some()));

        // Removal on the Mac reaches the PC and outlives every older replica.
        mac.memberships.retain(|m| m != &tape);
        sync(&mut mac, &mut relay);
        let removal = relay.clone();
        for old in [&stale, &removal, &stale] {
            merge(&mut relay, old);
        }
        assert_eq!(relay, removal);
        assert_eq!(sync(&mut pc, &mut relay), [tape.server_id().unwrap()]);
        assert_eq!(hosts(&pc), ["night.example", "north.example"]);
        assert!(!pending(&pc).unwrap() && !pending(&mac).unwrap());
        pc.roster = stale.clone();
        merge(&mut pc.roster, &relay);
        assert!(memberships(&pc.roster).iter().all(|m| m != &tape));

        // A later, explicit rejoin supersedes the removal it has seen.
        pc.memberships.push(tape.clone());
        sync(&mut pc, &mut relay);
        sync(&mut mac, &mut relay);
        assert!(mac.memberships.contains(&tape));
    }

    #[test]
    fn a_removal_beats_an_independent_join_in_either_delivery_order() {
        let north = member("north.example");
        let id = north.server_id().unwrap();
        let mut old = record("old");
        old.remember_signed_in(north.clone(), Some(1)).unwrap();
        stage(&mut old, grant).unwrap();
        let original = old.roster.clone();
        assert!(old.forget(&id));
        stage(&mut old, grant).unwrap();

        // The other installation has never seen the original join or removal.
        let mut fresh = record("fresh");
        fresh.remember_signed_in(north, Some(1)).unwrap();
        stage(&mut fresh, grant).unwrap();
        let mut expected = old.roster.clone();
        merge(&mut expected, &fresh.roster);
        for (first, second) in [(&old.roster, &fresh.roster), (&fresh.roster, &old.roster)] {
            let mut relay = first.clone();
            for copy in [second, first, &original, second] {
                merge(&mut relay, copy);
                assert_eq!(memberships(&relay), []);
            }
            assert_eq!(relay, expected);
            let mut reader = record("reader");
            for copy in [first, second, &original, first] {
                apply(&mut reader, copy).unwrap();
            }
            assert!(reader.memberships.is_empty() && reader.recovery_grants.is_empty());
        }
    }

    #[test]
    fn only_the_confirmed_member_can_consume_a_pending_grant() {
        let mut reader = record("reader");
        let north = member("north.example");
        let id = north.server_id().unwrap();
        reader.memberships.push(north.clone());
        reader
            .recovery_grants
            .insert(id.as_str().into(), Grant::example());
        assert!(matches!(
            reader.remember_signed_in(member("north.example"), Some(1)),
            Err(PolicyError::MembershipChanged)
        ));
        assert!(reader.recovery_grants.contains_key(id.as_str()));
        assert_eq!(reader.grant_generation(&id), 0);
        assert!(reader.remember_signed_in(north.clone(), Some(1)).unwrap());
        assert!(reader.recovery_grants.is_empty());
        assert_eq!(reader.grant_generation(&id), 1);
        assert!(!reader.remember_signed_in(north, Some(1)).unwrap());
    }

    #[test]
    fn a_concurrent_removal_wins_and_an_edit_during_sync_stays_pending() {
        let (mut pc, mut mac) = (record("pc"), record("mac"));
        let north = member("north.example");
        pc.memberships = vec![north.clone()];
        let mut relay = Roster::new();
        sync(&mut pc, &mut relay);
        sync(&mut mac, &mut relay);
        // Offline: the PC removes North Studio while the Mac sees it renamed.
        pc.memberships.clear();
        mac.memberships[0].name = "North Studio".into();
        sync(&mut mac, &mut relay);
        sync(&mut pc, &mut relay);
        sync(&mut mac, &mut relay);
        assert!(pc.memberships.is_empty() && mac.memberships.is_empty());

        // A join made after this device uploaded is kept and stays pending.
        let tape = member("tape.example");
        stage(&mut mac, grant).unwrap();
        merge(&mut relay, &mac.roster);
        mac.memberships.push(tape.clone());
        apply(&mut mac, &relay.clone()).unwrap();
        assert_eq!(mac.memberships, [tape]);
        assert!(pending(&mac).unwrap());
        sync(&mut mac, &mut relay);
        assert!(!pending(&mac).unwrap());
    }

    #[test]
    fn removing_a_device_reissues_the_grant_and_replaces_a_cancelled_pending_one() {
        // The Mac joined North Studio. The PC enrolled with its grant, and
        // Windows is offline with the same grant pending.
        let (mut mac, mut pc, mut win) = (record("mac"), record("pc"), record("win"));
        let north = member("north.example");
        let id = north.server_id().unwrap();
        let server = id.as_str().to_owned();
        mac.memberships = vec![north.clone()];
        let mut relay = Roster::new();
        sync(&mut mac, &mut relay);
        sync(&mut pc, &mut relay);
        sync(&mut win, &mut relay);
        assert_eq!(win.recovery_grants[&server].generation(), 0);
        pc.recovery_grants.clear();
        pc.grant_generations.insert(server.clone(), 0);
        assert!(
            edits(&pc).unwrap().is_empty(),
            "a current grant is not rewritten"
        );

        // The PC removes the lost Mac, and the server reports generation 1.
        pc.grant_generations.insert(server.clone(), 1);
        // Nothing is re-signed while the removal still waits for the sync server.
        pc.hold_grants = true;
        assert!(edits(&pc).unwrap().is_empty(), "held");
        pc.hold_grants = false;
        assert_eq!(edits(&pc).unwrap(), [(id.clone(), Some(north.clone()))]);
        assert!(pending(&pc).unwrap());
        let cancelled = relay.clone();
        stage(&mut pc, |_, _| Ok(Some(Grant::example_at(1)))).unwrap();
        merge(&mut relay, &pc.roster);
        apply(&mut pc, &relay.clone()).unwrap();
        assert!(!pending(&pc).unwrap(), "one rewrite settles it");

        // Windows takes the re-signed grant and keeps its membership.
        sync(&mut win, &mut relay);
        assert_eq!(win.memberships, std::slice::from_ref(&north));
        assert_eq!(win.recovery_grants[&server].generation(), 1);
        // A stale replica cannot hand back the cancelled grant.
        apply(&mut win, &cancelled).unwrap();
        assert_eq!(win.recovery_grants[&server].generation(), 1);

        // A device that hasn't seen the new generation leaves the newer grant.
        win.recovery_grants.clear();
        win.grant_generations.insert(server, 0);
        assert!(edits(&win).unwrap().is_empty(), "the newer grant stays");
    }
}
