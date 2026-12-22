//! `users` rows.

use sqlx::SqliteConnection;
use ss_core::{Id, Timestamp, UserKind};

use super::{
    Error,
    convert::{changed, stamp, stamp_opt},
    db,
    model::User,
};

/// Fields stored on insert. The repository sets `created_at`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewUser {
    /// Primary key.
    pub id: Id,
    /// Unique name on this server.
    pub username: String,
    /// Display name.
    pub display_name: String,
    /// Human or bot.
    pub kind: UserKind,
}

/// Display name and avatar written by [`set_profile`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserProfile {
    /// Display name.
    pub display_name: String,
    /// Avatar attachment, or `None` to clear it.
    pub avatar_attachment_id: Option<Id>,
}

/// Display name of a deleted account.
pub const DELETED_NAME: &str = "Deleted member";

const BY_ID: &str = "SELECT id, username, display_name, avatar_attachment_id, kind, created_at, disabled_at, deleted_at FROM users WHERE id = ?";
const BY_USERNAME: &str = "SELECT id, username, display_name, avatar_attachment_id, kind, created_at, disabled_at, deleted_at FROM users WHERE username_key = ?";
const ALL_USERS: &str = "SELECT id, username, display_name, avatar_attachment_id, kind, created_at, disabled_at, deleted_at FROM users ORDER BY username, id";

/// Case-insensitive identity for uniqueness, exact lookup and member search.
/// Canonical equivalents match, but look-alikes never select another user.
pub(crate) fn username_key(name: &str) -> String {
    let folded = icu_casemap::CaseMapper::new()
        .fold_string(&crate::text::nfc(name))
        .into_owned();
    crate::text::nfc(&folded)
}

