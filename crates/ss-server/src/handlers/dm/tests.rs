use super::*;
use crate::{
    db::{
        TestPool, attachments,
        testing::{self, id},
    },
    handlers::{DeletedAccount, delete_account},
    storage::Store,
};
use ss_proto::validate::id_to_bytes;

const ADA: u8 = 1;
const BEA: u8 = 2;
const CYD: u8 = 3;
const DEE: u8 = 4;

/// Four members and the DM commands over one database.
async fn world() -> (TestPool, DirectMessages) {
    let db = testing::pool().await;
    let mut conn = db.write().await;
    for n in [ADA, BEA, CYD, DEE] {
        testing::user(&mut conn, n).await;
    }
    drop(conn);
    let dms = commands(&db).await;
    (db, dms)
}

async fn commands(db: &TestPool) -> DirectMessages {
    let pool = Arc::new(db::Pool::open(db.path()).await.unwrap());
    DirectMessages::new(
        Arc::new(PermissionService::open(pool).await.unwrap()),
        EventBus::new(),
    )
}

fn cause() -> Cause {
    Cause {
        conn: id(99),
        request_id: 1,
    }
}

async fn create(dms: &DirectMessages, actor: u8, others: &[u8]) -> Id {
    let command = v1::CreateDm {
        user_ids: others.iter().map(|n| id_to_bytes(id(*n))).collect(),
    };
    let reply = dms.create(id(actor), cause(), &command).await.unwrap();
    let ack::Result::DmChannel(channel) = reply.ack else {
        panic!("expected a conversation")
    };
    id_from_bytes(&channel.id).unwrap()
}

async fn leave(dms: &DirectMessages, actor: u8, channel: Id) -> Result<CommandReply, Error> {
    dms.leave(
        id(actor),
        cause(),
        &v1::LeaveDm {
            channel_id: id_to_bytes(channel),
        },
    )
    .await
}

async fn add(
    dms: &DirectMessages,
    actor: u8,
    channel: Id,
    person: u8,
) -> Result<CommandReply, Error> {
    dms.add(
        id(actor),
        cause(),
        &v1::AddDmMembers {
            channel_id: id_to_bytes(channel),
            user_ids: vec![id_to_bytes(id(person))],
        },
    )
    .await
}

async fn erase(dms: &DirectMessages, person: u8) -> DeletedAccount {
    delete_account(dms.perms.pool(), &format!("user{person}"))
        .await
        .unwrap()
}

/// Queues both commands behind a held writer, `first` in front, then lets
/// them go. The writer lock is fair, so they run in that order.
async fn at_once<A, B>(
    dms: &DirectMessages,
    first: impl Future<Output = A>,
    second: impl Future<Output = B>,
) -> (A, B) {
    let writer = dms.perms.pool().write().await;
    let (first, second, ()) = tokio::join!(first, second, async move { drop(writer) });
    (first, second)
}

async fn deleted(dms: &DirectMessages, channel: Id) -> bool {
    let mut conn = dms.perms.pool().read().await.unwrap();
    channels::get(&mut conn, channel)
        .await
        .unwrap()
        .unwrap()
        .deleted_at
        .is_some()
}

async fn started(dms: &DirectMessages, user: u8) -> i64 {
    let mut conn = dms.perms.pool().read().await.unwrap();
    channels::groups_created(&mut conn, id(user)).await.unwrap()
}

async fn count_rows(dms: &DirectMessages, sql: &'static str) -> i64 {
    let mut conn = dms.perms.pool().read().await.unwrap();
    sqlx::query_scalar(sql).fetch_one(&mut *conn).await.unwrap()
}

#[tokio::test]
async fn the_last_person_to_leave_deletes_the_group() {
    let (_db, dms) = world().await;
    let group = create(&dms, ADA, &[BEA, CYD]).await;
    let other = create(&dms, ADA, &[BEA, CYD]).await;
    {
        let mut conn = dms.perms.pool().write().await;
        testing::message(&mut conn, 20, group, id(ADA)).await;
        testing::message(&mut conn, 21, group, id(BEA)).await;
        testing::message(&mut conn, 22, other, id(ADA)).await;
        messages::soft_delete(&mut conn, id(21), Timestamp::from_millis(7))
            .await
            .unwrap();
        for message in [20, 22] {
            db::reactions::insert(&mut conn, id(message), id(BEA), "👍", 1)
                .await
                .unwrap();
            sqlx::query(
                "INSERT INTO message_emoji_refs (message_id, start_byte, byte_len) VALUES (?, 0, 5)",
            )
            .bind(id(message))
            .execute(&mut *conn)
            .await
            .unwrap();
        }
    }

    // The creator leaves first, and the two who remain keep the group.
    for person in [ADA, BEA] {
        let reply = leave(&dms, person, group).await.unwrap();
        assert!(matches!(
            reply.events.as_slice(),
            [server_envelope::Msg::ChannelUpdated(_)]
        ));
        assert!(!deleted(&dms, group).await);
        assert_eq!(started(&dms, ADA).await, 2);
    }
    let reply = leave(&dms, CYD, group).await.unwrap();
    assert!(matches!(
        reply.events.as_slice(),
        [server_envelope::Msg::ChannelDeleted(_)]
    ));
    assert!(deleted(&dms, group).await);
    assert_eq!(started(&dms, ADA).await, 1);

    let mut conn = dms.perms.pool().read().await.unwrap();
    let message = async |conn: &mut sqlx::SqliteConnection, n: u8| {
        messages::get(conn, id(n))
            .await
            .unwrap()
            .unwrap()
            .deleted_at
    };
    assert!(message(&mut conn, 20).await.is_some());
    assert_eq!(
        message(&mut conn, 21).await,
        Some(Timestamp::from_millis(7))
    );
    assert_eq!(message(&mut conn, 22).await, None);
    drop(conn);
    assert!(!deleted(&dms, other).await);
    // Only the other group's message is still searchable, with its reactions and emoji.
    assert_eq!(
        count_rows(
            &dms,
            "SELECT COUNT(*) FROM message_search WHERE message_search MATCH 'message20'"
        )
        .await,
        0
    );
    assert_eq!(
        count_rows(&dms, "SELECT COUNT(*) FROM message_reactions").await,
        1
    );
    assert_eq!(
        count_rows(&dms, "SELECT COUNT(*) FROM message_emoji_refs").await,
        1
    );
}

