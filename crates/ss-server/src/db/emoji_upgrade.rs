//! One offline conversion under the SQLite writer. The same walk is available
//! on an unmodified 0018 database in a read-only snapshot.
use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};
use ss_core::{Id, emoji::normalize_name, emoji_refs::tokens, reaction::CustomKey};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

use super::{
    Error,
    emoji_refs::{self, Binding},
    settings,
};

const MARKER: &str = "migration.emoji_ids";

#[derive(Default, Debug, serde::Serialize)]
struct Counts {
    active: usize,
    retired: usize,
    uncertain: usize,
    outside_lifetime: usize,
    // Breakdown of uncertain occurrences.
    inconsistent_history: usize,
    boundary_or_edit: usize,
    reversed_clock: usize,
}

/// Aggregate preflight statistics. Contains no message text or member information.
#[derive(Default, Debug, serde::Serialize)]
pub struct Report {
    already_migrated: bool,
    messages: Counts,
    reactions: Counts,
    split_groups: usize,
    most_groups: usize,
    above_configured_limit: usize,
    above_previous_ceiling: usize,
    invalid_audit_entries: usize,
    conflicting_names: usize,
    largest_summary_bytes: usize,
}

struct Life {
    id: Id,
    start: i64,
    end: Option<i64>,
}

#[derive(Default)]
struct Timeline {
    lives: HashMap<String, Vec<Life>>,
    invalid: HashSet<String>,
}

impl Timeline {
    async fn read(conn: &mut SqliteConnection, report: &mut Report) -> Result<Self, Error> {
        let mut timeline = Self::default();
        let mut open = HashMap::<Id, (String, i64)>::new();
        let mut seen = HashMap::<Id, String>::new();
        // rowid reflects insertion order even when timestamps tie or regress.
        let rows = sqlx::query_as::<_, (String, Option<Id>, String, i64)>(
            "SELECT action, target_id, details, created_at FROM audit_log
             WHERE target_kind = 'emoji' AND action IN ('emoji.create', 'emoji.delete')
             ORDER BY rowid",
        )
        .fetch_all(&mut *conn)
        .await?;
        for (action, target, details, t) in rows {
            let parsed = serde_json::from_str::<serde_json::Value>(&details).ok();
            let name = parsed
                .as_ref()
                .and_then(|d| d.get("name")?.as_str())
                .and_then(|s| normalize_name(s).ok());
            let (Some(id), Some(name)) = (target, name.clone()) else {
                report.invalid_audit_entries += 1;
                if let Some(n) = name {
                    timeline.invalid.insert(n);
                }
                if let Some(n) = target.and_then(|id| seen.get(&id)) {
                    timeline.invalid.insert(n.clone());
                }
                continue;
            };
            if action == "emoji.create" {
                if let Some(prior) = seen.insert(id, name.clone()) {
                    timeline.invalid.extend([prior, name.clone()]);
                }
                open.insert(id, (name, t));
            } else if let Some((prior, start)) = open.remove(&id) {
                if prior != name || start > t {
                    timeline.invalid.extend([prior, name]);
                } else {
                    timeline.lives.entry(name).or_default().push(Life {
                        id,
                        start,
                        end: Some(t),
                    });
                }
            } else {
                timeline.invalid.insert(name);
            }
        }
        let active =
            sqlx::query_as::<_, (Id, String, i64)>("SELECT id,name,created_at FROM custom_emoji")
                .fetch_all(conn)
                .await?;
        for (id, name, created) in active {
            if let Some((prior, start)) = open.remove(&id) {
                if name == prior && created <= start {
                    timeline.lives.entry(name).or_default().push(Life {
                        id,
                        start,
                        end: None,
                    });
                    continue;
                }
                timeline.invalid.insert(prior);
            }
            timeline.invalid.insert(name);
        }
        timeline
            .invalid
            .extend(open.into_values().map(|(name, _)| name));
        for (name, periods) in &timeline.lives {
            if periods
                .windows(2)
                .any(|w| w[0].end.is_none_or(|end| end > w[1].start))
            {
                timeline.invalid.insert(name.clone());
            }
        }
        report.conflicting_names = timeline.invalid.len();
        Ok(timeline)
    }

