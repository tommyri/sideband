use super::*;
use ss_client_core::{Client, ServerAddr, State as ClientState};
use ss_net::{pins::PinStore, server::Endpoint, tls};
use std::{sync::Arc, time::Duration};
struct World {
    owner: AppState,
    guest: AppState,
    key: String,
    task: tokio::task::JoinHandle<()>,
    _dir: tempfile::TempDir,
}
impl World {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let pool = Arc::new(
            ss_server::db::Pool::open(dir.path().join("server.db"))
                .await
                .unwrap(),
        );
        let invite = ss_server::auth::ensure_owner_invite(&pool)
            .await
            .unwrap()
            .unwrap();
        let identity = tls::generate_self_signed(dir.path()).await.unwrap();
        let fingerprint = tls::fingerprint(identity.certificates[0].as_ref());
        let endpoint = Endpoint::bind("127.0.0.1:0".parse().unwrap(), identity).unwrap();
        let address = ServerAddr::new("127.0.0.1", endpoint.local_addr().unwrap().port()).unwrap();
        let key = address.id().unwrap();
        let server = Arc::new(ss_server::connection::Server::open(pool).await.unwrap());
        let task = tokio::spawn(server.run(endpoint));
        let owner = AppState::open(&dir.path().join("owner")).unwrap();
        owner.pins.set(&key, fingerprint).unwrap();
        let client = Client::connect_with_storage(
            address.clone(),
            crate::test_support::member(&address, "owner", &invite),
            owner.pins.clone(),
            owner.storage.clone(),
        )
        .await
        .unwrap();
        let invite = client
            .create_invite(v1::CreateInvite::default())
            .await
            .unwrap();
        owner.clients().insert(client).unwrap();
        let guest = AppState::open(&dir.path().join("guest")).unwrap();
        guest.pins.set(&key, fingerprint).unwrap();
        let client = Client::connect_with_storage(
            address.clone(),
            crate::test_support::member(&address, "guest", &invite.code),
            guest.pins.clone(),
            guest.storage.clone(),
        )
        .await
        .unwrap();
        guest.clients().insert(client).unwrap();
        Self {
            owner,
            guest,
            key: key.as_str().to_owned(),
            task,
            _dir: dir,
        }
    }
}
async fn wait(state: &AppState, server: &str, predicate: impl Fn(&ClientState) -> bool) {
    let client = state.client(&parse_server_id(server).unwrap()).unwrap();
    let mut events = client.subscribe();
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if predicate(&client.state().read()) {
                break;
            }
            events.recv().await.unwrap();
        }
    })
    .await
    .unwrap();
}

