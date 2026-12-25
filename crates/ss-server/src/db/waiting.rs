//! Webhook posts that wait to go out as one, and the IDs webhooks have used.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use ss_core::{Id, Timestamp};
use ss_proto::v1::CardPart;

use super::{Error, db};
use crate::posts::{Group, Topic};

/// Groups of one webhook that still take posts. One more closes the group
/// that has been quiet longest.
const MAX_OPEN: i64 = 20;
/// Groups of one webhook, with those that only wait for their turn.
const MAX_GROUPS: i64 = 50;
/// Posts in one group.
const MAX_POSTS: i64 = 1000;
/// How long after its first post a group goes out at the latest.
const LONGEST: i64 = 60 * 60 * 1000;
const MINUTE: i64 = 60 * 1000;
/// How long a used ID is remembered.
const REMEMBERED: i64 = 30 * 24 * 60 * 60 * 1000;

/// What the newest post of a group says about the message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Newest {
    pub username: Option<String>,
    pub content: String,
    pub card: Vec<CardPart>,
    pub topic: Option<Topic>,
    pub label: String,
}

/// A group that hasn't gone out.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub(crate) struct Waiting {
    pub id: Id,
    pub webhook_id: Id,
    pub name: String,
    pub posts: i64,
    /// When it goes out, in Unix milliseconds.
    pub post_at: i64,
}

/// Whether the webhook used `post_id` in the last 30 days, and the message it
/// made. A post that joined a group has none.
pub(crate) async fn used(
    conn: &mut SqliteConnection,
    webhook: Id,
    post_id: &str,
    now: Timestamp,
) -> Result<Option<Option<Id>>, Error> {
    db(sqlx::query_scalar(
        "SELECT message_id FROM webhook_post_ids
         WHERE webhook_id = ? AND post_id = ? AND created_at >= ?",
    )
    .bind(webhook)
    .bind(post_id)
    .bind(now.as_millis().saturating_sub(REMEMBERED))
    .fetch_optional(&mut *conn)
    .await)
}

/// Remembers `post_id`, which isn't [`used`]. Do it in the transaction that
/// saves the post.
pub(crate) async fn remember(
    conn: &mut SqliteConnection,
    webhook: Id,
    post_id: &str,
    message: Option<Id>,
    now: Timestamp,
) -> Result<(), Error> {
    db(
        sqlx::query("DELETE FROM webhook_post_ids WHERE created_at < ?")
            .bind(now.as_millis().saturating_sub(REMEMBERED))
            .execute(&mut *conn)
            .await,
    )?;
    db(sqlx::query(
        "INSERT OR REPLACE INTO webhook_post_ids (webhook_id, post_id, message_id, created_at)
         VALUES (?, ?, ?, ?)",
    )
    .bind(webhook)
    .bind(post_id)
    .bind(message)
    .bind(now.as_millis())
    .execute(&mut *conn)
    .await)?;
    Ok(())
}

/// Adds a post to its group, or starts one. `None` when the webhook has too
/// many groups that wait for their turn.
pub(crate) async fn add(
    conn: &mut SqliteConnection,
    webhook: Id,
    group: &Group,
    newest: &Newest,
    now: Timestamp,
) -> Result<Option<Waiting>, Error> {
    let now = now.as_millis();
    let open: Option<(Id, i64, i64)> = db(sqlx::query_as(
        "SELECT id, posts, first_at FROM waiting_groups
         WHERE webhook_id = ? AND key = ? AND closed = 0",
    )
    .bind(webhook)
    .bind(&group.key)
    .fetch_optional(&mut *conn)
    .await)?;
    if open.is_none() && !make_room(conn, webhook, now).await? {
        return Ok(None);
    }
    let (id, before, first_at) = open.unwrap_or_else(|| (Id::generate(), 0, now));
    let posts = before + 1;
    let full = posts >= MAX_POSTS;
    let post_at = if full {
        now
    } else {
        (now + i64::from(group.wait) * MINUTE).min(first_at + LONGEST)
    };
    let post = serde_json::to_string(newest).map_err(|_| Error::Corrupt("waiting post"))?;
    db(sqlx::query(
        "INSERT INTO waiting_groups (id, webhook_id, key, name, post, posts, first_at, post_at, closed)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT (id) DO UPDATE SET name = excluded.name, post = excluded.post,
             posts = excluded.posts, post_at = excluded.post_at, closed = excluded.closed",
    )
    .bind(id)
    .bind(webhook)
    .bind(&group.key)
    .bind(&group.name)
    .bind(post)
    .bind(posts)
    .bind(first_at)
    .bind(post_at)
    .bind(full)
    .execute(&mut *conn)
    .await)?;
    db(
        sqlx::query("INSERT INTO waiting_lines (group_id, place, line) VALUES (?, ?, ?)")
            .bind(id)
            .bind(posts)
            .bind(&group.line)
            .execute(&mut *conn)
            .await,
    )?;
    Ok(Some(Waiting {
        id,
        webhook_id: webhook,
        name: group.name.clone(),
        posts,
        post_at,
    }))
}

