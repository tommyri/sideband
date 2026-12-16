use super::*;
use crate::db::{
    self, attachments,
    testing::{self, id},
};
use sqlx::Connection;
use ss_core::uploads::{Period, Unit};

async fn seed(conn: &mut SqliteConnection) {
    testing::user(conn, 1).await;
    testing::text_channel(conn, 2, id(1)).await;
    testing::message(conn, 3, id(2), id(1)).await;
    attachments::insert(
        conn,
        db::NewAttachment {
            id: id(4),
            uploader_id: id(1),
            message_id: Some(id(3)),
            filename: "private-filename.wav".into(),
            mime: "audio/wav".into(),
            size: 32,
            sha256: [7; 32],
            width: None,
            height: None,
            storage_path: "attachments/26/12/test".into(),
        },
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn confirmation_requires_the_same_actor_rule_scope_and_files() {
    let db = testing::pool().await;
    let mut conn = db.write().await;
    seed(&mut conn).await;
    let scoped = |server_wide| Change::Cleanup {
        rule: Rule::LargerThan {
            bytes: 1,
            server_wide,
        },
    };
    let actor = Some(id(1));
    let visible = [id(2)];
    let original = scoped(false);
    let token = review(&mut conn, &visible, actor, &original)
        .await
        .unwrap()
        .token;
    let mut tx = conn.begin().await.unwrap();
    for (scope, who, change) in [
        (&visible[..], Some(id(5)), &original),
        (&visible, actor, &scoped(true)),
        (&[], actor, &original),
    ] {
        assert!(matches!(
            apply(&mut tx, scope, who, change, &token).await,
            Err(Error::Conflict)
        ));
    }
    // Same count, same bytes, new upload. A check of just the totals would lose it.
    sqlx::query("UPDATE attachments SET id=? WHERE id=?")
        .bind(id(8))
        .bind(id(4))
        .execute(&mut *tx)
        .await
        .unwrap();
    assert!(matches!(
        apply(&mut tx, &visible, actor, &original, &token).await,
        Err(Error::Conflict)
    ));
    assert_eq!(audit_log::recent(&mut tx, 10).await.unwrap().len(), 0);
    assert!(attachments::get(&mut tx, id(8)).await.unwrap().is_some());
}

#[tokio::test]
async fn private_review_and_audit_omit_file_and_message_details() {
    let db = testing::pool().await;
    let mut conn = db.write().await;
    seed(&mut conn).await;
    let actor = Some(id(1));
    let selected = Change::Cleanup {
        rule: Rule::Selection { ids: vec![id(4)] },
    };
    assert!(matches!(
        review(&mut conn, &[], actor, &selected).await,
        Err(Error::Conflict)
    ));
    let rule = Change::Cleanup {
        rule: Rule::LargerThan {
            bytes: 1,
            server_wide: true,
        },
    };
    let preview = review(&mut conn, &[], actor, &rule).await.unwrap();
    assert_eq!(preview.usage.private_files, 1);
    let mut tx = conn.begin().await.unwrap();
    let done = apply(&mut tx, &[], actor, &rule, &preview.token)
        .await
        .unwrap();
    assert_eq!(done.messages, [id(3)]);
    tx.commit().await.unwrap();
    let audit = audit_log::recent(&mut conn, 10).await.unwrap();
    assert_eq!(audit.len(), 1);
    assert_eq!(audit[0].action, "storage.cleanup");
    assert_eq!(audit[0].actor_id, actor);
    for payload in [
        audit[0].details.clone(),
        serde_json::to_string(&preview).unwrap(),
        serde_json::to_string(&done).unwrap(),
    ] {
        assert!(!payload.contains("private-filename"));
        for n in 1..=4 {
            assert!(!payload.contains(&id(n).to_string()));
        }
    }
    let mut tx = conn.begin().await.unwrap();
    assert!(matches!(
        apply(&mut tx, &[], actor, &rule, &preview.token).await,
        Err(Error::Conflict)
    ));
    assert_eq!(audit_log::recent(&mut tx, 10).await.unwrap().len(), 1);
}

#[tokio::test]
async fn policy_preview_counts_due_files_and_rejects_a_second_save() {
    let db = testing::pool().await;
    let mut conn = db.write().await;
    seed(&mut conn).await;
    sqlx::query("UPDATE attachments SET created_at=1")
        .execute(&mut *conn)
        .await
        .unwrap();
    let change = Change::Retention {
        period: Some(Period {
            value: 2,
            unit: Unit::Weeks,
        }),
        revision: "0".into(),
    };
    let actor = Some(id(1));
    let preview = review(&mut conn, &[], actor, &change).await.unwrap();
    assert_eq!(
        (preview.usage.private_files, preview.usage.reclaimable_bytes),
        (1, 32)
    );
    let mut tx = conn.begin().await.unwrap();
    apply(&mut tx, &[], actor, &change, &preview.token)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let audit = audit_log::recent(&mut conn, 1).await.unwrap();
    assert_eq!(audit[0].action, "storage.retention");
    let policy = retention::policy(&mut conn).await.unwrap();
    assert_eq!(policy.revision, audit[0].id.to_string());
    assert!(matches!(
        review(&mut conn, &[], actor, &change).await,
        Err(Error::Conflict)
    ));
}

#[tokio::test]
async fn cleanup_across_batches_retires_each_id_and_queues_one_shared_blob() {
    let db = testing::pool().await;
    let mut writer = db.write().await;
    seed(&mut writer).await;
    // Fill one page plus the original. All rows share the same bytes.
    sqlx::query(
        "WITH RECURSIVE rows(n) AS (
             SELECT 1 UNION ALL SELECT n+1 FROM rows WHERE n < ?
         )
         INSERT INTO attachments (id, uploader_id, message_id, filename, mime, size, sha256, storage_path, created_at)
         SELECT randomblob(16), uploader_id, message_id, filename, mime, size, sha256, storage_path, created_at
         FROM attachments CROSS JOIN rows WHERE id = ?"
    ).bind(BATCH).bind(id(4)).execute(&mut *writer).await.unwrap();
    let change = Change::Cleanup {
        rule: Rule::Channel { channel_id: id(2) },
    };
    let scope = [id(2)];
    let preview = review(&mut writer, &scope, None, &change).await.unwrap();
    assert_eq!(preview.usage.files, i64::from(BATCH) + 1);
    assert_eq!(preview.usage.reclaimable_bytes, 32);
    let mut tx = writer.begin().await.unwrap();
    let result = apply(&mut tx, &scope, None, &change, &preview.token)
        .await
        .unwrap();
    assert_eq!(result.messages, [id(3)]);
    assert_eq!(
        inventory::usage(&mut tx, &scope, None).await.unwrap().files,
        0
    );
    let pending: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM pending_attachment_unlinks")
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    assert_eq!(pending, 1);
    tx.rollback().await.unwrap();
    assert_eq!(
        inventory::usage(&mut writer, &scope, None).await.unwrap(),
        preview.usage
    );
}
