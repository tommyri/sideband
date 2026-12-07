//! `message_reactions` rows: one per member, message and emoji.
//!
//! `emoji` is the stored form of [`ss_core::reaction::ReactionEmoji`]: a
//! Unicode emoji without U+FE0F, or `:name:` for a custom emoji. Rows are
//! deleted with their message ([`super::messages::soft_delete`]) and kept
//! when their member leaves or their custom emoji is removed.

use std::collections::HashMap;

use sqlx::SqliteConnection;
use ss_core::Id;

use super::{Error, db};

/// One emoji's reactions on a message, as one member sees them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    /// Stored emoji text.
    pub emoji: String,
    /// Members who reacted with it.
    pub count: i64,
    /// Whether the viewing member is one of them.
    pub me: bool,
}

/// One member's reaction, for the who-reacted list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reactor {
    /// The member.
    pub user_id: Id,
    /// When they reacted, Unix milliseconds.
    pub created_at: i64,
}

/// Adds a reaction. `false` when the member already had it.
pub async fn insert(
    conn: &mut SqliteConnection,
    message: Id,
    user: Id,
    emoji: &str,
    created_at: i64,
) -> Result<bool, Error> {
    let result = db(sqlx::query(
        "INSERT OR IGNORE INTO message_reactions (message_id, user_id, emoji, created_at)
         VALUES (?, ?, ?, ?)",
    )
    .bind(message)
    .bind(user)
    .bind(emoji)
    .bind(created_at)
    .execute(&mut *conn)
    .await)?;
    Ok(result.rows_affected() > 0)
}

/// Removes a member's reaction. `false` when they did not have it.
pub async fn delete(
    conn: &mut SqliteConnection,
    message: Id,
    user: Id,
    emoji: &str,
) -> Result<bool, Error> {
    let result = db(sqlx::query(
        "DELETE FROM message_reactions WHERE message_id = ? AND user_id = ? AND emoji = ?",
    )
    .bind(message)
    .bind(user)
    .bind(emoji)
    .execute(&mut *conn)
    .await)?;
    Ok(result.rows_affected() > 0)
}

/// Removes every reaction on `message`.
pub async fn delete_for_message(conn: &mut SqliteConnection, message: Id) -> Result<(), Error> {
    db(
        sqlx::query("DELETE FROM message_reactions WHERE message_id = ?")
            .bind(message)
            .execute(&mut *conn)
            .await,
    )?;
    Ok(())
}

/// Whether `user` reacted to `message` with `emoji`.
pub async fn has(
    conn: &mut SqliteConnection,
    message: Id,
    user: Id,
    emoji: &str,
) -> Result<bool, Error> {
    let found: Option<i64> = db(sqlx::query_scalar(
        "SELECT 1 FROM message_reactions WHERE message_id = ? AND user_id = ? AND emoji = ?",
    )
    .bind(message)
    .bind(user)
    .bind(emoji)
    .fetch_optional(&mut *conn)
    .await)?;
    Ok(found.is_some())
}

/// How many members reacted to `message` with `emoji`.
pub async fn count(conn: &mut SqliteConnection, message: Id, emoji: &str) -> Result<i64, Error> {
    db(sqlx::query_scalar(
        "SELECT COUNT(*) FROM message_reactions WHERE message_id = ? AND emoji = ?",
    )
    .bind(message)
    .bind(emoji)
    .fetch_one(&mut *conn)
    .await)
}

/// How many different emoji `message` has.
pub async fn distinct_emoji(conn: &mut SqliteConnection, message: Id) -> Result<i64, Error> {
    db(sqlx::query_scalar(
        "SELECT COUNT(DISTINCT emoji) FROM message_reactions WHERE message_id = ?",
    )
    .bind(message)
    .fetch_one(&mut *conn)
    .await)
}

/// How many reactions `user` has on `message`.
pub async fn by_member(conn: &mut SqliteConnection, message: Id, user: Id) -> Result<i64, Error> {
    db(sqlx::query_scalar(
        "SELECT COUNT(*) FROM message_reactions WHERE message_id = ? AND user_id = ?",
    )
    .bind(message)
    .bind(user)
    .fetch_one(&mut *conn)
    .await)
}

/// Each message's reactions as `viewer` sees them, per emoji, ordered by the
/// oldest reaction each emoji still has. Messages without reactions are
/// absent.
pub async fn summaries(
    conn: &mut SqliteConnection,
    messages: &[Id],
    viewer: Id,
) -> Result<HashMap<Id, Vec<Summary>>, Error> {
    let mut out: HashMap<Id, Vec<Summary>> = HashMap::new();
    // Well under SQLite's 32,766 bound parameters.
    for chunk in messages.chunks(500) {
        let marks = vec!["?"; chunk.len()].join(", ");
        let sql = format!(
            "SELECT message_id, emoji, COUNT(*), MAX(user_id = ?), MIN(created_at) AS first
             FROM message_reactions WHERE message_id IN ({marks})
             GROUP BY message_id, emoji
             ORDER BY message_id, first, emoji"
        );
        let mut query =
            sqlx::query_as::<_, (Id, String, i64, i64, i64)>(sqlx::AssertSqlSafe(sql)).bind(viewer);
        for id in chunk {
            query = query.bind(*id);
        }
        for (message, emoji, count, me, _) in db(query.fetch_all(&mut *conn).await)? {
            out.entry(message).or_default().push(Summary {
                emoji,
                count,
                me: me != 0,
            });
        }
    }
    Ok(out)
}

