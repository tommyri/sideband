//! Immutable custom emoji bindings. A name is a lookup key only at write time.
use sqlx::SqliteConnection;
use ss_core::{
    Id,
    emoji_refs::{self, Token},
};
use std::collections::{HashMap, HashSet};

use super::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Binding {
    pub start: u32,
    pub len: u32,
    pub id: Option<Id>,
}

impl Binding {
    pub fn at(token: &Token, id: Option<Id>) -> Result<Self, Error> {
        Ok(Self {
            start: u32::try_from(token.start).map_err(|_| Error::Corrupt("emoji offset"))?,
            len: u32::try_from(token.end() - token.start)
                .map_err(|_| Error::Corrupt("emoji length"))?,
            id,
        })
    }
}

pub(crate) async fn load(
    conn: &mut SqliteConnection,
    ids: &[Id],
) -> Result<HashMap<Id, Vec<Binding>>, Error> {
    let mut out = HashMap::<Id, Vec<Binding>>::new();
    for chunk in ids.chunks(500) {
        let marks = vec!["?"; chunk.len()].join(",");
        let sql = format!(
            "SELECT message_id,start_byte,byte_len,emoji_id FROM message_emoji_refs WHERE message_id IN ({marks}) ORDER BY message_id,start_byte"
        );
        let mut query = sqlx::query_as::<_, (Id, u32, u32, Option<Id>)>(sqlx::AssertSqlSafe(sql));
        for id in chunk {
            query = query.bind(*id);
        }
        for (message, start, len, id) in query.fetch_all(&mut *conn).await? {
            out.entry(message)
                .or_default()
                .push(Binding { start, len, id });
        }
    }
    Ok(out)
}

pub(crate) async fn save(
    conn: &mut SqliteConnection,
    message: Id,
    refs: &[Binding],
) -> Result<(), Error> {
    for chunk in refs.chunks(200) {
        let mut insert = sqlx::QueryBuilder::new(
            "INSERT INTO message_emoji_refs (message_id, start_byte, byte_len, emoji_id) ",
        );
        insert.push_values(chunk, |mut row, r| {
            row.push_bind(message)
                .push_bind(r.start)
                .push_bind(r.len)
                .push_bind(r.id);
        });
        insert.build().execute(&mut *conn).await?;
    }
    Ok(())
}

pub(crate) async fn clear(conn: &mut SqliteConnection, message: Id) -> Result<(), Error> {
    sqlx::query("DELETE FROM message_emoji_refs WHERE message_id=?")
        .bind(message)
        .execute(conn)
        .await?;
    Ok(())
}

/// [`clear`] for every message in `channel`.
pub(crate) async fn clear_channel(conn: &mut SqliteConnection, channel: Id) -> Result<(), Error> {
    sqlx::query(
        "DELETE FROM message_emoji_refs
         WHERE message_id IN (SELECT id FROM messages WHERE channel_id = ?)",
    )
    .bind(channel)
    .execute(conn)
    .await?;
    Ok(())
}

fn spelling(content: &str, r: Binding) -> Option<&str> {
    content.get(r.start as usize..r.start.checked_add(r.len)? as usize)
}

/// A bot may edit just the text. With equal multiplicity, keep each
/// spelling's bindings in source order. If that spelling gained or lost
/// copies, retain it only when all possible matches agree.
fn existing(body: &str, refs: &[Binding], tokens: &[Token]) -> HashMap<usize, Option<Id>> {
    let mut old = HashMap::<String, Vec<Option<Id>>>::new();
    for r in refs {
        if let Some(raw) = spelling(body, *r).and_then(|s| s.strip_prefix(':')?.strip_suffix(':')) {
            old.entry(raw.to_ascii_lowercase()).or_default().push(r.id);
        }
    }
    let mut positions = HashMap::<&str, Vec<usize>>::new();
    for t in tokens {
        positions.entry(&t.name).or_default().push(t.start);
    }
    let mut kept = HashMap::new();
    for (name, ids) in old {
        let Some(starts) = positions.remove(name.as_str()) else {
            continue;
        };
        if starts.len() == ids.len() {
            kept.extend(starts.into_iter().zip(ids));
        } else if starts.len() < ids.len() && ids.iter().all(|id| *id == ids[0]) {
            kept.extend(starts.into_iter().map(|at| (at, ids[0])));
        } else {
            kept.extend(starts.into_iter().map(|at| (at, None)));
        }
    }
    kept
}

/// Called inside the message transaction. Invalid explicit input rolls it
/// back, including nonce and mention changes.
pub(crate) async fn resolve(
    conn: &mut SqliteConnection,
    body: &str,
    prior: Option<(Id, &str)>,
    explicit: Option<&[Binding]>,
) -> Result<Vec<Binding>, Error> {
    let tokens = emoji_refs::tokens(body);
    let (old_body, mut previous) = if let Some((message, old)) = prior {
        (
            old,
            load(conn, &[message])
                .await?
                .remove(&message)
                .unwrap_or_default(),
        )
    } else {
        ("", Vec::new())
    };
    let old = existing(old_body, &previous, &tokens);
    let names: HashSet<_> = tokens.iter().map(|t| t.name.as_str()).collect();
    let mut active = HashMap::new();
    if !names.is_empty() {
        let marks = vec!["?"; names.len()].join(",");
        let sql = format!("SELECT name,id FROM custom_emoji WHERE name IN ({marks})");
        let mut q = sqlx::query_as::<_, (String, Id)>(sqlx::AssertSqlSafe(sql));
        for name in names {
            q = q.bind(name);
        }
        active.extend(q.fetch_all(&mut *conn).await?);
    }
    let mut selections = explicit.unwrap_or_default().iter().copied().peekable();
    let mut result = Vec::new();
    for token in &tokens {
        let raw = &body[token.start..token.end()];
        let current = active.get(&token.name).copied();
        let given = selections.next_if(|r| r.start as usize == token.start);
        let id = if let Some(r) = given {
            if spelling(body, r) != Some(raw) {
                return Err(Error::Conflict);
            }
            if r.id.is_some() && r.id != current {
                // A deleted ID can only be carried over from the same
                // message, once for each previously stored occurrence.
                let pos = previous
                    .iter()
                    .position(|old| old.id == r.id && spelling(old_body, *old) == Some(raw))
                    .ok_or(Error::Conflict)?;
                previous.swap_remove(pos);
            }
            r.id
        } else if explicit.is_some() {
            None
        } else {
            old.get(&token.start).copied().unwrap_or(current)
        };
        if id.is_some() || given.is_some() || !crate::emoji::is_built_in(&token.name) {
            result.push(Binding::at(token, id)?);
        }
    }
    if selections.next().is_some() {
        return Err(Error::Conflict);
    }
    Ok(result)
}