/// Inserts a user.
pub async fn insert(conn: &mut SqliteConnection, user: NewUser) -> Result<User, Error> {
    let kind = user.kind.as_i64();
    let created_at = Timestamp::now().as_millis();
    db(sqlx::query(
        "INSERT INTO users (id, username, username_key, display_name, kind, created_at)
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(user.id)
    .bind(&user.username)
    .bind(username_key(&user.username))
    .bind(&user.display_name)
    .bind(kind)
    .bind(created_at)
    .execute(&mut *conn)
    .await)?;
    get(conn, user.id).await?.ok_or(Error::NotFound)
}

/// Loads a user by id, including disabled accounts.
pub async fn get(conn: &mut SqliteConnection, id: Id) -> Result<Option<User>, Error> {
    let row = db(sqlx::query_as::<_, UserRow>(BY_ID)
        .bind(id)
        .fetch_optional(&mut *conn)
        .await)?;
    row.map(UserRow::into_user).transpose()
}

/// Human accounts eligible to enter rooms, ordered for a stable access list.
pub async fn active_member_ids(conn: &mut SqliteConnection) -> Result<Vec<Id>, Error> {
    db(sqlx::query_scalar(
        "SELECT u.id FROM users u WHERE u.kind = ? AND u.disabled_at IS NULL
         AND NOT EXISTS (SELECT 1 FROM bans b WHERE b.user_id = u.id
         AND b.lifted_at IS NULL AND (b.expires_at IS NULL OR b.expires_at > ?))
         ORDER BY u.username, u.id",
    )
    .bind(UserKind::User.as_i64())
    .bind(Timestamp::now().as_millis())
    .fetch_all(conn)
    .await)
}

/// Every user, including disabled accounts, ordered by username.
pub async fn list(conn: &mut SqliteConnection) -> Result<Vec<User>, Error> {
    let rows = db(sqlx::query_as::<_, UserRow>(ALL_USERS)
        .fetch_all(&mut *conn)
        .await)?;
    rows.into_iter().map(UserRow::into_user).collect()
}

/// Keyset walk for one connection. User ids stay fixed across profile edits.
pub(crate) async fn page(
    conn: &mut SqliteConnection,
    caller: Id,
    after: Option<Id>,
    limit: u32,
) -> Result<Vec<User>, Error> {
    let rows = db(sqlx::query_as::<_, UserRow>(
        "SELECT id, username, display_name, avatar_attachment_id, kind, created_at, disabled_at, deleted_at
         FROM users WHERE id > COALESCE(?, X'') AND id != ? ORDER BY id LIMIT ?",
    )
    .bind(after)
    .bind(caller)
    .bind(limit)
    .fetch_all(conn)
    .await)?;
    rows.into_iter().map(UserRow::into_user).collect()
}

/// Loads a user by username. The comparison is case-insensitive.
pub async fn get_by_username(
    conn: &mut SqliteConnection,
    username: &str,
) -> Result<Option<User>, Error> {
    let row = db(sqlx::query_as::<_, UserRow>(BY_USERNAME)
        .bind(username_key(username))
        .fetch_optional(&mut *conn)
        .await)?;
    row.map(UserRow::into_user).transpose()
}

/// Last published revision, including removals. Zero means never published.
pub(crate) async fn photo_revision(conn: &mut SqliteConnection, user: Id) -> Result<i64, Error> {
    Ok(db(
        sqlx::query_scalar("SELECT revision FROM profile_photo_versions WHERE user_id = ?")
            .bind(user)
            .fetch_optional(conn)
            .await,
    )?
    .unwrap_or(0))
}

/// The caller commits this in the same transaction as the profile update.
pub(crate) async fn advance_photo(
    conn: &mut SqliteConnection,
    user: Id,
    revision: i64,
) -> Result<bool, Error> {
    Ok(db(sqlx::query(
        "INSERT INTO profile_photo_versions (user_id, revision) VALUES (?, ?)
         ON CONFLICT(user_id) DO UPDATE SET revision = excluded.revision
         WHERE excluded.revision > profile_photo_versions.revision",
    )
    .bind(user)
    .bind(revision)
    .execute(conn)
    .await)?
    .rows_affected()
        == 1)
}

/// Replaces the display name and avatar.
pub async fn set_profile(
    conn: &mut SqliteConnection,
    id: Id,
    profile: UserProfile,
) -> Result<User, Error> {
    changed(db(sqlx::query(
        "UPDATE users SET display_name = ?, avatar_attachment_id = ? WHERE id = ?",
    )
    .bind(&profile.display_name)
    .bind(profile.avatar_attachment_id)
    .bind(id)
    .execute(&mut *conn)
    .await)?)?;
    get(conn, id).await?.ok_or(Error::NotFound)
}

/// Sets or clears `disabled_at`.
pub async fn set_disabled(
    conn: &mut SqliteConnection,
    id: Id,
    disabled_at: Option<Timestamp>,
) -> Result<(), Error> {
    changed(db(sqlx::query(
        "UPDATE users SET disabled_at = ? WHERE id = ?",
    )
    .bind(disabled_at.map(Timestamp::as_millis))
    .bind(id)
    .execute(&mut *conn)
    .await)?)
}

/// Whether any account uses this file as its avatar.
pub async fn uses_avatar(conn: &mut SqliteConnection, attachment: Id) -> Result<bool, Error> {
    let count = db(sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM users WHERE avatar_attachment_id = ?",
    )
    .bind(attachment)
    .fetch_one(&mut *conn)
    .await)?;
    Ok(count > 0)
}

/// Number of accounts, including disabled ones.
pub async fn count(conn: &mut SqliteConnection) -> Result<i64, Error> {
    db(sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users")
        .fetch_one(&mut *conn)
        .await)
}

/// Human accounts that have not been deleted, including disabled ones. The
/// owner invite exists only while this is zero.
pub async fn count_members(conn: &mut SqliteConnection) -> Result<i64, Error> {
    db(sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM users WHERE kind = ? AND deleted_at IS NULL",
    )
    .bind(UserKind::User.as_i64())
    .fetch_one(&mut *conn)
    .await)
}

