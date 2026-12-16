//! Pinned HTTPS storage commands and QUIC message updates against an isolated server.
use super::*;
use ss_core::uploads::{Change, Group, Period, Rule, Sort, Unit};

async fn setup() -> (World, Client, Client, JoinHandle<()>) {
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    (world, owner, guest, task)
}

fn rejected(error: &Error, expected: v1::ErrorCode) {
    assert!(
        matches!(error, Error::Server {code, ..} if *code == i32::from(expected)),
        "{error:?}"
    );
}

#[tokio::test]
async fn members_receive_the_period_only_and_cannot_apply_a_managers_review() {
    let (_world, owner, guest, task) = setup().await;
    let manager = owner.attachment_session().await.unwrap();
    let member = guest.attachment_session().await.unwrap();
    let policy = manager.upload_storage().await.unwrap().policy;
    assert_eq!(
        policy.period,
        Some(Period {
            value: 7,
            unit: Unit::Days
        })
    );
    assert_eq!(member.upload_period().await.unwrap().period, policy.period);
    let change = Change::Retention {
        period: None,
        revision: policy.revision,
    };
    let plan = manager.review_uploads(&change).await.unwrap();
    for error in [
        member.upload_storage().await.unwrap_err(),
        member.upload_files(Sort::Largest, 0, 50).await.unwrap_err(),
        member
            .upload_breakdown(Group::Member, 0, 50)
            .await
            .unwrap_err(),
        member.review_uploads(&change).await.unwrap_err(),
        member
            .apply_uploads(&change, &plan.token)
            .await
            .unwrap_err(),
    ] {
        rejected(&error, v1::ErrorCode::Forbidden);
    }
    assert_eq!(member.upload_period().await.unwrap().period, policy.period);
    let mut events = guest.subscribe();
    manager.apply_uploads(&change, &plan.token).await.unwrap();
    timeout(WAIT, async {
        while !matches!(
            events.recv().await.unwrap(),
            ClientEvent::UploadPeriodChanged
        ) {}
    })
    .await
    .expect("members with files staged should receive the policy change");
    assert_eq!(member.upload_period().await.unwrap().period, None);
    let updated = manager.upload_storage().await.unwrap();
    assert_eq!(updated.change.unwrap().revision, updated.policy.revision);
    rejected(
        &manager
            .apply_uploads(&change, &plan.token)
            .await
            .unwrap_err(),
        v1::ErrorCode::Conflict,
    );
    task.abort();
}

#[tokio::test]
async fn private_uploads_only_appear_in_totals_and_explicit_server_wide_rules() {
    let (_world, owner, guest, task) = setup().await;
    let manager = owner.attachment_session().await.unwrap();
    let member = guest.attachment_session().await.unwrap();
    let dm = guest
        .create_dm(v1::CreateDm {
            user_ids: vec![wire(own_id(&owner))],
        })
        .await
        .unwrap();
    let channel = id_from_bytes(&dm.id).unwrap();
    let rule = |server_wide| Change::Cleanup {
        rule: Rule::LargerThan {
            bytes: 1,
            server_wide,
        },
    };
    let post_file = || async {
        let id = member
            .upload(channel, "private.txt".into(), b"dm".to_vec())
            .await
            .unwrap();
        let mut message = post(channel, &format!("private {id}"));
        message.attachment_ids.push(wire(id));
        let _ = guest.send_message(message).await.unwrap();
        id
    };
    let id = post_file().await;
    let usage = manager.upload_storage().await.unwrap().usage;
    assert_eq!(
        (usage.files, usage.private_files, usage.private_bytes),
        (1, 1, 2)
    );
    assert!(
        manager
            .upload_files(Sort::Oldest, 0, 50)
            .await
            .unwrap()
            .is_empty()
    );
    for group in [Group::Channel, Group::Member] {
        assert!(
            manager
                .upload_breakdown(group, 0, 50)
                .await
                .unwrap()
                .is_empty()
        );
    }
    let direct = Change::Cleanup {
        rule: Rule::Selection { ids: vec![id] },
    };
    rejected(
        &manager.review_uploads(&direct).await.unwrap_err(),
        v1::ErrorCode::Conflict,
    );
    assert_eq!(
        manager
            .review_uploads(&rule(false))
            .await
            .unwrap()
            .usage
            .files,
        0
    );
    let plan = manager.review_uploads(&rule(true)).await.unwrap();
    assert_eq!(plan.usage.private_files, 1);
    let second = post_file().await;
    rejected(
        &manager
            .apply_uploads(&rule(true), &plan.token)
            .await
            .unwrap_err(),
        v1::ErrorCode::Conflict,
    );
    assert_eq!(member.download(second, "private.txt").await.unwrap(), b"dm");
    let fresh = manager.review_uploads(&rule(true)).await.unwrap();
    let receipt = manager
        .apply_uploads(&rule(true), &fresh.token)
        .await
        .unwrap();
    assert_eq!(receipt.usage.private_files, 2);
    assert_eq!(receipt.usage.reclaimable_bytes, 2);
    assert!(member.download(id, "private.txt").await.is_err());
    task.abort();
}

