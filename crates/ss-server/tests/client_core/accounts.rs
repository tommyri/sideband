//! An administrator removes a member's lost device or deletes the account.
use super::{
    Client, ClientEvent, Id, Permissions, WAIT, World, assert_profile_refused, backup_keys,
    broadcast, https, named, own_id, post, recover_profile, sign_in_profile, timeout, until, v1,
    wire,
};
use ss_client_core::{ConnectionState, Error};

async fn invite(owner: &Client) -> String {
    owner
        .create_invite(v1::CreateInvite::default())
        .await
        .unwrap()
        .code
}

/// Why the server ended the session `events` belongs to.
async fn removed(events: &mut broadcast::Receiver<ClientEvent>) -> v1::SignOutCause {
    timeout(WAIT, async {
        loop {
            if let ClientEvent::Removed { banned, cause, .. } = events.recv().await.unwrap() {
                assert!(!banned);
                return cause;
            }
        }
    })
    .await
    .expect("the session ends at once")
}

fn refused<T>(result: Result<T, Error>, code: v1::ErrorCode) {
    match result {
        Err(Error::Server { code: got, .. }) => assert_eq!(got, i32::from(code)),
        Err(other) => panic!("{other:?}"),
        Ok(_) => panic!("accepted"),
    }
}

async fn give_role(owner: &Client, member: Id, name: &str, permissions: Permissions) {
    let role = owner
        .create_role(v1::CreateRole {
            name: name.into(),
            permissions: permissions.bits(),
            position: 2,
            ..Default::default()
        })
        .await
        .unwrap();
    set_roles(owner, member, vec![role.id]).await;
}

async fn set_roles(owner: &Client, member: Id, role_ids: Vec<bytes::Bytes>) {
    owner
        .set_user_roles(v1::SetUserRoles {
            expected: None,
            user_id: wire(member),
            role_ids,
        })
        .await
        .unwrap();
}

fn device(user: Id, id: &str) -> v1::RemoveMemberDevice {
    v1::RemoveMemberDevice {
        user_id: wire(user),
        device_id: wire(id.parse().unwrap()),
    }
}

#[tokio::test]
async fn an_administrator_removes_a_lost_device_but_never_the_only_one() {
    let mut world = World::new().await;
    let (port, listener) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let lost = sign_in_profile(&world, 2, &invite(&owner).await)
        .await
        .unwrap();
    let mika = own_id(&lost);

    let listed = owner.member_devices(mika).await;
    let only = listed.unwrap();
    assert_eq!(only.len(), 1);
    assert!(only[0].connected && only[0].last_used_at.is_some());
    refused(
        owner.remove_member_device(device(mika, &only[0].id)).await,
        v1::ErrorCode::Invalid,
    );

    // A backup made on the lost computer brings a second one in.
    let kept = recover_profile(
        &world,
        3,
        mika,
        backup_keys(&world, 2).recovery_grant(mika, 0),
    )
    .await
    .unwrap();
    // A moderator with every other right can neither look nor remove.
    let moderator = world.guest(&owner).await;
    give_role(
        &owner,
        own_id(&moderator),
        "mods",
        Permissions::all() - Permissions::ADMINISTRATOR,
    )
    .await;
    assert!(moderator.member_devices(mika).await.is_err());
    refused(
        moderator
            .remove_member_device(device(mika, &only[0].id))
            .await,
        v1::ErrorCode::Forbidden,
    );
    // Another member's device is not found under this member.
    refused(
        owner
            .remove_member_device(device(own_id(&moderator), &only[0].id))
            .await,
        v1::ErrorCode::NotFound,
    );

    let mut events = lost.subscribe();
    owner
        .remove_member_device(device(mika, &only[0].id))
        .await
        .unwrap();
    assert_eq!(removed(&mut events).await, v1::SignOutCause::DeviceRemoved);
    assert_eq!(kept.state().read().connection, ConnectionState::Connected);
    // Its key is dead, and so is every backup it made.
    assert_profile_refused(
        sign_in_profile(&world, 2, "").await,
        v1::ErrorCode::Unauthenticated,
    );
    let left = owner.member_devices(mika).await;
    let left = left.unwrap();
    assert_eq!(left.len(), 1);
    assert_ne!(left[0].id, only[0].id);

    // An administrator's stolen computer can be removed as well, but nobody
    // removes their own from here.
    let page = owner
        .moderation_page(false, None, "owner")
        .await
        .unwrap()
        .members;
    let me = own_id(&owner).to_string();
    let own = page.iter().find(|m| m.id == me).unwrap();
    assert!(own.administrator && !own.can_manage_account);
    let own = owner.member_devices(own_id(&owner)).await.unwrap();
    refused(
        owner
            .remove_member_device(device(own_id(&owner), &own[0].id))
            .await,
        v1::ErrorCode::Forbidden,
    );
    listener.abort();
}

