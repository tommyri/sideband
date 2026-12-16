//! Shared storage review for the admin API and the operator CLI.
//! A token detects changes to the exact impact. It grants no authority.
use crate::db::{
    Error, NewAuditEntry,
    attachments::inventory::{self, Rule, Usage},
    audit_log,
    retention::{self, Reason},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::{Sqlite, SqliteConnection, Transaction};
use ss_core::{Id, Timestamp};
use std::collections::BTreeSet;

const BATCH: u32 = 500;

pub use ss_core::uploads::Change;

/// Only aggregates leave the server, even for a server-wide rule.
#[derive(Serialize, Debug)]
pub struct Review {
    pub usage: Usage,
    pub token: String,
    #[serde(skip)]
    pub(crate) messages: Vec<Id>,
}

fn audit_rule(change: &Change) -> serde_json::Value {
    match change {
        Change::Cleanup {
            rule: Rule::Selection { .. },
        } => json!({"kind":"selection"}),
        Change::Cleanup { rule } => json!(rule),
        Change::Retention { period, .. } => json!({"period":period}),
    }
}

fn valid(change: &Change) -> bool {
    match change {
        Change::Cleanup { rule } => match rule {
            Rule::Selection { ids } => {
                !ids.is_empty()
                    && ids.len() <= 1000
                    && ids.iter().collect::<BTreeSet<_>>().len() == ids.len()
            }
            Rule::LargerThan { bytes, .. } => *bytes >= 0,
            Rule::OlderThan { before_ms, .. } => *before_ms > 0,
            Rule::Channel { .. } | Rule::Member { .. } => true,
        },
        Change::Retention { period, .. } => {
            period.is_none_or(|p| retention::cutoff(p, Timestamp::now().as_millis()).is_ok())
        }
    }
}

/// Read within one snapshot. Hash ordered IDs to detect equal-size replacements.
pub async fn review(
    conn: &mut SqliteConnection,
    visible: &[Id],
    actor: Option<Id>,
    change: &Change,
) -> Result<Review, Error> {
    if !valid(change) {
        return Err(Error::Corrupt("invalid upload rule"));
    }
    let proposed;
    let rule = match change {
        Change::Cleanup { rule } => Some(rule),
        Change::Retention { period, revision } => {
            if retention::policy(conn).await?.revision != *revision {
                return Err(Error::Conflict);
            }
            proposed = period
                .map(|p| retention::cutoff(p, Timestamp::now().as_millis()))
                .transpose()?
                .map(|cutoff| Rule::OlderThan {
                    before_ms: cutoff + 1,
                    server_wide: true,
                });
            proposed.as_ref()
        }
    };
    let mut digest = Sha256::new();
    let mut usage = Usage::default();
    if let Some(rule) = rule {
        usage = inventory::usage(conn, visible, Some(rule)).await?;
        if let Rule::Selection { ids } = rule
            && usize::try_from(usage.files).ok() != Some(ids.len())
        {
            return Err(Error::Conflict);
        }
        let mut after = None;
        loop {
            let ids = inventory::matching_ids(conn, visible, rule, after, BATCH).await?;
            for id in &ids {
                digest.update(id.as_bytes());
            }
            if ids.len() < BATCH as usize {
                break;
            }
            after = ids.last().copied();
        }
    }
    digest.update(
        serde_json::to_vec(&(actor, change, &usage))
            .map_err(|_| Error::Corrupt("upload review"))?,
    );
    Ok(Review {
        token: URL_SAFE_NO_PAD.encode(digest.finalize()),
        usage,
        messages: Vec::new(),
    })
}

/// Recheck inside the writer transaction. Publish messages and schedule
/// filesystem work only after committing the mutation and audit together.
pub async fn apply(
    tx: &mut Transaction<'_, Sqlite>,
    visible: &[Id],
    actor: Option<Id>,
    change: &Change,
    token: &str,
) -> Result<Review, Error> {
    let mut result = review(tx, visible, actor, change).await?;
    if token != result.token {
        return Err(Error::Conflict);
    }
    let id = Id::generate();
    let action = match change {
        Change::Retention { period, revision } => {
            retention::set_policy(tx, *period, revision, id).await?;
            "storage.retention"
        }
        Change::Cleanup { rule } => {
            if result.usage.files == 0 {
                return Err(Error::Conflict);
            }
            let mut changed = BTreeSet::new();
            let mut after = None;
            let mut remaining = result.usage.files;
            while remaining > 0 {
                let ids = inventory::matching_ids(tx, visible, rule, after, BATCH).await?;
                after = Some(*ids.last().ok_or(Error::Conflict)?);
                remaining -= i64::try_from(ids.len()).map_err(|_| Error::Conflict)?;
                changed.extend(retention::retire(tx, &ids, Reason::Removed).await?);
            }
            if remaining != 0 {
                return Err(Error::Conflict);
            }
            result.messages = changed.into_iter().collect();
            "storage.cleanup"
        }
    };
    let details = json!({
        "operator": actor.is_none(),
        "rule": audit_rule(change),
        "files": result.usage.files,
        "bytes": result.usage.bytes
    });
    audit_log::insert(
        tx,
        NewAuditEntry {
            id,
            actor_id: actor,
            action: action.into(),
            target_kind: "storage".into(),
            target_id: None,
            details: details.to_string(),
        },
    )
    .await?;
    Ok(result)
}

#[cfg(test)]
mod tests;
