//! `apps`, who may use them, and the entries they keep.
//!
//! These functions don't know about secrets. Only `crate::apps` may read
//! entries, and it decides who sees one.

use sqlx::SqliteConnection;
use ss_core::Id;

use super::{Error, db};

/// An installed app.
#[derive(Debug, Clone)]
pub(crate) struct AppRow {
    pub rules: String,
    /// The roles that may use it. `None` is everyone.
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

pub(crate) async fn insert(
    conn: &mut SqliteConnection,
    id: Id,
    rules: &str,
    only_for: Option<&[Id]>,
    installed_by: Id,
    now: i64,
) -> Result<(), Error> {
    db(sqlx::query(
        "INSERT INTO apps (id, rules, everyone, installed_by, installed_at) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(id)
    .bind(rules)
    .bind(only_for.is_none())
    .bind(installed_by)
    .bind(now)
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

/// Removes an app with everything it keeps. `false` when it isn't there.
pub(crate) async fn delete(conn: &mut SqliteConnection, id: Id) -> Result<bool, Error> {
    Ok(db(sqlx::query("DELETE FROM apps WHERE id = ?")
        .bind(id)
        .execute(&mut *conn)
        .await)?
    .rows_affected()
        == 1)
}

pub(crate) async fn get(conn: &mut SqliteConnection, id: Id) -> Result<Option<AppRow>, Error> {
    let row: Option<(String, bool)> = db(sqlx::query_as(
        "SELECT rules, everyone FROM apps WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&mut *conn)
    .await)?;
    let Some((rules, everyone)) = row else {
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
    Ok(Some(AppRow { rules, only_for }))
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