/// Up to `limit` reactions to `message` with `emoji` after `after` (a
/// reaction's time and member), oldest first.
pub async fn reactors(
    conn: &mut SqliteConnection,
    message: Id,
    emoji: &str,
    after: Option<Reactor>,
    limit: i64,
) -> Result<Vec<Reactor>, Error> {
    let (time, user) = after.map_or((i64::MIN, Id::nil()), |at| (at.created_at, at.user_id));
    let rows: Vec<(Id, i64)> = db(sqlx::query_as(
        "SELECT user_id, created_at FROM message_reactions
         WHERE message_id = ? AND emoji = ?
           AND (created_at > ? OR (created_at = ? AND user_id > ?))
         ORDER BY created_at, user_id LIMIT ?",
    )
    .bind(message)
    .bind(emoji)
    .bind(time)
    .bind(time)
    .bind(user)
    .bind(limit)
    .fetch_all(&mut *conn)
    .await)?;
    Ok(rows
        .into_iter()
        .map(|(user_id, created_at)| Reactor {
            user_id,
            created_at,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use sqlx::{Connection, SqliteConnection};
    use ss_core::{Id, Permissions, Timestamp};

    use super::{Reactor, count, distinct_emoji, has, insert, reactors, summaries};
    use crate::db::{EVERYONE_ROLE_ID, convert::permissions_from_i64, messages, migrator, testing};

    #[tokio::test]
    async fn counts_order_and_viewer_flags_follow_the_rows() {
        let db = testing::pool().await;
        let mut conn = db.write().await;
        let (ada, bea, message) = seed(&mut conn).await;
        assert!(insert(&mut conn, message, ada, "👍", 10).await.unwrap());
        assert!(!insert(&mut conn, message, ada, "👍", 11).await.unwrap());
        assert!(
            insert(&mut conn, message, bea, ":parrot:", 5)
                .await
                .unwrap()
        );
        assert!(insert(&mut conn, message, bea, "👍", 12).await.unwrap());
        assert_eq!(count(&mut conn, message, "👍").await.unwrap(), 2);
        assert_eq!(distinct_emoji(&mut conn, message).await.unwrap(), 2);
        assert!(has(&mut conn, message, bea, ":parrot:").await.unwrap());
        let seen = summaries(&mut conn, &[message, Id::generate()], ada)
            .await
            .unwrap();
        assert_eq!(seen.len(), 1);
        let list = &seen[&message];
        assert_eq!(
            list.iter()
                .map(|s| (s.emoji.as_str(), s.count, s.me))
                .collect::<Vec<_>>(),
            [(":parrot:", 1, false), ("👍", 2, true)]
        );
        let first = reactors(&mut conn, message, "👍", None, 1).await.unwrap();
        assert_eq!(
            first,
            [Reactor {
                user_id: ada,
                created_at: 10
            }]
        );
        let rest = reactors(&mut conn, message, "👍", Some(first[0]), 10)
            .await
            .unwrap();
        assert_eq!(rest.len(), 1);
        assert_eq!(rest[0].user_id, bea);
        // Deleting the message deletes its reactions.
        messages::soft_delete(&mut conn, message, Timestamp::from_millis(99))
            .await
            .unwrap();
        assert_eq!(distinct_emoji(&mut conn, message).await.unwrap(), 0);
    }

    async fn seed(conn: &mut SqliteConnection) -> (Id, Id, Id) {
        let ada = testing::user(conn, 1).await.id;
        let bea = testing::user(conn, 2).await.id;
        let channel = testing::text_channel(conn, 3, ada).await.id;
        let message = testing::message(conn, 4, channel, ada).await.id;
        (ada, bea, message)
    }

    #[tokio::test]
    async fn the_upgrade_grants_add_reactions_to_everyone() {
        let dir = tempfile::tempdir().unwrap();
        let url = format!("sqlite://{}?mode=rwc", dir.path().join("old.db").display());
        let mut conn = SqliteConnection::connect(&url).await.unwrap();
        let mut old = migrator();
        old.migrations = Cow::Owned(
            old.migrations
                .iter()
                .filter(|migration| migration.version < 18)
                .cloned()
                .collect(),
        );
        old.run(&mut conn).await.unwrap();
        // An existing server whose @everyone may not send.
        let before = Permissions::EVERYONE
            .difference(Permissions::ADD_REACTIONS)
            .difference(Permissions::SEND_MESSAGES);
        sqlx::query("UPDATE roles SET permissions = ? WHERE id = ?")
            .bind(i64::try_from(before.bits()).unwrap())
            .bind(EVERYONE_ROLE_ID)
            .execute(&mut conn)
            .await
            .unwrap();
        migrator().run(&mut conn).await.unwrap();
        let raw: i64 = sqlx::query_scalar("SELECT permissions FROM roles WHERE id = ?")
            .bind(EVERYONE_ROLE_ID)
            .fetch_one(&mut conn)
            .await
            .unwrap();
        assert_eq!(
            permissions_from_i64(raw).unwrap(),
            before | Permissions::ADD_REACTIONS
        );
        let limits: Vec<(String, String)> = sqlx::query_as(
            "SELECT key, value FROM server_settings WHERE key LIKE 'reaction_%' ORDER BY key",
        )
        .fetch_all(&mut conn)
        .await
        .unwrap();
        assert_eq!(
            limits,
            [
                ("reaction_max_emoji".to_owned(), "50".to_owned()),
                ("reaction_max_per_member".to_owned(), "23".to_owned())
            ]
        );
    }
}
