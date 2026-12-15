//! Live settings through the same QUIC control stream and pinned HTTPS
//! session as the desktop, with an editor, a second manager and a member.
use super::*;

async fn manager(world: &World, owner: &Client) -> Client {
    let admin = world.named_guest(owner, "editor").await;
    let role = owner
        .create_role(v1::CreateRole {
            name: "Editors".into(),
            permissions: Permissions::MANAGE_SERVER.bits(),
            position: 1,
            ..Default::default()
        })
        .await
        .unwrap();
    owner
        .set_user_roles(v1::SetUserRoles {
            user_id: wire(own_id(&admin)),
            role_ids: vec![role.id],
        })
        .await
        .unwrap();
    admin
}

async fn profile_event(events: &mut broadcast::Receiver<ClientEvent>) -> v1::ServerSettingsChanged {
    timeout(WAIT, async {
        loop {
            if let ClientEvent::ServerSettingsChanged(change) = events.recv().await.unwrap() {
                return change;
            }
        }
    })
    .await
    .unwrap()
}

async fn limits_event(events: &mut broadcast::Receiver<ClientEvent>) -> v1::ReactionSettings {
    timeout(WAIT, async {
        loop {
            if let ClientEvent::ReactionLimitsChanged(change) = events.recv().await.unwrap() {
                return change.settings.unwrap();
            }
        }
    })
    .await
    .unwrap()
}

fn assert_editor(
    changes: &[v1::SettingsFieldChange],
    field: &str,
    actor: &Client,
    changed_at_ms: i64,
) {
    let change = changes.iter().find(|entry| entry.field == field).unwrap();
    let user = actor.state().read().own_user.clone().unwrap();
    assert_eq!(change.actor_name, user.display_name);
    assert_eq!(change.actor_username, user.username);
    assert_eq!(change.changed_at_ms, changed_at_ms);
}

#[tokio::test]
async fn profile_fields_keep_their_own_editors_across_saves_and_operator_overrides() {
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let admin = manager(&world, &owner).await;
    let original = owner.server_settings().await.unwrap();
    assert_eq!(original.field_changes, []);
    let mut input = original.settings;
    input.name = "Owner named this".into();
    input.icon_id = Some(owner.upload_server_icon(settings_icon()).await.unwrap());
    input.public_icon = true;
    let first = owner.save_server_settings(&input).await.unwrap();
    let owner_time = first.change.unwrap().changed_at_ms;
    assert_eq!(first.field_changes.len(), 3);
    let mut edited = first.settings;
    edited.description = "Second manager edited this".into();
    edited.registration_mode = "closed".into();
    edited.profile_sync = true;
    let second = admin.save_server_settings(&edited).await.unwrap();
    let admin_time = second.change.unwrap().changed_at_ms;
    assert_eq!(second.field_changes.len(), 6);
    for field in ["name", "iconId", "publicIcon"] {
        assert_editor(&second.field_changes, field, &owner, owner_time);
    }
    for field in ["description", "registrationMode", "profileSync"] {
        assert_editor(&second.field_changes, field, &admin, admin_time);
    }
    // A no-op and a rejected stale update must not take credit for any field.
    let same = owner.save_server_settings(&second.settings).await.unwrap();
    assert_eq!(same.field_changes, second.field_changes);
    assert!(admin.save_server_settings(&input).await.is_err());
    let read = admin.server_settings().await.unwrap();
    assert_eq!(read.field_changes, same.field_changes);
    // An out-of-band update has no recorded manager for the new name.
    {
        let mut conn = world.pool.write().await;
        db::settings::set(&mut conn, db::NAME, "Operator value")
            .await
            .unwrap();
    }
    let read = admin.server_settings().await.unwrap();
    assert_eq!(read.field_changes.len(), 5);
    assert!(!read.field_changes.iter().any(|c| c.field == "name"));
    task.abort();
}

#[tokio::test]
async fn limits_keep_separate_editors_and_hide_them_from_members_and_events() {
    let world = World::new().await;
    let owner = world.owner().await;
    let admin = manager(&world, &owner).await;
    let member = world.guest(&owner).await;
    let mut admin_events = admin.subscribe();
    let mut member_events = member.subscribe();
    let get = v1::GetReactionLimits {};
    let first = owner
        .set_reaction_limits(v1::SetReactionLimits {
            emoji_per_message: Some(4),
            per_member: None,
            expected_revision: owner.get_reaction_limits(get).await.unwrap().revision,
        })
        .await
        .unwrap();
    assert_eq!(first.field_changes.len(), 1);
    let second = admin
        .set_reaction_limits(v1::SetReactionLimits {
            emoji_per_message: Some(4),
            per_member: Some(2),
            expected_revision: first.revision,
        })
        .await
        .unwrap();
    assert_eq!(second.field_changes.len(), 2);
    assert_editor(
        &second.field_changes,
        "emojiPerMessage",
        &owner,
        first.change.unwrap().changed_at_ms,
    );
    assert_editor(
        &second.field_changes,
        "perMember",
        &admin,
        second.change.as_ref().unwrap().changed_at_ms,
    );
    assert_eq!(owner.get_reaction_limits(get).await.unwrap(), second);
    assert_eq!(
        member.get_reaction_limits(get).await.unwrap().field_changes,
        []
    );
    for events in [&mut admin_events, &mut member_events] {
        assert_eq!(limits_event(events).await.field_changes, []);
        assert_eq!(limits_event(events).await.field_changes, []);
    }
    // Simulate an out-of-band setting now above the operator's ceiling.
    {
        let mut conn = world.pool.write().await;
        db::settings::set(&mut conn, ss_server::reactions::MAX_EMOJI_KEY, "120")
            .await
            .unwrap();
    }
    let clamped = admin.get_reaction_limits(get).await.unwrap();
    assert_eq!(clamped.limits.unwrap().emoji_per_message, 100);
    assert_eq!(clamped.field_changes.len(), 1);
    assert_eq!(clamped.field_changes[0].field, "perMember");
    owner
        .set_user_roles(v1::SetUserRoles {
            user_id: wire(own_id(&admin)),
            role_ids: vec![],
        })
        .await
        .unwrap();
    assert_eq!(
        admin.get_reaction_limits(get).await.unwrap().field_changes,
        []
    );
}

