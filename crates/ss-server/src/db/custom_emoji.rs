//! `custom_emoji` and `custom_emoji_removed` rows.
//!
//! Each emoji names an attachment row for its image; the media type, size
//! and pixel size are read from it.

use sqlx::SqliteConnection;
use ss_core::{Id, Timestamp};

use super::{Error, convert::changed, db};

/// A custom emoji with its image's attachment fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomEmoji {
    /// Primary key.
    pub id: Id,
    /// Lowercase name, unique.
    pub name: String,
    /// The image's attachment.
    pub attachment_id: Id,
    /// The member or bot who added it.
    pub created_by: Id,
    /// When it was added, Unix milliseconds.
    pub created_at: i64,
    /// A GIF with more than one frame.
    pub animated: bool,
    /// The image's media type.
    pub mime: String,
    /// The image's size in bytes.
    pub size: i64,
    /// Pixel width.
    pub width: i64,
    /// Pixel height.
    pub height: i64,
    /// The image's path relative to the data directory.
    pub storage_path: String,
}

/// Fields stored on insert. The repository sets `created_at`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewEmoji {
    /// Primary key.
    pub id: Id,
    /// Lowercase name.
    pub name: String,
    /// The image's attachment, which no message, avatar or icon uses.
    pub attachment_id: Id,
    /// Who added it.
    pub created_by: Id,
    /// A GIF with more than one frame.
    pub animated: bool,
}

/// The emoji columns joined with their attachment's, then `$tail`.
macro_rules! select {
    ($tail:literal) => {
        concat!(
            "SELECT e.id, e.name, e.attachment_id, e.created_by, e.created_at, e.animated,
                a.mime, a.size, a.width, a.height, a.storage_path
             FROM custom_emoji e
             JOIN attachments a ON a.id = e.attachment_id ",
            $tail
        )
    };
}