fn input(name: &str) -> RoleFields {
    RoleFields {
        name: name.into(),
        color: Some(0x12_34_56),
        permissions: Permissions::SEND_MESSAGES.bits().to_string(),
    }
}
#[allow(
    clippy::too_many_lines,
    reason = "one end-to-end scenario against a real server"
)]
#[tokio::test]
async fn real_bridge_roles_assignments_reorder_clear_and_delete() {
    let world = World::new().await;
    assert!(
        perform(
            &world.guest,
            &world.key,
            RoleAction::Create {
                fields: input("Denied")
            }
        )
        .await
        .is_err()
    );
    perform(
        &world.owner,
        &world.key,
        RoleAction::Create {
            fields: input("Helper"),
        },
    )
    .await
    .unwrap();
    wait(&world.guest, &world.key, |s| {
        s.roles.values().any(|r| r.name == "Helper")
    })
    .await;
    let (role, guest) = {
        let clients = world.guest.clients();
        let store = clients
            .get(&parse_server_id(&world.key).unwrap())
            .unwrap()
            .state();
        let state = store.read();
        (
            display(
                &state
                    .roles
                    .values()
                    .find(|r| r.name == "Helper")
                    .unwrap()
                    .id,
            )
            .unwrap(),
            display(&state.own_user.as_ref().unwrap().id).unwrap(),
        )
    };
    perform(
        &world.owner,
        &world.key,
        RoleAction::Assign {
            expected: vec![],
            member: guest.clone(),
            roles: vec![role.clone()],
        },
    )
    .await
    .unwrap();
    wait(&world.guest, &world.key, |s| {
        s.members
            .get(&parse(&guest).unwrap())
            .unwrap()
            .roles
            .contains(&wire(&role).unwrap())
    })
    .await;
    let mut edited = input("Guide");
    edited.color = None;
    perform(
        &world.owner,
        &world.key,
        RoleAction::Edit {
            expected: input("Helper"),
            role: role.clone(),
            fields: edited,
        },
    )
    .await
    .unwrap();
    wait(&world.guest, &world.key, |s| {
        s.roles
            .get(&parse(&role).unwrap())
            .is_some_and(|r| r.name == "Guide" && r.color.is_none())
    })
    .await;
    let stale = perform(
        &world.owner,
        &world.key,
        RoleAction::Edit {
            expected: input("Helper"),
            role: role.clone(),
            fields: input("Assistant"),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(stale.code, "stale_role");
    perform(
        &world.owner,
        &world.key,
        RoleAction::Move {
            role: role.clone(),
            before: None,
        },
    )
    .await
    .unwrap();
    wait(&world.guest, &world.key, |s| {
        s.roles
            .get(&parse(&role).unwrap())
            .is_some_and(|r| r.position == 0)
            && s.roles.values().filter(|r| r.position == 0).count() == 1
    })
    .await;
    perform(
        &world.owner,
        &world.key,
        RoleAction::Delete { role: role.clone() },
    )
    .await
    .unwrap();
    wait(&world.guest, &world.key, |s| {
        !s.roles.contains_key(&parse(&role).unwrap())
            && !s
                .members
                .get(&parse(&guest).unwrap())
                .unwrap()
                .roles
                .contains(&wire(&role).unwrap())
    })
    .await;
    world.task.abort();
}

/// A mask from a newer server: one bit this build has no name for.
fn newer_mask() -> u64 {
    let mask = Permissions::SEND_MESSAGES.bits() | 1 << 62;
    assert!(
        Permissions::from_bits(mask).is_none(),
        "bit 62 is unnamed here"
    );
    mask
}
#[test]
fn edits_keep_permission_bits_this_build_has_no_name_for() {
    let mut edited = input("Newer");
    edited.permissions = newer_mask().to_string();
    let (_, _, permissions) = fields(&edited).unwrap();
    assert_eq!(permissions, newer_mask());
    assert_eq!(mask(&newer_mask().to_string()).unwrap(), newer_mask());
    for bad in ["", "-1", "0x10", "18446744073709551616", "send"] {
        assert!(mask(bad).is_err(), "{bad:?} is not a mask");
    }
}
#[tokio::test]
async fn the_server_validates_the_bits_the_shell_passes_through() {
    let world = World::new().await;
    perform(
        &world.owner,
        &world.key,
        RoleAction::Create {
            fields: input("Helper"),
        },
    )
    .await
    .unwrap();
    wait(&world.owner, &world.key, |s| {
        s.roles.values().any(|r| r.name == "Helper")
    })
    .await;
    let role = {
        let client = world
            .owner
            .client(&parse_server_id(&world.key).unwrap())
            .unwrap();
        let store = client.state();
        let state = store.read();
        display(
            &state
                .roles
                .values()
                .find(|r| r.name == "Helper")
                .unwrap()
                .id,
        )
        .unwrap()
    };
    let mut edited = input("Helper");
    edited.permissions = newer_mask().to_string();
    let error = perform(
        &world.owner,
        &world.key,
        RoleAction::Edit {
            expected: input("Helper"),
            role,
            fields: edited,
        },
    )
    .await
    .unwrap_err();
    // This server does not know bit 62 either, so it refuses the edit.
    assert_eq!(error.code, "server_4", "{}", error.message);
    assert_eq!(error.message, "unknown permission bits");
    world.task.abort();
}

#[allow(
    clippy::too_many_lines,
    reason = "one fixture checked against every hierarchy rule"
)]
#[test]
fn snapshot_matches_server_hierarchy_and_administrator_bypass() {
    let own = Id::generate();
    let peer = Id::generate();
    let junior = Id::generate();
    let everyone = Id::generate();
    let manager = Id::generate();
    let helper = Id::generate();
    let admin = Id::generate();
    let user = |id: Id| v1::User {
        id: id.as_bytes().to_vec().into(),
        username: id.to_string(),
        ..Default::default()
    };
    let mut state = ClientState {
        connection: ConnectionState::Connected,
        own_user: Some(user(own)),
        ..Default::default()
    };
    for (id, name, position, permissions, is_default) in [
        (everyone, "Everyone", 0, Permissions::EVERYONE.bits(), true),
        (
            manager,
            "Manager",
            10,
            Permissions::MANAGE_ROLES.bits(),
            false,
        ),
        (helper, "Helper", 1, 0, false),
        (admin, "Admin", 2, 1, false),
    ] {
        state.roles.insert(
            id,
            v1::Role {
                id: id.as_bytes().to_vec().into(),
                name: name.into(),
                position,
                permissions,
                is_default,
                color: None,
            },
        );
    }
    for (id, roles) in [
        (own, vec![manager]),
        (peer, vec![manager]),
        (junior, vec![helper]),
    ] {
        state.members.insert(
            id,
            v1::Member {
                user: Some(user(id)),
                roles: roles
                    .into_iter()
                    .map(|id| id.as_bytes().to_vec().into())
                    .collect(),
                ..Default::default()
            },
        );
    }
    let projected = snapshot(&state, None).unwrap();
    assert!(projected.manage_roles);
    assert!(!projected.manage_channels);
    assert!(!projected.administrator);
    assert!(
        !projected
            .roles
            .iter()
            .find(|r| r.id == admin.to_string())
            .unwrap()
            .editable
    );
    assert!(
        !projected
            .members
            .iter()
            .find(|m| m.id == peer.to_string())
            .unwrap()
            .editable
    );
    assert!(
        !projected
            .members
            .iter()
            .find(|m| m.id == own.to_string())
            .unwrap()
            .editable
    );
    assert!(
        projected
            .members
            .iter()
            .find(|m| m.id == junior.to_string())
            .unwrap()
            .editable
    );
    state.members.get_mut(&own).unwrap().roles = vec![admin.as_bytes().to_vec().into()];
    let projected = snapshot(&state, None).unwrap();
    assert!(projected.administrator && projected.manage_channels);
    assert!(projected.roles.iter().all(|r| r.editable));
    assert!(projected.members.iter().all(|m| m.editable));
    // Emoji and reaction bits apply only where the server has the features.
    assert_eq!(projected.supports_custom_emoji, None);
    assert_eq!(projected.supports_reactions, None);
    state.server = Some(v1::ServerInfo {
        features: vec!["custom-emoji".into(), "reactions".into()],
        ..Default::default()
    });
    let projected = snapshot(&state, None).unwrap();
    assert_eq!(projected.supports_custom_emoji, Some(true));
    assert_eq!(projected.supports_reactions, Some(true));
    state.connection = ConnectionState::Disconnected;
    assert!(snapshot(&state, None).is_err());
}

