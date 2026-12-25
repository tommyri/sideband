//! `topics`, and who follows them. What a member follows is private: nothing
//! here may reach an answer or event for anyone else.

use sqlx::SqliteConnection;
use ss_core::Id;

use super::{Error, db};

/// Topics one member can follow.
pub(crate) const MAX_FOLLOWED: i64 = 500;

/// A topic a member follows.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub(crate) struct Followed {
    pub id: Id,
    pub name: String,
    pub channel_id: Id,
    /// Name of the webhook or bot.
    pub sender: String,
}

/// The topic `sender` calls `key` in `channel`, with its newest name.
pub(crate) async fn named(
    conn: &mut SqliteConnection,
    channel: Id,
    sender: Id,
    key: &str,
    name: &str,
) -> Result<Id, Error> {
    db(sqlx::query_scalar(
        "INSERT INTO topics (id, channel_id, sender_id, key, name) VALUES (?, ?, ?, ?, ?)
         ON CONFLICT (channel_id, sender_id, key) DO UPDATE SET name = excluded.name
         RETURNING id",
    )
    .bind(Id::generate())
    .bind(channel)
    .bind(sender)
    .bind(key)
    .bind(name)
    .fetch_one(&mut *conn)
    .await)
}

/// A topic's name and channel.
pub(crate) async fn get(
    conn: &mut SqliteConnection,
    id: Id,
) -> Result<Option<(String, Id)>, Error> {
    db(
        sqlx::query_as("SELECT name, channel_id FROM topics WHERE id = ?")
            .bind(id)
            .fetch_optional(&mut *conn)
            .await,
    )
}

pub(crate) async fn followers(conn: &mut SqliteConnection, id: Id) -> Result<Vec<Id>, Error> {
    db(
        sqlx::query_scalar("SELECT user_id FROM topic_followers WHERE topic_id = ?")
            .bind(id)
            .fetch_all(&mut *conn)
            .await,
    )
}

/// Follows a topic. Following it again changes nothing. `false` when `user`
/// follows [`MAX_FOLLOWED`] others.
pub(crate) async fn follow(conn: &mut SqliteConnection, user: Id, id: Id) -> Result<bool, Error> {
    let others: i64 = db(sqlx::query_scalar(
        "SELECT COUNT(*) FROM topic_followers WHERE user_id = ? AND topic_id != ?",
    )
    .bind(user)
    .bind(id)
    .fetch_one(&mut *conn)
    .await)?;
    if others >= MAX_FOLLOWED {
        return Ok(false);
    }
    db(
        sqlx::query("INSERT OR IGNORE INTO topic_followers (user_id, topic_id) VALUES (?, ?)")
            .bind(user)
            .bind(id)
            .execute(&mut *conn)
            .await,
    )?;
    Ok(true)
}

pub(crate) async fn unfollow(conn: &mut SqliteConnection, user: Id, id: Id) -> Result<(), Error> {
    db(
        sqlx::query("DELETE FROM topic_followers WHERE user_id = ? AND topic_id = ?")
            .bind(user)
            .bind(id)
            .execute(&mut *conn)
            .await,
    )?;
    Ok(())
}

/// Everything `user` follows, by name. The caller leaves out channels they
/// can't view.
pub(crate) async fn followed(
    conn: &mut SqliteConnection,
    user: Id,
) -> Result<Vec<Followed>, Error> {
    db(sqlx::query_as(
        "SELECT topics.id, topics.name, topics.channel_id,
                COALESCE(webhooks.name, users.display_name, '') AS sender
         FROM topic_followers
         JOIN topics ON topics.id = topic_followers.topic_id
         LEFT JOIN webhooks ON webhooks.id = topics.sender_id
         LEFT JOIN users ON users.id = topics.sender_id
         WHERE topic_followers.user_id = ?
         ORDER BY topics.name COLLATE NOCASE, topics.id",
    )
    .bind(user)
    .fetch_all(&mut *conn)
    .await)
}
