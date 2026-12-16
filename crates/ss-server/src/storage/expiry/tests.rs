use super::*;
use crate::{
    db::{
        NewChannel, Pool, attachments, channels,
        testing::{self, id},
    },
    perms::PermissionService,
    snapshot,
};
use ss_core::ChannelKind;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
use tokio::time::timeout;

async fn setup(pool: &Pool) {
    let mut conn = pool.write().await;
    for n in 1..=3 {
        testing::user(&mut conn, n).await;
    }
    channels::insert(
        &mut conn,
        NewChannel {
            id: id(4),
            kind: ChannelKind::Dm,
            name: String::new(),
            topic: None,
            parent_id: None,
            position: 0,
            voice_profile: None,
            voice_bitrate: None,
            user_limit: None,
            created_by: id(1),
        },
    )
    .await
    .unwrap();
    for n in 1..=2 {
        channels::add_member(&mut conn, id(4), id(n)).await.unwrap();
    }
    testing::message(&mut conn, 5, id(4), id(1)).await;
}

async fn attach_old_file(store: &Store, data: &[u8]) -> (Id, PathBuf) {
    let saved = store.save(id(1), "note.txt", data).await.unwrap();
    let mut conn = store.inner.pool.write().await;
    attachments::set_message(&mut conn, saved.id, Some(id(5)))
        .await
        .unwrap();
    sqlx::query("UPDATE attachments SET created_at=1 WHERE id=?")
        .bind(saved.id)
        .execute(&mut *conn)
        .await
        .unwrap();
    let file = attachments::get(&mut conn, saved.id)
        .await
        .unwrap()
        .unwrap();
    (saved.id, store.data_dir().join(file.storage_path))
}

async fn wait_for_unlink(path: &Path) {
    timeout(Duration::from_secs(5), async {
        while path.exists() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("worker should finish before its next minute tick");
}

#[tokio::test]
async fn startup_expires_old_dm_files_with_one_member_scoped_update_and_stops_on_drop() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.db");
    let blob = {
        let pool = Arc::new(Pool::open(&path).await.unwrap());
        setup(&pool).await;
        let files = Store::open(pool).await.unwrap();
        let (_, blob) = attach_old_file(&files, b"first").await;
        let _ = attach_old_file(&files, b"second").await;
        blob
    };
    let pool = Arc::new(Pool::open(&path).await.unwrap());
    let perms = PermissionService::open(pool.clone()).await.unwrap();
    let store = Store::open(pool.clone()).await.unwrap();
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let (stop, receiver) = watch::channel(false);
    store.start_expiry(bus.clone(), receiver);
    let event = timeout(Duration::from_secs(5), events.recv())
        .await
        .unwrap()
        .unwrap();
    let Msg::MessageUpdated(update) = &*event.msg else {
        panic!("expected an update")
    };
    let files = &update.message.as_ref().unwrap().attachments;
    assert_eq!(files.len(), 2);
    assert!(
        files
            .iter()
            .all(|f| f.state() == v1::AttachmentState::Expired)
    );
    for n in 1..=3 {
        assert_eq!(snapshot::delivers(&perms, id(n), &event.msg), n != 3);
    }
    wait_for_unlink(&blob).await;

    // A message deleted after a cleanup commits but before it notifies
    // subscribers must never have its old body published again.
    db::messages::soft_delete(&mut *pool.write().await, id(5), Timestamp::now())
        .await
        .unwrap();
    crate::storage::publish_retired(&pool, &bus, &[id(5)]).await;
    assert!(events.try_recv().is_err());
    assert!(
        retention::for_message(&mut pool.read().await.unwrap(), id(5))
            .await
            .unwrap()
            .is_empty()
    );

    let weak = Arc::downgrade(&store.inner);
    drop(store);
    drop(stop);
    timeout(Duration::from_secs(2), async {
        while weak.upgrade().is_some() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("server drop should release the worker's store");
}

#[tokio::test]
async fn manual_cleanup_wakeup_unlinks_even_with_forever() {
    let dir = tempfile::tempdir().unwrap();
    let pool = Arc::new(Pool::open(dir.path().join("test.db")).await.unwrap());
    setup(&pool).await;
    let store = Store::open(pool.clone()).await.unwrap();
    retention::set_policy(&mut *pool.write().await, None, "0", id(10))
        .await
        .unwrap();
    let (first, first_path) = attach_old_file(&store, b"first").await;
    let (second, second_path) = attach_old_file(&store, b"second").await;
    retention::retire(&mut *pool.write().await, &[first], Reason::Removed)
        .await
        .unwrap();
    let (_stop, receiver) = watch::channel(false);
    store.start_expiry(EventBus::new(), receiver);
    wait_for_unlink(&first_path).await;
    assert!(second_path.exists());
    retention::retire(&mut *pool.write().await, &[second], Reason::Removed)
        .await
        .unwrap();
    store.request_sweep();
    wait_for_unlink(&second_path).await;
}

#[tokio::test]
async fn each_batch_observes_the_latest_policy() {
    let db = testing::pool().await;
    setup(&db).await;
    sqlx::query(
        "WITH RECURSIVE batch(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM batch WHERE n <= ?)
         INSERT INTO attachments(id,uploader_id,message_id,filename,mime,size,sha256,storage_path,created_at)
         SELECT randomblob(16), ?, ?, 'old.txt', 'text/plain', 3, zeroblob(32), 'attachments/shared', n FROM batch"
    )
    .bind(BATCH).bind(id(1)).bind(id(5)).execute(&mut *db.write().await).await.unwrap();
    let bus = EventBus::new();
    assert!(expire_batch(&db, &bus).await.unwrap());
    retention::set_policy(&mut *db.write().await, None, "0", id(20))
        .await
        .unwrap();
    assert!(!expire_batch(&db, &bus).await.unwrap());
    assert_eq!(
        retention::due(&mut db.read().await.unwrap(), i64::MAX, 100)
            .await
            .unwrap()
            .len(),
        1
    );
}