/// Whether the webhook may start another group. The one that would go out
/// first is closed to make room, so its posts aren't lost.
async fn make_room(conn: &mut SqliteConnection, webhook: Id, now: i64) -> Result<bool, Error> {
    let (all, open): (i64, i64) = db(sqlx::query_as(
        "SELECT COUNT(*), COALESCE(SUM(closed = 0), 0) FROM waiting_groups WHERE webhook_id = ?",
    )
    .bind(webhook)
    .fetch_one(&mut *conn)
    .await)?;
    if all >= MAX_GROUPS {
        return Ok(false);
    }
    if open >= MAX_OPEN {
        db(sqlx::query(
            "UPDATE waiting_groups SET closed = 1, post_at = MIN(post_at, ?) WHERE id = (
                 SELECT id FROM waiting_groups WHERE webhook_id = ? AND closed = 0
                 ORDER BY post_at, id LIMIT 1)",
        )
        .bind(now)
        .bind(webhook)
        .execute(&mut *conn)
        .await)?;
    }
    Ok(true)
}

/// Every waiting group, the next to go out first.
pub(crate) async fn all(conn: &mut SqliteConnection) -> Result<Vec<Waiting>, Error> {
    db(sqlx::query_as(
        "SELECT id, webhook_id, name, posts, post_at FROM waiting_groups ORDER BY post_at, id",
    )
    .fetch_all(&mut *conn)
    .await)
}

/// [`all`], by webhook.
pub(crate) async fn by_webhook(
    conn: &mut SqliteConnection,
) -> Result<HashMap<Id, Vec<Waiting>>, Error> {
    let mut found: HashMap<Id, Vec<Waiting>> = HashMap::new();
    for group in all(conn).await? {
        found.entry(group.webhook_id).or_default().push(group);
    }
    Ok(found)
}