#[tokio::test]
async fn two_people_leaving_at_once_delete_the_group() {
    let (_db, dms) = world().await;
    for (first, second) in [(ADA, BEA), (BEA, ADA)] {
        let group = create(&dms, ADA, &[BEA, CYD]).await;
        leave(&dms, CYD, group).await.unwrap();
        let (left, right) =
            at_once(&dms, leave(&dms, first, group), leave(&dms, second, group)).await;
        left.unwrap();
        right.unwrap();
        assert!(deleted(&dms, group).await);
        assert_eq!(started(&dms, ADA).await, 0);
    }
}

#[tokio::test]
async fn the_last_person_leaving_twice_at_once_deletes_the_group_once() {
    let (_db, dms) = world().await;
    let group = create(&dms, ADA, &[BEA, CYD]).await;
    leave(&dms, BEA, group).await.unwrap();
    leave(&dms, CYD, group).await.unwrap();
    let (first, second) = at_once(&dms, leave(&dms, ADA, group), leave(&dms, ADA, group)).await;
    first.unwrap();
    assert!(matches!(second, Err(Error::NotFound("unknown channel"))));
    assert!(deleted(&dms, group).await);
}

/// Only the creator can add people, so this is one person on two devices.
#[tokio::test]
async fn adding_someone_as_the_last_member_leaves_keeps_or_deletes_the_group() {
    let (_db, dms) = world().await;
    let alone = async || {
        let group = create(&dms, ADA, &[BEA, CYD]).await;
        leave(&dms, BEA, group).await.unwrap();
        leave(&dms, CYD, group).await.unwrap();
        group
    };

    let group = alone().await;
    let (added, left) = at_once(&dms, add(&dms, ADA, group, DEE), leave(&dms, ADA, group)).await;
    added.unwrap();
    left.unwrap();
    assert!(!deleted(&dms, group).await);
    assert_eq!(dms.perms.direct_members(group), Some(vec![id(DEE)]));

    let group = alone().await;
    let (left, added) = at_once(&dms, leave(&dms, ADA, group), add(&dms, ADA, group, DEE)).await;
    left.unwrap();
    assert!(matches!(added, Err(Error::NotFound("unknown channel"))));
    assert!(deleted(&dms, group).await);
    let mut conn = dms.perms.pool().read().await.unwrap();
    assert_eq!(
        channels::members(&mut conn, group).await.unwrap(),
        Vec::<Id>::new()
    );
}

#[tokio::test]
async fn a_deleted_groups_files_go_with_the_next_cleanup() {
    let (db, dms) = world().await;
    let group = create(&dms, ADA, &[BEA, CYD]).await;
    let pair = create(&dms, ADA, &[BEA]).await;
    let pool = Arc::new(db::Pool::open(db.path()).await.unwrap());
    let store = Store::open(pool).await.unwrap();
    // The second group file has the same bytes as the one in the DM.
    let mut files = Vec::new();
    for (n, channel, data) in [
        (20, group, &b"only here"[..]),
        (21, group, b"shared"),
        (22, pair, b"shared"),
    ] {
        let saved = store.save(id(ADA), "note.txt", data).await.unwrap();
        let mut conn = dms.perms.pool().write().await;
        testing::message(&mut conn, n, channel, id(ADA)).await;
        attachments::set_message(&mut conn, saved.id, Some(id(n)))
            .await
            .unwrap();
        let row = attachments::get(&mut conn, saved.id)
            .await
            .unwrap()
            .unwrap();
        files.push((saved.id, store.data_dir().join(row.storage_path)));
    }

    leave(&dms, ADA, group).await.unwrap();
    leave(&dms, BEA, group).await.unwrap();
    store.collect_orphans().await.unwrap();
    assert!(files.iter().all(|(_, path)| path.is_file()));
    leave(&dms, CYD, group).await.unwrap();
    store.collect_orphans().await.unwrap();

    let mut conn = dms.perms.pool().read().await.unwrap();
    let mut kept = Vec::new();
    for (file, path) in &files {
        let row = attachments::get(&mut conn, *file).await.unwrap();
        kept.push((row.is_some(), path.is_file()));
    }
    // The shared bytes stay for the DM's copy.
    assert_eq!(kept, [(false, false), (false, true), (true, true)]);
}

