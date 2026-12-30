//! `apps`, their files, who may use them, and the entries they keep.
//!
//! These functions don't know about secrets. Only `crate::apps` may read
//! entries, and it decides who sees one.

use serde_json::Value;
use sqlx::SqliteConnection;
use ss_core::{Id, Timestamp};

use super::{Error, channels, db, messages};
use crate::apps::file::AppFile;

/// An installed app.
#[derive(Debug, Clone)]
pub(crate) struct AppRow {
    pub rules: String,
    /// The roles that may use it. `None` is everyone.
    pub only_for: Option<Vec<Id>>,
    pub removed_at: Option<i64>,
}

/// An app and what its file says about it, without the file.
#[derive(Debug, Clone, sqlx::FromRow)]
pub(crate) struct AppInfo {
    pub id: Id,
    everyone: bool,
    pub installed_by: Id,
    pub installed_at: i64,
    pub revision: u32,
    pub removed_at: Option<i64>,
    pub author_key: Vec<u8>,
    pub name_id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub places: String,
    pub hash: Vec<u8>,
    pub size: u32,
    /// Where it posts, unless that channel was deleted.
    pub post_channel: Option<Id>,
    /// The roles that may use it. `None` is everyone.
    #[sqlx(skip)]
    pub only_for: Option<Vec<Id>>,
}

/// One entry in one of an app's lists.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub(crate) struct Entry {
    pub id: Id,
    pub list: String,
    /// The date the round started, or empty.
    pub round: String,
    pub user_id: Id,
    pub at: i64,
    pub changed: Option<i64>,
    /// New at every write in this app. Never sent.
    pub version: i64,
    pub item: String,
}

/// Where entries are: a list in one app and, for a list that belongs to
/// rounds, one round. `round` is empty for the others.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Place<'a> {
    pub app: Id,
    pub list: &'a str,
    pub round: &'a str,
}

/// Installs an app without who may use it. [`set_access`] comes next.
pub(crate) async fn insert(
    conn: &mut SqliteConnection,
    id: Id,
    file: &AppFile,
    bytes: &[u8],
    installed_by: Id,
    now: i64,
) -> Result<(), Error> {
    db(sqlx::query(
        "INSERT INTO apps (id, rules, everyone, installed_by, installed_at) VALUES (?, ?, 0, ?, ?)",
    )
    .bind(id)
    .bind(&file.plain)
    .bind(installed_by)
    .bind(now)
    .execute(&mut *conn)
    .await)?;
    put_file(conn, id, file, bytes).await
}

