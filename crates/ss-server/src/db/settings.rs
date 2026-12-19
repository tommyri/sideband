//! `server_settings` rows.
//!
//! The migration seeds [`NAME`], [`DESCRIPTION`], [`ICON`], and
//! [`REGISTRATION_MODE`]. Registration starts as [`REGISTRATION_INVITE`].

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};
use sqlx::SqliteConnection;
use ss_core::Id;
use ss_proto::v1::{SettingsChange, SettingsFieldChange};

use super::{Error, convert::changed, db, model::Setting};

/// Seeded server name key.
pub const NAME: &str = "name";
/// Seeded server description key.
pub const DESCRIPTION: &str = "description";
/// Seeded icon key. The value is an attachment id or empty.
pub const ICON: &str = "icon";
/// Whether visitors can see the server icon before signing in. Defaults to false.
pub const PUBLIC_ICON: &str = "public_icon";
/// Whether this server accepts encrypted profile copies from its members.
pub const PROFILE_SYNC: &str = "profile_sync";
/// Published Welcome cover, retained during orphan cleanup.
pub const WELCOME_COVER: &str = "welcome.cover";
/// Latest profile save, or an operator configuration revision.
pub const PROFILE_REVISION: &str = "profile_revision";
/// Latest reaction limits save, independent of the profile.
pub const REACTION_REVISION: &str = "reaction_revision";

#[derive(sqlx::FromRow)]
struct Editor {
    username: String,
    display_name: String,
    created_at: i64,
}

/// Resolve identities at read time. A deleted account, pruned audit row or
/// operator revision has no attributable editor.
async fn editor(conn: &mut SqliteConnection, revision: &str) -> Result<Option<Editor>, Error> {
    let Ok(id) = revision.parse::<ss_core::Id>() else {
        return Ok(None);
    };
    db(sqlx::query_as::<_, Editor>(
        "SELECT u.username, u.display_name, a.created_at
         FROM audit_log a JOIN users u ON u.id = a.actor_id
         WHERE a.id = ? AND u.deleted_at IS NULL",
    )
    .bind(id)
    .fetch_optional(conn)
    .await)
}

pub(crate) async fn change(
    conn: &mut SqliteConnection,
    revision: &str,
) -> Result<Option<SettingsChange>, Error> {
    Ok(editor(conn, revision).await?.map(|actor| SettingsChange {
        revision: revision.to_owned(),
        actor_name: actor.display_name,
        changed_at_ms: actor.created_at,
    }))
}

// Bind the audit id to the effective value without retaining a second copy
// of the description or other private settings. An operator override or a
// lower reaction ceiling must not be credited to an earlier manager.
fn digest(value: &impl ToString) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(value.to_string()))
}

