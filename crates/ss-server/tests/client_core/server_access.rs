//! Exercise admission, protected reconnects and HTTP authorization against the
//! same QUIC listener and HTTPS router that a desktop member uses.
use super::*;
use ss_net::pins::ServerId;

#[derive(Default)]
struct Vault {
    password: Option<&'static str>,
    storage: MemoryStorage,
}

impl Storage for Vault {
    fn server_password(&self, _: &ServerId, _: bool) -> Result<Option<String>, Error> {
        Ok(Some(
            self.password
                .expect("unexpected password prompt")
                .to_owned(),
        ))
    }
    fn session(&self, id: &ServerId) -> Result<Option<String>, Error> {
        self.storage.session(id)
    }
    fn save_session(&self, id: &ServerId, token: &str) -> Result<(), Error> {
        self.storage.save_session(id, token)
    }
    fn last_server(&self) -> Result<Option<ServerAddr>, Error> {
        self.storage.last_server()
    }
    fn save_last_server(&self, address: &ServerAddr) -> Result<(), Error> {
        self.storage.save_last_server(address)
    }
}

async fn connect(
    world: &World,
    credentials: Credentials,
    password: Option<&'static str>,
) -> Result<Client, Error> {
    Client::connect_with_storage(
        world.address.clone(),
        credentials,
        world.pins.clone(),
        Arc::new(Vault {
            password,
            ..Default::default()
        }),
    )
    .await
}

#[tokio::test]
async fn open_enrollment_is_address_only_and_never_redeems_invitations() {
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let invite = owner
        .create_invite(v1::CreateInvite {
            max_uses: Some(1),
            expires_at: None,
        })
        .await
        .unwrap();
    let mut settings = owner.server_settings().await.unwrap().settings;
    assert_eq!(settings.registration_mode, "invite");
    assert!(!settings.server_password_required);
    settings.registration_mode = "open".into();
    let mut settings = owner
        .save_server_settings(&settings)
        .await
        .unwrap()
        .settings;
    let guest = connect(
        &world,
        common::credentials(&world.address, "visitor", ""),
        None,
    )
    .await
    .unwrap();
    let linked = connect(
        &world,
        common::credentials(&world.address, "linked", &invite.code),
        None,
    )
    .await
    .unwrap();
    assert!(linked.profile_devices().await.is_ok());
    assert!(guest.save_server_settings(&settings).await.is_err());
    {
        let mut conn = world.pool.read().await.unwrap();
        assert_eq!(
            db::invites::get_by_code(&mut conn, &invite.code)
                .await
                .unwrap()
                .unwrap()
                .uses,
            0
        );
    }
    settings.registration_mode = "closed".into();
    owner.save_server_settings(&settings).await.unwrap();
    assert!(
        connect(
            &world,
            common::credentials(&world.address, "late", &invite.code),
            None
        )
        .await
        .is_err()
    );
    guest.close().await;
    connect(
        &world,
        common::credentials(&world.address, "visitor", ""),
        None,
    )
    .await
    .unwrap();
    task.abort();
}

fn denied(result: Result<Client, Error>, reason: v1::ErrorCode) {
    let error = result.err().expect("connection should have failed");
    assert!(matches!(error, Error::Server { code, .. } if code == i32::from(reason)));
}