/// Saves an app's file in place of the one it had.
async fn put_file(
    conn: &mut SqliteConnection,
    id: Id,
    file: &AppFile,
    bytes: &[u8],
) -> Result<(), Error> {
    // Not `INSERT OR REPLACE`, which would also take the file of another app
    // with the same key and name.
    db(sqlx::query("DELETE FROM app_files WHERE app_id = ?")
        .bind(id)
        .execute(&mut *conn)
        .await)?;
    db(sqlx::query(
        "INSERT INTO app_files
         (app_id, author_key, name_id, name, version, author, places, hash, size, file)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(id)
    .bind(&file.key)
    .bind(&file.name_id)
    .bind(&file.rules.name)
    .bind(&file.version)
    .bind(&file.author)
    .bind(file.places.join(","))
    .bind(&file.hash)
    .bind(i64::try_from(bytes.len()).unwrap_or(i64::MAX))
    .bind(bytes)
    .execute(&mut *conn)
    .await)?;
    Ok(())
}

/// Puts a new version in place of the one that is there. `added` are fields
/// that the entries don't have yet: list, name and value.
pub(crate) async fn replace_file(
    conn: &mut SqliteConnection,
    id: Id,
    file: &AppFile,
    bytes: &[u8],
    added: &[(String, String, Value)],
) -> Result<(), Error> {
    put_file(conn, id, file, bytes).await?;
    db(
        sqlx::query("UPDATE apps SET rules = ?, revision = revision + 1 WHERE id = ?")
            .bind(&file.plain)
            .bind(id)
            .execute(&mut *conn)
            .await,
    )?;
    for (list, field, value) in added {
        // A new version, so every device gets the entry again.
        let version = next_version(conn, id).await?;
        // Field names are letters and digits, so they need no quotes.
        db(sqlx::query(
            "UPDATE app_entries SET item = json_insert(item, '$.' || ?, json(?)), version = ?
             WHERE app_id = ? AND list = ?",
        )
        .bind(field)
        .bind(value.to_string())
        .bind(version)
        .bind(id)
        .bind(list)
        .execute(&mut *conn)
        .await)?;
        db(sqlx::query(
            "UPDATE app_entries SET size = length(CAST(item AS BLOB))
             WHERE app_id = ? AND list = ?",
        )
        .bind(id)
        .bind(list)
        .execute(&mut *conn)
        .await)?;
    }
    Ok(())
}

/// How large what the app keeps would be with `added` in every entry.
pub(crate) async fn size_with(
    conn: &mut SqliteConnection,
    id: Id,
    added: &[(String, String, Value)],
) -> Result<i64, Error> {
    let lists: Vec<(String, i64, i64)> = db(sqlx::query_as(
        "SELECT list, COUNT(*), SUM(size) FROM app_entries WHERE app_id = ? GROUP BY list",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await)?;
    Ok(lists.iter().fold(0, |all, (list, entries, size)| {
        let more = added
            .iter()
            .filter(|(of, ..)| of == list)
            // The quotes, the colon and the comma.
            .map(|(_, field, value)| field.len() + value.to_string().len() + 4)
            .sum::<usize>();
        let more = i64::try_from(more).unwrap_or(i64::MAX);
        all.saturating_add(*size)
            .saturating_add(entries.saturating_mul(more))
    }))
}

/// The file as it was uploaded, and its hash.
pub(crate) async fn file(
    conn: &mut SqliteConnection,
    id: Id,
) -> Result<Option<(Vec<u8>, Vec<u8>)>, Error> {
    db(
        sqlx::query_as("SELECT hash, file FROM app_files WHERE app_id = ?")
            .bind(id)
            .fetch_optional(&mut *conn)
            .await,
    )
}

/// Every app that is installed or still kept, the oldest first.
pub(crate) async fn all(conn: &mut SqliteConnection) -> Result<Vec<AppInfo>, Error> {
    let mut apps: Vec<AppInfo> = db(sqlx::query_as(
        "SELECT id, everyone, installed_by, installed_at, revision, removed_at, author_key,
                name_id, name, app_files.version, author, places, hash, size,
                (SELECT id FROM channels WHERE id = post_channel AND deleted_at IS NULL)
                AS post_channel
         FROM apps JOIN app_files ON app_id = id ORDER BY installed_at, id",
    )
    .fetch_all(&mut *conn)
    .await)?;
    let roles: Vec<(Id, Id)> = db(sqlx::query_as(
        "SELECT app_id, role_id FROM app_roles ORDER BY app_id, role_id",
    )
    .fetch_all(&mut *conn)
    .await)?;
    for app in &mut apps {
        app.only_for = (!app.everyone).then(|| {
            roles
                .iter()
                .filter(|(id, _)| *id == app.id)
                .map(|(_, role)| *role)
                .collect()
        });
    }
    Ok(apps)
}

/// An installed app with a channel for its posts.
#[derive(Debug, Clone, Copy, sqlx::FromRow)]
pub(crate) struct Posting {
    pub app: Id,
    pub channel: Id,
    /// A round that closed before this gets no post.
    pub since: i64,
}

pub(crate) async fn posting(conn: &mut SqliteConnection) -> Result<Vec<Posting>, Error> {
    db(sqlx::query_as(
        "SELECT id AS app, post_channel AS channel, posts_since AS since FROM apps
         WHERE post_channel IS NOT NULL AND removed_at IS NULL",
    )
    .fetch_all(&mut *conn)
    .await)
}

/// Saves where an app posts, from now on.
pub(crate) async fn set_post_channel(
    conn: &mut SqliteConnection,
    id: Id,
    channel: Option<Id>,
    now: i64,
) -> Result<(), Error> {
    db(
        sqlx::query("UPDATE apps SET post_channel = ?, posts_since = ? WHERE id = ?")
            .bind(channel)
            .bind(now)
            .bind(id)
            .execute(&mut *conn)
            .await,
    )?;
    Ok(())
}

/// Whether a round has had its post.
pub(crate) async fn has_posted(
    conn: &mut SqliteConnection,
    id: Id,
    round: &str,
) -> Result<bool, Error> {
    db(
        sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM app_posts WHERE app_id = ? AND round = ?)",
        )
        .bind(id)
        .bind(round)
        .fetch_one(&mut *conn)
        .await,
    )
}