/// Both arrays come from the same field projection before and after a save.
/// Keep the last actual edit across later saves of unrelated fields.
pub(crate) async fn record_edits<T: ToString + Eq, const N: usize>(
    conn: &mut SqliteConnection,
    revision: &str,
    before: [(&'static str, T); N],
    after: [(&'static str, T); N],
) -> Result<(), Error> {
    for ((key, old), (field, new)) in before.into_iter().zip(after) {
        debug_assert_eq!(key, field);
        if old != new {
            let marker = format!("{revision}:{}", digest(&new));
            set(conn, &format!("editor.{field}"), &marker).await?;
        }
    }
    Ok(())
}

pub(crate) async fn field_editor(
    conn: &mut SqliteConnection,
    field: &str,
    revision: &str,
) -> Result<Option<SettingsFieldChange>, Error> {
    Ok(editor(conn, revision)
        .await?
        .map(|actor| SettingsFieldChange {
            field: field.to_owned(),
            actor_name: actor.display_name,
            actor_username: actor.username,
            changed_at_ms: actor.created_at,
        }))
}

pub(crate) async fn field_changes<T: ToString, const N: usize>(
    conn: &mut SqliteConnection,
    fields: [(&'static str, T); N],
) -> Result<Vec<SettingsFieldChange>, Error> {
    let mut changes = Vec::new();
    for (field, value) in fields {
        if let Some(marker) = get(conn, &format!("editor.{field}")).await?
            && let Some((revision, hash)) = marker.value.split_once(':')
            && hash == digest(&value)
            && let Some(change) = field_editor(conn, field, revision).await?
        {
            changes.push(change);
        }
    }
    Ok(changes)
}

/// A direct operator rename supersedes the manager's edit, even if a
/// subsequent configuration change happens to restore the old spelling.
pub(crate) async fn clear_name_editor(conn: &mut SqliteConnection) -> Result<(), Error> {
    db(
        sqlx::query("DELETE FROM server_settings WHERE key = 'editor.name'")
            .execute(conn)
            .await,
    )?;
    Ok(())
}

/// The operator opts in explicitly. Upgrading an existing database keeps sync off.
pub async fn offers_profile_sync(conn: &mut SqliteConnection) -> Result<bool, Error> {
    Ok(get(conn, PROFILE_SYNC)
        .await?
        .is_some_and(|setting| setting.value == "true"))
}

/// Seeded registration policy key.
pub const REGISTRATION_MODE: &str = "registration_mode";
/// Argon2id verifier. This private row exists only on protected Open servers.
pub(crate) const SERVER_PASSWORD: &str = "server_password";
/// Invite-only registration.
pub const REGISTRATION_INVITE: &str = "invite";

/// Loads one setting.
pub async fn get(conn: &mut SqliteConnection, key: &str) -> Result<Option<Setting>, Error> {
    let row = db(sqlx::query_as::<_, SettingRow>(
        "SELECT key, value FROM server_settings WHERE key = ?",
    )
    .bind(key)
    .fetch_optional(&mut *conn)
    .await)?;
    Ok(row.map(SettingRow::into_setting))
}

/// Returns the current logo only when the operator opted in and its attachment exists.
pub async fn public_icon(conn: &mut SqliteConnection) -> Result<Option<super::Attachment>, Error> {
    let enabled = get(conn, PUBLIC_ICON)
        .await?
        .is_some_and(|s| s.value == "true");
    if !enabled {
        return Ok(None);
    }
    let Some(id) = get(conn, ICON).await?.and_then(|s| s.value.parse().ok()) else {
        return Ok(None);
    };
    Ok(super::attachments::get(conn, id).await?.filter(valid_icon))
}

/// Only standalone raster uploads within the server icon limits can be published.
pub fn valid_icon(file: &super::Attachment) -> bool {
    file.message_id.is_none()
        && matches!(
            file.mime.as_str(),
            "image/png" | "image/jpeg" | "image/webp"
        )
        && (1..=2 * 1024 * 1024).contains(&file.size)
        && file.width.is_some_and(|n| (1..=4096).contains(&n))
        && file.height.is_some_and(|n| (1..=4096).contains(&n))
}

/// Inserts or replaces a setting.
pub async fn set(conn: &mut SqliteConnection, key: &str, value: &str) -> Result<Setting, Error> {
    db(sqlx::query(
        "INSERT INTO server_settings (key, value) VALUES (?, ?)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
    )
    .bind(key)
    .bind(value)
    .execute(&mut *conn)
    .await)?;
    get(conn, key).await?.ok_or(Error::NotFound)
}

/// Deletes a setting only when it still holds `value`.
pub async fn take(conn: &mut SqliteConnection, key: &str, value: &str) -> Result<bool, Error> {
    let result = db(
        sqlx::query("DELETE FROM server_settings WHERE key = ? AND value = ?")
            .bind(key)
            .bind(value)
            .execute(&mut *conn)
            .await,
    )?;
    Ok(result.rows_affected() == 1)
}

/// Deletes a setting.
pub async fn delete(conn: &mut SqliteConnection, key: &str) -> Result<(), Error> {
    changed(db(sqlx::query(
        "DELETE FROM server_settings WHERE key = ?",
    )
    .bind(key)
    .execute(&mut *conn)
    .await)?)
}

/// Every setting, ordered by key.
pub async fn list(conn: &mut SqliteConnection) -> Result<Vec<Setting>, Error> {
    let rows = db(sqlx::query_as::<_, SettingRow>(
        "SELECT key, value FROM server_settings ORDER BY key",
    )
    .fetch_all(&mut *conn)
    .await)?;
    Ok(rows.into_iter().map(SettingRow::into_setting).collect())
}

#[derive(Debug, sqlx::FromRow)]
struct SettingRow {
    key: String,
    value: String,
}

impl SettingRow {
    fn into_setting(self) -> Setting {
        Setting {
            key: self.key,
            value: self.value,
        }
    }
}

pub(crate) async fn image_id(conn: &mut SqliteConnection, key: &str) -> Result<Option<Id>, Error> {
    let Some(setting) = get(conn, key).await? else {
        return Ok(None);
    };
    Ok(setting.value.parse().ok())
}

#[cfg(test)]
mod tests {
    use super::{
        DESCRIPTION, ICON, NAME, REGISTRATION_INVITE, REGISTRATION_MODE, delete, get, list, set,
        take,
    };
    use crate::db::testing;

    #[test]
    fn icons_and_welcome_covers_require_a_standalone_raster_within_limits() {
        let mut image = crate::db::Attachment {
            id: testing::id(1),
            uploader_id: testing::id(2),
            message_id: None,
            filename: "cover.png".into(),
            mime: "image/png".into(),
            size: 2 * 1024 * 1024,
            sha256: [0; 32],
            width: Some(4096),
            height: Some(4096),
            storage_path: "files/cover.png".into(),
            created_at: 0.into(),
        };
        for mime in ["image/png", "image/jpeg", "image/webp"] {
            image.mime = mime.into();
            assert!(super::valid_icon(&image));
        }
        image.mime = "image/gif".into();
        assert!(!super::valid_icon(&image));
        image.mime = "image/png".into();
        for size in [0, 2 * 1024 * 1024 + 1] {
            image.size = size;
            assert!(!super::valid_icon(&image));
        }
        image.size = 1;
        for dimension in [None, Some(0), Some(4097)] {
            image.width = dimension;
            assert!(!super::valid_icon(&image));
            image.width = Some(1);
            image.height = dimension;
            assert!(!super::valid_icon(&image));
            image.height = Some(1);
        }
        assert!(super::valid_icon(&image));
        image.message_id = Some(testing::id(3));
        assert!(!super::valid_icon(&image));
    }

    #[tokio::test]
    async fn seeds_and_updates() {
        let db = testing::pool().await;
        let mut conn = db.write().await;
        assert_eq!(
            get(&mut conn, NAME).await.unwrap().unwrap().value,
            "SocialSpeak"
        );
        assert_eq!(
            get(&mut conn, DESCRIPTION).await.unwrap().unwrap().value,
            ""
        );
        assert_eq!(get(&mut conn, ICON).await.unwrap().unwrap().value, "");
        assert_eq!(
            get(&mut conn, REGISTRATION_MODE)
                .await
                .unwrap()
                .unwrap()
                .value,
            REGISTRATION_INVITE
        );
        set(&mut conn, NAME, "Friends").await.unwrap();
        assert_eq!(
            get(&mut conn, NAME).await.unwrap().unwrap().value,
            "Friends"
        );
        set(&mut conn, "motd", "hello").await.unwrap();
        // The four seeded settings, five custom emoji ones (0017), two
        // reaction limits (0018), the emoji migration marker, upload
        // retention for a new server and `motd`.
        assert_eq!(list(&mut conn).await.unwrap().len(), 14);
        assert!(!take(&mut conn, "motd", "other").await.unwrap());
        assert!(take(&mut conn, "motd", "hello").await.unwrap());
        assert!(get(&mut conn, "motd").await.unwrap().is_none());
        delete(&mut conn, "motd").await.unwrap_err();
    }
}
