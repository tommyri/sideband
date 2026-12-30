//! Inventory of live message uploads. Private uploads contribute to aggregate
//! usage and, on explicit request, server-wide date and size rules only.

use crate::db::{Error, db, settings};
use sqlx::{QueryBuilder, Sqlite, SqliteConnection};
use ss_core::Id;
pub use ss_core::uploads::{Bucket, File, Group, Rule, Sort, Usage};
use std::fmt::Write;

/// Append the shared FROM and WHERE for retention, previews, and removals.
/// Callers can further constrain attachments (a), messages (m) or channels (c).
/// Protected rows are excluded even if a message also references them.
pub async fn eligible(
    conn: &mut SqliteConnection,
    query: &mut QueryBuilder<Sqlite>,
) -> Result<(), Error> {
    query.push(
        " FROM attachments a JOIN messages m ON m.id = a.message_id
          JOIN channels c ON c.id = m.channel_id
          WHERE a.message_id IS NOT NULL AND m.deleted_at IS NULL
          AND a.id NOT IN (SELECT avatar_attachment_id FROM users WHERE avatar_attachment_id IS NOT NULL)
          AND a.id NOT IN (SELECT attachment_id FROM custom_emoji)",
    );
    for key in [settings::ICON, settings::WELCOME_COVER] {
        query
            .push(" AND a.id IS NOT ")
            .push_bind(settings::image_id(conn, key).await?);
    }
    Ok(())
}

// Match db::search's JSON binding to avoid SQLite's parameter limit.
fn id_list(ids: &[Id]) -> String {
    let mut json = String::from("[");
    for id in ids {
        if json.len() > 1 {
            json.push(',');
        }
        json.push('"');
        for byte in id.as_bytes() {
            write!(json, "{byte:02X}").expect("write to String");
        }
        json.push('"');
    }
    json.push(']');
    json
}

