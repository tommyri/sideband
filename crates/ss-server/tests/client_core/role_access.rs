//! Role editor previews, concurrent saves and live access over HTTPS and QUIC.
use super::*;
use ss_client_core::role_admin::ProposedOverride;

fn conflict(error: &Error) {
    assert!(
        matches!(error, Error::Server { code, .. } if *code == i32::from(v1::ErrorCode::Conflict))
    );
}

fn proposal(channel: Id, role: &v1::Role) -> ProposedOverride {
    ProposedOverride {
        channel: channel.to_string(),
        role_id: id_from_bytes(&role.id).unwrap().to_string(),
        allow: Permissions::SEND_MESSAGES.bits().to_string(),
        deny: (Permissions::ATTACH_FILES
            | Permissions::MENTION_EVERYONE
            | Permissions::ADD_REACTIONS)
            .bits()
            .to_string(),
    }
}

#[tokio::test]
async fn proposed_exception_uses_saved_member_roles_and_cannot_reveal_hidden_rooms() {
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    let member = own_id(&guest);
    let channel = named(&owner.state().read(), "general", v1::ChannelKind::Text);
    let hidden = owner
        .create_private_channel(v1::CreateChannel {
            name: "Restricted".into(),
            kind: v1::ChannelKind::Text.into(),
            ..Default::default()
        })
        .await
        .unwrap();
    let role = owner
        .create_role(v1::CreateRole {
            name: "Manager".into(),
            permissions: Permissions::MANAGE_ROLES.bits(),
            position: 1,
            ..Default::default()
        })
        .await
        .unwrap();
    assert!(
        guest
            .role_access(member, &[], Some(proposal(channel, &role)))
            .await
            .is_err()
    );
    owner
        .set_user_roles(v1::SetUserRoles {
            user_id: wire(member),
            role_ids: vec![role.id.clone()],
            expected: Some(v1::ExpectedAssignments::default()),
        })
        .await
        .unwrap();
    let deny = v1::SetChannelOverride {
        channel_id: wire(channel),
        role_id: wire(db::EVERYONE_ROLE_ID),
        allow: 0,
        deny: Permissions::SEND_MESSAGES.bits(),
        expected: Some(v1::ExpectedOverride::default()),
    };
    owner.set_channel_override(deny.clone()).await.unwrap();
    conflict(
        &owner
            .set_channel_override(v1::SetChannelOverride { deny: 0, ..deny })
            .await
            .unwrap_err(),
    );
    let admin = [db::ADMIN_ROLE_ID.to_string()];
    let assigned = guest.role_access(member, &admin, None).await.unwrap();
    assert!(assigned.reasons[&channel.to_string()].administrator);
    let private = hidden.to_string();
    assert!(!assigned.channels.contains_key(&private));
    assert!(!assigned.current.contains_key(&private));
    assert!(!assigned.reasons.contains_key(&private));
    // Role managers can preview grants, channel managers only a room rule.
    assert!(
        guest
            .role_access(member, &[], Some(proposal(channel, &role)))
            .await
            .is_err()
    );
    owner
        .update_role(v1::UpdateRole {
            role_id: role.id.clone(),
            permissions: Some(Permissions::MANAGE_CHANNELS.bits()),
            ..Default::default()
        })
        .await
        .unwrap();
    assert!(guest.role_access(member, &admin, None).await.is_err());
    assert!(
        guest
            .role_access(member, &[], Some(proposal(hidden, &role)))
            .await
            .is_err()
    );
    let draft = guest
        .role_access(member, &admin, Some(proposal(channel, &role)))
        .await
        .unwrap();
    let key = channel.to_string();
    assert_eq!(draft.channels.len(), 1);
    assert!(!draft.reasons[&key].administrator);
    let send = Permissions::SEND_MESSAGES.bits();
    assert_eq!(draft.current[&key].parse::<u64>().unwrap() & send, 0);
    assert_eq!(draft.channels[&key].parse::<u64>().unwrap() & send, send);
    let rules = &draft.reasons[&key].rules;
    assert_eq!(rules.len(), 2);
    assert_eq!(rules[0].role_id, db::EVERYONE_ROLE_ID.to_string());
    assert_eq!(rules[0].deny, send.to_string());
    assert_eq!(rules[1].role_id, proposal(channel, &role).role_id);
    assert_eq!(rules[1].allow, send.to_string());
    assert_eq!(rules[1].deny, proposal(channel, &role).deny);
    assert_eq!(guest.channel_overrides(channel).await.unwrap().len(), 1);
    task.abort();
}

#[tokio::test]
async fn saved_grants_and_revocations_apply_live_and_stale_edits_do_not_write() {
    let world = World::new().await;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    let member = own_id(&guest);
    let mut events = guest.subscribe();
    let channel = named(&owner.state().read(), "general", v1::ChannelKind::Text);
    let role = owner
        .create_role(v1::CreateRole {
            name: "Helper".into(),
            permissions: Permissions::MANAGE_MESSAGES.bits(),
            position: 1,
            ..Default::default()
        })
        .await
        .unwrap();
    let assign = v1::SetUserRoles {
        user_id: wire(member),
        role_ids: vec![role.id.clone()],
        expected: Some(v1::ExpectedAssignments {
            role_ids: vec![wire(db::EVERYONE_ROLE_ID)],
        }),
    };
    owner.set_user_roles(assign.clone()).await.unwrap();
    until(&guest, &mut events, |s| {
        s.permissions(channel) == Some(Permissions::EVERYONE | Permissions::MANAGE_MESSAGES)
    })
    .await;
    conflict(
        &owner
            .set_user_roles(v1::SetUserRoles {
                role_ids: vec![],
                ..assign
            })
            .await
            .unwrap_err(),
    );
    let edit = v1::UpdateRole {
        role_id: role.id.clone(),
        expected: Some(v1::ExpectedRoleFields {
            name: role.name,
            permissions: role.permissions,
            color: role.color,
        }),
        permissions: Some(Permissions::KICK_MEMBERS.bits()),
        ..Default::default()
    };
    owner.update_role(edit.clone()).await.unwrap();
    until(&guest, &mut events, |s| {
        s.permissions(channel) == Some(Permissions::EVERYONE | Permissions::KICK_MEMBERS)
    })
    .await;
    conflict(
        &owner
            .update_role(v1::UpdateRole {
                permissions: Some(0),
                ..edit
            })
            .await
            .unwrap_err(),
    );
    owner
        .set_user_roles(v1::SetUserRoles {
            user_id: wire(member),
            role_ids: vec![],
            expected: Some(v1::ExpectedAssignments {
                role_ids: vec![role.id],
            }),
        })
        .await
        .unwrap();
    until(&guest, &mut events, |s| {
        s.permissions(channel) == Some(Permissions::EVERYONE)
    })
    .await;
}