#[tokio::test]
async fn protected_open_checks_every_connection_and_keeps_live_grants_through_rotation() {
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let id = world.address.id().unwrap();
    let saved = world.storage.session(&id).unwrap().unwrap();
    let mut policy = owner.server_settings().await.unwrap().settings;
    policy.server_password_required = true;
    assert!(owner.save_server_settings(&policy).await.is_err());
    policy.registration_mode = "open".into();
    assert!(owner.save_server_settings(&policy).await.is_err());
    policy.server_password = Some("  ".into());
    assert!(owner.save_server_settings(&policy).await.is_err());
    policy.server_password = Some("first".into());
    let mut policy = owner.save_server_settings(&policy).await.unwrap().settings;
    assert!(policy.server_password.is_none());
    assert!(policy.server_password_required);
    policy.description = "Other edits keep protection".into();
    let mut policy = owner.save_server_settings(&policy).await.unwrap().settings;
    assert!(owner.profile_devices().await.is_ok());
    let auth = auth::Auth::new(world.pool.clone());
    assert!(auth.authenticate_bearer(&saved).await.is_err());
    let credentials = || common::credentials(&world.address, "friend", "");
    denied(
        Client::connect(world.address.clone(), credentials(), world.pins.clone()).await,
        v1::ErrorCode::ServerPasswordRequired,
    );
    denied(
        connect(&world, credentials(), Some("wrong")).await,
        v1::ErrorCode::ServerPasswordInvalid,
    );
    assert_eq!(
        db::users::count_members(&mut world.pool.read().await.unwrap())
            .await
            .unwrap(),
        1
    );
    let friend = connect(&world, credentials(), Some("first")).await.unwrap();
    let grant = friend.profile_device_access().unwrap();
    grant.list().await.unwrap();
    policy.server_password = Some("second".into());
    let mut rotated = owner.save_server_settings(&policy).await.unwrap().settings;
    assert!(
        matches!(owner.save_server_settings(&policy).await, Err(Error::Server { code, .. }) if code == i32::from(v1::ErrorCode::Conflict))
    );
    grant.list().await.unwrap();
    owner.profile_devices().await.unwrap();
    let mut events = friend.subscribe();
    let connection = world.server.registry().connection_ids(own_id(&friend))[0];
    drop_without_lease(&world, connection);
    until(&friend, &mut events, |s| {
        s.connection.server_password_error() == Some(v1::ErrorCode::ServerPasswordInvalid as u32)
    })
    .await;
    friend.close().await;
    timeout(WAIT, async {
        while grant.list().await.is_ok() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    let session = || Credentials::Session(saved.clone());
    denied(
        connect(&world, session(), Some("first")).await,
        v1::ErrorCode::ServerPasswordInvalid,
    );
    let resumed = connect(&world, session(), Some("second")).await.unwrap();
    assert_eq!(own_id(&resumed), own_id(&owner));
    resumed.profile_devices().await.unwrap();
    rotated.server_password_required = false;
    resumed.save_server_settings(&rotated).await.unwrap();
    auth.authenticate_bearer(&saved).await.unwrap();
    connect(&world, session(), None).await.unwrap();
    task.abort();
}

#[tokio::test]
async fn password_rotation_preserves_voice_and_chat_until_each_member_disconnects() {
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let mut policy = owner.server_settings().await.unwrap().settings;
    policy.registration_mode = "open".into();
    policy.server_password_required = true;
    policy.server_password = Some("first".into());
    let mut policy = owner.save_server_settings(&policy).await.unwrap().settings;
    let credentials = |name| common::credentials(&world.address, name, "");
    let alice = connect(&world, credentials("alice"), Some("first"))
        .await
        .unwrap();
    let bob = connect(&world, credentials("bob"), Some("first"))
        .await
        .unwrap();
    let alice_id = own_id(&alice);
    let room = named(&owner.state().read(), "General", v1::ChannelKind::Voice);
    let speaking = VoiceSession::start(&alice, room, tone()).await.unwrap();
    let listening = VoiceSession::start(&bob, room, silent()).await.unwrap();
    let track = audio_tracks(&bob.state().read(), alice_id, room)[0].clone();
    hears(&listening, track.0, alice_id, WAIT).await;
    speaking.set_self_mute(true).await.unwrap();

    policy.server_password = Some("second".into());
    owner.save_server_settings(&policy).await.unwrap();
    let mut events = bob.subscribe();
    let _ = alice.send_message(post(room, "Still here?")).await.unwrap();
    until(&bob, &mut events, |s| unread::is_unread(s, room)).await;
    let _ = bob.send_message(post(room, "Yes!")).await.unwrap();
    speaking.set_self_mute(false).await.unwrap();
    hears(&listening, track.0, alice_id, WAIT).await;
    assert_eq!(
        audio_tracks(&bob.state().read(), alice_id, room),
        vec![track]
    );
    speaking.leave().await.unwrap();
    listening.leave().await.unwrap();
    alice.close().await;
    bob.close().await;

    for name in ["alice", "bob"] {
        denied(
            connect(&world, credentials(name), Some("first")).await,
            v1::ErrorCode::ServerPasswordInvalid,
        );
    }
    // The owner, both members and the two rejected passwords all share
    // one loopback address. Respect the normal sign-in budget for that peer.
    let retry = || connect(&world, credentials("alice"), Some("second"));
    let returned = match retry().await {
        Err(Error::Server {
            code,
            retry_after: Some(delay),
            ..
        }) if code == i32::from(v1::ErrorCode::RateLimited) => {
            tokio::time::sleep(delay + Duration::from_millis(20)).await;
            retry().await.unwrap()
        }
        result => result.unwrap(),
    };
    assert_eq!(own_id(&returned), alice_id);
    task.abort();
}