/// Turns the row into a tombstone: a placeholder name no registration can
/// take, no avatar, disabled, and marked deleted at `now`. The row and
/// everything that references it stay.
pub async fn tombstone(conn: &mut SqliteConnection, id: Id, now: Timestamp) -> Result<User, Error> {
    let deleted = format!("deleted-{}", id.to_string().to_ascii_lowercase());
    changed(db(sqlx::query(
        "UPDATE users SET username = ?, username_key = ?, display_name = ?, avatar_attachment_id = NULL,
         disabled_at = COALESCE(disabled_at, ?), deleted_at = ?
         WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(&deleted)
    .bind(&deleted)
    .bind(DELETED_NAME)
    .bind(now.as_millis())
    .bind(now.as_millis())
    .bind(id)
    .execute(&mut *conn)
    .await)?)?;
    get(conn, id).await?.ok_or(Error::NotFound)
}

/// Deletes a user who has no dependent rows.
pub async fn delete(conn: &mut SqliteConnection, id: Id) -> Result<(), Error> {
    changed(db(sqlx::query("DELETE FROM users WHERE id = ?")
        .bind(id)
        .execute(&mut *conn)
        .await)?)
}

#[derive(Debug, sqlx::FromRow)]
struct UserRow {
    id: Id,
    username: String,
    display_name: String,
    avatar_attachment_id: Option<Id>,
    kind: i64,
    created_at: i64,
    disabled_at: Option<i64>,
    deleted_at: Option<i64>,
}

impl UserRow {
    fn into_user(self) -> Result<User, Error> {
        Ok(User {
            id: self.id,
            username: self.username,
            display_name: self.display_name,
            avatar_attachment_id: self.avatar_attachment_id,
            kind: UserKind::try_from(self.kind)?,
            created_at: stamp(self.created_at),
            disabled_at: stamp_opt(self.disabled_at),
            deleted_at: stamp_opt(self.deleted_at),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        NewUser, UserProfile, count, delete, get, get_by_username, insert, set_disabled,
        set_profile,
    };
    use crate::db::{Error, testing};

    #[tokio::test]
    async fn insert_read_update_and_delete() {
        let db = testing::pool().await;
        let mut conn = db.write().await;
        let created = insert(
            &mut conn,
            NewUser {
                id: testing::id(1),
                username: "Ada".into(),
                display_name: "Ada".into(),
                kind: ss_core::UserKind::User,
            },
        )
        .await
        .unwrap();
        assert_eq!(get(&mut conn, created.id).await.unwrap().unwrap(), created);
        assert_eq!(
            get_by_username(&mut conn, "ada").await.unwrap().unwrap().id,
            created.id
        );
        let updated = set_profile(
            &mut conn,
            created.id,
            UserProfile {
                display_name: "Ada Lovelace".into(),
                avatar_attachment_id: None,
            },
        )
        .await
        .unwrap();
        assert_eq!(updated.display_name, "Ada Lovelace");
        let disabled_at = ss_core::Timestamp::from_millis(10);
        set_disabled(&mut conn, created.id, Some(disabled_at))
            .await
            .unwrap();
        assert_eq!(
            get(&mut conn, created.id)
                .await
                .unwrap()
                .unwrap()
                .disabled_at,
            Some(disabled_at)
        );
        let duplicate = insert(
            &mut conn,
            NewUser {
                id: testing::id(2),
                username: "ADA".into(),
                display_name: "Other".into(),
                kind: ss_core::UserKind::Bot,
            },
        )
        .await;
        assert!(matches!(duplicate, Err(Error::Conflict)));
        assert_eq!(count(&mut conn).await.unwrap(), 1);
        delete(&mut conn, created.id).await.unwrap();
        assert_eq!(count(&mut conn).await.unwrap(), 0);
        assert!(get(&mut conn, created.id).await.unwrap().is_none());
        assert!(matches!(
            delete(&mut conn, created.id).await,
            Err(Error::NotFound)
        ));
    }
}