#[tokio::test]
async fn profile_and_public_icon_follow_saves_revocation_and_fresh_welcome() {
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let admin = manager(&world, &owner).await;
    let member = world.guest(&owner).await;
    let mut admin_events = admin.subscribe();
    let mut member_events = member.subscribe();
    let mut views = member.state().subscribe_views();
    let stale = admin.server_settings().await.unwrap().settings;
    let mut input = owner.server_settings().await.unwrap().settings;
    input.name = "Current".into();
    input.description = "For managers only".into();
    input.public_icon = true;
    input.profile_sync = true;
    input.icon_id = Some(owner.upload_server_icon(settings_icon()).await.unwrap());
    let saved = owner.save_server_settings(&input).await.unwrap();

    let event = profile_event(&mut admin_events).await;
    let change = event.change.unwrap();
    assert_eq!(
        change.actor_name,
        owner.state().read().own_user.as_ref().unwrap().display_name
    );
    assert!(change.changed_at_ms > 0);
    assert_eq!(change.revision, saved.settings.revision);
    assert_eq!(saved.change.as_ref(), Some(&change));
    let fresh = admin.server_settings().await.unwrap();
    assert_eq!(fresh.change, Some(change));
    assert_eq!(fresh.settings.description, input.description);
    assert!(matches!(admin.save_server_settings(&stale).await,
        Err(Error::Server { code, .. }) if code == i32::from(v1::ErrorCode::Conflict)));

    let public = profile_event(&mut member_events).await;
    assert!(public.change.is_none());
    assert!(public.has_public_icon && public.profile_sync);
    let server = member.state().read().server.clone().unwrap();
    assert_eq!(server.name, "Current");
    assert!(server.has_public_icon);
    assert!(server.profile_sync);
    assert!(std::iter::from_fn(|| views.try_recv().ok()).any(|c| {
        c.views
            .contains(&ss_client_core::state::views::View::Status)
    }));
    let other = second_device(&world).await;
    assert_eq!(other.state().read().server.as_ref(), Some(&server));

    owner
        .set_user_roles(v1::SetUserRoles {
            user_id: wire(own_id(&admin)),
            role_ids: vec![],
        })
        .await
        .unwrap();
    let mut settings = saved.settings;
    settings.public_icon = false;
    settings.profile_sync = false;
    owner.save_server_settings(&settings).await.unwrap();
    let revoked = profile_event(&mut admin_events).await;
    assert!(revoked.change.is_none());
    assert!(admin.server_settings().await.is_err());
    assert!(!revoked.has_public_icon && !revoked.profile_sync);
    assert_eq!(
        member.state().read().server.as_ref().unwrap().name,
        "Current"
    );
    let _ = profile_event(&mut member_events).await;
    assert!(
        !member
            .state()
            .read()
            .server
            .as_ref()
            .unwrap()
            .has_public_icon
    );
    task.abort();
}

#[tokio::test]
async fn concurrent_reaction_edits_have_one_winner_and_one_visible_revision() {
    let world = World::new().await;
    let owner = world.owner().await;
    let admin = manager(&world, &owner).await;
    let member = world.guest(&owner).await;
    let mut owner_events = owner.subscribe();
    let mut admin_events = admin.subscribe();
    let mut member_events = member.subscribe();
    let get = v1::GetReactionLimits {};
    let original = admin.get_reaction_limits(get).await.unwrap();
    assert_eq!(original.revision, "0");
    let left = v1::SetReactionLimits {
        emoji_per_message: Some(5),
        per_member: None,
        expected_revision: original.revision.clone(),
    };
    let right = v1::SetReactionLimits {
        emoji_per_message: None,
        per_member: Some(3),
        expected_revision: original.revision,
    };
    let (first, second) = tokio::join!(
        owner.set_reaction_limits(left),
        admin.set_reaction_limits(right)
    );
    let winner = match (first, second) {
        (Ok(value), Err(Error::Server { code, .. }))
        | (Err(Error::Server { code, .. }), Ok(value)) => {
            assert_eq!(code, i32::from(v1::ErrorCode::Conflict));
            value
        }
        other => panic!("expected exactly one rejected write, got {other:?}"),
    };
    assert_eq!(winner.revision, winner.change.as_ref().unwrap().revision);
    let mut broadcast = winner.clone();
    broadcast.field_changes.clear();
    assert_eq!(limits_event(&mut admin_events).await, broadcast);
    assert_eq!(limits_event(&mut owner_events).await, broadcast);
    assert_eq!(admin.get_reaction_limits(get).await.unwrap(), winner);
    let public = limits_event(&mut member_events).await;
    assert!(public.change.is_none());
    assert_eq!(public.limits, winner.limits);
    assert_eq!(member.get_reaction_limits(get).await.unwrap(), public);
    assert!(matches!(admin.set_reaction_limits(v1::SetReactionLimits {
        per_member: Some(4),
        ..Default::default()
    }).await, Err(Error::Server { code, .. }) if code == i32::from(v1::ErrorCode::Conflict)));
    assert_eq!(owner.get_reaction_limits(get).await.unwrap(), winner);
}