    fn resolve(&self, name: &str, start: i64, end: i64, counts: &mut Counts) -> Option<Id> {
        if !self.invalid.contains(name) && start <= end {
            let periods = self.lives.get(name).map_or(&[][..], Vec::as_slice);
            let i = periods.partition_point(|life| life.start < start);
            if let Some(life) = i.checked_sub(1).and_then(|n| periods.get(n))
                && life.end.is_none_or(|stop| end < stop)
            {
                if life.end.is_none() {
                    counts.active += 1;
                } else {
                    counts.retired += 1;
                }
                return Some(life.id);
            }
            if !periods
                .iter()
                .any(|life| life.start <= end && life.end.is_none_or(|t| start <= t))
            {
                counts.outside_lifetime += 1;
                return None;
            }
            counts.boundary_or_edit += 1;
        } else if start > end {
            counts.reversed_clock += 1;
        } else {
            counts.inconsistent_history += 1;
        }
        counts.uncertain += 1;
        None
    }
}

async fn bodies(
    conn: &mut SqliteConnection,
    history: &Timeline,
    report: &mut Report,
    write: bool,
) -> Result<(), Error> {
    let mut cursor = None::<Id>;
    loop {
        let rows = sqlx::query_as::<_, (Id, String, i64, i64)>(
            "SELECT id, content, created_at, coalesce(edited_at, created_at)
             FROM messages WHERE id > coalesce(?, x'') AND deleted_at IS NULL
               AND instr(content, ':') > 0 ORDER BY id LIMIT 256",
        )
        .bind(cursor)
        .fetch_all(&mut *conn)
        .await?;
        if rows.is_empty() {
            break;
        }
        for (message, body, start, end) in rows {
            cursor = Some(message);
            let mut refs = Vec::new();
            for token in tokens(&body) {
                if crate::emoji::is_built_in(&token.name)
                    && !history.lives.contains_key(&token.name)
                    && !history.invalid.contains(&token.name)
                {
                    continue;
                }
                let id = history.resolve(&token.name, start, end, &mut report.messages);
                refs.push(Binding::at(&token, id)?);
            }
            if write {
                emoji_refs::save(conn, message, &refs).await?;
            }
        }
    }
    Ok(())
}