pub(crate) async fn set_posted(
    conn: &mut SqliteConnection,
    id: Id,
    round: &str,
) -> Result<(), Error> {
    db(
        sqlx::query("INSERT INTO app_posts (app_id, round) VALUES (?, ?)")
            .bind(id)
            .bind(round)
            .execute(&mut *conn)
            .await,
    )?;
    Ok(())
}

/// Marks an app as removed, or brings it back with `None`.
pub(crate) async fn set_removed(
    conn: &mut SqliteConnection,
    id: Id,
    at: Option<i64>,
) -> Result<(), Error> {
    db(
        sqlx::query("UPDATE apps SET removed_at = ?, revision = revision + 1 WHERE id = ?")
            .bind(at)
            .bind(id)
            .execute(&mut *conn)
            .await,
    )?;
    Ok(())
}

/// Saves who may use an app, in place of who could.
pub(crate) async fn set_access(
    conn: &mut SqliteConnection,
    id: Id,
    only_for: Option<&[Id]>,
) -> Result<(), Error> {
    db(
        sqlx::query("UPDATE apps SET everyone = ?, revision = revision + 1 WHERE id = ?")
            .bind(only_for.is_none())
            .bind(id)
            .execute(&mut *conn)
            .await,
    )?;
    db(sqlx::query("DELETE FROM app_roles WHERE app_id = ?")
        .bind(id)
        .execute(&mut *conn)
        .await)?;
    for role in only_for.unwrap_or_default() {
        db(
            sqlx::query("INSERT OR IGNORE INTO app_roles (app_id, role_id) VALUES (?, ?)")
                .bind(id)
                .bind(role)
                .execute(&mut *conn)
                .await,
        )?;
    }
    Ok(())
}