#[tokio::test]
async fn an_administrator_deletes_an_account_and_everyone_sees_a_deleted_member() {
    let mut world = World::new().await;
    let (port, listener) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let mika = world.named_guest(&owner, "mika").await;
    let witness = world.guest(&owner).await;
    let target = own_id(&mika);
    let general = named(&owner.state().read(), "general", v1::ChannelKind::Text);
    let mut seen = witness.subscribe();
    let _ = mika.send_message(post(general, "hello")).await.unwrap();
    let author = |state: &ss_client_core::state::State| {
        state.messages.get(&general).and_then(|cache| {
            let message = cache.ordered().into_iter().find(|m| m.content == "hello")?;
            message.author.as_ref().map(|user| user.deleted)
        })
    };
    until(&witness, &mut seen, |s| author(s) == Some(false)).await;
    let invited = mika
        .create_invite(v1::CreateInvite::default())
        .await
        .unwrap();
    let delete = || v1::DeleteMember {
        user_id: wire(target),
    };

    refused(
        witness.delete_member(delete()).await,
        v1::ErrorCode::Forbidden,
    );
    refused(
        owner
            .delete_member(v1::DeleteMember {
                user_id: wire(own_id(&owner)),
            })
            .await,
        v1::ErrorCode::Forbidden,
    );
    // An administrator has to lose the role first.
    give_role(&owner, target, "deputies", Permissions::ADMINISTRATOR).await;
    refused(
        owner.delete_member(delete()).await,
        v1::ErrorCode::Forbidden,
    );
    set_roles(&owner, target, Vec::new()).await;

    let mut events = mika.subscribe();
    owner.delete_member(delete()).await.unwrap();
    assert_eq!(removed(&mut events).await, v1::SignOutCause::AccountDeleted);
    until(&witness, &mut seen, |s| author(s) == Some(true)).await;
    {
        let state = witness.state();
        let state = state.read();
        let user = state.members[&target].user.as_ref().unwrap();
        assert!(user.deleted);
        assert_eq!(user.display_name, "Deleted member");
    }
    let page = owner.moderation_page(false, None, "").await.unwrap();
    assert!(page.members.iter().all(|m| m.id != target.to_string()));
    refused(owner.delete_member(delete()).await, v1::ErrorCode::Invalid);

    // The invite is gone too, and the name is free for a new account.
    let join = |code: String| {
        Client::connect(
            world.address.clone(),
            super::common::credentials(&world.address, "mika", &code),
            world.pins.clone(),
        )
    };
    assert!(join(invited.code).await.is_err());
    let again = join(invite(&owner).await).await.unwrap();
    assert_ne!(own_id(&again), target);

    let entries = owner
        .audit_page(
            None,
            &ss_client_core::AuditFilter {
                action: Some("user.delete".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].actor_id, Some(own_id(&owner)));
    assert_eq!(entries[0].target_id, Some(target));
    assert_eq!(entries[0].details["username"], "mika");
    listener.abort();
}