async fn apply_during_transfers(
    uploads: &ss_client_core::attachments::AttachmentSession,
    change: &Change,
    channel: Id,
    remaining: Id,
) {
    let review = uploads.review_uploads(change).await.unwrap();
    assert_eq!((review.usage.files, review.usage.reclaimable_bytes), (1, 0));
    let (receipt, upload, download) = tokio::join!(
        uploads.apply_uploads(change, &review.token),
        uploads.upload(channel, "new.txt".into(), b"new".to_vec()),
        uploads.download(remaining, "three.txt"),
    );
    assert_eq!(receipt.unwrap().usage.files, 1);
    assert_eq!(download.unwrap(), b"shared");
    assert_eq!(
        uploads.download(upload.unwrap(), "new.txt").await.unwrap(),
        b"new"
    );
}

#[tokio::test]
async fn expiry_and_manual_cleanup_update_live_chat_and_restored_history() {
    let (world, owner, guest, task) = setup().await;
    let channel = named(&owner.state().read(), "general", v1::ChannelKind::Text);
    let uploads = owner.attachment_session().await.unwrap();
    let mut ids = Vec::new();
    for name in ["one.txt", "two.txt", "three.txt"] {
        ids.push(
            uploads
                .upload(channel, name.into(), b"shared".to_vec())
                .await
                .unwrap(),
        );
    }
    let mut events = guest.subscribe();
    let mut message = post(channel, "");
    message.attachment_ids = ids.iter().copied().map(wire).collect();
    let key = owner.send_message(message).await.unwrap();
    // Only the first upload will expire under the shorter policy.
    sqlx::query("UPDATE attachments SET created_at = created_at - 172800000 WHERE id = ?")
        .bind(ids[0])
        .execute(&mut *world.pool.write().await)
        .await
        .unwrap();
    let overview = uploads.upload_storage().await.unwrap();
    assert_eq!((overview.usage.files, overview.usage.stored_bytes), (3, 6));
    let oldest = uploads.upload_files(Sort::Oldest, 0, 1).await.unwrap();
    assert_eq!(oldest[0].id, ids[0]);
    for (group, id) in [(Group::Channel, channel), (Group::Member, own_id(&owner))] {
        let buckets = uploads.upload_breakdown(group, 0, 50).await.unwrap();
        assert_eq!(
            (buckets[0].id, buckets[0].files, buckets[0].bytes),
            (id, 3, 18)
        );
    }
    let expected = [
        ("one.txt", v1::AttachmentState::Expired),
        ("two.txt", v1::AttachmentState::Removed),
        ("three.txt", v1::AttachmentState::Available),
    ];
    // Another administrator could already be reviewing the expiring file.
    let pending = Change::Cleanup {
        rule: Rule::Selection { ids: vec![ids[0]] },
    };
    let earlier = uploads.review_uploads(&pending).await.unwrap();
    for (index, change) in [
        Change::Retention {
            period: Some(Period {
                value: 1,
                unit: Unit::Days,
            }),
            revision: overview.policy.revision,
        },
        Change::Cleanup {
            rule: Rule::Selection { ids: vec![ids[1]] },
        },
    ]
    .iter()
    .enumerate()
    {
        apply_during_transfers(&uploads, change, channel, ids[2]).await;
        until(&guest, &mut events, |s| {
            s.messages.get(&channel).is_some_and(|c| {
                c.ordered().iter().any(|m| {
                    m.id == wire(key)
                        && m.attachments
                            .iter()
                            .any(|f| f.id == wire(ids[index]) && f.state() == expected[index].1)
                })
            })
        })
        .await;
    }
    rejected(
        &uploads
            .apply_uploads(&pending, &earlier.token)
            .await
            .unwrap_err(),
        v1::ErrorCode::Conflict,
    );
    let fresh = world.named_guest(&owner, "reader").await;
    let page = fresh.load_around(channel, key).await.unwrap();
    let files = &page[0].attachments;
    assert_eq!(files.len(), 3);
    for (id, (name, state)) in ids.iter().zip(expected) {
        let file = files.iter().find(|f| f.id == wire(*id)).unwrap();
        assert_eq!(file.filename, name);
        assert_eq!(file.state(), state);
    }
    assert_eq!(
        &guest.state().read().messages[&channel].ordered()[0].attachments,
        files
    );
    assert_eq!(
        uploads.download(ids[2], "three.txt").await.unwrap(),
        b"shared"
    );
    task.abort();
}
