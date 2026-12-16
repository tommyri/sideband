use super::*;
use crate::db::{
    self, NewAttachment, attachments,
    testing::{self, id},
};
use chrono::{TimeZone, Utc};

fn utc(y: i32, m: u32, d: u32) -> i64 {
    Utc.with_ymd_and_hms(y, m, d, 12, 13, 14)
        .unwrap()
        .timestamp_millis()
        + 234
}

#[test]
fn cutoff_keeps_utc_time_of_day_and_clamps_to_short_months() {
    let from = utc(2024, 3, 31);
    let before = |unit, value| cutoff(Period { value, unit }, from).unwrap();
    assert_eq!(before(Unit::Days, 7), utc(2024, 3, 24));
    assert_eq!(before(Unit::Weeks, 2), utc(2024, 3, 17));
    assert_eq!(before(Unit::Months, 1), utc(2024, 2, 29));
    assert_eq!(before(Unit::Months, 13), utc(2023, 2, 28));
    assert_eq!(
        cutoff(
            Period {
                value: 1,
                unit: Unit::Years
            },
            utc(2024, 2, 29)
        )
        .unwrap(),
        utc(2023, 2, 28)
    );
    for unit in [Unit::Days, Unit::Weeks, Unit::Months, Unit::Years] {
        for value in [0, u32::MAX] {
            assert!(cutoff(Period { value, unit }, from).is_err());
        }
    }
}

#[tokio::test]
async fn only_fresh_servers_are_seeded_and_explicit_forever_survives_restart() {
    let db = testing::pool().await;
    let fresh = policy(&mut *db.write().await).await.unwrap();
    assert_eq!(
        fresh.period,
        Some(Period {
            value: 7,
            unit: Unit::Days
        })
    );
    assert!(!fresh.needs_choice);
    let again = Pool::open(db.path()).await.unwrap();
    assert_eq!(policy(&mut *again.write().await).await.unwrap(), fresh);

    // Even a previously initialized server with no users or files is an upgrade.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("upgrade.db");
    let mut old = SqliteConnection::connect_with(&db::options(&path, true))
        .await
        .unwrap();
    db::migrator().run_to(19, &mut old).await.unwrap();
    old.close().await.unwrap();
    let upgraded = Pool::open(&path).await.unwrap();
    let mut writer = upgraded.write().await;
    let inherited = policy(&mut writer).await.unwrap();
    assert!(inherited.period.is_none() && inherited.needs_choice);
    let saved = set_policy(&mut writer, None, &inherited.revision, id(7))
        .await
        .unwrap();
    assert!(!saved.needs_choice);
    assert_eq!(saved.revision, id(7).to_string());
    assert!(matches!(
        set_policy(&mut writer, fresh.period, &inherited.revision, id(8)).await,
        Err(Error::Conflict)
    ));
    drop(writer);
    drop(upgraded);
    let reopened = Pool::open(&path).await.unwrap();
    assert_eq!(policy(&mut *reopened.write().await).await.unwrap(), saved);
}

async fn setup(conn: &mut SqliteConnection) {
    let user = testing::user(conn, 1).await;
    let channel = testing::text_channel(conn, 2, user.id).await;
    testing::message(conn, 3, channel.id, user.id).await;
}

async fn upload(conn: &mut SqliteConnection, n: u8, blob: u8) -> String {
    let storage_path = format!("attachments/26/12/{}", id(blob));
    attachments::insert(
        conn,
        NewAttachment {
            id: id(n),
            uploader_id: id(1),
            message_id: Some(id(3)),
            filename: format!("{n}.png"),
            mime: "image/png".into(),
            size: 4,
            sha256: [blob; 32],
            width: Some(10),
            height: Some(12),
            storage_path: storage_path.clone(),
        },
    )
    .await
    .unwrap();
    sqlx::query("UPDATE attachments SET created_at = ? WHERE id = ?")
        .bind(i64::from(n))
        .bind(id(n))
        .execute(conn)
        .await
        .unwrap();
    storage_path
}

