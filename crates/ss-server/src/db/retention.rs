//! Retire uploads without deleting their messages. Automatic expiry and
//! manual cleanup use the same eligibility checks and last-reference queue.
use super::{Error, Pool, attachments::inventory::eligible, settings};
use chrono::{DateTime, Days, Months};
use sqlx::{Connection, QueryBuilder, Sqlite, SqliteConnection};
pub use ss_core::uploads::{Period, Policy, Unit};
use ss_core::{Id, Timestamp};
use std::{
    collections::BTreeSet,
    io::ErrorKind,
    path::{Path, PathBuf},
};

const KEY: &str = "upload_retention";

/// Inclusive upload time in Unix milliseconds. Calendar subtraction
/// clamps the day to the last valid day of a shorter month.
pub fn cutoff(period: Period, now_ms: i64) -> Result<i64, Error> {
    let invalid = || Error::Corrupt("upload retention period");
    if period.value == 0 {
        return Err(invalid());
    }
    let now = DateTime::from_timestamp_millis(now_ms).ok_or_else(invalid)?;
    let cutoff = match period.unit {
        Unit::Days => now.checked_sub_days(Days::new(u64::from(period.value))),
        Unit::Weeks => now.checked_sub_days(Days::new(u64::from(period.value) * 7)),
        Unit::Months => now.checked_sub_months(Months::new(period.value)),
        Unit::Years => now.checked_sub_months(Months::new(
            period.value.checked_mul(12).ok_or_else(invalid)?,
        )),
    };
    Ok(cutoff.ok_or_else(invalid)?.timestamp_millis())
}

fn encode(policy: &Policy) -> Result<String, Error> {
    serde_json::to_string(policy).map_err(|_| Error::Corrupt(KEY))
}

pub(super) async fn seed(conn: &mut SqliteConnection) -> Result<(), Error> {
    let initial = Policy {
        period: Some(Period {
            value: 7,
            unit: Unit::Days,
        }),
        revision: "0".into(),
        needs_choice: false,
    };
    sqlx::query("INSERT OR IGNORE INTO server_settings (key, value) VALUES (?, ?)")
        .bind(KEY)
        .bind(encode(&initial)?)
        .execute(conn)
        .await?;
    Ok(())
}

/// Upgrades have no setting until a manager chooses one. An explicit
/// Forever is saved like any other period and no longer needs a prompt.
pub async fn policy(conn: &mut SqliteConnection) -> Result<Policy, Error> {
    let Some(setting) = settings::get(conn, KEY).await? else {
        return Ok(Policy {
            period: None,
            revision: "0".into(),
            needs_choice: true,
        });
    };
    serde_json::from_str(&setting.value).map_err(|_| Error::Corrupt(KEY))
}

/// The caller owns the transaction and writes the audit entry with `revision`.
pub async fn set_policy(
    conn: &mut SqliteConnection,
    period: Option<Period>,
    expected_revision: &str,
    revision: Id,
) -> Result<Policy, Error> {
    if let Some(p) = period {
        cutoff(p, Timestamp::now().as_millis())?;
    }
    if policy(conn).await?.revision != expected_revision {
        return Err(Error::Conflict);
    }
    let next = Policy {
        period,
        revision: revision.to_string(),
        needs_choice: false,
    };
    settings::set(conn, KEY, &encode(&next)?).await?;
    Ok(next)
}

/// Return one oldest-first batch. A policy change and the sweep must take
/// the same writer so a stale cutoff cannot race a manager choosing Forever.
pub async fn due(
    conn: &mut SqliteConnection,
    cutoff_ms: i64,
    limit: u32,
) -> Result<Vec<Id>, Error> {
    let mut query = QueryBuilder::<Sqlite>::new("SELECT a.id");
    eligible(conn, &mut query).await?;
    query
        .push(" AND a.created_at <= ")
        .push_bind(cutoff_ms)
        .push(" ORDER BY a.created_at, a.id LIMIT ")
        .push_bind(limit);
    Ok(query.build_query_scalar().fetch_all(conn).await?)
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "TEXT", rename_all = "lowercase")]
pub enum Reason {
    Expired,
    Removed,
}

/// Conversation metadata has no storage paths, download tokens or hashes.
#[derive(Debug, sqlx::FromRow)]
pub struct MessageFile {
    pub id: Id,
    pub filename: String,
    pub mime: String,
    pub size: i64,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub reason: Option<Reason>,
}