async fn register_member(owner: &Client, pins: Arc<dyn PinStore>, name: &str) -> Client {
    let invite = owner
        .create_invite(v1::CreateInvite::default())
        .await
        .unwrap();
    Client::connect(
        owner.address().clone(),
        crate::test_support::member(owner.address(), name, &invite.code),
        pins,
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn new_moderator_can_kick_an_ordinary_member_but_cannot_ban_or_delete_channels() {
    let world = World::new().await;
    let key = parse_server_id(&world.key).unwrap();
    let owner = world.owner.client(&key).unwrap();
    let moderator = world.guest.client(&key).unwrap();
    let target = register_member(&owner, world.owner.pins.clone(), "listener").await;
    let target_id = target.state().read().own_user.as_ref().unwrap().id.clone();
    let moderator_id = moderator
        .state()
        .read()
        .own_user
        .as_ref()
        .unwrap()
        .id
        .clone();
    perform(
        &world.owner,
        &world.key,
        RoleAction::Create {
            fields: RoleFields {
                name: "Moderator".into(),
                color: None,
                permissions: Permissions::KICK_MEMBERS.bits().to_string(),
            },
        },
    )
    .await
    .unwrap();
    wait(&world.owner, &world.key, |s| {
        s.roles.values().any(|r| r.name == "Moderator")
    })
    .await;
    let role = owner
        .state()
        .read()
        .roles
        .values()
        .find(|r| r.name == "Moderator")
        .unwrap()
        .id
        .clone();
    perform(
        &world.owner,
        &world.key,
        RoleAction::Assign {
            expected: vec![],
            member: display(&moderator_id).unwrap(),
            roles: vec![display(&role).unwrap()],
        },
    )
    .await
    .unwrap();
    let member = Id::try_from(moderator_id.as_ref()).unwrap();
    wait(&world.guest, &world.key, |s| {
        s.members
            .get(&member)
            .is_some_and(|m| m.roles.contains(&role))
    })
    .await;
    let channel_id = owner
        .state()
        .read()
        .channels
        .values()
        .find(|c| c.kind == i32::from(v1::ChannelKind::Voice))
        .unwrap()
        .id
        .clone();
    let owner_id = owner.state().read().own_user.as_ref().unwrap().id.clone();
    for denied in [
        moderator
            .ban_user(v1::BanUser {
                user_id: target_id.clone(),
                ..Default::default()
            })
            .await,
        moderator
            .delete_channel(v1::DeleteChannel { channel_id })
            .await,
        moderator
            .kick_user(v1::KickUser {
                user_id: owner_id,
                ..Default::default()
            })
            .await,
    ] {
        assert!(
            matches!(denied, Err(ss_client_core::Error::Server { code, .. }) if code == i32::from(v1::ErrorCode::Forbidden)),
            "{denied:?}"
        );
    }
    moderator
        .kick_user(v1::KickUser {
            user_id: target_id,
            ..Default::default()
        })
        .await
        .unwrap();
    world.task.abort();
}