/// Inserts an emoji. A taken name or attachment is [`Error::Conflict`].
pub async fn insert(conn: &mut SqliteConnection, emoji: NewEmoji) -> Result<CustomEmoji, Error> {
    db(sqlx::query(
        "INSERT INTO custom_emoji (id, name, attachment_id, created_by, created_at, animated)
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(emoji.id)
    .bind(&emoji.name)
    .bind(emoji.attachment_id)
    .bind(emoji.created_by)
    .bind(Timestamp::now().as_millis())
    .bind(i64::from(emoji.animated))
    .execute(&mut *conn)
    .await)?;
    get(conn, emoji.id).await?.ok_or(Error::NotFound)
}

/// Loads an emoji by id.
pub async fn get(conn: &mut SqliteConnection, id: Id) -> Result<Option<CustomEmoji>, Error> {
    let row = db(sqlx::query_as::<_, EmojiRow>(select!("WHERE e.id = ?"))
        .bind(id)
        .fetch_optional(&mut *conn)
        .await)?;
    Ok(row.map(EmojiRow::into_emoji))
}

/// The emoji whose image is `attachment_id`, if any.
pub async fn by_attachment(
    conn: &mut SqliteConnection,
    attachment_id: Id,
) -> Result<Option<CustomEmoji>, Error> {
    let row = db(
        sqlx::query_as::<_, EmojiRow>(select!("WHERE e.attachment_id = ?"))
            .bind(attachment_id)
            .fetch_optional(&mut *conn)
            .await,
    )?;
    Ok(row.map(EmojiRow::into_emoji))
}

/// Whether `attachment_id` is an emoji image.
pub async fn is_image(conn: &mut SqliteConnection, attachment_id: Id) -> Result<bool, Error> {
    let found: Option<i64> = db(sqlx::query_scalar(
        "SELECT 1 FROM custom_emoji WHERE attachment_id = ?",
    )
    .bind(attachment_id)
    .fetch_optional(&mut *conn)
    .await)?;
    Ok(found.is_some())
}

/// Whether an emoji is named `name`.
pub async fn name_taken(conn: &mut SqliteConnection, name: &str) -> Result<bool, Error> {
    let found: Option<i64> = db(
        sqlx::query_scalar("SELECT 1 FROM custom_emoji WHERE name = ?")
            .bind(name)
            .fetch_optional(&mut *conn)
            .await,
    )?;
    Ok(found.is_some())
}

/// Whether `name` was removed at or after `since` (Unix milliseconds).
pub async fn held_since(
    conn: &mut SqliteConnection,
    name: &str,
    since: i64,
) -> Result<bool, Error> {
    let found: Option<i64> = db(sqlx::query_scalar(
        "SELECT 1 FROM custom_emoji_removed WHERE name = ? AND removed_at >= ?",
    )
    .bind(name)
    .bind(since)
    .fetch_optional(&mut *conn)
    .await)?;
    Ok(found.is_some())
}

/// How many emoji the server holds.
pub async fn count(conn: &mut SqliteConnection) -> Result<i64, Error> {
    db(sqlx::query_scalar("SELECT COUNT(*) FROM custom_emoji")
        .fetch_one(&mut *conn)
        .await)
}

/// Up to `limit` emoji after `after`, in id order (oldest first).
pub async fn page(
    conn: &mut SqliteConnection,
    after: Option<Id>,
    limit: i64,
) -> Result<Vec<CustomEmoji>, Error> {
    let rows = match after {
        Some(after) => db(sqlx::query_as::<_, EmojiRow>(select!(
            "WHERE e.id > ? ORDER BY e.id LIMIT ?"
        ))
        .bind(after)
        .bind(limit)
        .fetch_all(&mut *conn)
        .await)?,
        None => db(
            sqlx::query_as::<_, EmojiRow>(select!("ORDER BY e.id LIMIT ?"))
                .bind(limit)
                .fetch_all(&mut *conn)
                .await,
        )?,
    };
    Ok(rows.into_iter().map(EmojiRow::into_emoji).collect())
}

/// Deletes an emoji row. The caller deletes its attachment.
pub async fn delete(conn: &mut SqliteConnection, id: Id) -> Result<(), Error> {
    changed(db(sqlx::query("DELETE FROM custom_emoji WHERE id = ?")
        .bind(id)
        .execute(&mut *conn)
        .await)?)
}

/// Records that `name` was removed at `at`, and drops holds older than
/// `expired_before`.
pub async fn hold(
    conn: &mut SqliteConnection,
    name: &str,
    at: i64,
    by: Id,
    expired_before: i64,
) -> Result<(), Error> {
    db(
        sqlx::query("DELETE FROM custom_emoji_removed WHERE removed_at < ?")
            .bind(expired_before)
            .execute(&mut *conn)
            .await,
    )?;
    db(sqlx::query(
        "INSERT INTO custom_emoji_removed (name, removed_at, removed_by) VALUES (?, ?, ?)
         ON CONFLICT (name) DO UPDATE SET removed_at = excluded.removed_at,
             removed_by = excluded.removed_by",
    )
    .bind(name)
    .bind(at)
    .bind(by)
    .execute(&mut *conn)
    .await)?;
    Ok(())
}

#[derive(Debug, sqlx::FromRow)]
struct EmojiRow {
    id: Id,
    name: String,
    attachment_id: Id,
    created_by: Id,
    created_at: i64,
    animated: i64,
    mime: String,
    size: i64,
    width: Option<i64>,
    height: Option<i64>,
    storage_path: String,
}

impl EmojiRow {
    fn into_emoji(self) -> CustomEmoji {
        CustomEmoji {
            id: self.id,
            name: self.name,
            attachment_id: self.attachment_id,
            created_by: self.created_by,
            created_at: self.created_at,
            animated: self.animated != 0,
            mime: self.mime,
            size: self.size,
            width: self.width.unwrap_or(0),
            height: self.height.unwrap_or(0),
            storage_path: self.storage_path,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use sqlx::{Connection, SqliteConnection};
    use ss_core::Permissions;

    use crate::db::{EVERYONE_ROLE_ID, convert::permissions_from_i64, migrator};

    /// The `@everyone` bits after migrating a database whose `@everyone`
    /// held `before` when it reached 0016.
    async fn upgraded(before: Permissions) -> Permissions {
        let dir = tempfile::tempdir().unwrap();
        let url = format!("sqlite://{}?mode=rwc", dir.path().join("old.db").display());
        let mut conn = SqliteConnection::connect(&url).await.unwrap();
        let mut old = migrator();
        old.migrations = Cow::Owned(
            old.migrations
                .iter()
                .filter(|migration| migration.version < 17)
                .cloned()
                .collect(),
        );
        old.run(&mut conn).await.unwrap();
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
        permissions_from_i64(raw).unwrap()
    }

    #[tokio::test]
    async fn the_upgrade_grants_create_emoji_only_where_everyone_attaches_files() {
        let attaching = Permissions::EVERYONE.difference(Permissions::CREATE_EMOJI);
        assert!(attaching.contains(Permissions::ATTACH_FILES));
        assert_eq!(
            upgraded(attaching).await,
            attaching | Permissions::CREATE_EMOJI
        );
        let no_files = attaching.difference(Permissions::ATTACH_FILES);
        assert_eq!(upgraded(no_files).await, no_files);
    }

    #[tokio::test]
    async fn a_fresh_server_seeds_create_emoji_but_not_manage_emoji() {
        let db = crate::db::testing::pool().await;
        let mut conn = db.write().await;
        let everyone = crate::db::roles::get(&mut conn, EVERYONE_ROLE_ID)
            .await
            .unwrap()
            .unwrap();
        assert!(everyone.permissions.contains(Permissions::CREATE_EMOJI));
        assert!(!everyone.permissions.contains(Permissions::MANAGE_EMOJI));
        let limits = crate::emoji::limits(&mut conn, crate::emoji::Limits::CEILINGS)
            .await
            .unwrap();
        assert_eq!(limits, crate::emoji::Limits::DEFAULT);
        assert_eq!(crate::emoji::revision(&mut conn).await.unwrap().len(), 16);
        assert_ne!(
            crate::emoji::revision(&mut conn).await.unwrap(),
            vec![0; 16]
        );
    }
}
