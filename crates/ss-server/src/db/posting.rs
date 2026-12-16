//! Posting deadlines. Use the message writer for enforcement and the same
//! queries on a reader for the countdown. The clock is supplied by the server.
use sqlx::SqliteConnection;
use ss_core::Id;

use super::{Error, db};

#[derive(Debug, sqlx::FromRow)]
pub(crate) struct Timeout {
    pub(crate) expires_at: i64,
    pub(crate) reason: Option<String>,
}

pub(crate) async fn active_timeout(
    conn: &mut SqliteConnection,
    user: Id,
    now: i64,
) -> Result<Option<Timeout>, Error> {
    db(sqlx::query_as(
        "SELECT expires_at, reason FROM member_timeouts WHERE user_id = ? AND expires_at > ?",
    )
    .bind(user)
    .bind(now)
    .fetch_optional(conn)
    .await)
}

pub(crate) async fn set_timeout(
    conn: &mut SqliteConnection,
    user: Id,
    expires_at: i64,
    reason: Option<&str>,
) -> Result<(), Error> {
    db(sqlx::query(
        "INSERT INTO member_timeouts (user_id, expires_at, reason) VALUES (?, ?, ?)
         ON CONFLICT(user_id) DO UPDATE SET expires_at = excluded.expires_at, reason = excluded.reason",
    )
    .bind(user)
    .bind(expires_at)
    .bind(reason)
    .execute(conn)
    .await)?;
    Ok(())
}

pub(crate) async fn lift_timeout(conn: &mut SqliteConnection, user: Id) -> Result<(), Error> {
    db(sqlx::query("DELETE FROM member_timeouts WHERE user_id = ?")
        .bind(user)
        .execute(conn)
        .await)?;
    Ok(())
}

/// Count deleted messages too: removing a post cannot reset the interval.
pub(crate) async fn slow_mode_until(
    conn: &mut SqliteConnection,
    user: Id,
    channel: Id,
    interval_seconds: u32,
    now: i64,
) -> Result<Option<i64>, Error> {
    let latest: Option<i64> = db(sqlx::query_scalar(
        "SELECT created_at FROM messages WHERE author_id = ? AND channel_id = ?
         ORDER BY created_at DESC LIMIT 1",
    )
    .bind(user)
    .bind(channel)
    .fetch_optional(conn)
    .await)?;
    Ok(latest
        .map(|last| last.saturating_add(i64::from(interval_seconds) * 1000))
        .filter(|until| *until > now))
}

#[cfg(test)]
mod tests {
    use super::{active_timeout, set_timeout, slow_mode_until};
    use crate::db::{Pool, testing};

    #[tokio::test]
    async fn restart_preserves_both_deadlines_and_the_exact_boundary_allows_posting() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("server.db");
        let (user, channel, sent) = {
            let pool = Pool::open(&path).await.unwrap();
            let mut writer = pool.write().await;
            let user = testing::user(&mut writer, 1).await.id;
            let room = testing::text_channel(&mut writer, 2, user).await.id;
            let sent = testing::message(&mut writer, 3, room, user)
                .await
                .created_at
                .as_millis();
            set_timeout(&mut writer, user, sent + 60_000, Some("spam"))
                .await
                .unwrap();
            (user, room, sent)
        };
        let pool = Pool::open(&path).await.unwrap();
        let mut reader = pool.read().await.unwrap();
        let active = active_timeout(&mut reader, user, sent + 59_999)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(active.reason.as_deref(), Some("spam"));
        assert_eq!(active.expires_at, sent + 60_000);
        assert!(
            active_timeout(&mut reader, user, sent + 60_000)
                .await
                .unwrap()
                .is_none()
        );
        assert_eq!(
            slow_mode_until(&mut reader, user, channel, 10, sent + 9999)
                .await
                .unwrap(),
            Some(sent + 10_000)
        );
        assert_eq!(
            slow_mode_until(&mut reader, user, channel, 10, sent + 10_000)
                .await
                .unwrap(),
            None
        );
    }
}