pub(crate) async fn get(conn: &mut SqliteConnection, id: Id) -> Result<Option<Waiting>, Error> {
    db(sqlx::query_as(
        "SELECT id, webhook_id, name, posts, post_at FROM waiting_groups WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&mut *conn)
    .await)
}

/// Removes a group and returns its newest post and every line, in the order
/// they came. Post its message in the same transaction.
pub(crate) async fn take(
    conn: &mut SqliteConnection,
    id: Id,
) -> Result<(Newest, Vec<String>), Error> {
    let lines = db(sqlx::query_scalar(
        "SELECT line FROM waiting_lines WHERE group_id = ? ORDER BY place",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await)?;
    let post: String = db(sqlx::query_scalar(
        "DELETE FROM waiting_groups WHERE id = ? RETURNING post",
    )
    .bind(id)
    .fetch_optional(&mut *conn)
    .await)?
    .ok_or(Error::NotFound)?;
    let newest = serde_json::from_str(&post).map_err(|_| Error::Corrupt("waiting post"))?;
    Ok((newest, lines))
}

/// Drops a group without posting it.
pub(crate) async fn drop_group(conn: &mut SqliteConnection, id: Id) -> Result<(), Error> {
    db(sqlx::query("DELETE FROM waiting_groups WHERE id = ?")
        .bind(id)
        .execute(&mut *conn)
        .await)?;
    Ok(())
}

/// Drops what waits for a webhook, when it is revoked.
pub(crate) async fn drop_for_webhook(
    conn: &mut SqliteConnection,
    webhook: Id,
) -> Result<(), Error> {
    db(
        sqlx::query("DELETE FROM waiting_groups WHERE webhook_id = ?")
            .bind(webhook)
            .execute(&mut *conn)
            .await,
    )?;
    Ok(())
}

/// Drops what waits for a channel, when it is deleted.
pub(crate) async fn drop_for_channel(
    conn: &mut SqliteConnection,
    channel: Id,
) -> Result<(), Error> {
    db(sqlx::query(
        "DELETE FROM waiting_groups WHERE webhook_id IN (SELECT id FROM webhooks WHERE channel_id = ?)",
    )
    .bind(channel)
    .execute(&mut *conn)
    .await)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{NewWebhook, TestPool, testing, webhooks};

    const NOW: i64 = 1_800_000_000_000;

    async fn hook(db: &TestPool) -> Id {
        let mut conn = db.write().await;
        let owner = testing::user(&mut conn, 1).await;
        let channel = testing::text_channel(&mut conn, 2, owner.id).await;
        let new = NewWebhook {
            id: testing::id(3),
            channel_id: channel.id,
            name: "news".into(),
            token_hash: "hash".into(),
            created_by: owner.id,
        };
        webhooks::insert(&mut conn, new).await.unwrap().id
    }

    fn group(key: &str, line: &str, wait: u32) -> Group {
        Group {
            key: key.into(),
            name: format!("Name of {key}"),
            line: line.into(),
            label: "new posts".into(),
            wait,
        }
    }

    fn newest(content: &str) -> Newest {
        Newest {
            username: None,
            content: content.into(),
            card: Vec::new(),
            topic: None,
            label: "new posts".into(),
        }
    }

    async fn put(db: &TestPool, hook: Id, group: &Group, minute: i64) -> Option<Waiting> {
        let mut conn = db.write().await;
        let now = Timestamp::from_millis(NOW + minute * MINUTE);
        add(&mut conn, hook, group, &newest(&group.line), now)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn each_post_starts_the_wait_again_for_an_hour_at_most() {
        let db = testing::pool().await;
        let hook = hook(&db).await;
        let mut seen = Vec::new();
        for (minute, wait) in [(0, 10), (9, 10), (18, 30), (20, 1), (20, 30), (45, 30)] {
            let waiting = put(&db, hook, &group("a", &minute.to_string(), wait), minute)
                .await
                .unwrap();
            seen.push((waiting.posts, (waiting.post_at - NOW) / MINUTE));
        }
        assert_eq!(seen, [(1, 10), (2, 19), (3, 48), (4, 21), (5, 50), (6, 60)]);

        let mut conn = db.write().await;
        let all = all(&mut conn).await.unwrap();
        assert_eq!(all.len(), 1);
        let (newest, lines) = take(&mut conn, all[0].id).await.unwrap();
        assert_eq!(newest.content, "45");
        assert_eq!(lines, ["0", "9", "18", "20", "20", "45"]);
        assert!(matches!(
            take(&mut conn, all[0].id).await,
            Err(Error::NotFound)
        ));
    }

    #[tokio::test]
    async fn a_full_group_goes_out_and_the_next_post_starts_another() {
        let db = testing::pool().await;
        let hook = hook(&db).await;
        let first = put(&db, hook, &group("a", "1", 10), 0).await.unwrap();
        sqlx::query("UPDATE waiting_groups SET posts = 999")
            .execute(&mut *db.write().await)
            .await
            .unwrap();
        let last = put(&db, hook, &group("a", "1000", 10), 1).await.unwrap();
        assert_eq!((last.id, last.posts), (first.id, 1000));
        assert_eq!(last.post_at, NOW + MINUTE);
        let next = put(&db, hook, &group("a", "1001", 10), 1).await.unwrap();
        assert_ne!(next.id, first.id);
        assert_eq!(next.posts, 1);
    }

    #[tokio::test]
    async fn one_group_too_many_sends_the_quietest_and_loses_nothing() {
        let db = testing::pool().await;
        let hook = hook(&db).await;
        for n in 0..20 {
            put(&db, hook, &group(&n.to_string(), "x", 10), n)
                .await
                .unwrap();
        }
        // Group 0 got another post, so group 1 is quietest.
        put(&db, hook, &group("0", "y", 10), 20).await.unwrap();
        put(&db, hook, &group("new", "x", 10), 5).await.unwrap();
        let mut conn = db.write().await;
        let groups = all(&mut conn).await.unwrap();
        assert_eq!(groups.len(), 21);
        assert_eq!(groups[0].name, "Name of 1");
        assert_eq!(groups[0].post_at, NOW + 5 * MINUTE);
        drop(conn);

        for n in 0..29 {
            put(&db, hook, &group(&format!("more {n}"), "x", 10), 6)
                .await
                .unwrap();
        }
        assert!(
            put(&db, hook, &group("too many", "x", 10), 6)
                .await
                .is_none()
        );
        // A group that is already there still takes posts.
        assert!(
            put(&db, hook, &group("more 28", "y", 10), 6)
                .await
                .is_some()
        );
    }

    #[tokio::test]
    async fn an_id_is_remembered_for_thirty_days() {
        let db = testing::pool().await;
        let hook = hook(&db).await;
        let mut conn = db.write().await;
        let day = 24 * 60 * MINUTE;
        for (at, new) in [(0, true), (30 * day, false), (30 * day + 1, true)] {
            let now = Timestamp::from_millis(NOW + at);
            let found = used(&mut conn, hook, "a", now).await.unwrap();
            assert_eq!(found.is_none(), new);
            if new {
                remember(&mut conn, hook, "a", None, now).await.unwrap();
            }
        }
    }
}