// Never include DMs, even if the manager is a participant. An empty list
// deliberately yields no visible rows.
fn query(visible: &[Id]) -> QueryBuilder<Sqlite> {
    let mut q = QueryBuilder::new(
        "WITH visible AS (SELECT id FROM channels WHERE deleted_at IS NULL
          AND kind NOT IN (3, 4, 5) AND id IN (SELECT unhex(value) FROM json_each(",
    );
    q.push_bind(id_list(visible)).push("))) ");
    q
}

fn constrain(q: &mut QueryBuilder<Sqlite>, rule: &Rule) {
    if !matches!(
        rule,
        Rule::OlderThan {
            server_wide: true,
            ..
        } | Rule::LargerThan {
            server_wide: true,
            ..
        }
    ) {
        q.push(" AND m.channel_id IN visible");
    }
    match rule {
        Rule::Selection { ids } => q
            .push(" AND a.id IN (SELECT unhex(value) FROM json_each(")
            .push_bind(id_list(ids))
            .push("))"),
        Rule::OlderThan { before_ms, .. } => q.push(" AND a.created_at < ").push_bind(*before_ms),
        Rule::LargerThan { bytes, .. } => q.push(" AND a.size > ").push_bind(*bytes),
        Rule::Channel { channel_id } => q.push(" AND m.channel_id = ").push_bind(*channel_id),
        Rule::Member { member_id } => q.push(" AND a.uploader_id = ").push_bind(*member_id),
    };
}

/// One aggregate result, regardless of how many uploads match. Count references
/// across the whole attachment table, including protected and unlinked assets.
pub async fn usage(
    conn: &mut SqliteConnection,
    visible: &[Id],
    rule: Option<&Rule>,
) -> Result<Usage, Error> {
    let mut q = query(visible);
    q.push(
        ", selected AS (
          SELECT a.storage_path, COUNT(*) AS files, SUM(a.size) AS bytes, MAX(a.size) AS stored,
            COUNT(*) FILTER (WHERE m.channel_id NOT IN visible) AS private_files,
            SUM(a.size) FILTER (WHERE m.channel_id NOT IN visible) AS private_bytes",
    );
    eligible(conn, &mut q).await?;
    if let Some(rule) = rule {
        constrain(&mut q, rule);
    }
    q.push(
        " GROUP BY a.storage_path)
          SELECT COALESCE(SUM(files), 0) AS files, COALESCE(SUM(bytes), 0) AS bytes,
            COALESCE(SUM(stored), 0) AS stored_bytes,
            COALESCE(SUM(stored) FILTER (WHERE files =
              (SELECT COUNT(*) FROM attachments WHERE storage_path = selected.storage_path)), 0)
              AS reclaimable_bytes,
            COALESCE(SUM(private_files), 0) AS private_files,
            COALESCE(SUM(private_bytes), 0) AS private_bytes
          FROM selected",
    );
    db(q.build_query_as().fetch_one(conn).await)
}

/// Internal, ordered cleanup batches for digesting and retiring the same set.
/// Never expose these IDs to the caller of a server-wide rule.
pub async fn matching_ids(
    conn: &mut SqliteConnection,
    visible: &[Id],
    rule: &Rule,
    after: Option<Id>,
    limit: u32,
) -> Result<Vec<Id>, Error> {
    let mut q = query(visible);
    q.push("SELECT a.id");
    eligible(conn, &mut q).await?;
    constrain(&mut q, rule);
    if let Some(id) = after {
        q.push(" AND a.id > ").push_bind(id);
    }
    q.push(" ORDER BY a.id LIMIT ").push_bind(limit);
    db(q.build_query_scalar().fetch_all(conn).await)
}

/// Page visible uploads. Apply visibility before ordering and pagination.
pub async fn files(
    conn: &mut SqliteConnection,
    visible: &[Id],
    sort: Sort,
    offset: u32,
    limit: u32,
) -> Result<Vec<File>, Error> {
    let mut q = query(visible);
    q.push(
        "SELECT a.id, a.filename, a.size, a.created_at AS created_at_ms,
           c.id AS channel_id, c.name AS channel_name, a.uploader_id AS member_id,
           (SELECT display_name FROM users WHERE id = a.uploader_id) AS member_name",
    );
    eligible(conn, &mut q).await?;
    q.push(" AND m.channel_id IN visible ORDER BY ")
        .push(match sort {
            Sort::Largest => "a.size DESC, a.id DESC",
            Sort::Oldest => "a.created_at, a.id",
        })
        .push(" LIMIT ")
        .push_bind(limit.min(100))
        .push(" OFFSET ")
        .push_bind(offset);
    db(q.build_query_as().fetch_all(conn).await)
}

/// Page groups by upload volume, largest first. Every row in every group is visible.
pub async fn breakdown(
    conn: &mut SqliteConnection,
    visible: &[Id],
    group: Group,
    offset: u32,
    limit: u32,
) -> Result<Vec<Bucket>, Error> {
    let mut q = query(visible);
    let (id, name) = match group {
        Group::Channel => ("c.id", "c.name"),
        Group::Member => (
            "a.uploader_id",
            "(SELECT display_name FROM users WHERE id = a.uploader_id)",
        ),
    };
    q.push("SELECT ")
        .push(id)
        .push(" AS id, ")
        .push(name)
        .push(" AS name, COUNT(*) AS files, SUM(a.size) AS bytes");
    eligible(conn, &mut q).await?;
    q.push(" AND m.channel_id IN visible GROUP BY ")
        .push(id)
        .push(" ORDER BY bytes DESC, ")
        .push(id)
        .push(" LIMIT ")
        .push_bind(limit.min(100))
        .push(" OFFSET ")
        .push_bind(offset);
    db(q.build_query_as().fetch_all(conn).await)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{
        custom_emoji, messages,
        testing::{self, id},
        users,
    };
    use ss_core::Timestamp;

    // Use deterministic upload times (the attachment number in ms) and blob
    // paths to exercise strict date rules and deduplication independently.
    async fn upload(
        conn: &mut SqliteConnection,
        n: u8,
        member: u8,
        message: Option<u8>,
        path: &str,
        size: i64,
    ) {
        sqlx::query(
            "INSERT INTO attachments
             (id, uploader_id, message_id, filename, mime, size, sha256, width, height, storage_path, created_at)
             VALUES (?, ?, ?, ?, 'image/png', ?, zeroblob(32), 1, 1, ?, ?)",
        )
        .bind(id(n))
        .bind(id(member))
        .bind(message.map(id))
        .bind(format!("{n}.png"))
        .bind(size)
        .bind(path)
        .bind(i64::from(n))
        .execute(conn)
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn only_live_uploads_count_and_shared_blobs_are_reclaimed_once() {
        let pool = testing::pool().await;
        let conn = &mut *pool.write().await;
        testing::user(conn, 1).await;
        testing::text_channel(conn, 2, id(1)).await;
        testing::message(conn, 3, id(2), id(1)).await;
        testing::message(conn, 4, id(2), id(1)).await;
        upload(conn, 5, 1, Some(4), "deleted", 20).await;
        messages::soft_delete(conn, id(4), Timestamp::now())
            .await
            .unwrap();
        upload(conn, 6, 1, None, "pending", 20).await;
        for (n, path) in [(7, "avatar"), (8, "icon"), (9, "cover"), (10, "emoji")] {
            upload(conn, n, 1, Some(3), path, 20).await;
        }
        users::set_profile(
            conn,
            id(1),
            users::UserProfile {
                display_name: "User 1".into(),
                avatar_attachment_id: Some(id(7)),
            },
        )
        .await
        .unwrap();
        settings::set(conn, settings::ICON, &id(8).to_string())
            .await
            .unwrap();
        settings::set(conn, settings::WELCOME_COVER, &id(9).to_string())
            .await
            .unwrap();
        custom_emoji::insert(
            conn,
            custom_emoji::NewEmoji {
                id: id(11),
                attachment_id: id(10),
                name: "sun".into(),
                created_by: id(1),
                animated: false,
            },
        )
        .await
        .unwrap();
        assert_eq!(usage(conn, &[id(2)], None).await.unwrap(), Usage::default());

        upload(conn, 12, 1, Some(3), "cover", 20).await;
        upload(conn, 13, 1, Some(3), "duplicate", 15).await;
        upload(conn, 14, 1, Some(3), "duplicate", 15).await;
        let visible = &[id(2)];
        assert_eq!(
            usage(conn, visible, None).await.unwrap(),
            Usage {
                files: 3,
                bytes: 50,
                stored_bytes: 35,
                reclaimable_bytes: 15,
                private_files: 0,
                private_bytes: 0,
            }
        );
        let rule = Rule::Selection {
            ids: vec![id(8), id(13), id(13)],
        };
        let single = usage(conn, visible, Some(&rule)).await.unwrap();
        assert_eq!(
            (single.files, single.bytes, single.reclaimable_bytes),
            (1, 15, 0)
        );
        let oldest = files(conn, visible, Sort::Oldest, 0, 10).await.unwrap();
        assert_eq!(
            oldest.iter().map(|file| file.id).collect::<Vec<_>>(),
            [id(12), id(13), id(14)]
        );
        let second = files(conn, visible, Sort::Largest, 1, 1).await.unwrap();
        assert_eq!(second[0].id, id(14));
    }

    async fn private_uploads(conn: &mut SqliteConnection) -> [Id; 3] {
        testing::user(conn, 1).await;
        testing::user(conn, 2).await;
        for n in 3..=6 {
            testing::text_channel(conn, n, id(1)).await;
            testing::message(conn, n + 10, id(n), id(1)).await;
        }
        for (n, kind) in [
            (5, ss_core::ChannelKind::Dm),
            (6, ss_core::ChannelKind::GroupDm),
        ] {
            sqlx::query("UPDATE channels SET kind = ? WHERE id = ?")
                .bind(kind.as_i64())
                .bind(id(n))
                .execute(&mut *conn)
                .await
                .unwrap();
        }
        upload(conn, 20, 1, Some(13), "visible", 8).await;
        upload(conn, 21, 1, Some(14), "hidden", 32).await;
        upload(conn, 22, 2, Some(15), "dm", 64).await;
        upload(conn, 23, 1, Some(16), "group", 128).await;
        // Even granting the caller access to both DMs cannot expose them here.
        [id(3), id(5), id(6)]
    }

    #[tokio::test]
    async fn private_rows_only_contribute_to_aggregate_usage() {
        let pool = testing::pool().await;
        let conn = &mut *pool.write().await;
        let visible = &private_uploads(conn).await;
        let totals = usage(conn, visible, None).await.unwrap();
        assert_eq!(
            (
                totals.files,
                totals.bytes,
                totals.private_files,
                totals.private_bytes
            ),
            (4, 232, 3, 224)
        );
        let largest = files(conn, visible, Sort::Largest, 0, 1).await.unwrap();
        assert_eq!(largest[0].id, id(20));
        assert!(
            files(conn, &[], Sort::Oldest, 0, 100)
                .await
                .unwrap()
                .is_empty()
        );
        for (group, expected) in [(Group::Channel, 3), (Group::Member, 1)] {
            let list = breakdown(conn, visible, group, 0, 10).await.unwrap();
            assert_eq!(list.len(), 1);
            assert_eq!(
                (list[0].id, list[0].bytes, list[0].files),
                (id(expected), 8, 1)
            );
        }
    }

    #[tokio::test]
    async fn only_explicit_server_wide_date_and_size_rules_include_private_uploads() {
        let pool = testing::pool().await;
        let conn = &mut *pool.write().await;
        let visible = &private_uploads(conn).await;
        for rule in [
            Rule::Member { member_id: id(1) },
            Rule::Channel { channel_id: id(3) },
            Rule::Selection {
                ids: vec![id(20), id(21), id(22), id(23)],
            },
            Rule::LargerThan {
                bytes: 7,
                server_wide: false,
            },
            Rule::OlderThan {
                before_ms: 24,
                server_wide: false,
            },
        ] {
            assert_eq!(
                matching_ids(conn, visible, &rule, None, 10).await.unwrap(),
                [id(20)]
            );
            assert_eq!(usage(conn, visible, Some(&rule)).await.unwrap().bytes, 8);
        }
        let hidden = Rule::Channel { channel_id: id(4) };
        assert_eq!(
            usage(conn, visible, Some(&hidden)).await.unwrap(),
            Usage::default()
        );
        let age = Rule::OlderThan {
            before_ms: 22,
            server_wide: true,
        };
        assert_eq!(
            matching_ids(conn, visible, &age, None, 10).await.unwrap(),
            [id(20), id(21)]
        );
        let size = Rule::LargerThan {
            bytes: 32,
            server_wide: true,
        };
        assert_eq!(
            matching_ids(conn, visible, &size, None, 1).await.unwrap(),
            [id(22)]
        );
        assert_eq!(
            matching_ids(conn, visible, &size, Some(id(22)), 10)
                .await
                .unwrap(),
            [id(23)]
        );
        let review = usage(conn, visible, Some(&size)).await.unwrap();
        assert_eq!(
            (review.bytes, review.private_bytes, review.files),
            (192, 192, 2)
        );
    }

    #[test]
    fn extra_scope_is_rejected_for_an_explicit_selection() {
        assert!(
            serde_json::from_str::<Rule>(r#"{"kind":"selection","ids":[],"serverWide":true}"#)
                .is_err()
        );
    }
}