async fn groups(
    conn: &mut SqliteConnection,
    history: &Timeline,
    report: &mut Report,
    write: bool,
) -> Result<(), Error> {
    let limit = settings::get(conn, crate::reactions::MAX_EMOJI_KEY)
        .await?
        .and_then(|s| s.value.parse().ok())
        .unwrap_or(50);
    let mut after: Option<Id> = None;
    loop {
        // Page by message ID only. Rewriting a key cannot move a row
        // across the cursor. All users of a name share one uncertain group.
        let ids = sqlx::query_scalar::<_, Id>(
            "SELECT DISTINCT message_id FROM message_reactions
             WHERE message_id > coalesce(?, x'') ORDER BY message_id LIMIT 128",
        )
        .bind(after)
        .fetch_all(&mut *conn)
        .await?;
        if ids.is_empty() {
            break;
        }
        for message in ids {
            after = Some(message);
            let rows = sqlx::query_as::<_, (Id, String, i64)>(
                "SELECT user_id, emoji, created_at FROM message_reactions
                 WHERE message_id = ? ORDER BY user_id, emoji",
            )
            .bind(message)
            .fetch_all(&mut *conn)
            .await?;
            let mut distinct = HashMap::<String, (Option<&str>, u32)>::new();
            let mut by_name = HashMap::<&str, HashSet<CustomKey>>::new();
            let mut legacy = HashMap::new();
            for (user, key, time) in &rows {
                let Some(name) = key.strip_prefix(':').and_then(|s| s.strip_suffix(':')) else {
                    distinct.entry(key.clone()).or_default().1 += 1;
                    continue;
                };
                let id = history.resolve(name, *time, *time, &mut report.reactions);
                let new = CustomKey {
                    id: id.unwrap_or_else(|| *legacy.entry(name).or_insert_with(Id::generate)),
                    legacy: id.is_none(),
                };
                distinct.entry(new.to_string()).or_insert((Some(name), 0)).1 += 1;
                by_name.entry(name).or_default().insert(new);
                if write {
                    let changed = sqlx::query(
                        "UPDATE message_reactions SET emoji = ?, custom_name = ?
                         WHERE message_id = ? AND user_id = ? AND emoji = ?",
                    )
                    .bind(new.to_string())
                    .bind(name)
                    .bind(message)
                    .bind(user)
                    .bind(key)
                    .execute(&mut *conn)
                    .await?;
                    if changed.rows_affected() != 1 {
                        return Err(Error::Corrupt("reaction migration conflict"));
                    }
                }
            }
            if write {
                let check = sqlx::query_as::<_, (Id, String, i64)>(
                    "SELECT user_id, coalesce(':' || custom_name || ':', emoji) AS original, created_at
                     FROM message_reactions WHERE message_id = ? ORDER BY user_id, original",
                )
                .bind(message)
                .fetch_all(&mut *conn)
                .await?;
                if check != rows {
                    return Err(Error::Corrupt("reaction migration changed attribution"));
                }
            }
            // Size the unpaged JSON with every viewer flag present. The
            // actual response pages these groups at the old hard ceiling.
            let summaries: Vec<_> = distinct
                .iter()
                .map(|(key, &(name, count))| ss_proto::v1::ReactionSummary {
                    emoji: Some(crate::reactions::wire_stored(key, name)),
                    count,
                    me: true,
                })
                .collect();
            let bytes = crate::http::messages::reactions_json(&summaries)
                .to_string()
                .len();
            report.largest_summary_bytes = report.largest_summary_bytes.max(bytes);
            report.split_groups += by_name.values().filter(|s| s.len() > 1).count();
            report.most_groups = report.most_groups.max(distinct.len());
            report.above_configured_limit += usize::from(distinct.len() > limit);
            report.above_previous_ceiling += usize::from(distinct.len() > 100);
        }
    }
    Ok(())
}

async fn walk(conn: &mut SqliteConnection, write: bool) -> Result<Report, Error> {
    let mut report = Report::default();
    if settings::get(conn, MARKER)
        .await?
        .is_some_and(|s| s.value == "done")
    {
        report.already_migrated = true;
        return Ok(report);
    }
    let history = Timeline::read(conn, &mut report).await?;
    bodies(conn, &history, &mut report, write).await?;
    groups(conn, &history, &mut report, write).await?;
    Ok(report)
}

/// Preview on a pre-upgrade database without running SQLx migrations.
pub async fn preview(path: &Path) -> Result<Report, Error> {
    let mut conn =
        SqliteConnection::connect_with(&SqliteConnectOptions::new().filename(path).read_only(true))
            .await?;
    let mut tx = conn.begin().await?;
    let report = walk(&mut tx, false).await?;
    tx.rollback().await?;
    Ok(report)
}