#[tokio::test]
async fn due_and_retire_exclude_every_protected_reference_even_on_message_rows() {
    let db = testing::pool().await;
    let mut conn = db.write().await;
    setup(&mut conn).await;
    for n in 4..=10 {
        upload(&mut conn, n, n).await;
    }
    settings::set(&mut conn, settings::WELCOME_COVER, &id(4).to_string())
        .await
        .unwrap();
    settings::set(&mut conn, settings::ICON, &id(5).to_string())
        .await
        .unwrap();
    sqlx::query("UPDATE users SET avatar_attachment_id = ?")
        .bind(id(6))
        .execute(&mut *conn)
        .await
        .unwrap();
    sqlx::query("INSERT INTO custom_emoji(id,name,attachment_id,created_by,created_at) VALUES (?, 'test', ?, ?, 1)")
        .bind(id(23)).bind(id(7)).bind(id(1)).execute(&mut *conn).await.unwrap();
    attachments::set_message(&mut conn, id(8), None)
        .await
        .unwrap();
    assert_eq!(due(&mut conn, 8, 10).await.unwrap(), Vec::<Id>::new());
    assert_eq!(due(&mut conn, 9, 10).await.unwrap(), vec![id(9)]);
    assert_eq!(due(&mut conn, 10, 1).await.unwrap(), vec![id(9)]);
    for n in 4..=8 {
        assert!(matches!(
            retire(&mut conn, &[id(9), id(n)], Reason::Expired).await,
            Err(Error::Conflict)
        ));
    }
    assert_eq!(due(&mut conn, 10, 10).await.unwrap(), vec![id(9), id(10)]);
    assert!(
        for_message(&mut conn, id(3))
            .await
            .unwrap()
            .iter()
            .all(|f| f.reason.is_none())
    );
}

#[tokio::test]
async fn rollback_and_retry_preserve_shared_blobs_and_the_first_reason() {
    let db = testing::pool().await;
    let root = db.path().parent().unwrap();
    let mut conn = db.write().await;
    setup(&mut conn).await;
    let path = upload(&mut conn, 4, 4).await;
    upload(&mut conn, 5, 4).await;
    let blob = root.join(path);
    std::fs::create_dir_all(blob.parent().unwrap()).unwrap();
    std::fs::write(&blob, b"same").unwrap();

    let mut tx = conn.begin().await.unwrap();
    assert_eq!(
        retire(&mut tx, &[id(4), id(5)], Reason::Removed)
            .await
            .unwrap(),
        [id(3)]
    );
    tx.rollback().await.unwrap();
    assert_eq!(due(&mut conn, 5, 10).await.unwrap(), [id(4), id(5)]);

    retire(&mut conn, &[id(4)], Reason::Expired).await.unwrap();
    assert!(attachments::get(&mut conn, id(4)).await.unwrap().is_none());
    let files = for_message(&mut conn, id(3)).await.unwrap();
    assert_eq!(files[0].reason, Some(Reason::Expired));
    assert_eq!(
        (&*files[0].filename, files[0].width, files[0].height),
        ("4.png", Some(10), Some(12))
    );
    assert!(files[1].reason.is_none());
    drop(conn);
    assert_eq!(unlink_pending(&db, root, 10).await.unwrap(), 0);
    assert!(blob.exists());

    let mut conn = db.write().await;
    assert!(matches!(
        retire(&mut conn, &[id(4), id(5)], Reason::Removed).await,
        Err(Error::Conflict)
    ));
    retire(&mut conn, &[id(5)], Reason::Removed).await.unwrap();
    let files = for_message(&mut conn, id(3)).await.unwrap();
    assert_eq!(files[0].reason, Some(Reason::Expired));
    assert_eq!(files[1].reason, Some(Reason::Removed));
    assert!(
        attachments::storage_for_hash(&mut conn, &[4; 32])
            .await
            .unwrap()
            .is_none()
    );
    drop(conn);
    let reopened = Pool::open(db.path()).await.unwrap();
    assert_eq!(unlink_pending(&reopened, root, 1).await.unwrap(), 1);
    assert!(!blob.exists());
    assert_eq!(unlink_pending(&reopened, root, 1).await.unwrap(), 0);
}