/// Removes an app with everything it keeps, its chats too. `false` when it
/// isn't there.
pub(crate) async fn delete(conn: &mut SqliteConnection, id: Id) -> Result<bool, Error> {
    let chats: Vec<Id> = db(sqlx::query_scalar(
        "SELECT channel_id FROM app_chats WHERE app_id = ?",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await)?;
    for chat in chats {
        let now = Timestamp::now();
        channels::soft_delete(conn, chat, now).await?;
        messages::soft_delete_all(conn, chat, now).await?;
    }
    Ok(db(sqlx::query("DELETE FROM apps WHERE id = ?")
        .bind(id)
        .execute(&mut *conn)
        .await)?
    .rows_affected()
        == 1)
}

pub(crate) async fn get(conn: &mut SqliteConnection, id: Id) -> Result<Option<AppRow>, Error> {
    let row: Option<(String, bool, Option<i64>)> = db(sqlx::query_as(
        "SELECT rules, everyone, removed_at FROM apps WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&mut *conn)
    .await)?;
    let Some((rules, everyone, removed_at)) = row else {
        return Ok(None);
    };
    let only_for = if everyone {
        None
    } else {
        Some(db(sqlx::query_scalar(
            "SELECT role_id FROM app_roles WHERE app_id = ?",
        )
        .bind(id)
        .fetch_all(&mut *conn)
        .await)?)
    };
    Ok(Some(AppRow {
        rules,
        only_for,
        removed_at,
    }))
}

macro_rules! entries {
    ($rest:literal) => {
        concat!(
            "SELECT id, list, round, user_id, at, changed, version, item FROM app_entries ",
            $rest
        )
    };
}

pub(crate) async fn entry(
    conn: &mut SqliteConnection,
    app: Id,
    id: Id,
) -> Result<Option<Entry>, Error> {
    db(sqlx::query_as(entries!("WHERE app_id = ? AND id = ?"))
        .bind(app)
        .bind(id)
        .fetch_optional(&mut *conn)
        .await)
}

/// The newest entries of a place, at most `limit`.
pub(crate) async fn newest(
    conn: &mut SqliteConnection,
    place: Place<'_>,
    limit: i64,
) -> Result<Vec<Entry>, Error> {
    db(sqlx::query_as(entries!(
        "WHERE app_id = ? AND list = ? AND round = ? ORDER BY at DESC, id DESC LIMIT ?"
    ))
    .bind(place.app)
    .bind(place.list)
    .bind(place.round)
    .bind(limit)
    .fetch_all(&mut *conn)
    .await)
}

/// What one member added to a place.
pub(crate) async fn of_member(
    conn: &mut SqliteConnection,
    place: Place<'_>,
    user: Id,
) -> Result<Vec<Entry>, Error> {
    db(sqlx::query_as(entries!(
        "WHERE app_id = ? AND user_id = ? AND list = ? AND round = ?"
    ))
    .bind(place.app)
    .bind(user)
    .bind(place.list)
    .bind(place.round)
    .fetch_all(&mut *conn)
    .await)
}

/// How many entries a member has in a place.
pub(crate) async fn count_of(
    conn: &mut SqliteConnection,
    place: Place<'_>,
    user: Id,
) -> Result<i64, Error> {
    db(sqlx::query_scalar(
        "SELECT COUNT(*) FROM app_entries
         WHERE app_id = ? AND user_id = ? AND list = ? AND round = ?",
    )
    .bind(place.app)
    .bind(user)
    .bind(place.list)
    .bind(place.round)
    .fetch_one(&mut *conn)
    .await)
}

/// How many entries each member has in a place, ordered by member.
pub(crate) async fn adders(
    conn: &mut SqliteConnection,
    place: Place<'_>,
) -> Result<Vec<(Id, i64)>, Error> {
    db(sqlx::query_as(
        "SELECT user_id, COUNT(*) FROM app_entries WHERE app_id = ? AND list = ? AND round = ?
         GROUP BY user_id ORDER BY user_id",
    )
    .bind(place.app)
    .bind(place.list)
    .bind(place.round)
    .fetch_all(&mut *conn)
    .await)
}

/// Who added something from the round `first` until the one before `place`,
/// ordered by id.
pub(crate) async fn earlier_adders(
    conn: &mut SqliteConnection,
    place: Place<'_>,
    first: &str,
) -> Result<Vec<Id>, Error> {
    db(sqlx::query_scalar(
        "SELECT DISTINCT user_id FROM app_entries
         WHERE app_id = ? AND list = ? AND round >= ? AND round < ? ORDER BY user_id",
    )
    .bind(place.app)
    .bind(place.list)
    .bind(first)
    .bind(place.round)
    .fetch_all(&mut *conn)
    .await)
}

/// Bytes the app keeps, and how many of them are `user`'s.
pub(crate) async fn size(
    conn: &mut SqliteConnection,
    app: Id,
    user: Id,
) -> Result<(i64, i64), Error> {
    db(sqlx::query_as(
        "SELECT COALESCE(SUM(size), 0), COALESCE(SUM(size) FILTER (WHERE user_id = ?), 0)
         FROM app_entries WHERE app_id = ?",
    )
    .bind(user)
    .bind(app)
    .fetch_one(&mut *conn)
    .await)
}

async fn next_version(conn: &mut SqliteConnection, app: Id) -> Result<i64, Error> {
    db(
        sqlx::query_scalar("UPDATE apps SET version = version + 1 WHERE id = ? RETURNING version")
            .bind(app)
            .fetch_one(&mut *conn)
            .await,
    )
}

/// Saves a new entry. [`Error::Conflict`] when its id is taken.
pub(crate) async fn add(
    conn: &mut SqliteConnection,
    place: Place<'_>,
    id: Id,
    user: Id,
    at: i64,
    item: &str,
) -> Result<(), Error> {
    let version = next_version(conn, place.app).await?;
    db(sqlx::query(
        "INSERT INTO app_entries (app_id, id, list, round, user_id, at, version, size, item)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(place.app)
    .bind(id)
    .bind(place.list)
    .bind(place.round)
    .bind(user)
    .bind(at)
    .bind(version)
    .bind(bytes(item))
    .bind(item)
    .execute(&mut *conn)
    .await)?;
    Ok(())
}

pub(crate) async fn update(
    conn: &mut SqliteConnection,
    app: Id,
    id: Id,
    changed: Option<i64>,
    item: &str,
) -> Result<(), Error> {
    let version = next_version(conn, app).await?;
    db(sqlx::query(
        "UPDATE app_entries SET changed = ?, version = ?, size = ?, item = ?
         WHERE app_id = ? AND id = ?",
    )
    .bind(changed)
    .bind(version)
    .bind(bytes(item))
    .bind(item)
    .bind(app)
    .bind(id)
    .execute(&mut *conn)
    .await)?;
    Ok(())
}

pub(crate) async fn remove(conn: &mut SqliteConnection, app: Id, id: Id) -> Result<(), Error> {
    db(
        sqlx::query("DELETE FROM app_entries WHERE app_id = ? AND id = ?")
            .bind(app)
            .bind(id)
            .execute(&mut *conn)
            .await,
    )?;
    Ok(())
}

/// The entries that point at `target`.
pub(crate) async fn pointing_at(
    conn: &mut SqliteConnection,
    app: Id,
    target: Id,
) -> Result<Vec<Entry>, Error> {
    db(sqlx::query_as(entries!(
        "WHERE app_id = ?1 AND id IN
         (SELECT entry_id FROM app_pointers WHERE app_id = ?1 AND target = ?2)"
    ))
    .bind(app)
    .bind(target)
    .fetch_all(&mut *conn)
    .await)
}

/// Saves what an entry points at now, in place of what it did before.
pub(crate) async fn set_pointers(
    conn: &mut SqliteConnection,
    app: Id,
    entry: Id,
    targets: &[Id],
) -> Result<(), Error> {
    db(
        sqlx::query("DELETE FROM app_pointers WHERE app_id = ? AND entry_id = ?")
            .bind(app)
            .bind(entry)
            .execute(&mut *conn)
            .await,
    )?;
    for target in targets {
        db(sqlx::query(
            "INSERT OR IGNORE INTO app_pointers (app_id, target, entry_id) VALUES (?, ?, ?)",
        )
        .bind(app)
        .bind(target)
        .bind(entry)
        .execute(&mut *conn)
        .await)?;
    }
    Ok(())
}

/// What one member keeps in all apps: app and entry.
pub(crate) async fn everything_of(
    conn: &mut SqliteConnection,
    user: Id,
) -> Result<Vec<(Id, Id)>, Error> {
    db(
        sqlx::query_as("SELECT app_id, id FROM app_entries WHERE user_id = ?")
            .bind(user)
            .fetch_all(&mut *conn)
            .await,
    )
}

fn bytes(item: &str) -> i64 {
    i64::try_from(item.len()).unwrap_or(i64::MAX)
}