pub(super) async fn complete(conn: &mut SqliteConnection) -> Result<(), Error> {
    let mut tx = conn.begin_with("BEGIN IMMEDIATE").await?;
    let report = walk(&mut tx, true).await?;
    if !report.already_migrated {
        settings::set(&mut tx, MARKER, "done").await?;
    }
    tx.commit().await?;
    if !report.already_migrated {
        tracing::info!(?report, "converted custom emoji references");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{
        self,
        testing::{self, id},
    };

    async fn fixture(path: &Path) -> SqliteConnection {
        let mut c = SqliteConnection::connect_with(&db::options(path, true))
            .await
            .unwrap();
        db::migrator().run_to(18, &mut c).await.unwrap();
        for n in 1..=5 {
            // Seed the v18 schema before username keys were added.
            sqlx::query(
                "INSERT INTO users(id, username, display_name, kind, created_at)
                 VALUES(?, ?, ?, 0, 0)",
            )
            .bind(id(n))
            .bind(format!("user{n}"))
            .bind(format!("User {n}"))
            .execute(&mut c)
            .await
            .unwrap();
        }
        let _ = testing::legacy_text_channel(&mut c, 10, id(1)).await;
        sqlx::query(
            "INSERT INTO attachments(id, uploader_id, filename, mime, size, sha256,
                                     storage_path, created_at)
             VALUES (?,?,'a.png','image/png',100,zeroblob(32),'a',300)",
        )
        .bind(id(40))
        .bind(id(1))
        .execute(&mut c)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO custom_emoji(id,name,attachment_id,created_by,created_at)
             VALUES (?,'partyparrot',?,?,300)",
        )
        .bind(id(22))
        .bind(id(40))
        .bind(id(1))
        .execute(&mut c)
        .await
        .unwrap();
        for (n, action, target, time) in [
            (31, "emoji.create", 21, 100),
            (32, "emoji.delete", 21, 200),
            (33, "emoji.create", 22, 300),
        ] {
            sqlx::query(
                "INSERT INTO audit_log(id,action,target_kind,target_id,details,created_at)
                 VALUES (?,?,'emoji',?,?,?)",
            )
            .bind(id(n))
            .bind(action)
            .bind(id(target))
            .bind(r#"{"name":"partyparrot"}"#)
            .bind(time)
            .execute(&mut c)
            .await
            .unwrap();
        }
        for (n, start, end) in [
            (60, 50, None),
            (61, 150, None),
            (62, 250, None),
            (63, 350, None),
            (64, 300, None),
            (65, 150, Some(340)),
            (66, 315, Some(400)),
            (67, 120, None),
        ] {
            sqlx::query(
            "INSERT INTO messages(id,channel_id,author_id,content,created_at,edited_at,deleted_at)
                VALUES (?,?,?,'🎉 :PartyParrot: ` :partyparrot: `',?,?,?)",
        )
                .bind(id(n))
            .bind(id(10))
            .bind(id(1))
            .bind(start)
            .bind(end)
            .bind((n==67).then_some(140))
            .execute(&mut c)
            .await.unwrap();
        }
        for (user, t) in [(1, 150), (2, 320), (3, 300), (4, 399), (5, 200)] {
            sqlx::query("INSERT INTO message_reactions VALUES(?, ?, ':partyparrot:', ?)")
                .bind(id(60))
                .bind(id(user))
                .bind(t)
                .execute(&mut c)
                .await
                .unwrap();
        }
        sqlx::query("INSERT INTO message_reactions VALUES(?,?,'👍',160)")
            .bind(id(60))
            .bind(id(1))
            .execute(&mut c)
            .await
            .unwrap();
        c
    }

    #[tokio::test]
    async fn preview_then_upgrade_retains_attribution_and_is_idempotent() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("old.db");
        let mut old = fixture(&path).await;
        let before = preview(&path).await.unwrap();
        assert_eq!(before.messages.active, 2);
        assert_eq!(before.messages.retired, 1);
        assert_eq!(before.reactions.uncertain, 2);
        assert_eq!(before.split_groups, 1);
        assert_eq!(before.most_groups, 4);
        assert!(before.largest_summary_bytes > 0);
        assert_eq!(before.reactions.boundary_or_edit, 2);
        assert!(settings::get(&mut old, MARKER).await.unwrap().is_none());
        drop(old);
        let pool = db::Pool::open(&path).await.unwrap();
        let mut c = pool.write().await;
        let refs = sqlx::query_as::<_, (u32, u32, Option<Id>)>(
            "SELECT start_byte,byte_len,emoji_id FROM message_emoji_refs ORDER BY message_id",
        )
        .fetch_all(&mut *c)
        .await
        .unwrap();
        assert_eq!(
            refs,
            [
                None,
                Some(id(21)),
                None,
                Some(id(22)),
                None,
                None,
                Some(id(22))
            ]
            .map(|key| (5, 13, key))
        );
        let hits: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM message_search WHERE message_search MATCH 'partyparrot'",
        )
        .fetch_one(&mut *c)
        .await
        .unwrap();
        assert_eq!(hits, 7);
        let groups = db::reactions::summaries(&mut c, &[id(60)], id(3))
            .await
            .unwrap();
        let list = &groups[&id(60)];
        assert_eq!(list.len(), 4);
        assert_eq!(list[0].emoji, format!("c:{}", id(21)));
        assert_eq!(list[1].emoji, "👍");
        assert!(list[2].me && list[2].emoji.starts_with("l:"));
        assert_eq!(list[2].count, 2);
        assert_eq!(list[3].emoji, format!("c:{}", id(22)));
        assert_eq!(list[3].count, 2);
        complete(&mut c).await.unwrap();
        assert_eq!(
            db::reactions::summaries(&mut c, &[id(60)], id(3))
                .await
                .unwrap(),
            groups
        );
        assert!(
            db::reactions::delete(&mut c, id(60), id(3), &list[2].emoji)
                .await
                .unwrap()
        );
        assert!(preview(&path).await.unwrap().already_migrated);
        let violations = sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(&mut *c)
            .await
            .unwrap();
        assert!(violations.is_empty());
    }

    #[tokio::test]
    async fn missing_or_contradictory_history_cannot_bind_to_the_current_owner() {
        for change in [
            "DELETE FROM audit_log WHERE created_at=200",
            "DELETE FROM audit_log WHERE created_at=300",
            "UPDATE audit_log SET created_at=301 WHERE action='emoji.delete'",
            "UPDATE audit_log SET details='{}' WHERE created_at=100",
        ] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("ambiguous.db");
            let mut c = fixture(&path).await;
            sqlx::query(sqlx::AssertSqlSafe(change))
                .execute(&mut c)
                .await
                .unwrap();
            let report = preview(&path).await.unwrap();
            assert_eq!(report.conflicting_names, 1);
            assert_eq!(report.messages.inconsistent_history, 7);
            assert_eq!(report.reactions.inconsistent_history, 5);
            assert_eq!(report.most_groups, 2);
        }
    }

    #[tokio::test]
    async fn interrupted_conversion_retries_without_partially_rewritten_keys() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("interrupted.db");
        let mut c = fixture(&path).await;
        db::migrator().run(&mut c).await.unwrap();
        sqlx::query(
            "CREATE TRIGGER stop BEFORE UPDATE ON message_reactions WHEN old.created_at=320
             BEGIN SELECT RAISE(ABORT,'stop'); END",
        )
        .execute(&mut c)
        .await
        .unwrap();
        assert!(complete(&mut c).await.is_err());
        assert_eq!(
            db::reactions::count(&mut c, id(60), ":partyparrot:")
                .await
                .unwrap(),
            5
        );
        assert!(
            emoji_refs::load(&mut c, &[id(61)])
                .await
                .unwrap()
                .is_empty()
        );
        assert!(matches!(
            db::check(&path).await,
            Err(Error::PendingMigrations)
        ));
        sqlx::query("DROP TRIGGER stop")
            .execute(&mut c)
            .await
            .unwrap();
        sqlx::query("DELETE FROM audit_log WHERE action='emoji.create'")
            .execute(&mut c)
            .await
            .unwrap();
        complete(&mut c).await.unwrap();
        let list = db::reactions::summaries(&mut c, &[id(60)], id(1))
            .await
            .unwrap();
        assert_eq!(list[&id(60)][0].count, 5);
        assert!(list[&id(60)][0].emoji.starts_with("l:"));
        db::check(&path).await.unwrap();
    }
}