#[tokio::test]
async fn online_backup_defers_unlink_without_delaying_revocation() {
    let db = testing::pool().await;
    let root = db.path().parent().unwrap();
    let mut conn = db.write().await;
    setup(&mut conn).await;
    let path = root.join(upload(&mut conn, 4, 4).await);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, b"snapshot").unwrap();

    let pin = crate::backup::pin_blobs(root).unwrap();
    retire(&mut conn, &[id(4)], Reason::Expired).await.unwrap();
    assert!(attachments::get(&mut conn, id(4)).await.unwrap().is_none());
    drop(conn);
    assert_eq!(unlink_pending(&db, root, 10).await.unwrap(), 0);
    assert_eq!(std::fs::read(&path).unwrap(), b"snapshot");
    drop(pin);
    assert_eq!(unlink_pending(&db, root, 10).await.unwrap(), 1);
    assert!(!path.exists());
}

#[tokio::test]
async fn backup_ignores_pending_unlinks_but_restores_live_blobs_and_history() {
    let db = testing::pool().await;
    let root = db.path().parent().unwrap();
    let mut conn = db.write().await;
    setup(&mut conn).await;
    let gone = upload(&mut conn, 4, 4).await;
    let keep = upload(&mut conn, 5, 5).await;
    std::fs::create_dir_all(root.join("attachments/26/12")).unwrap();
    std::fs::write(root.join(&gone), b"gone").unwrap();
    std::fs::write(root.join(&keep), b"keep").unwrap();
    retire(&mut conn, &[id(4)], Reason::Expired).await.unwrap();
    drop(conn);

    let archive = root.join("backup.tar");
    crate::backup::write(&db, root, &archive).await.unwrap();
    assert!(root.join(&gone).exists());
    let restored = tempfile::tempdir().unwrap();
    tar::Archive::new(std::fs::File::open(archive).unwrap())
        .unpack(restored.path())
        .unwrap();
    assert!(!restored.path().join(&gone).exists());
    assert_eq!(
        &std::fs::read(restored.path().join(&keep)).unwrap(),
        b"keep"
    );
    let restored_db = Pool::open(restored.path().join("socialspeak.db"))
        .await
        .unwrap();
    assert_eq!(
        unlink_pending(&restored_db, restored.path(), 10)
            .await
            .unwrap(),
        1
    );
    let files = for_message(&mut *restored_db.write().await, id(3))
        .await
        .unwrap();
    assert_eq!(files[0].reason, Some(Reason::Expired));
    assert!(files[1].reason.is_none());
}

#[tokio::test]
async fn a_failed_unlink_retries_after_other_paths_in_the_queue() {
    let db = testing::pool().await;
    let dir = db.path().parent().unwrap();
    let mut conn = db.write().await;
    setup(&mut conn).await;
    let busy = dir.join(upload(&mut conn, 4, 4).await);
    let ready = dir.join(upload(&mut conn, 5, 5).await);
    std::fs::create_dir_all(&busy).unwrap();
    std::fs::write(&ready, b"data").unwrap();
    retire(&mut conn, &[id(4), id(5)], Reason::Removed)
        .await
        .unwrap();
    drop(conn);

    // A directory in place of the file makes remove_file fail on every OS.
    assert_eq!(unlink_pending(&db, dir, 1).await.unwrap(), 0);
    assert_eq!(unlink_pending(&db, dir, 1).await.unwrap(), 1);
    assert!(!ready.exists());
    std::fs::remove_dir(&busy).unwrap();
    std::fs::write(&busy, b"data").unwrap();
    assert_eq!(unlink_pending(&db, dir, 1).await.unwrap(), 1);
    assert!(!busy.exists());
}
