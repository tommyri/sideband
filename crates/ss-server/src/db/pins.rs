//! `message_pins` rows: one per pinned message. A trigger removes the row
//! when its message is deleted.

use std::collections::HashSet;

use sqlx::SqliteConnection;
use ss_core::Id;

use super::{Error, db};

/// One pinned message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::FromRow)]
pub struct Pin {
    /// The message.
    pub message_id: Id,
    /// Who pinned it.
    pub pinned_by: Id,
    /// When, Unix milliseconds.
    pub pinned_at: i64,
}

/// Pins a message. `false` when it already was pinned: the first pin stays.
pub async fn insert(conn: &mut SqliteConnection, channel: Id, pin: Pin) -> Result<bool, Error> {
    let result = db(sqlx::query(
        "INSERT OR IGNORE INTO message_pins (message_id, channel_id, pinned_by, pinned_at)
         VALUES (?, ?, ?, ?)",
    )
    .bind(pin.message_id)
    .bind(channel)
    .bind(pin.pinned_by)
    .bind(pin.pinned_at)
    .execute(&mut *conn)
    .await)?;
    Ok(result.rows_affected() > 0)
}

/// Unpins a message. `false` when it was not pinned.
pub async fn delete(conn: &mut SqliteConnection, message: Id) -> Result<bool, Error> {
    let result = db(sqlx::query("DELETE FROM message_pins WHERE message_id = ?")
        .bind(message)
        .execute(&mut *conn)
        .await)?;
    Ok(result.rows_affected() > 0)
}

/// Whether `message` is pinned.
pub async fn has(conn: &mut SqliteConnection, message: Id) -> Result<bool, Error> {
    db(
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM message_pins WHERE message_id = ?)")
            .bind(message)
            .fetch_one(&mut *conn)
            .await,
    )
}

/// How many messages `channel` has pinned.
pub async fn count(conn: &mut SqliteConnection, channel: Id) -> Result<i64, Error> {
    db(
        sqlx::query_scalar("SELECT COUNT(*) FROM message_pins WHERE channel_id = ?")
            .bind(channel)
            .fetch_one(&mut *conn)
            .await,
    )
}

/// The channel's pins, the newest pin first.
pub async fn list(conn: &mut SqliteConnection, channel: Id) -> Result<Vec<Pin>, Error> {
    db(sqlx::query_as(
        "SELECT message_id, pinned_by, pinned_at FROM message_pins
         WHERE channel_id = ? ORDER BY seq DESC",
    )
    .bind(channel)
    .fetch_all(&mut *conn)
    .await)
}

/// The messages `channel` has pinned.
pub async fn ids(conn: &mut SqliteConnection, channel: Id) -> Result<HashSet<Id>, Error> {
    Ok(list(conn, channel)
        .await?
        .into_iter()
        .map(|pin| pin.message_id)
        .collect())
}