/// Read active and retired files in the original order using one snapshot.
pub async fn for_message(
    conn: &mut SqliteConnection,
    message: Id,
) -> Result<Vec<MessageFile>, Error> {
    Ok(sqlx::query_as(
        "SELECT id, filename, mime, size, width, height, NULL AS reason
         FROM attachments WHERE message_id = ?
         UNION ALL
         SELECT id, filename, mime, size, width, height, reason
         FROM retired_attachments WHERE message_id = ?
         ORDER BY id",
    )
    .bind(message)
    .bind(message)
    .fetch_all(conn)
    .await?)
}

fn restrict<'q, T: sqlx::Encode<'q, Sqlite> + sqlx::Type<Sqlite>>(
    query: &mut QueryBuilder<Sqlite>,
    values: impl IntoIterator<Item = T>,
) {
    query.push(" IN (");
    let mut list = query.separated(", ");
    for value in values {
        list.push_bind(value);
    }
    query.push(")");
}

/// Retire exactly the reviewed IDs or roll back the entire set. The returned
/// message IDs need one update each after the caller commits its audit entry.
/// The trigger queues only paths whose last attachment was deleted.
pub async fn retire(
    conn: &mut SqliteConnection,
    ids: &[Id],
    reason: Reason,
) -> Result<Vec<Id>, Error> {
    let mut changed = BTreeSet::new();
    // A savepoint when called inside the manager or worker transaction.
    let mut tx = conn.begin().await?;
    for batch in ids.chunks(500) {
        let mut copy = QueryBuilder::<Sqlite>::new(
            "INSERT INTO retired_attachments
             (id, message_id, filename, mime, size, width, height, reason)
             SELECT a.id, a.message_id, a.filename, a.mime, a.size, a.width, a.height, ",
        );
        copy.push_bind(reason);
        eligible(&mut tx, &mut copy).await?;
        copy.push(" AND a.id");
        restrict(&mut copy, batch);
        copy.push(" RETURNING message_id");
        let messages = copy.build_query_scalar::<Id>().fetch_all(&mut *tx).await?;
        if messages.len() != batch.len() {
            return Err(Error::Conflict);
        }
        changed.extend(messages);
        let mut delete = QueryBuilder::<Sqlite>::new("DELETE FROM attachments WHERE id");
        restrict(&mut delete, batch);
        delete.build().execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(changed.into_iter().collect())
}

/// Both archiving and unlinking accept only paths under attachments/.
pub(crate) fn blob_path(data_dir: &Path, path: &str) -> std::io::Result<PathBuf> {
    if !path.starts_with("attachments/") {
        return Err(std::io::Error::new(
            ErrorKind::InvalidInput,
            "invalid upload path",
        ));
    }
    crate::storage::resolve(data_dir, path)
}

/// Finish committed removals without holding a writer during filesystem I/O.
/// No new upload can reuse an unreferenced path. Deduplication only looks at
/// live rows, and new paths contain a fresh ULID. Failed operations stay in
/// the queue and move behind untouched entries.
pub async fn unlink_pending(pool: &Pool, data_dir: &Path, limit: u32) -> Result<usize, Error> {
    let paths: Vec<String> = sqlx::query_scalar(
        "SELECT p.storage_path FROM pending_attachment_unlinks p
         WHERE NOT EXISTS (SELECT 1 FROM attachments a WHERE a.storage_path = p.storage_path)
         ORDER BY p.last_attempt, p.storage_path LIMIT ?",
    )
    .bind(limit.min(256))
    .fetch_all(&mut *pool.read().await?)
    .await?;
    if paths.is_empty() {
        return Ok(0);
    }
    let Some(_guard) = crate::backup::try_cleanup(data_dir)? else {
        return Ok(0);
    };
    let mut removed = Vec::new();
    let mut retry = Vec::new();
    for path in paths {
        let result = match blob_path(data_dir, &path) {
            Ok(file) => tokio::fs::remove_file(file).await,
            Err(error) => Err(error),
        };
        match result {
            Ok(()) => removed.push(path),
            Err(error) if error.kind() == ErrorKind::NotFound => removed.push(path),
            Err(error) => {
                tracing::warn!(%error, "retired upload could not be removed, will retry");
                retry.push(path);
            }
        }
    }
    let count = removed.len();
    let mut writer = pool.write().await;
    let mut tx = writer.begin().await?;
    if !removed.is_empty() {
        let mut done =
            QueryBuilder::new("DELETE FROM pending_attachment_unlinks WHERE storage_path");
        restrict(&mut done, removed);
        done.build().execute(&mut *tx).await?;
    }
    if !retry.is_empty() {
        let mut defer = QueryBuilder::new("UPDATE pending_attachment_unlinks SET last_attempt = ");
        defer
            .push_bind(Timestamp::now().as_millis())
            .push(" WHERE storage_path");
        restrict(&mut defer, retry);
        defer.build().execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(count)
}

#[cfg(test)]
mod tests;