#[tokio::test]
async fn conversations_that_cannot_be_left_stay() {
    let (_db, dms) = world().await;
    let pair = create(&dms, ADA, &[BEA]).await;
    let own = create(&dms, ADA, &[ADA]).await;
    for channel in [pair, own] {
        assert!(matches!(
            leave(&dms, ADA, channel).await,
            Err(Error::Invalid("a direct message cannot be left"))
        ));
        assert!(!deleted(&dms, channel).await);
    }
    // A stranger's attempt changes nothing either.
    let group = create(&dms, ADA, &[BEA, CYD]).await;
    assert!(leave(&dms, DEE, group).await.is_err());
    assert!(!deleted(&dms, group).await);
}

#[tokio::test]
async fn leaving_only_deleted_accounts_behind_deletes_the_group() {
    let (_db, dms) = world().await;
    let group = create(&dms, ADA, &[BEA, CYD, DEE]).await;
    assert_eq!(erase(&dms, BEA).await.groups, 0);
    assert_eq!(erase(&dms, CYD).await.groups, 0);
    leave(&dms, DEE, group).await.unwrap();
    assert!(!deleted(&dms, group).await);

    let reply = leave(&dms, ADA, group).await.unwrap();
    assert!(matches!(
        reply.events.as_slice(),
        [server_envelope::Msg::ChannelDeleted(_)]
    ));
    assert!(deleted(&dms, group).await);
    assert_eq!(started(&dms, ADA).await, 0);
    // A deleted account's connection may live for seconds more; it loses
    // access too.
    assert_eq!(dms.perms.direct_members(group), Some(Vec::new()));
}

#[tokio::test]
async fn deleting_the_last_members_account_deletes_the_group() {
    let (_db, dms) = world().await;
    let group = create(&dms, ADA, &[BEA, CYD]).await;
    let shared = create(&dms, ADA, &[BEA, CYD]).await;
    let left = create(&dms, ADA, &[BEA, CYD]).await;
    let pair = create(&dms, ADA, &[CYD]).await;
    let own = create(&dms, CYD, &[CYD]).await;
    for (person, channel) in [(ADA, group), (BEA, group), (BEA, shared), (CYD, left)] {
        leave(&dms, person, channel).await.unwrap();
    }
    {
        let mut conn = dms.perms.pool().write().await;
        testing::message(&mut conn, 20, group, id(ADA)).await;
        testing::message(&mut conn, 21, pair, id(CYD)).await;
    }

    assert_eq!(erase(&dms, CYD).await.groups, 1);
    assert!(deleted(&dms, group).await);
    for kept in [shared, left, pair, own] {
        assert!(!deleted(&dms, kept).await);
    }
    assert_eq!(started(&dms, ADA).await, 2);
    let mut conn = dms.perms.pool().read().await.unwrap();
    for (message, gone) in [(20, true), (21, false)] {
        let row = messages::get(&mut conn, id(message)).await.unwrap();
        assert_eq!(row.unwrap().deleted_at.is_some(), gone);
    }
}

#[tokio::test]
async fn leaving_as_the_other_account_is_deleted_deletes_the_group() {
    for leaves_first in [true, false] {
        let (_db, dms) = world().await;
        let group = create(&dms, ADA, &[BEA, CYD]).await;
        leave(&dms, CYD, group).await.unwrap();
        let left = if leaves_first {
            at_once(&dms, leave(&dms, ADA, group), erase(&dms, BEA))
                .await
                .0
        } else {
            at_once(&dms, erase(&dms, BEA), leave(&dms, ADA, group))
                .await
                .1
        };
        left.unwrap();
        assert!(deleted(&dms, group).await);
        assert_eq!(started(&dms, ADA).await, 0);
    }
}

/// The creator's connection outlives the account by some seconds.
#[tokio::test]
async fn adding_someone_as_the_last_account_is_deleted_keeps_or_deletes_the_group() {
    for adds_first in [true, false] {
        let (_db, dms) = world().await;
        let group = create(&dms, ADA, &[BEA, CYD]).await;
        leave(&dms, BEA, group).await.unwrap();
        leave(&dms, CYD, group).await.unwrap();
        if adds_first {
            let (added, erased) = at_once(&dms, add(&dms, ADA, group, DEE), erase(&dms, ADA)).await;
            added.unwrap();
            assert_eq!(erased.groups, 0);
        } else {
            let (erased, added) = at_once(&dms, erase(&dms, ADA), add(&dms, ADA, group, DEE)).await;
            assert_eq!(erased.groups, 1);
            assert!(matches!(added, Err(Error::NotFound("unknown channel"))));
        }
        assert_eq!(deleted(&dms, group).await, !adds_first);
    }
}
