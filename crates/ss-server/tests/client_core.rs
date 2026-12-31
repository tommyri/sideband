//! Real QUIC client/server integration; no audio devices or external network.
mod common;

use ss_client_core::{
    AudioConfig, AudioSource, Client, ClientEvent, ConnectionState, Credentials, Error, ServerAddr,
    State, TalkGate, VoiceSession,
    storage::{MemoryStorage, Storage},
    unread, v1,
    voice::Membership,
};
use ss_core::{Id, Permissions};
use ss_net::{
    pins::{MemoryPinStore, PinStore, ServerId},
    server::Endpoint,
    tls,
};
use ss_proto::validate::{id_from_bytes, id_to_bytes as wire};
use ss_server::{auth, connection::Server, db};
use std::{sync::Arc, time::Duration};
use tokio::{sync::broadcast, task::JoinHandle, time::timeout};

const WAIT: Duration = Duration::from_secs(12);
struct World {
    dir: tempfile::TempDir,
    pool: Arc<db::Pool>,
    endpoint: Endpoint,
    server: Arc<Server>,
    worker: JoinHandle<()>,
    address: ServerAddr,
    pins: Arc<MemoryPinStore>,
    storage: Arc<MemoryStorage>,
    invite: String,
}
impl World {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let pool = Arc::new(db::Pool::open(dir.path().join("test.db")).await.unwrap());
        let invite = auth::ensure_owner_invite(&pool).await.unwrap().unwrap();
        let identity = tls::generate_self_signed(dir.path()).await.unwrap();
        let fingerprint = tls::fingerprint(identity.certificates[0].as_ref());
        let endpoint = Endpoint::bind("127.0.0.1:0".parse().unwrap(), identity).unwrap();
        let address = ServerAddr::new("127.0.0.1", endpoint.local_addr().unwrap().port()).unwrap();
        let pins = Arc::new(MemoryPinStore::default());
        pins.set(&address.id().unwrap(), fingerprint).unwrap();
        let server = Arc::new(Server::open(pool.clone()).await.unwrap());
        let worker = tokio::spawn(server.clone().run(endpoint.clone()));
        Self {
            dir,
            pool,
            endpoint,
            server,
            worker,
            address,
            pins,
            storage: Arc::default(),
            invite,
        }
    }
    async fn owner(&self) -> Client {
        Client::connect_with_storage(
            self.address.clone(),
            common::credentials(&self.address, "owner", &self.invite),
            self.pins.clone(),
            self.storage.clone(),
        )
        .await
        .unwrap()
    }
    async fn guest(&self, owner: &Client) -> Client {
        self.named_guest(owner, "guest").await
    }
    async fn named_guest(&self, owner: &Client, name: &str) -> Client {
        let invite = owner
            .create_invite(v1::CreateInvite {
                max_uses: Some(1),
                expires_at: None,
            })
            .await
            .unwrap();
        Client::connect(
            self.address.clone(),
            common::credentials(&self.address, name, &invite.code),
            self.pins.clone(),
        )
        .await
        .unwrap()
    }
    async fn restart(&mut self) {
        self.restart_after(Duration::ZERO).await;
    }
    async fn restart_after(&mut self, outage: Duration) {
        let addr = self.endpoint.local_addr().unwrap();
        // As `serve` does on shutdown, so clients start their backoff over.
        self.endpoint
            .close(ss_server::registry::CLOSE_SHUTDOWN, b"forced restart");
        self.worker.abort();
        let _ = (&mut self.worker).await;
        self.endpoint.wait_idle().await;
        let identity = tls::generate_self_signed(self.dir.path()).await.unwrap();
        // Drop the old socket before rebinding the same UDP address.
        let replacement = Endpoint::bind(
            "127.0.0.1:0".parse().unwrap(),
            tls::generate_self_signed(self.dir.path()).await.unwrap(),
        )
        .unwrap();
        let old = std::mem::replace(&mut self.endpoint, replacement);
        drop(old);
        tokio::time::sleep(outage).await;
        self.server = Arc::new(Server::open(self.pool.clone()).await.unwrap());
        self.endpoint = timeout(WAIT, async {
            loop {
                match Endpoint::bind(
                    addr,
                    tls::TlsConfig {
                        certificates: identity.certificates.clone(),
                        private_key: identity.private_key.clone_key(),
                    },
                ) {
                    Ok(endpoint) => break endpoint,
                    Err(ss_net::Error::Io(error))
                        if error.kind() == std::io::ErrorKind::AddrInUse =>
                    {
                        tokio::time::sleep(Duration::from_millis(10)).await;
                    }
                    Err(error) => panic!("restart bind: {error}"),
                }
            }
        })
        .await
        .unwrap();
        self.worker = tokio::spawn(self.server.clone().run(self.endpoint.clone()));
    }
}
impl Drop for World {
    fn drop(&mut self) {
        self.endpoint.close(0, b"test done");
        self.worker.abort();
    }
}
async fn until(
    client: &Client,
    events: &mut broadcast::Receiver<ClientEvent>,
    predicate: impl Fn(&State) -> bool,
) {
    timeout(WAIT, async {
        loop {
            if predicate(&client.state().read()) {
                break;
            }
            let _ = events.recv().await.unwrap();
        }
    })
    .await
    .unwrap_or_else(|_| panic!("state: {:?}", client.state().snapshot()));
}
fn named(state: &State, name: &str, kind: v1::ChannelKind) -> Id {
    *state
        .channels
        .iter()
        .find(|(_, c)| c.name == name && c.kind == i32::from(kind))
        .unwrap()
        .0
}
fn post(channel: Id, content: &str) -> v1::SendMessage {
    v1::SendMessage {
        channel_id: wire(channel),
        content: content.into(),
        nonce: Some(content.into()),
        ..Default::default()
    }
}

async fn sign_in_profile(world: &World, device: u8, invite: &str) -> Result<Client, Error> {
    let profile = ss_client_core::profile::ProfileCredentials::new(
        &[1; 32],
        &[device; 32],
        &world.address.id()?,
        "profile_owner".into(),
        invite.into(),
    )?;
    Client::connect_with_storage(
        world.address.clone(),
        Credentials::Profile(Box::new(profile)),
        world.pins.clone(),
        world.storage.clone(),
    )
    .await
}

#[tokio::test]
async fn profile_membership_survives_restart_and_device_revocation_ends_its_sessions() {
    let mut world = World::new().await;
    assert!(matches!(sign_in_profile(&world, 2, "invalid").await,
        Err(Error::Server { code, .. }) if code == i32::from(v1::ErrorCode::Invalid)));
    let first = sign_in_profile(&world, 2, &world.invite).await.unwrap();
    let member = own_id(&first);
    let general = named(&first.state().read(), "general", v1::ChannelKind::Text);
    assert_eq!(
        first.state().read().permissions(general),
        Some(Permissions::all())
    );
    first.close().await;

    world.restart().await;
    // New client, same two local roots, no invite or saved session needed.
    let returned = sign_in_profile(&world, 2, "").await.unwrap();
    assert_eq!(own_id(&returned), member);
    assert_eq!(
        returned.state().read().permissions(general),
        Some(Permissions::all())
    );
    assert!(matches!(sign_in_profile(&world, 3, &world.invite).await,
        Err(Error::Server { code, .. }) if code == i32::from(v1::ErrorCode::Unauthenticated)));
    let token = world
        .storage
        .session(&world.address.id().unwrap())
        .unwrap()
        .unwrap();
    let devices = auth::list_profile_devices(&world.pool, "profile_owner")
        .await
        .unwrap();
    assert_eq!(devices.len(), 1);
    assert_eq!(
        auth::revoke_profile_device(&world.pool, "profile_owner", devices[0].id)
            .await
            .unwrap(),
        2
    );
    let auth = auth::Auth::new(world.pool.clone());
    assert!(matches!(
        auth.authenticate_bearer(&token).await,
        Err(auth::Error::Unauthenticated)
    ));
    assert!(matches!(sign_in_profile(&world, 2, &world.invite).await,
        Err(Error::Server { code, .. }) if code == i32::from(v1::ErrorCode::Unauthenticated)));
    returned.close().await;
}

#[tokio::test]
async fn profile_registration_obeys_closed_registration_and_existing_member_bans() {
    let world = World::new().await;
    let owner = world.owner().await;
    let invite = owner
        .create_invite(v1::CreateInvite {
            max_uses: Some(1),
            expires_at: None,
        })
        .await
        .unwrap();
    let set_mode = async |value: &str| {
        let mut conn = world.pool.write().await;
        db::settings::set(&mut conn, db::REGISTRATION_MODE, value)
            .await
            .unwrap();
    };
    set_mode("closed").await;
    assert!(matches!(sign_in_profile(&world, 2, &invite.code).await,
        Err(Error::Server { code, .. }) if code == i32::from(v1::ErrorCode::Invalid)));
    set_mode(db::REGISTRATION_INVITE).await;
    let member = sign_in_profile(&world, 2, &invite.code).await.unwrap();
    let general = named(&member.state().read(), "general", v1::ChannelKind::Text);
    assert_eq!(
        member.state().read().permissions(general),
        Some(Permissions::EVERYONE)
    );
    let id = own_id(&member);
    member.close().await;
    set_mode("closed").await;
    let returned = sign_in_profile(&world, 2, &invite.code).await.unwrap();
    assert_eq!(own_id(&returned), id);
    returned.close().await;
    ss_server::handlers::ban_account(&world.pool, "profile_owner", Some("test ban"))
        .await
        .unwrap();
    assert!(matches!(sign_in_profile(&world, 2, &invite.code).await,
        Err(Error::Server { code, .. }) if code == i32::from(v1::ErrorCode::Banned)));
    owner.close().await;
}

fn backup_keys(world: &World, device: u8) -> ss_client_core::profile::ProfileCredentials {
    ss_client_core::profile::ProfileCredentials::new(
        &[1; 32],
        &[device; 32],
        &world.address.id().unwrap(),
        String::new(),
        String::new(),
    )
    .unwrap()
}

async fn recover_profile(
    world: &World,
    device: u8,
    member: Id,
    grant: v1::RecoveryGrant,
) -> Result<Client, Error> {
    Client::connect_with_storage(
        world.address.clone(),
        Credentials::Profile(Box::new(
            backup_keys(world, device).recovering(member, grant),
        )),
        world.pins.clone(),
        world.storage.clone(),
    )
    .await
}

fn assert_profile_refused(result: Result<Client, Error>, expected: v1::ErrorCode) {
    let Some(error) = result.err() else {
        panic!("expected profile refusal");
    };
    assert!(
        matches!(&error,Error::Server{code,..} if *code==i32::from(expected)),
        "unexpected result {error}"
    );
}

#[tokio::test]
async fn profile_recovery_authorizes_one_new_device_and_respects_revocation() {
    let world = World::new().await;
    let first = sign_in_profile(&world, 2, &world.invite).await.unwrap();
    let user = own_id(&first);
    first.close().await;
    let grant = backup_keys(&world, 2).recovery_grant(user, 0);
    let source = auth::list_profile_devices(&world.pool, "profile_owner")
        .await
        .unwrap()[0]
        .id;
    let new = recover_profile(&world, 3, user, grant.clone())
        .await
        .unwrap();
    assert_eq!(own_id(&new), user);
    let general = named(&new.state().read(), "general", v1::ChannelKind::Text);
    assert_eq!(
        new.state().read().permissions(general),
        Some(Permissions::all())
    );
    new.close().await;
    assert_eq!(
        auth::list_profile_devices(&world.pool, "profile_owner")
            .await
            .unwrap()
            .len(),
        2
    );
    auth::revoke_profile_device(&world.pool, "profile_owner", source)
        .await
        .unwrap();
    // An enrolled replacement is independent of its original device. An old
    // backup cannot authorize a third device once its source is removed.
    recover_profile(&world, 3, user, grant.clone())
        .await
        .unwrap()
        .close()
        .await;
    assert_profile_refused(
        recover_profile(&world, 4, user, grant).await,
        v1::ErrorCode::Unauthenticated,
    );
    let fresh = backup_keys(&world, 3).recovery_grant(user, 0);
    assert_profile_refused(
        recover_profile(&world, 2, user, fresh).await,
        v1::ErrorCode::Unauthenticated,
    );
}

#[tokio::test]
async fn a_revoked_mac_cannot_enroll_a_key_with_the_pcs_grant_it_kept() {
    // The Mac (device 2) joins first and hands the membership to the PC
    // (device 3). The PC then writes its own grant into the sync copy, which
    // the Mac can read until it is removed.
    let mut world = World::new().await;
    let mac = sign_in_profile(&world, 2, &world.invite).await.unwrap();
    let user = own_id(&mac);
    assert_eq!(mac.state().read().profile_grant_generation, Some(0));
    mac.close().await;
    let mac_device = auth::list_profile_devices(&world.pool, "profile_owner")
        .await
        .unwrap()[0]
        .id;
    let pc = recover_profile(
        &world,
        3,
        user,
        backup_keys(&world, 2).recovery_grant(user, 0),
    )
    .await
    .unwrap();
    pc.close().await;
    let kept = backup_keys(&world, 3).recovery_grant(user, 0);

    auth::revoke_profile_device(&world.pool, "profile_owner", mac_device)
        .await
        .unwrap();
    // A fresh key authorized by the Mac's membership root, with the PC's
    // pre-removal grant, is refused. Relabelling the grant doesn't help: the
    // PC's signature covers the generation.
    assert_profile_refused(
        recover_profile(&world, 4, user, kept.clone()).await,
        v1::ErrorCode::Unauthenticated,
    );
    let relabelled = v1::RecoveryGrant {
        generation: 1,
        ..kept.clone()
    };
    assert_profile_refused(
        recover_profile(&world, 4, user, relabelled).await,
        v1::ErrorCode::Unauthenticated,
    );
    // Revoking the removed device again cancels nothing further.
    auth::revoke_profile_device(&world.pool, "profile_owner", mac_device)
        .await
        .unwrap();
    // A restart also clears the per-address sign-in limiter.
    world.restart().await;

    // The PC learns the new generation when it signs in and re-signs its
    // grant, so a computer that was offline still receives the membership.
    let pc = sign_in_profile(&world, 3, "").await.unwrap();
    assert_eq!(own_id(&pc), user);
    assert_eq!(pc.state().read().profile_grant_generation, Some(1));
    pc.close().await;
    let current = backup_keys(&world, 3).recovery_grant(user, 1);
    let offline = recover_profile(&world, 5, user, current.clone())
        .await
        .unwrap();
    assert_eq!(own_id(&offline), user);
    offline.close().await;
    // The Mac's own key stays refused, even with a current grant.
    assert_profile_refused(
        recover_profile(&world, 2, user, current).await,
        v1::ErrorCode::Unauthenticated,
    );
    assert_eq!(
        auth::list_profile_devices(&world.pool, "profile_owner")
            .await
            .unwrap()
            .len(),
        2
    );
}

#[tokio::test]
async fn profile_recovery_and_recorded_login_never_register_on_a_reset_server() {
    // The restored file names a member id that this current server has never seen.
    let world = World::new().await;
    let user = Id::generate();
    let source = backup_keys(&world, 2).recovery_grant(user, 0);
    assert_profile_refused(
        recover_profile(&world, 3, user, source).await,
        v1::ErrorCode::Unauthenticated,
    );
    let keys = ss_client_core::profile::ProfileCredentials::new(
        &[1; 32],
        &[2; 32],
        &world.address.id().unwrap(),
        "old_member".into(),
        world.invite.clone(),
    )
    .unwrap()
    .existing_member(user);
    let refused = Client::connect_with_storage(
        world.address.clone(),
        Credentials::Profile(Box::new(keys)),
        world.pins.clone(),
        world.storage.clone(),
    )
    .await;
    assert_profile_refused(refused, v1::ErrorCode::Unauthenticated);
    // Even with a valid owner invite, both paths left the bootstrap invitation unconsumed.
    let owner = world.owner().await;
    assert_ne!(own_id(&owner), user);
    owner.close().await;
}

#[tokio::test]
async fn profile_recovery_rejects_other_members_an_unknown_source_and_bans() {
    let world = World::new().await;
    let first = sign_in_profile(&world, 2, &world.invite).await.unwrap();
    let user = own_id(&first);
    first.close().await;
    let grant = backup_keys(&world, 2).recovery_grant(user, 0);
    assert_profile_refused(
        recover_profile(&world, 3, Id::generate(), grant.clone()).await,
        v1::ErrorCode::Unauthenticated,
    );
    assert_profile_refused(
        recover_profile(
            &world,
            3,
            user,
            backup_keys(&world, 9).recovery_grant(user, 0),
        )
        .await,
        v1::ErrorCode::Unauthenticated,
    );
    ss_server::handlers::ban_account(&world.pool, "profile_owner", Some("test ban"))
        .await
        .unwrap();
    assert_profile_refused(
        recover_profile(&world, 3, user, grant).await,
        v1::ErrorCode::Banned,
    );
    assert_eq!(
        auth::list_profile_devices(&world.pool, "profile_owner")
            .await
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn snapshot_commands_events_persisted_session_and_drop() {
    let world = World::new().await;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    let mut owner_events = owner.subscribe();
    let mut guest_events = guest.subscribe();
    let general = named(&owner.state().read(), "general", v1::ChannelKind::Text);
    assert_eq!(
        owner.state().read().permissions(general),
        Some(Permissions::all())
    );
    assert_eq!(
        guest.state().read().permissions(general),
        Some(Permissions::EVERYONE)
    );
    let sent = owner
        .send_message(post(general, "hello core"))
        .await
        .unwrap();
    until(&guest, &mut guest_events, |s| {
        s.messages
            .get(&general)
            .is_some_and(|c| c.ordered().iter().any(|m| m.id == wire(sent)))
    })
    .await;
    until(&owner, &mut owner_events, |s| {
        s.messages
            .get(&general)
            .is_some_and(|c| c.ordered().len() == 1)
    })
    .await;
    owner
        .edit_message(v1::EditMessage {
            message_id: wire(sent),
            content: "edited".into(),
            ..Default::default()
        })
        .await
        .unwrap();
    until(&guest, &mut guest_events, |s| {
        s.messages[&general].ordered()[0].content == "edited"
    })
    .await;
    let created = owner
        .create_channel(v1::CreateChannel {
            name: "new channel".into(),
            kind: v1::ChannelKind::Text.into(),
            ..Default::default()
        })
        .await
        .unwrap();
    until(&guest, &mut guest_events, |s| {
        s.channels.contains_key(&created)
    })
    .await;
    owner
        .delete_channel(v1::DeleteChannel {
            channel_id: wire(created),
        })
        .await
        .unwrap();
    until(&guest, &mut guest_events, |s| {
        !s.channels.contains_key(&created)
    })
    .await;
    assert_eq!(
        world.storage.last_server().unwrap(),
        Some(world.address.clone())
    );
    let saved = Client::connect_with_storage(
        world.address.clone(),
        Credentials::Saved,
        world.pins.clone(),
        world.storage.clone(),
    )
    .await
    .unwrap();
    assert_eq!(saved.state().read().own_user, owner.state().read().own_user);
    let user = id_from_bytes(&owner.state().read().own_user.as_ref().unwrap().id).unwrap();
    drop(saved);
    owner.close().await;
    drop(guest);
    timeout(WAIT, async {
        while !world.server.registry().connection_ids(user).is_empty() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn voice_session_routes_test_tone_and_releases_workers() {
    let world = World::new().await;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    let voice = named(&owner.state().read(), "General", v1::ChannelKind::Voice);
    let sender = VoiceSession::start(
        &owner,
        voice,
        AudioConfig {
            source: AudioSource::Test,
            gate: TalkGate::OpenMic,
            ..AudioConfig::default()
        },
    )
    .await
    .unwrap();
    let receiver = VoiceSession::start(
        &guest,
        voice,
        AudioConfig {
            source: AudioSource::Silent,
            ..AudioConfig::default()
        },
    )
    .await
    .unwrap();

    timeout(WAIT, async {
        loop {
            if receiver.stats().output_rms > 0.01 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();

    sender.set_self_mute(true).await.unwrap();
    timeout(WAIT, async {
        loop {
            let stats = receiver.stats();
            if stats.output_rms < 0.001 && stats.speakers.iter().all(|speaker| !speaker.speaking) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    sender.set_self_mute(false).await.unwrap();
    receiver.set_self_deaf(true).await.unwrap();
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert!(receiver.stats().output_rms < 0.001);
    sender.leave().await.unwrap();
    receiver.leave().await.unwrap();

    for _ in 0..50 {
        let session = VoiceSession::start(
            &owner,
            voice,
            AudioConfig {
                source: AudioSource::Silent,
                ..AudioConfig::default()
            },
        )
        .await
        .unwrap();
        session.leave().await.unwrap();
        tokio::time::sleep(Duration::from_millis(60)).await;
    }
}

/// Waits for the open-mic tone to stop, then requires a full second with no
/// encoded frame. Published stats lag the worker by up to 500 ms.
async fn assert_transmission_stopped(session: &VoiceSession, own: Id) {
    timeout(Duration::from_millis(200), async {
        while session.speaking_users().contains(&own) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the talk gate stays open after mute returned");
    tokio::time::sleep(Duration::from_millis(600)).await;
    let before = session.stats().sent_packets;
    for _ in 0..50 {
        assert!(!session.speaking_users().contains(&own), "gate reopened");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(
        session.stats().sent_packets,
        before,
        "frames sent while muted"
    );
}

#[tokio::test]
async fn mute_closes_the_gate_before_the_server_and_reconciles_after_reconnect() {
    let mut world = World::new().await;
    let owner = world.owner().await;
    let mut events = owner.subscribe();
    let own_bytes = owner.state().read().own_user.as_ref().unwrap().id.clone();
    let own = id_from_bytes(&own_bytes).unwrap();
    let voice = named(&owner.state().read(), "General", v1::ChannelKind::Voice);
    let session = VoiceSession::start(
        &owner,
        voice,
        AudioConfig {
            source: AudioSource::Test,
            gate: TalkGate::OpenMic,
            ..AudioConfig::default()
        },
    )
    .await
    .unwrap();
    let talking = || async {
        timeout(WAIT, async {
            while !session.speaking_users().contains(&own) {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap();
    };
    talking().await;

    // The gate closes when mute is requested, before the server round trip.
    let pending = session.set_self_mute(true);
    assert!(session.self_muted());
    assert_transmission_stopped(&session, own).await;
    pending.await.unwrap();
    session.set_self_mute(false).await.unwrap();
    talking().await;

    // While reconnecting the server cannot be told, but the microphone stops.
    world.restart().await;
    until(&owner, &mut events, |s| {
        matches!(s.connection, ConnectionState::Reconnecting { .. })
    })
    .await;
    assert!(matches!(
        session.set_self_mute(true).await,
        Err(Error::Disconnected)
    ));
    assert!(session.self_muted());
    // An unmute the server never confirmed leaves the gate closed.
    assert!(session.set_self_mute(false).await.is_err());
    assert!(session.self_muted());
    assert_transmission_stopped(&session, own).await;
    until(&owner, &mut events, |s| {
        s.connection == ConnectionState::Connected
            && s.voice_states
                .values()
                .any(|v| v.user_id == own_bytes && v.channel_id == Some(wire(voice)) && v.self_mute)
    })
    .await;
    assert_transmission_stopped(&session, own).await;

    // Unmuting still waits for the server, then reopens the gate.
    session.set_self_mute(false).await.unwrap();
    talking().await;
    session.leave().await.unwrap();
}

fn tone() -> AudioConfig {
    AudioConfig {
        source: AudioSource::Test,
        gate: TalkGate::OpenMic,
        ..AudioConfig::default()
    }
}
fn silent() -> AudioConfig {
    AudioConfig {
        source: AudioSource::Silent,
        ..AudioConfig::default()
    }
}
fn own_id(client: &Client) -> Id {
    id_from_bytes(&client.state().read().own_user.as_ref().unwrap().id).unwrap()
}
/// The owner's account signed in on another device: its own session and
/// connection.
async fn second_device(world: &World) -> Client {
    Client::connect(
        world.address.clone(),
        common::credentials(&world.address, "owner", ""),
        world.pins.clone(),
    )
    .await
    .unwrap()
}
/// `(track, conn)` for each audio track `user` publishes in `channel`.
fn audio_tracks(state: &State, user: Id, channel: Id) -> Vec<(u32, bytes::Bytes)> {
    state
        .tracks
        .values()
        .filter(|t| {
            t.kind == i32::from(v1::TrackKind::Audio)
                && t.user_id == wire(user)
                && t.channel_id == wire(channel)
        })
        .map(|t| (t.track_id, t.conn_id.clone()))
        .collect()
}
/// Waits until `session` plays `track` as speech from `user`.
async fn hears(session: &VoiceSession, track: u32, user: Id, within: Duration) {
    timeout(within, async {
        while !session
            .stats()
            .speakers
            .iter()
            .any(|s| s.track == track && s.user == user && s.speaking)
        {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap_or_else(|_| {
        panic!(
            "track {track} from {user} not heard: {:?}",
            session.stats().speakers
        )
    });
}
/// Closes `conn` from the server side as a slow consumer. The server drops
/// its voice seat at once, without a resume lease: the same state as a
/// reconnect after the 60 s lease expired.
fn drop_without_lease(world: &World, conn: Id) {
    let registry = world.server.registry();
    let grace = registry.slow_after();
    registry.set_slow_after(Duration::ZERO);
    // The server's writer shares this current-thread runtime, so the queue
    // fills without being drained.
    for _ in 0..=ss_server::registry::OUTBOUND_CAPACITY {
        registry.enqueue(
            conn,
            v1::ServerEnvelope {
                request_id: 0,
                msg: Some(v1::server_envelope::Msg::ServerNotice(v1::ServerNotice {
                    text: "filler".into(),
                })),
            },
        );
    }
    registry.set_slow_after(grace);
}

/// `(conn, channel)` for each voice seat `user` holds.
fn seats(state: &State, user: Id) -> Vec<(bytes::Bytes, bytes::Bytes)> {
    state
        .voice_states
        .values()
        .filter(|v| v.user_id == wire(user))
        .filter_map(|v| Some((v.conn_id.clone(), v.channel_id.clone()?)))
        .collect()
}
async fn voice_channel(owner: &Client, name: &str) -> Id {
    owner
        .create_channel(v1::CreateChannel {
            name: name.into(),
            kind: v1::ChannelKind::Voice.into(),
            ..Default::default()
        })
        .await
        .unwrap()
}

async fn reconnected(client: &Client, events: &mut broadcast::Receiver<ClientEvent>) {
    until(client, events, |s| {
        matches!(s.connection, ConnectionState::Reconnecting { .. })
    })
    .await;
    until(client, events, |s| {
        s.connection == ConnectionState::Connected
    })
    .await;
}

#[tokio::test]
async fn diagnostics_only_sample_the_authenticated_path_and_reset_on_resume() {
    let mut world = World::new().await;
    let owner = world.owner().await;
    let guest = Arc::new(world.guest(&owner).await);
    let mut events = guest.subscribe();
    let id = guest.state().read().own_conn.unwrap().to_string();
    let generation = guest.state().read().generation;
    let path = || {
        world
            .server
            .registry()
            .diagnostics()
            .into_iter()
            .find(|row| row["connectionId"] == id)
            .unwrap()
    };
    let before = path();
    assert!(
        guest
            .diagnostics()
            .and_then(|s| s.peer_sent_packets)
            .is_none()
    );
    guest.request_peer_stats();
    let (sent, lost) = timeout(WAIT, async {
        loop {
            if let Some(counts) = guest
                .diagnostics()
                .and_then(|s| s.peer_sent_packets.zip(s.peer_lost_packets))
            {
                break counts;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    let after = path();
    assert!(before["sentPackets"].as_u64().unwrap() <= sent);
    assert!(sent > 0 && sent <= after["sentPackets"].as_u64().unwrap());
    assert!(before["lostPackets"].as_u64().unwrap() <= lost);
    assert!(lost <= after["lostPackets"].as_u64().unwrap());

    world.restart().await;
    until(&guest, &mut events, |state| {
        state.generation != generation && state.connection == ConnectionState::Connected
    })
    .await;
    let resumed = guest.diagnostics().unwrap();
    assert_eq!(resumed.peer_sent_packets, None);
    assert_eq!(resumed.peer_lost_packets, None);
    assert_eq!(resumed.receive_bps, None);
    let summary = guest.connection_diagnostics();
    assert_eq!(summary.reconnects, 1);
    assert_eq!(summary.last_disconnect, Some("Server shut down"));
}

/// The server keeps one voice seat per user: joining on a second device
/// takes the seat from the first. A device that lost the seat, while away or
/// while connected, must not take it back when it reconnects. The device
/// holding it gets it back after losing it with no lease to resume.
#[tokio::test]
async fn one_accounts_devices_share_its_voice_seat_across_reconnects() {
    let world = World::new().await;
    let phone = world.owner().await;
    let listener = world.guest(&phone).await;
    let laptop = second_device(&world).await;
    let own = own_id(&phone);
    let general = named(&phone.state().read(), "General", v1::ChannelKind::Voice);
    let mut listener_events = listener.subscribe();
    let other = voice_channel(&phone, "Other").await;
    let mut phone_events = phone.subscribe();
    let mut laptop_events = laptop.subscribe();
    until(&laptop, &mut laptop_events, |s| {
        s.channels.contains_key(&other)
    })
    .await;
    // Guild channel diffs are debounced per session, so each client learns of
    // the new channel on its own schedule.
    until(&listener, &mut listener_events, |s| {
        s.channels.contains_key(&other)
    })
    .await;
    let listening = VoiceSession::start(&listener, other, silent())
        .await
        .unwrap();
    let phone_voice = VoiceSession::start(&phone, general, silent())
        .await
        .unwrap();
    let (phone_conn, _) = seats(&phone.state().read(), own)[0].clone();

    // The laptop joins while the phone is away; the phone stays out.
    drop_without_lease(&world, id_from_bytes(&phone_conn).unwrap());
    until(&phone, &mut phone_events, |s| {
        matches!(s.connection, ConnectionState::Reconnecting { .. })
    })
    .await;
    let laptop_voice = VoiceSession::start(&laptop, other, tone()).await.unwrap();
    let (track, laptop_conn) = audio_tracks(&laptop.state().read(), own, other)[0].clone();
    until(&phone, &mut phone_events, |s| {
        s.connection == ConnectionState::Connected
    })
    .await;
    assert_eq!(
        seats(&phone.state().read(), own),
        [(laptop_conn.clone(), wire(other))],
        "the phone took the seat back after it reconnected"
    );
    hears(&listening, track, own, WAIT).await;

    // The phone joins again and takes the seat while the laptop is
    // connected; the laptop then reconnects and stays out.
    drop(phone_voice);
    let _phone_voice = VoiceSession::start(&phone, other, tone()).await.unwrap();
    until(&laptop, &mut laptop_events, |s| {
        let seats = seats(s, own);
        seats.len() == 1 && seats[0].0 != laptop_conn
    })
    .await;
    let (phone_track, phone_conn) = audio_tracks(&phone.state().read(), own, other)[0].clone();
    drop(laptop_voice);
    drop_without_lease(&world, id_from_bytes(&laptop_conn).unwrap());
    reconnected(&laptop, &mut laptop_events).await;
    assert_eq!(
        seats(&laptop.state().read(), own),
        [(phone_conn.clone(), wire(other))],
        "the laptop took the seat back after it reconnected"
    );
    hears(&listening, phone_track, own, WAIT).await;

    // The phone loses its seat with no lease to resume, as after the 60 s
    // lease, and is back in voice on its new connection with its own track.
    drop_without_lease(&world, id_from_bytes(&phone_conn).unwrap());
    reconnected(&phone, &mut phone_events).await;
    let seats = seats(&phone.state().read(), own);
    assert_eq!(seats.len(), 1);
    assert_ne!(seats[0].0, phone_conn);
    assert_eq!(seats[0].1, wire(other));
    let (track, conn) = audio_tracks(&phone.state().read(), own, other)[0].clone();
    assert_eq!(conn, seats[0].0);
    hears(&listening, track, own, WAIT).await;
}

#[tokio::test]
async fn a_moved_member_rejoins_the_channel_it_was_moved_to_after_a_restart() {
    let mut world = World::new().await;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    let user = own_id(&guest);
    let general = named(&owner.state().read(), "General", v1::ChannelKind::Voice);
    let other = voice_channel(&owner, "Other").await;
    let mut events = guest.subscribe();
    guest
        .join_voice(v1::JoinVoice {
            channel_id: wire(general),
            self_mute: true,
            self_deaf: false,
        })
        .await
        .unwrap();
    owner
        .move_user(v1::MoveUser {
            user_id: wire(user),
            channel_id: wire(other),
        })
        .await
        .unwrap();
    until(&guest, &mut events, |s| {
        seats(s, user)
            .iter()
            .any(|(_, channel)| *channel == wire(other))
    })
    .await;
    world.restart().await;
    until(&guest, &mut events, |s| {
        matches!(s.connection, ConnectionState::Reconnecting { .. })
    })
    .await;
    until(&guest, &mut events, |s| {
        s.connection == ConnectionState::Connected && !seats(s, user).is_empty()
    })
    .await;
    assert_eq!(seats(&guest.state().read(), user)[0].1, wire(other));
}

/// Polls the call's reconcile step until it reports something other than
/// [`Membership::Seated`].
async fn changed(session: &VoiceSession) -> Membership {
    timeout(WAIT, async {
        loop {
            match session.reconcile() {
                Membership::Seated => tokio::time::sleep(Duration::from_millis(10)).await,
                other => break other,
            }
        }
    })
    .await
    .expect("the call stayed seated")
}

async fn music_channel(owner: &Client) -> Id {
    owner
        .create_channel(v1::CreateChannel {
            name: "Stage".into(),
            kind: v1::ChannelKind::Voice.into(),
            voice: Some(v1::VoiceSettings {
                profile: v1::VoiceProfile::Music.into(),
                ..Default::default()
            }),
            ..Default::default()
        })
        .await
        .unwrap()
}

async fn press_and_wait_for_speech(session: &VoiceSession, user: Id) {
    session.set_ptt(true);
    timeout(WAIT, async {
        while !session.speaking_users().contains(&user) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("a fresh press should transmit");
}

#[tokio::test]
async fn moderator_mute_stops_ptt_locally_until_a_fresh_press() {
    let world = World::new().await;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    let user = own_id(&guest);
    let voice = named(&guest.state().read(), "General", v1::ChannelKind::Voice);
    let session = VoiceSession::start(
        &guest,
        voice,
        AudioConfig {
            gate: TalkGate::PushToTalk,
            release_delay: Duration::from_secs(2),
            ..tone()
        },
    )
    .await
    .unwrap();
    let mut events = guest.subscribe();
    press_and_wait_for_speech(&session, user).await;
    session.set_ptt(false);
    for muted in [true, false] {
        owner
            .server_mute_user(v1::ServerMuteUser {
                user_id: wire(user),
                muted,
            })
            .await
            .unwrap();
        until(&guest, &mut events, |state| {
            state.voice_states[&session.connection()].server_mute == muted
        })
        .await;
        if muted {
            timeout(Duration::from_millis(500), async {
                while session.speaking_users().contains(&user) {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            })
            .await
            .expect("moderator mute must cut the release tail");
            session.set_ptt(true);
        }
    }
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!session.speaking_users().contains(&user));
    session.set_ptt(false);
    press_and_wait_for_speech(&session, user).await;
    session.leave().await.unwrap();
}

/// A moderator moves a member. The call reports the move, and following it
/// restarts the call muted in the destination with that channel's profile.
#[tokio::test]
async fn a_moved_member_follows_muted_into_the_new_channel_and_its_profile() {
    let world = World::new().await;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    let user = own_id(&guest);
    let general = named(&owner.state().read(), "General", v1::ChannelKind::Voice);
    let mut events = guest.subscribe();
    let stage = music_channel(&owner).await;
    // Channel diffs are debounced: the guest must know the destination.
    until(&guest, &mut events, |s| s.channels.contains_key(&stage)).await;
    let session = Arc::new(VoiceSession::start(&guest, general, tone()).await.unwrap());
    assert_eq!(session.reconcile(), Membership::Seated);
    assert!(!session.self_muted());
    session.set_self_deaf(true).await.unwrap();

    owner
        .move_user(v1::MoveUser {
            user_id: wire(user),
            channel_id: wire(stage),
        })
        .await
        .unwrap();
    assert_eq!(
        changed(&session).await,
        Membership::Follow { channel: stage }
    );
    let conn = session.connection();
    let session = session.follow(&guest, stage).await.unwrap();
    assert_eq!(session.channel(), stage);
    assert!(session.self_muted(), "a moved member follows muted");
    assert!(
        session.self_deafened(),
        "live deafen overrides saved settings"
    );
    assert_eq!(session.reconcile(), Membership::Seated);
    until(&guest, &mut events, |s| {
        s.voice_states
            .get(&conn)
            .is_some_and(|v| v.channel_id == Some(wire(stage)) && v.self_mute && v.self_deaf)
    })
    .await;
    // The music profile's default bitrate, not the voice profile's 80 kb/s.
    timeout(WAIT, async {
        while session.stats().encoder_bitrate != 128_000 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("encoder at {}", session.stats().encoder_bitrate));
    assert_transmission_stopped(&session, user).await;
    session.leave().await.unwrap();
}

/// The UI observed the first move but was busy until a second one arrived.
#[tokio::test]
async fn delayed_follow_uses_the_latest_room_and_releases_held_ptt() {
    let world = World::new().await;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    let user = own_id(&guest);
    let general = named(&owner.state().read(), "General", v1::ChannelKind::Voice);
    let mut events = guest.subscribe();
    let first = voice_channel(&owner, "First").await;
    let last = music_channel(&owner).await;
    until(&guest, &mut events, |s| s.channels.contains_key(&last)).await;
    let saved = AudioConfig {
        source: AudioSource::Test,
        start_deafened: true,
        ..AudioConfig::default()
    };
    let session = Arc::new(
        VoiceSession::start(&guest, general, saved.clone())
            .await
            .unwrap(),
    );
    let conn = session.connection();
    session.set_self_deaf(false).await.unwrap();
    press_and_wait_for_speech(&session, user).await;
    for room in [first, last] {
        owner
            .move_user(v1::MoveUser {
                user_id: wire(user),
                channel_id: wire(room),
            })
            .await
            .unwrap();
        until(&guest, &mut events, |s| {
            seats(s, user) == [(wire(conn), wire(room))]
        })
        .await;
        assert!(
            guest.state().read().voice_states[&conn].self_mute,
            "the server must mute the destination before the host can follow"
        );
        assert_eq!(session.reconcile(), Membership::Follow { channel: room });
    }
    // A concurrent host operation may still hold the old session.
    let previous = Arc::clone(&session);
    let session = session.follow(&guest, first).await.unwrap();
    assert!(previous.self_muted());
    assert_eq!(session.channel(), last);
    assert_eq!(session.reconcile(), Membership::Seated);
    assert!(!session.self_deafened());
    assert!(session.self_muted());
    assert_eq!(
        seats(&guest.state().read(), user),
        [(wire(conn), wire(last))]
    );
    assert_eq!(world.server.voice_members(), 1);
    until(&guest, &mut events, |s| {
        s.voice_states
            .get(&conn)
            .is_some_and(|v| v.self_mute && !v.self_deaf)
    })
    .await;
    session.set_self_mute(false).await.unwrap();
    assert_transmission_stopped(&session, user).await;
    assert_eq!(session.stats().encoder_bitrate, 128_000);
    press_and_wait_for_speech(&session, user).await;
    session.leave().await.unwrap();
}

#[tokio::test]
async fn delayed_follow_cannot_take_a_seat_back_from_another_device() {
    let world = World::new().await;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    let user = own_id(&guest);
    let general = named(&owner.state().read(), "General", v1::ChannelKind::Voice);
    let mut events = guest.subscribe();
    let other = voice_channel(&owner, "Other").await;
    until(&guest, &mut events, |s| s.channels.contains_key(&other)).await;
    let phone = Client::connect(
        world.address.clone(),
        common::credentials(&world.address, "guest", ""),
        world.pins.clone(),
    )
    .await
    .unwrap();
    let session = Arc::new(VoiceSession::start(&guest, general, tone()).await.unwrap());
    owner
        .move_user(v1::MoveUser {
            user_id: wire(user),
            channel_id: wire(other),
        })
        .await
        .unwrap();
    until(&guest, &mut events, |s| {
        seats(s, user) == [(wire(session.connection()), wire(other))]
    })
    .await;
    let active = VoiceSession::start(&phone, general, silent())
        .await
        .unwrap();
    let seat = [(wire(active.connection()), wire(general))];
    until(&guest, &mut events, |s| seats(s, user) == seat).await;
    assert!(session.follow(&guest, other).await.is_err());
    assert_eq!(seats(&guest.state().read(), user), seat);
    assert_eq!(active.reconcile(), Membership::Seated);
    active.leave().await.unwrap();
}

/// Storage whose saved playback settings become unreadable on request.
#[derive(Default)]
struct LockedStorage {
    inner: MemoryStorage,
    locked: std::sync::atomic::AtomicBool,
}
impl LockedStorage {
    fn lock(&self) {
        self.locked.store(true, std::sync::atomic::Ordering::SeqCst);
    }
}
impl Storage for LockedStorage {
    fn session(&self, server: &ServerId) -> Result<Option<String>, Error> {
        self.inner.session(server)
    }
    fn save_session(&self, server: &ServerId, token: &str) -> Result<(), Error> {
        self.inner.save_session(server, token)
    }
    fn last_server(&self) -> Result<Option<ServerAddr>, Error> {
        self.inner.last_server()
    }
    fn save_last_server(&self, server: &ServerAddr) -> Result<(), Error> {
        self.inner.save_last_server(server)
    }
    fn user_volume(&self, server: &ServerId, user: Id) -> Result<Option<f32>, Error> {
        if self.locked.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(Error::Storage("settings are locked".into()));
        }
        self.inner.user_volume(server, user)
    }
}
/// The guest account signed in again, with its settings in `storage`.
async fn guest_with(world: &World, storage: Arc<LockedStorage>) -> Client {
    Client::connect_with_storage(
        world.address.clone(),
        common::credentials(&world.address, "guest", ""),
        world.pins.clone(),
        storage,
    )
    .await
    .unwrap()
}
/// Drops the client's connection, then checks that the automatic return did
/// not take a voice seat.
async fn returns_without_a_seat(world: &World, client: &Client) {
    let mut events = client.subscribe();
    drop_without_lease(world, client.state().read().own_conn.unwrap());
    until(client, &mut events, |s| {
        matches!(s.connection, ConnectionState::Reconnecting { .. })
    })
    .await;
    until(client, &mut events, |s| {
        s.connection == ConnectionState::Connected
    })
    .await;
    assert_eq!(seats(&client.state().read(), own_id(client)), []);
}

/// The server grants the seat, then reading the other member's volume fails.
#[tokio::test]
async fn a_join_that_fails_after_its_seat_was_granted_leaves_the_room() {
    let world = World::new().await;
    let owner = world.owner().await;
    world.guest(&owner).await.close().await;
    let storage = Arc::new(LockedStorage::default());
    let guest = guest_with(&world, storage.clone()).await;
    let user = own_id(&guest);
    let general = named(&owner.state().read(), "General", v1::ChannelKind::Voice);
    let mut watching = owner.subscribe();
    let present = VoiceSession::start(&owner, general, silent())
        .await
        .unwrap();
    let mut events = guest.subscribe();
    until(&guest, &mut events, |s| !s.tracks.is_empty()).await;

    storage.lock();
    assert!(matches!(
        VoiceSession::start(&guest, general, silent()).await,
        Err(Error::Storage(_))
    ));
    assert_eq!(world.server.voice_members(), 1, "only the owner is left");
    until(&owner, &mut watching, |s| seats(s, user).is_empty()).await;
    returns_without_a_seat(&world, &guest).await;
    assert_eq!(world.server.voice_members(), 1);
    present.leave().await.unwrap();
}

/// The old audio is gone once a follow starts, so a failed one gives up the
/// seat wherever the moderator put it.
#[tokio::test]
async fn a_follow_that_fails_leaves_the_room_it_was_moved_to() {
    let world = World::new().await;
    let owner = world.owner().await;
    world.guest(&owner).await.close().await;
    let storage = Arc::new(LockedStorage::default());
    let guest = guest_with(&world, storage.clone()).await;
    let user = own_id(&guest);
    let general = named(&owner.state().read(), "General", v1::ChannelKind::Voice);
    let mut events = guest.subscribe();
    let other = voice_channel(&owner, "Other").await;
    until(&guest, &mut events, |s| s.channels.contains_key(&other)).await;
    let present = VoiceSession::start(&owner, other, silent()).await.unwrap();
    let session = Arc::new(
        VoiceSession::start(&guest, general, silent())
            .await
            .unwrap(),
    );
    owner
        .move_user(v1::MoveUser {
            user_id: wire(user),
            channel_id: wire(other),
        })
        .await
        .unwrap();
    assert_eq!(
        changed(&session).await,
        Membership::Follow { channel: other }
    );

    storage.lock();
    assert!(matches!(
        session.follow(&guest, other).await,
        Err(Error::Storage(_))
    ));
    assert_eq!(world.server.voice_members(), 1, "only the owner is left");
    returns_without_a_seat(&world, &guest).await;
    present.leave().await.unwrap();
}

/// The server cannot be told while the connection retries. The seat must not
/// come back with the connection when no audio is left to use it.
#[tokio::test]
async fn a_follow_that_fails_offline_does_not_rejoin_after_the_reconnect() {
    let world = World::new().await;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    let general = named(&owner.state().read(), "General", v1::ChannelKind::Voice);
    let mut events = guest.subscribe();
    let session = Arc::new(
        VoiceSession::start(&guest, general, silent())
            .await
            .unwrap(),
    );
    drop_without_lease(&world, session.connection());
    until(&guest, &mut events, |s| {
        matches!(s.connection, ConnectionState::Reconnecting { .. })
    })
    .await;
    assert!(matches!(
        session.follow(&guest, general).await,
        Err(Error::Disconnected)
    ));
    until(&guest, &mut events, |s| {
        s.connection == ConnectionState::Connected
    })
    .await;
    assert_eq!(seats(&guest.state().read(), own_id(&guest)), []);
    assert_eq!(world.server.voice_members(), 0);
}

/// The call ends when its seat goes while the connection stays up (the
/// account joined on another device), and when its client stops.
#[tokio::test]
async fn a_call_ends_when_its_seat_or_its_client_is_gone() {
    let world = World::new().await;
    let phone = world.owner().await;
    let laptop = second_device(&world).await;
    let general = named(&phone.state().read(), "General", v1::ChannelKind::Voice);
    let phone_voice = VoiceSession::start(&phone, general, silent())
        .await
        .unwrap();
    assert_eq!(phone_voice.reconcile(), Membership::Seated);
    let laptop_voice = VoiceSession::start(&laptop, general, silent())
        .await
        .unwrap();
    assert_eq!(changed(&phone_voice).await, Membership::Ended);
    assert_eq!(phone.state().read().connection, ConnectionState::Connected);

    // A host that stops a client may still share it, so its store can still
    // say connected. The call ends anyway.
    assert_eq!(laptop_voice.reconcile(), Membership::Seated);
    laptop.abort();
    assert_eq!(changed(&laptop_voice).await, Membership::Ended);
}

/// While the connection retries, the call releases push-to-talk, so a key
/// held through the outage does not transmit after it. A reconnect that lost
/// its lease has a new connection id; the call follows it and stays seated.
#[tokio::test]
async fn retrying_releases_ptt_and_a_new_connection_id_keeps_the_call() {
    let world = World::new().await;
    let owner = world.owner().await;
    let own = own_id(&owner);
    let mut events = owner.subscribe();
    let general = named(&owner.state().read(), "General", v1::ChannelKind::Voice);
    let session = VoiceSession::start(
        &owner,
        general,
        AudioConfig {
            source: AudioSource::Test,
            ..AudioConfig::default()
        },
    )
    .await
    .unwrap();
    let first = session.connection();
    assert_eq!(owner.state().read().own_conn, Some(first));
    let talking = |expected: bool, within: Duration| {
        let session = &session;
        async move {
            timeout(within, async {
                while session.speaking_users().contains(&own) != expected {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
            })
            .await
            .unwrap_or_else(|_| panic!("talking never became {expected}"));
        }
    };
    session.set_ptt(true);
    talking(true, WAIT).await;

    drop_without_lease(&world, first);
    until(&owner, &mut events, |s| {
        matches!(s.connection, ConnectionState::Reconnecting { .. })
    })
    .await;
    assert_eq!(session.reconcile(), Membership::Retrying);
    // Released at once, without the release tail.
    talking(false, Duration::from_millis(100)).await;

    until(&owner, &mut events, |s| {
        s.connection == ConnectionState::Connected
    })
    .await;
    assert_eq!(session.reconcile(), Membership::Seated);
    let second = session.connection();
    assert_ne!(second, first, "the lease was gone, so the id is new");
    assert_eq!(owner.state().read().own_conn, Some(second));
    assert_eq!(
        seats(&owner.state().read(), own),
        [(wire(second), wire(general))]
    );
    for _ in 0..25 {
        assert!(
            !session.speaking_users().contains(&own),
            "the key held through the outage transmits"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    session.leave().await.unwrap();
}

#[tokio::test]
async fn after_a_restart_a_reused_track_id_plays_as_its_new_speaker() {
    let mut world = World::new().await;
    let observer = world.owner().await;
    let first = world.guest(&observer).await;
    let invite = observer
        .create_invite(v1::CreateInvite {
            max_uses: Some(1),
            expires_at: None,
        })
        .await
        .unwrap();
    let third_storage = Arc::new(MemoryStorage::default());
    let third = Client::connect_with_storage(
        world.address.clone(),
        common::credentials(&world.address, "third", &invite.code),
        world.pins.clone(),
        third_storage.clone(),
    )
    .await
    .unwrap();
    let third_user = own_id(&third);
    let third_token = third_storage
        .session(&world.address.id().unwrap())
        .unwrap()
        .unwrap();
    third.close().await;
    let first_user = own_id(&first);
    let voice = named(&observer.state().read(), "General", v1::ChannelKind::Voice);

    // Before the restart the first member holds track 1.
    let first_voice = VoiceSession::start(&first, voice, tone()).await.unwrap();
    let observing = VoiceSession::start(&observer, voice, silent())
        .await
        .unwrap();
    let (reused, _) = audio_tracks(&observer.state().read(), first_user, voice)[0].clone();
    hears(&observing, reused, first_user, WAIT).await;
    // Let the first member's sequence numbers run well ahead.
    tokio::time::sleep(Duration::from_secs(4)).await;

    // The first member goes away while the server is down, so the observer
    // never hears it leave.
    let mut events = observer.subscribe();
    let gone = async move {
        tokio::time::sleep(Duration::from_millis(100)).await;
        drop(first_voice);
        first.close().await;
    };
    tokio::join!(world.restart_after(Duration::from_millis(300)), gone);

    // The third member is back before the observer's reconnect backoff ends.
    let third = Client::connect(
        world.address.clone(),
        Credentials::Session(third_token),
        world.pins.clone(),
    )
    .await
    .unwrap();
    let _third_voice = VoiceSession::start(&third, voice, tone()).await.unwrap();
    until(&observer, &mut events, |s| {
        s.connection == ConnectionState::Connected && !audio_tracks(s, third_user, voice).is_empty()
    })
    .await;
    let (track, _) = audio_tracks(&observer.state().read(), third_user, voice)[0].clone();
    assert_eq!(track, reused, "the third member did not rejoin first");
    // At once: well before the new sequence catches up with the old one.
    hears(&observing, track, third_user, Duration::from_millis(1500)).await;
    assert!(
        observing
            .stats()
            .speakers
            .iter()
            .all(|speaker| speaker.user != first_user)
    );
}

#[tokio::test]
async fn mixed_channel_moves_reach_a_live_guest_and_survive_sign_in() {
    use v1::ChannelKind::{Category, Text, Voice};

    let world = World::new().await;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    let mut events = guest.subscribe();
    let general = named(&guest.state().read(), "General", Category);
    let create = async |name: &str, kind: v1::ChannelKind, parent: Option<Id>, position| {
        owner
            .create_channel(v1::CreateChannel {
                name: name.into(),
                kind: kind.into(),
                parent_id: parent.map(wire),
                position,
                ..Default::default()
            })
            .await
            .unwrap()
    };
    let weekend = create("Weekend", Category, None, 1).await;
    let maps = create("maps", Text, Some(weekend), 0).await;
    let room = create("Backstage", Voice, Some(weekend), 1).await;
    let music = create("music", Text, None, 2).await;
    until(&guest, &mut events, |s| s.channels.contains_key(&music)).await;

    let relocate = async |channel, parent: Option<Id>, position| {
        owner
            .move_channel(v1::MoveChannel {
                channel_id: wire(channel),
                parent_id: parent.map(wire),
                position,
            })
            .await
            .unwrap();
    };
    let siblings = |state: &State, parent: Option<Id>| {
        let parent = parent.map(wire);
        let mut rows: Vec<_> = state
            .channels
            .iter()
            .filter(|(_, c)| c.parent_id == parent)
            .map(|(&id, c)| (c.position, id))
            .collect();
        rows.sort_unstable();
        rows
    };
    relocate(music, Some(weekend), 0).await;
    until(&guest, &mut events, |s| {
        siblings(s, Some(weekend)) == [(0, music), (1, maps), (2, room)]
    })
    .await;

    relocate(music, Some(weekend), 2).await;
    relocate(weekend, None, 0).await;
    let reordered = |s: &State| {
        siblings(s, None) == [(0, weekend), (1, general)]
            && siblings(s, Some(weekend)) == [(0, maps), (1, room), (2, music)]
    };
    until(&guest, &mut events, reordered).await;
    guest.close().await;
    let fresh = Client::connect(
        world.address.clone(),
        common::credentials(&world.address, "guest", ""),
        world.pins.clone(),
    )
    .await
    .unwrap();
    assert!(reordered(&fresh.state().read()));
}

#[tokio::test]
async fn permission_changes_refresh_existing_and_newly_visible_channels() {
    let world = World::new().await;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    let mut events = guest.subscribe();
    let general = named(&owner.state().read(), "general", v1::ChannelKind::Text);
    let _ = guest
        .send_message(post(general, "cached private message"))
        .await
        .unwrap();
    until(&guest, &mut events, |s| s.messages.contains_key(&general)).await;
    let override_command = |deny: Permissions| v1::SetChannelOverride {
        expected: None,
        channel_id: wire(general),
        role_id: wire(db::EVERYONE_ROLE_ID),
        allow: 0,
        deny: deny.bits(),
    };
    owner
        .set_channel_override(override_command(Permissions::SEND_MESSAGES))
        .await
        .unwrap();
    until(&guest, &mut events, |s| {
        s.permissions(general)
            .is_some_and(|p| !p.contains(Permissions::SEND_MESSAGES))
    })
    .await;
    assert!(
        matches!(guest.send_message(post(general, "denied")).await, Err(Error::Server { code, .. }) if code == i32::from(v1::ErrorCode::Forbidden))
    );
    owner
        .set_channel_override(override_command(Permissions::VIEW_CHANNEL))
        .await
        .unwrap();
    until(&guest, &mut events, |s| !s.channels.contains_key(&general)).await;
    assert!(!guest.state().read().messages.contains_key(&general));
    owner
        .set_channel_override(override_command(Permissions::empty()))
        .await
        .unwrap();
    until(&guest, &mut events, |s| s.channels.contains_key(&general)).await;
    assert_eq!(
        guest.state().read().permissions(general),
        Some(Permissions::EVERYONE)
    );
}

#[tokio::test]
async fn forced_restart_resumes_snapshot_and_voice_without_duplicate_commands() {
    let mut world = World::new().await;
    let (https_port, https_task) = https(&world, false).await;
    world.address.https_port = https_port;
    let client = world.owner().await;
    let mut events = client.subscribe();
    let voice = named(&client.state().read(), "General", v1::ChannelKind::Voice);
    let general = named(&client.state().read(), "general", v1::ChannelKind::Text);
    client
        .join_voice(v1::JoinVoice {
            channel_id: wire(voice),
            self_mute: true,
            self_deaf: false,
        })
        .await
        .unwrap();
    until(&client, &mut events, |s| !s.voice_states.is_empty()).await;
    let _ = client.send_message(post(general, "once")).await.unwrap();
    world.restart().await;
    until(&client, &mut events, |s| {
        matches!(s.connection, ConnectionState::Reconnecting { .. })
    })
    .await;
    let poster = Client::connect_with_storage(
        world.address.clone(),
        Credentials::Saved,
        world.pins.clone(),
        world.storage.clone(),
    )
    .await
    .unwrap();
    let _ = poster
        .send_message(post(general, "missed while offline"))
        .await
        .unwrap();
    let queued = client.send_message(post(general, "during restart"));
    let queued_id = timeout(WAIT, queued).await.unwrap().unwrap();
    timeout(WAIT, async {
        loop {
            if matches!(events.recv().await.unwrap(), ClientEvent::Resynced) {
                break;
            }
        }
    })
    .await
    .unwrap();
    until(&client, &mut events, |s| {
        s.connection == ConnectionState::Connected
            && s.voice_states
                .values()
                .any(|v| v.channel_id == Some(wire(voice)) && v.self_mute)
    })
    .await;
    assert!(
        client.state().read().messages[&general]
            .ordered()
            .iter()
            .any(|message| message.content == "during restart")
    );
    // Missed history is fetched after `Connected`, alongside live traffic.
    until(&client, &mut events, |s| {
        s.messages[&general]
            .ordered()
            .iter()
            .any(|message| message.content == "missed while offline")
    })
    .await;
    assert!(!client.state().read().channels.is_empty());
    let mut conn = world.pool.read().await.unwrap();
    let stored: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM messages WHERE id = ? AND content = 'during restart'",
    )
    .bind(queued_id)
    .fetch_one(&mut *conn)
    .await
    .unwrap();
    assert_eq!(stored, 1);
    assert!(
        client
            .send_message(post(general, "after restart"))
            .await
            .is_ok()
    );
    https_task.abort();
}

#[tokio::test]
async fn edits_and_deletes_made_during_an_outage_show_after_resume() {
    let mut world = World::new().await;
    let (https_port, https_task) = https(&world, false).await;
    world.address.https_port = https_port;
    let client = world.owner().await;
    let mut events = client.subscribe();
    let general = named(&client.state().read(), "general", v1::ChannelKind::Text);
    let doomed = client.send_message(post(general, "doomed")).await.unwrap();
    let edited = client
        .send_message(post(general, "first draft"))
        .await
        .unwrap();
    let kept = client.send_message(post(general, "kept")).await.unwrap();
    until(&client, &mut events, |s| {
        s.messages
            .get(&general)
            .is_some_and(|cache| cache.ordered().len() == 3)
    })
    .await;
    // While the client is away its server changes two cached messages. It
    // never sees the events, as in an outage.
    let pool = world.pool.clone();
    let offline = async {
        until(&client, &mut events, |s| {
            matches!(s.connection, ConnectionState::Reconnecting { .. })
        })
        .await;
        let mut conn = pool.write().await;
        db::messages::soft_delete(&mut conn, doomed, ss_core::Timestamp::now())
            .await
            .unwrap();
        db::messages::edit(
            &mut conn,
            edited,
            "final text",
            &[],
            false,
            ss_core::Timestamp::now(),
        )
        .await
        .unwrap();
    };
    tokio::join!(world.restart_after(Duration::from_millis(300)), offline);
    until(&client, &mut events, |s| {
        s.connection == ConnectionState::Connected
            && s.messages.get(&general).is_some_and(|cache| {
                let ordered = cache.ordered();
                ordered.iter().all(|message| message.id != wire(doomed))
                    && ordered.iter().any(|message| {
                        message.id == wire(edited) && message.content == "final text"
                    })
            })
    })
    .await;
    assert!(
        client.state().read().messages[&general]
            .ordered()
            .iter()
            .any(|message| message.id == wire(kept))
    );
    https_task.abort();
}

/// The resync after a resume is refused once with `429` and
/// `Retry-After: 1`. It waits the stated second, plus up to a quarter more,
/// and then reads the page: the edit made while away shows, and no
/// "resync deferred" notice is raised.
#[tokio::test]
async fn a_rate_limited_resync_waits_as_told_and_then_catches_up() {
    let mut world = World::new().await;
    let throttle = Arc::new(Throttle::default());
    let (https_port, https_task) = https_with(&world, false, Some(throttle.clone())).await;
    world.address.https_port = https_port;
    let client = world.owner().await;
    let mut events = client.subscribe();
    let mut notices = client.subscribe();
    let general = named(&client.state().read(), "general", v1::ChannelKind::Text);
    let kept = client
        .send_message(post(general, "first draft"))
        .await
        .unwrap();
    until(&client, &mut events, |s| {
        s.messages
            .get(&general)
            .is_some_and(|cache| cache.ordered().len() == 1)
    })
    .await;
    let pool = world.pool.clone();
    let offline = async {
        until(&client, &mut events, |s| {
            matches!(s.connection, ConnectionState::Reconnecting { .. })
        })
        .await;
        throttle
            .refuse
            .store(1, std::sync::atomic::Ordering::SeqCst);
        let mut conn = pool.write().await;
        db::messages::edit(
            &mut conn,
            kept,
            "edited while away",
            &[],
            false,
            ss_core::Timestamp::now(),
        )
        .await
        .unwrap();
    };
    tokio::join!(world.restart_after(Duration::from_millis(300)), offline);
    until(&client, &mut events, |s| {
        s.connection == ConnectionState::Connected
            && s.messages.get(&general).is_some_and(|cache| {
                cache
                    .ordered()
                    .iter()
                    .any(|message| message.content == "edited while away")
            })
    })
    .await;
    let log = throttle.log.lock().clone();
    assert_eq!(
        log.iter().map(|(_, status, _)| *status).collect::<Vec<_>>(),
        [429, 200]
    );
    let waited = log[1].0 - log[0].0;
    assert!(
        waited >= Duration::from_secs(1) && waited < Duration::from_secs(3),
        "retried after {waited:?}"
    );
    loop {
        match notices.try_recv() {
            Ok(ClientEvent::Notice(text)) => {
                assert!(!text.contains("deferred"), "notice: {text}");
            }
            Ok(_) | Err(broadcast::error::TryRecvError::Lagged(_)) => {}
            Err(_) => break,
        }
    }
    https_task.abort();
}

/// Twelve sessions sign in while four accounts send twenty mentions. Each
/// mention must be counted once: in the snapshot's `mention_count` or as a
/// live `MessageCreated`, never both. Before T-113 the server subscribed to
/// the bus before it built the snapshot, and every session ended at 21 to 24
/// (T-107 notes). The client cannot tell such events apart: the snapshot
/// carries no message horizon for guild channels.
#[tokio::test]
async fn mentions_stored_while_a_session_signs_in_are_counted_once() {
    const SENDERS: usize = 4;
    // Each account may send five messages per five seconds.
    const EACH: usize = 5;
    const SESSIONS: u64 = 12;
    let world = World::new().await;
    let owner = world.owner().await;
    let general = named(&owner.state().read(), "general", v1::ChannelKind::Text);
    let mut senders = Vec::new();
    for index in 0..SENDERS {
        let invite = owner
            .create_invite(v1::CreateInvite {
                max_uses: Some(1),
                expires_at: None,
            })
            .await
            .unwrap();
        let credentials =
            common::credentials(&world.address, &format!("sender{index}"), &invite.code);
        senders.push(
            Client::connect(world.address.clone(), credentials, world.pins.clone())
                .await
                .unwrap(),
        );
    }
    let read = owner.send_message(post(general, "read")).await.unwrap();
    owner
        .mark_read(v1::MarkRead {
            channel_id: wire(general),
            message_id: wire(read),
        })
        .await
        .unwrap();
    let mention = format!("<@{}>", own_id(&owner));
    let saved = || {
        Client::connect_with_storage(
            world.address.clone(),
            Credentials::Saved,
            world.pins.clone(),
            world.storage.clone(),
        )
    };
    let flood = futures::future::join_all(senders.iter().enumerate().map(|(who, sender)| {
        let mention = &mention;
        async move {
            for index in 0..EACH {
                let content = format!("{mention} ping {who}.{index}");
                let _ = sender.send_message(post(general, &content)).await.unwrap();
                tokio::time::sleep(Duration::from_millis(3)).await;
            }
        }
    }));
    let sign_ins = futures::future::join_all((0..SESSIONS).map(|index| async move {
        tokio::time::sleep(Duration::from_millis(4 * index)).await;
        saved().await.unwrap()
    }));
    let (_, sessions) = tokio::join!(flood, sign_ins);
    // Late sessions may know every mention from their snapshot. Send a
    // marker after sign-in so every session has a live event to wait for.
    let marker = wire(
        owner
            .send_message(post(general, "after sign-in"))
            .await
            .unwrap(),
    );
    for session in &sessions {
        let mut events = session.subscribe();
        until(session, &mut events, |s| {
            s.messages
                .get(&general)
                .is_some_and(|cache| cache.ordered().iter().any(|m| m.id == marker))
        })
        .await;
    }
    let count = |client: &Client| {
        client
            .state()
            .read()
            .read_states
            .get(&general)
            .map(|read| read.mention_count)
    };
    let truth = count(&saved().await.unwrap());
    assert_eq!(truth, Some(u32::try_from(SENDERS * EACH).unwrap()));
    let counts: Vec<_> = sessions.iter().map(count).collect();
    assert!(
        counts.iter().all(|count| *count == truth),
        "{counts:?}, the database says {truth:?}"
    );
}

/// #79: another member's reactions reach the author's client as changed
/// messages and never as a received message, which is what the desktop
/// alerts on. Its read state, unread mark, mentions and the channel's
/// newest message stay as they were, on a read message and an unread one.
#[tokio::test]
#[allow(
    clippy::too_many_lines,
    reason = "two messages, their reactions and every event between"
)]
async fn reactions_reach_the_author_as_changes_never_as_new_messages() {
    let world = World::new().await;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    let general = named(&owner.state().read(), "general", v1::ChannelKind::Text);
    let mention = format!("<@{}> listen", own_id(&owner));
    let mut events = owner.subscribe();
    let read = guest.send_message(post(general, &mention)).await.unwrap();
    let held = |state: &State, key: Id| {
        state.messages.get(&general).and_then(|cache| {
            cache
                .ordered()
                .into_iter()
                .find(|m| m.id == wire(key))
                .cloned()
        })
    };
    until(&owner, &mut events, |s| held(s, read).is_some()).await;
    owner
        .mark_read(v1::MarkRead {
            channel_id: wire(general),
            message_id: wire(read),
        })
        .await
        .unwrap();
    let unread = guest
        .send_message(post(general, &format!("{mention} again")))
        .await
        .unwrap();
    until(&owner, &mut events, |s| {
        s.read_states
            .get(&general)
            .is_some_and(|r| r.last_read_message_id == wire(read) && r.mention_count == 1)
            && held(s, unread).is_some()
    })
    .await;
    let seen = |client: &Client| {
        let store = client.state();
        let state = store.read();
        (
            state.read_states.get(&general).cloned(),
            unread::is_unread(&state, general),
            unread::unread_conversations(&state),
            unread::newest_message(&state, general).cloned(),
            ss_client_core::notifications::mention_count(&state),
        )
    };
    let before = seen(&owner);
    assert!(before.1, "the second mention is unread");
    assert_eq!(before.4, 1);

    let mut events = owner.subscribe();
    let thumbs = || v1::ReactionEmoji {
        kind: Some(v1::reaction_emoji::Kind::Unicode("👍".into())),
    };
    for message in [read, unread] {
        guest
            .add_reaction(v1::AddReaction {
                message_id: wire(message),
                emoji: Some(thumbs()),
            })
            .await
            .unwrap();
    }
    guest
        .remove_reaction(v1::RemoveReaction {
            message_id: wire(read),
            emoji: Some(thumbs()),
        })
        .await
        .unwrap();
    // Every event until the owner holds the last change, then any after it.
    let mut heard = Vec::new();
    timeout(WAIT, async {
        loop {
            {
                let store = owner.state();
                let state = store.read();
                if held(&state, read).is_some_and(|m| m.reactions.is_empty())
                    && held(&state, unread).is_some_and(|m| m.reactions.len() == 1)
                    && heard.len() >= 3
                {
                    break;
                }
            }
            heard.push(events.recv().await.unwrap());
        }
    })
    .await
    .unwrap_or_else(|_| panic!("heard {heard:?}"));
    tokio::time::sleep(Duration::from_millis(100)).await;
    while let Ok(event) = events.try_recv() {
        heard.push(event);
    }
    // Presence or typing could arrive too; a received message or a read
    // state change must not.
    let changes = heard
        .iter()
        .filter(|event| matches!(event, ClientEvent::MessagesChanged { channel } if *channel == general))
        .count();
    assert!(changes >= 3, "{heard:?}");
    assert!(
        !heard.iter().any(|event| matches!(
            event,
            ClientEvent::MessageReceived { .. } | ClientEvent::ReadStatesChanged
        )),
        "{heard:?}"
    );
    assert_eq!(seen(&owner), before);
}

/// DM unread counts (`dm-unread-counts`) follow the same rule as mentions:
/// each message from someone else counts once, in the snapshot or live, and
/// the user's own messages never count. A read on one device clears the
/// count on every other one.
#[tokio::test]
async fn dm_unread_counts_add_each_message_once_and_clear_from_another_device() {
    // An account may send five messages per five seconds.
    const EACH: u32 = 5;
    const SESSIONS: u64 = 6;
    let world = World::new().await;
    let owner = world.owner().await;
    let invite = owner
        .create_invite(v1::CreateInvite {
            max_uses: Some(1),
            expires_at: None,
        })
        .await
        .unwrap();
    let sender = Client::connect(
        world.address.clone(),
        common::credentials(&world.address, "sender", &invite.code),
        world.pins.clone(),
    )
    .await
    .unwrap();
    let dm = id_from_bytes(
        &sender
            .create_dm(v1::CreateDm {
                user_ids: vec![wire(own_id(&owner))],
            })
            .await
            .unwrap()
            .id,
    )
    .unwrap();
    let _ = owner.send_message(post(dm, "own")).await.unwrap();
    let saved = || {
        Client::connect_with_storage(
            world.address.clone(),
            Credentials::Saved,
            world.pins.clone(),
            world.storage.clone(),
        )
    };
    let flood = async {
        for index in 0..EACH {
            let _ = sender
                .send_message(post(dm, &format!("ping {index}")))
                .await
                .unwrap();
            tokio::time::sleep(Duration::from_millis(3)).await;
        }
    };
    let sign_ins = futures::future::join_all((0..SESSIONS).map(|index| async move {
        tokio::time::sleep(Duration::from_millis(4 * index)).await;
        saved().await.unwrap()
    }));
    let ((), sessions) = tokio::join!(flood, sign_ins);
    // The owner's own marker gives every session a live event to wait for
    // and must not count.
    let marker = owner.send_message(post(dm, "after sign-in")).await.unwrap();
    for session in &sessions {
        let mut events = session.subscribe();
        until(session, &mut events, |s| {
            s.messages
                .get(&dm)
                .is_some_and(|cache| cache.ordered().iter().any(|m| m.id == wire(marker)))
        })
        .await;
    }
    let counts: Vec<_> = sessions
        .iter()
        .map(|session| unread::unread_count(&session.state().read(), dm))
        .collect();
    assert!(
        counts.iter().all(|count| *count == Some(EACH)),
        "{counts:?}"
    );
    let fresh = saved().await.unwrap();
    assert_eq!(unread::unread_count(&fresh.state().read(), dm), Some(EACH));
    // The DM's creator counts the owner's two messages from zero.
    let mut events = sender.subscribe();
    until(&sender, &mut events, |s| {
        unread::unread_count(s, dm) == Some(2)
    })
    .await;
    owner
        .mark_read(v1::MarkRead {
            channel_id: wire(dm),
            message_id: wire(marker),
        })
        .await
        .unwrap();
    for session in sessions.iter().chain([&fresh, &owner]) {
        let mut events = session.subscribe();
        until(session, &mut events, |s| {
            unread::unread_count(s, dm) == Some(0)
        })
        .await;
        assert!(!unread::is_unread(&session.state().read(), dm));
    }
}

/// The connection of `user` that `before` did not list, once registered.
async fn registered(world: &World, user: Id, before: &[Id]) -> Id {
    timeout(WAIT, async {
        loop {
            let now = world.server.registry().connection_ids(user);
            if let Some(conn) = now.into_iter().find(|conn| !before.contains(conn)) {
                break conn;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the signing-in connection was never registered")
}

/// Frames other tasks address to a connection while it signs in (here
/// read states, the realistic one: the user's other session marking a
/// channel read) must not stand between the client and its `Welcome`. The
/// client's `establish` reads nothing but the `Hello` reply, so more early
/// frames than its event queue holds would keep that reply from it.
#[tokio::test]
async fn a_sign_in_behind_hundreds_of_addressed_frames_still_succeeds() {
    const EARLY: usize = 300;
    let world = World::new().await;
    let owner = world.owner().await;
    let general = named(&owner.state().read(), "general", v1::ChannelKind::Text);
    let first = owner.send_message(post(general, "first")).await.unwrap();
    let second = owner.send_message(post(general, "second")).await.unwrap();
    let user = own_id(&owner);
    let before = world.server.registry().connection_ids(user);
    let hold = world.server.hold_sign_ins().await;
    let (address, pins, storage) = (
        world.address.clone(),
        world.pins.clone(),
        world.storage.clone(),
    );
    let signing_in = tokio::spawn(Client::connect_with_storage(
        address,
        Credentials::Saved,
        pins,
        storage,
    ));
    let conn = registered(&world, user, &before).await;
    for _ in 0..EARLY {
        world.server.registry().enqueue(
            conn,
            v1::ServerEnvelope {
                request_id: 0,
                msg: Some(v1::server_envelope::Msg::ReadStateUpdated(
                    v1::ReadStateUpdated {
                        channel_id: wire(general),
                        last_read_message_id: wire(first),
                        ..Default::default()
                    },
                )),
            },
        );
    }
    owner
        .mark_read(v1::MarkRead {
            channel_id: wire(general),
            message_id: wire(second),
        })
        .await
        .unwrap();
    drop(hold);
    let session = timeout(WAIT, signing_in)
        .await
        .expect("sign-in hung")
        .unwrap()
        .expect("sign-in failed");
    let mut events = session.subscribe();
    // The newest read state, sent last, wins over the snapshot and the
    // earlier frames.
    until(&session, &mut events, |state| {
        state
            .read_states
            .get(&general)
            .is_some_and(|read| read.last_read_message_id == wire(second))
    })
    .await;
    assert_eq!(
        session.state().read().connection,
        ConnectionState::Connected
    );
}

/// A kick aimed at a connection that is still signing in refuses its
/// `Hello` with `FORBIDDEN`: a first sign-in fails with that error.
#[tokio::test]
async fn a_member_kicked_while_signing_in_is_refused() {
    let world = World::new().await;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    let user = own_id(&guest);
    drop(guest);
    let before = world.server.registry().connection_ids(user);
    let hold = world.server.hold_sign_ins().await;
    let signing_in = tokio::spawn(Client::connect(
        world.address.clone(),
        common::credentials(&world.address, "guest", ""),
        world.pins.clone(),
    ));
    let _ = registered(&world, user, &before).await;
    owner
        .kick_user(v1::KickUser {
            user_id: wire(user),
            reason: "out".into(),
        })
        .await
        .unwrap();
    drop(hold);
    let refused = timeout(WAIT, signing_in)
        .await
        .expect("sign-in hung")
        .unwrap();
    assert!(
        matches!(
            refused,
            Err(Error::Server { code, .. }) if code == i32::from(v1::ErrorCode::Forbidden)
        ),
        "{:?}",
        refused.map(|_| ())
    );
}

/// The same kick while the client reconnects ends its session: the refused
/// `Hello` is final, so it stops and does not try again.
#[tokio::test]
async fn a_member_kicked_while_reconnecting_stops_reconnecting() {
    let world = World::new().await;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    let mut events = guest.subscribe();
    let user = own_id(&guest);
    let before = world.server.registry().connection_ids(user);
    let hold = world.server.hold_sign_ins().await;
    drop_without_lease(&world, before[0]);
    let _ = registered(&world, user, &before).await;
    owner
        .kick_user(v1::KickUser {
            user_id: wire(user),
            reason: "out".into(),
        })
        .await
        .unwrap();
    drop(hold);
    until(&guest, &mut events, |state| {
        matches!(state.connection, ConnectionState::Failed(_))
    })
    .await;
    tokio::time::sleep(Duration::from_millis(1400)).await;
    assert!(
        matches!(guest.state().read().connection, ConnectionState::Failed(_)),
        "{:?}",
        guest.state().read().connection
    );
    assert_eq!(
        world.server.registry().connection_ids(user),
        Vec::<Id>::new()
    );
}

#[tokio::test]
#[ignore = "two-minute CI chaos test"]
async fn two_minute_random_outages_leave_no_stuck_client_or_voice_tracks() {
    let mut world = World::new().await;
    let client = world.owner().await;
    // Every resume must fetch a non-empty roster page while restoring audio.
    let guest = world.guest(&client).await;
    let other = own_id(&guest);
    guest.close().await;
    let user = own_id(&client);
    let mut events = client.subscribe();
    let voice = named(&client.state().read(), "General", v1::ChannelKind::Voice);
    let general = named(&client.state().read(), "general", v1::ChannelKind::Text);
    client
        .join_voice(v1::JoinVoice {
            channel_id: wire(voice),
            self_mute: false,
            self_deaf: false,
        })
        .await
        .unwrap();
    until(&client, &mut events, |state| !state.tracks.is_empty()).await;

    let deadline = tokio::time::Instant::now() + Duration::from_secs(120);
    let mut sent = 0_i64;
    while tokio::time::Instant::now() < deadline {
        let mut random = [0_u8; 1];
        getrandom::fill(&mut random).unwrap();
        let outage = Duration::from_secs(1 + u64::from(random[0] % 10));
        let content = format!("chaos-{sent}");
        let restart = world.restart_after(outage);
        let exercise = async {
            until(&client, &mut events, |state| {
                matches!(state.connection, ConnectionState::Reconnecting { .. })
            })
            .await;
            let _ = client.send_message(post(general, &content)).await.unwrap();
        };
        tokio::join!(restart, exercise);
        until(&client, &mut events, |state| {
            state.connection == ConnectionState::Connected
                && state.members.contains_key(&other)
                && state
                    .voice_states
                    .values()
                    .any(|voice_state| voice_state.channel_id == Some(wire(voice)))
        })
        .await;
        assert_eq!(world.server.voice_members(), 1);
        assert_eq!(seats(&client.state().read(), user).len(), 1);
        assert_eq!(audio_tracks(&client.state().read(), user, voice).len(), 1);
        sent += 1;
    }

    assert!(sent >= 8, "only completed {sent} outage cycles");
    let mut conn = world.pool.read().await.unwrap();
    let stored: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM messages WHERE content LIKE 'chaos-%'")
            .fetch_one(&mut *conn)
            .await
            .unwrap();
    assert_eq!(stored, sent);
    assert_eq!(world.server.voice_members(), 1);
}

#[tokio::test]
async fn ban_stops_automatic_reconnect_and_new_pins_require_approval() {
    let world = World::new().await;
    let untrusted = Client::connect(
        world.address.clone(),
        common::credentials(&world.address, "unused", ""),
        Arc::new(MemoryPinStore::default()),
    )
    .await;
    assert!(matches!(
        untrusted,
        Err(Error::Network(ss_net::Error::Untrusted { .. }))
    ));
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    let mut events = guest.subscribe();
    let user = guest.state().read().own_user.as_ref().unwrap().id.clone();
    owner
        .ban_user(v1::BanUser {
            user_id: user,
            reason: "test ban".into(),
            expires_at: None,
        })
        .await
        .unwrap();
    until(&guest, &mut events, |s| {
        matches!(
            s.connection,
            ConnectionState::Disconnected | ConnectionState::Failed(_)
        )
    })
    .await;
    tokio::time::sleep(Duration::from_millis(1400)).await;
    assert!(!matches!(
        guest.state().read().connection,
        ConnectionState::Connected | ConnectionState::Reconnecting { .. }
    ));
}

// A small HTTPS adapter for the actual production Axum history router. The
// deployed server uses a TLS reverse proxy; this fixture supplies that boundary.
async fn https(world: &World, wrong_certificate: bool) -> (u16, JoinHandle<()>) {
    https_with(world, wrong_certificate, None).await
}
type PathFilter = fn(&str) -> bool;
/// Refuses the next `refuse` history requests with `429` and `Retry-After: 1`,
/// as `ss-server`'s per-address limiter answers. Fails those whose path and
/// query match `down` with `503`, as a proxy in front of a stopped server
/// does. Logs every history request's status and path with the time it
/// was answered.
#[derive(Default)]
struct Throttle {
    refuse: std::sync::atomic::AtomicUsize,
    down: parking_lot::Mutex<Option<PathFilter>>,
    log: parking_lot::Mutex<Vec<(std::time::Instant, u16, String)>>,
}
impl Throttle {
    fn failing(&self, path: &str) -> bool {
        self.down.lock().is_some_and(|down| down(path))
    }
    fn refused(&self) -> bool {
        self.refuse
            .try_update(
                std::sync::atomic::Ordering::SeqCst,
                std::sync::atomic::Ordering::SeqCst,
                |left| left.checked_sub(1),
            )
            .is_ok()
    }
}
async fn acceptor(world: &World, wrong_certificate: bool) -> tokio_rustls::TlsAcceptor {
    let other = tempfile::tempdir().unwrap();
    let identity = tls::generate_self_signed(if wrong_certificate {
        other.path()
    } else {
        world.dir.path()
    })
    .await
    .unwrap();
    let provider = tls::crypto_provider();
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(identity.certificates, identity.private_key)
        .unwrap();
    tokio_rustls::TlsAcceptor::from(Arc::new(config))
}
async fn https_with(
    world: &World,
    wrong_certificate: bool,
    throttle: Option<Arc<Throttle>>,
) -> (u16, JoinHandle<()>) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tower::ServiceExt;
    let acceptor = acceptor(world, wrong_certificate).await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let app = world.server.public_routes();
    let task = tokio::spawn(async move {
        let mut peers = tokio::task::JoinSet::new();
        loop {
            tokio::select! {
                accepted = listener.accept() => {
                    let (socket, _) = accepted.unwrap(); let acceptor = acceptor.clone(); let app = app.clone(); let throttle = throttle.clone();
                    peers.spawn(async move {
                        let Ok(mut stream) = acceptor.accept(socket).await else { return; };
                        let mut header = Vec::new(); let mut byte = [0];
                        while header.len() < 16384 && !header.ends_with(b"\r\n\r\n") {
                            if stream.read_exact(&mut byte).await.is_err() { return; } header.push(byte[0]);
                        }
                        let text = String::from_utf8(header).unwrap(); let mut lines = text.split("\r\n");
                        let mut start = lines.next().unwrap().split_whitespace();
                        let method = start.next().unwrap(); let path = start.next().unwrap();
                        let mut request = axum::http::Request::builder().method(method).uri(path);
                        let mut length = 0;
                        for line in lines { if let Some((key, value)) = line.split_once(':') {
                            if key.eq_ignore_ascii_case("content-length") { length = value.trim().parse::<usize>().unwrap(); }
                            request = request.header(key, value.trim());
                        } }
                        assert!(length <= 4 * 1024 * 1024);
                        let mut body = vec![0; length]; stream.read_exact(&mut body).await.unwrap();
                        let history = path.contains("/messages");
                        let (status, retry, body) = if history && throttle.as_ref().is_some_and(|t| t.refused()) {
                            (429, "Retry-After: 1\r\n".to_owned(), axum::body::Bytes::from_static(b"rate limited"))
                        } else if history && throttle.as_ref().is_some_and(|t| t.failing(path)) {
                            (503, String::new(), axum::body::Bytes::from_static(b"unavailable"))
                        } else {
                            let response = app.oneshot(request.body(axum::body::Body::from(body)).unwrap()).await.unwrap();
                            let retry = response.headers().get(axum::http::header::RETRY_AFTER).and_then(|v| v.to_str().ok()).map(|v| format!("Retry-After: {v}\r\n")).unwrap_or_default();
                            (response.status().as_u16(), retry, axum::body::to_bytes(response.into_body(), 4 * 1024 * 1024).await.unwrap())
                        };
                        if let Some(throttle) = throttle.as_ref().filter(|_| history) { throttle.log.lock().push((std::time::Instant::now(), status, path.to_owned())); }
                        let header = format!("HTTP/1.1 {status} OK\r\nContent-Length: {}\r\nContent-Type: application/json\r\n{retry}Connection: close\r\n\r\n", body.len());
                        let _ = stream.write_all(header.as_bytes()).await; let _ = stream.write_all(&body).await; let _ = stream.shutdown().await;
                    });
                }
                _ = peers.join_next(), if !peers.is_empty() => {}
            }
        }
    });
    (port, task)
}

#[tokio::test]
async fn https_history_uses_session_bearer_and_exact_quic_pin() {
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let mut events = owner.subscribe();
    let channel = named(&owner.state().read(), "general", v1::ChannelKind::Text);
    let first = owner
        .send_message(post(channel, "history one"))
        .await
        .unwrap();
    let second = owner
        .send_message(post(channel, "history two"))
        .await
        .unwrap();
    until(&owner, &mut events, |s| {
        s.messages
            .get(&channel)
            .is_some_and(|c| c.ordered().len() == 2)
    })
    .await;
    // A fresh session starts without cached messages, forcing the REST path.
    let fresh = Client::connect_with_storage(
        world.address.clone(),
        Credentials::Saved,
        world.pins.clone(),
        world.storage.clone(),
    )
    .await
    .unwrap();
    let page = fresh.load_older(channel, Some(second)).await.unwrap();
    assert_eq!(page.len(), 1);
    assert_eq!(page[0].id, wire(first));
    assert_eq!(page[0].content, "history one");
    assert_eq!(fresh.state().read().messages[&channel].history_len(), 1);
    let around = fresh.load_around(channel, second).await.unwrap();
    assert!(around.iter().any(|m| m.id == wire(second)));
    assert_eq!(fresh.state().read().messages[&channel].history_len(), 2);
    let file = attachment_roundtrip(&world, &fresh, &owner, channel).await;
    let (wrong_port, wrong_task) = https(&world, true).await;
    let mut address = world.address.clone();
    address.https_port = wrong_port;
    let wrong = Client::connect_with_storage(
        address,
        Credentials::Saved,
        world.pins.clone(),
        world.storage.clone(),
    )
    .await
    .unwrap();
    assert!(matches!(
        wrong.load_older(channel, None).await,
        Err(Error::Http(_))
    ));
    assert!(matches!(
        wrong.load_around(channel, second).await,
        Err(Error::Http(_))
    ));
    // An in-flight authenticated session must not adopt a subsequent store edit.
    world
        .pins
        .set(
            &world.address.id().unwrap(),
            ss_net::tls::fingerprint(b"unrelated approval"),
        )
        .unwrap();
    assert!(fresh.load_older(channel, None).await.is_ok());
    let wrong_files = wrong.attachment_session().await.unwrap();
    assert!(matches!(
        wrong_files.download(file, "notes with spaces.txt").await,
        Err(Error::Http(_))
    ));
    assert!(matches!(
        wrong_files
            .upload(channel, "notes.txt".into(), b"test".to_vec())
            .await,
        Err(Error::Http(_))
    ));
    task.abort();
    wrong_task.abort();
}

#[path = "client_core/upload_storage.rs"]
mod upload_storage;

async fn attachment_roundtrip(world: &World, fresh: &Client, owner: &Client, channel: Id) -> Id {
    let files = fresh.attachment_session().await.unwrap();
    let contents = b"attachment integration test".to_vec();
    let file = files
        .upload(channel, "notes with spaces.txt".into(), contents.clone())
        .await
        .unwrap();
    let mut received = Vec::new();
    let mut progress = |bytes| received.push(bytes);
    assert!(matches!(
        files
            .download_with_progress(
                file,
                "notes with spaces.txt",
                contents.len() - 1,
                &mut progress
            )
            .await,
        Err(Error::ResponseTooLarge)
    ));
    assert_eq!(
        files
            .download_with_progress(file, "notes with spaces.txt", contents.len(), &mut progress)
            .await
            .unwrap(),
        contents
    );
    assert!(received.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(received.last(), Some(&contents.len()));
    let guest = world.guest(owner).await;
    let guest_files = guest.attachment_session().await.unwrap();
    assert!(
        guest_files
            .download(file, "notes with spaces.txt")
            .await
            .is_err()
    );
    assert!(files.download(file, "wrong.txt").await.is_err());
    assert!(
        files
            .upload(Id::generate(), "no-access.txt".into(), b"test".to_vec())
            .await
            .is_err()
    );
    assert!(
        files
            .upload(channel, "empty.txt".into(), Vec::new())
            .await
            .is_err()
    );
    // Attachment-only posts are real messages, while entirely empty posts remain invalid.
    assert!(fresh.send_message(post(channel, "")).await.is_err());
    let mut attachment_post = post(channel, "");
    attachment_post.attachment_ids = vec![wire(file)];
    let attachment_message = fresh.send_message(attachment_post).await.unwrap();
    let loaded = fresh
        .load_around(channel, attachment_message)
        .await
        .unwrap();
    let sent_file = loaded
        .iter()
        .find(|m| m.id == wire(attachment_message))
        .unwrap();
    assert_eq!(sent_file.content, "");
    assert_eq!(sent_file.attachments.len(), 1);
    assert_eq!(
        guest_files
            .download(file, "notes with spaces.txt")
            .await
            .unwrap(),
        contents
    );
    file
}

#[tokio::test]
async fn invite_metadata_is_scoped_paginated_and_never_returns_codes() {
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    let server_invite = owner
        .create_invite(v1::CreateInvite {
            max_uses: Some(3),
            ..Default::default()
        })
        .await
        .unwrap();
    let guest_invite = guest
        .create_invite(v1::CreateInvite::default())
        .await
        .unwrap();
    assert_invite_rest_metadata(&world).await;
    let page = guest.list_invites(None).await.unwrap();
    assert_eq!(page.len(), 1);
    assert_eq!(page[0].id, guest_invite.id);
    assert_eq!(page[0].code, "");
    let all = owner.list_invites(None).await.unwrap();
    assert!(all.iter().any(|i| i.id == guest_invite.id));
    assert!(
        all.iter()
            .any(|i| i.id == server_invite.id && i.max_uses == Some(3))
    );
    assert!(all.iter().all(|i| i.code.is_empty()));
    let before = id_from_bytes(&all[1].id).unwrap();
    let older = owner.list_invites(Some(before)).await.unwrap();
    assert!(older.iter().all(|i| id_from_bytes(&i.id).unwrap() < before));
    assert_eq!(older.len(), all.len() - 2);
    assert!(
        guest
            .revoke_invite(v1::RevokeInvite {
                invite_id: server_invite.id.clone()
            })
            .await
            .is_err()
    );
    guest
        .revoke_invite(v1::RevokeInvite {
            invite_id: guest_invite.id.clone(),
        })
        .await
        .unwrap();
    assert!(
        guest.list_invites(None).await.unwrap()[0]
            .revoked_at
            .is_some()
    );
    owner
        .update_role(v1::UpdateRole {
            role_id: wire(db::EVERYONE_ROLE_ID),
            permissions: Some(
                Permissions::EVERYONE
                    .difference(Permissions::CREATE_INVITES)
                    .bits(),
            ),
            ..Default::default()
        })
        .await
        .unwrap();
    assert!(guest.list_invites(None).await.is_err());
    assert!(
        guest
            .create_invite(v1::CreateInvite::default())
            .await
            .is_err()
    );
    let (wrong_port, wrong_task) = https(&world, true).await;
    let mut address = world.address.clone();
    address.https_port = wrong_port;
    let wrong = Client::connect_with_storage(
        address,
        Credentials::Saved,
        world.pins.clone(),
        world.storage.clone(),
    )
    .await
    .unwrap();
    assert!(matches!(
        wrong.list_invites(None).await,
        Err(Error::Http(_))
    ));
    task.abort();
    wrong_task.abort();
}

async fn assert_invite_rest_metadata(world: &World) {
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use tower::ServiceExt;
    let unauthenticated = world
        .server
        .public_routes()
        .oneshot(
            Request::builder()
                .uri("/api/v1/invites")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauthenticated.status(), StatusCode::UNAUTHORIZED);
    let token = world
        .storage
        .session(&world.address.id().unwrap())
        .unwrap()
        .unwrap();
    for (query, expected) in [
        ("limit=1", StatusCode::OK),
        ("limit=0", StatusCode::BAD_REQUEST),
        ("limit=101", StatusCode::BAD_REQUEST),
        ("before=invalid", StatusCode::BAD_REQUEST),
    ] {
        let response = world
            .server
            .public_routes()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/invites?{query}"))
                    .header("authorization", format!("Bearer {token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), expected);
        if expected == StatusCode::OK {
            let bytes = axum::body::to_bytes(response.into_body(), 4096)
                .await
                .unwrap();
            let rows: Vec<serde_json::Value> = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(rows.len(), 1);
            assert!(rows[0].get("code").is_none());
            assert!(rows[0].get("codeHash").is_none());
            assert!(rows[0].get("code_hash").is_none());
        }
    }
}

#[tokio::test]
async fn audit_pages_filter_over_pinned_https_and_enforce_permissions() {
    use ss_client_core::AuditFilter;
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    let all = owner
        .audit_page(None, &AuditFilter::default())
        .await
        .unwrap();
    assert!(!all.is_empty());
    let selected = &all[0];
    let filter = AuditFilter {
        actor: selected.actor_id,
        action: Some(selected.action.clone()),
        since: Some(selected.created_at),
        until: Some(selected.created_at + 1),
    };
    let rows = owner.audit_page(None, &filter).await.unwrap();
    assert!(rows.iter().any(|row| row.id == selected.id));
    assert!(rows.iter().all(|row| row.action == selected.action
        && row.actor_id == selected.actor_id
        && row.created_at == selected.created_at));
    let older = owner.audit_page(Some(rows[0].id), &filter).await.unwrap();
    assert_eq!(older.len(), rows.len() - 1);
    assert!(
        guest
            .audit_page(None, &AuditFilter::default())
            .await
            .is_err()
    );
    owner
        .update_role(v1::UpdateRole {
            role_id: wire(db::EVERYONE_ROLE_ID),
            permissions: Some((Permissions::EVERYONE | Permissions::VIEW_AUDIT_LOG).bits()),
            ..Default::default()
        })
        .await
        .unwrap();
    assert!(!guest.audit_page(None, &filter).await.unwrap().is_empty());
    owner
        .update_role(v1::UpdateRole {
            role_id: wire(db::EVERYONE_ROLE_ID),
            permissions: Some(Permissions::EVERYONE.bits()),
            ..Default::default()
        })
        .await
        .unwrap();
    assert!(guest.audit_page(None, &filter).await.is_err());
    assert_audit_query_validation(&world).await;
    let (wrong_port, wrong_task) = https(&world, true).await;
    let mut address = world.address.clone();
    address.https_port = wrong_port;
    let wrong = Client::connect_with_storage(
        address,
        Credentials::Saved,
        world.pins.clone(),
        world.storage.clone(),
    )
    .await
    .unwrap();
    assert!(matches!(
        wrong.audit_page(None, &filter).await,
        Err(Error::Http(_))
    ));
    task.abort();
    wrong_task.abort();
}

async fn assert_audit_query_validation(world: &World) {
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use tower::ServiceExt;
    let token = world
        .storage
        .session(&world.address.id().unwrap())
        .unwrap()
        .unwrap();
    for (query, authenticated, expected) in [
        ("", false, StatusCode::UNAUTHORIZED),
        ("limit=1", true, StatusCode::OK),
        ("actor=invalid", true, StatusCode::BAD_REQUEST),
        ("action=", true, StatusCode::BAD_REQUEST),
        ("since=invalid", true, StatusCode::BAD_REQUEST),
        ("since=20&until=10", true, StatusCode::BAD_REQUEST),
        ("since=20&until=20", true, StatusCode::BAD_REQUEST),
        ("limit=101", true, StatusCode::BAD_REQUEST),
        ("before=invalid", true, StatusCode::BAD_REQUEST),
    ] {
        let mut request = Request::builder().uri(format!("/api/v1/audit-log?{query}"));
        if authenticated {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        let response = world
            .server
            .public_routes()
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), expected, "{query}");
    }
}

#[tokio::test]
async fn a_manager_sees_a_waiting_group_and_posts_it_early() {
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    let channel = named(&owner.state().read(), "general", v1::ChannelKind::Text);
    let created = owner
        .create_webhook_url(v1::CreateWebhook {
            channel_id: wire(channel),
            name: "Jellyfin".into(),
        })
        .await
        .unwrap();
    let url = reqwest::Url::parse(&created.url).unwrap();
    for body in [
        r#"{"content":"Low water","group":{"name":"The Last Ferry","line":"1"}}"#,
        r#"{"content":"Fog signal","group":{"name":"The Last Ferry","line":"3"}}"#,
    ] {
        webhook_post(&world, url.path(), body, axum::http::StatusCode::ACCEPTED).await;
    }
    let rows = owner.list_webhooks(None).await.unwrap();
    let [group] = rows[0].waiting.as_slice() else {
        panic!("one group waits");
    };
    assert_eq!((group.name.as_str(), group.posts), ("The Last Ferry", 2));
    assert!(group.posts_at > rows[0].created_at);
    let refused = |error: Result<(), ss_client_core::Error>| match error {
        Err(ss_client_core::Error::Http(error)) => error.status().map(|status| status.as_u16()),
        other => panic!("{other:?}"),
    };
    let early = guest.post_waiting_group(created.id, group.id).await;
    assert_eq!(refused(early), Some(403));
    owner
        .post_waiting_group(created.id, group.id)
        .await
        .unwrap();
    let again = owner.post_waiting_group(created.id, group.id).await;
    assert_eq!(refused(again), Some(404));
    let rows = owner.list_webhooks(None).await.unwrap();
    assert_eq!(rows[0].waiting.len(), 0);
    owner.close().await;
    guest.close().await;
    task.abort();
}

#[tokio::test]
async fn webhook_management_lists_metadata_and_revokes_the_created_url() {
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    let channel = named(&owner.state().read(), "general", v1::ChannelKind::Text);
    let command = v1::CreateWebhook {
        channel_id: wire(channel),
        name: "Builds".into(),
    };
    assert!(guest.create_webhook_url(command.clone()).await.is_err());
    assert!(guest.list_webhooks(None).await.is_err());
    let created = owner.create_webhook_url(command.clone()).await.unwrap();
    let url = reqwest::Url::parse(&created.url).unwrap();
    assert_eq!(url.scheme(), "https");
    assert_eq!(url.host_str(), Some("127.0.0.1"));
    assert_eq!(url.port(), Some(port));
    assert!(
        url.path()
            .starts_with(&format!("/api/v1/webhooks/{}/", created.id))
    );
    let second = owner.create_webhook_url(command).await.unwrap();
    // The list is newest id first. Two webhooks made in the same millisecond
    // get ULIDs whose random part sorts either way, so compare the page as a
    // set and page from whichever came first.
    let rows = owner.list_webhooks(None).await.unwrap();
    assert_eq!(rows.len(), 2);
    let mut listed: Vec<_> = rows.iter().map(|row| row.id).collect();
    listed.sort_unstable();
    let mut made = vec![created.id, second.id];
    made.sort_unstable();
    assert_eq!(listed, made);
    assert!(rows[0].id > rows[1].id, "the list is not newest id first");
    for row in &rows {
        assert_eq!(row.name, "Builds");
        assert_eq!(row.channel_id, channel);
        assert!(row.revoked_at.is_none());
    }
    let older = owner.list_webhooks(Some(rows[0].id)).await.unwrap();
    assert_eq!(older.len(), 1);
    assert_eq!(older[0].id, rows[1].id);
    assert_webhook_metadata(&world, &url).await;
    assert_webhook_post(&world, url.path(), axum::http::StatusCode::OK).await;
    assert!(
        guest
            .delete_webhook(v1::DeleteWebhook {
                webhook_id: wire(created.id)
            })
            .await
            .is_err()
    );
    owner
        .delete_webhook(v1::DeleteWebhook {
            webhook_id: wire(created.id),
        })
        .await
        .unwrap();
    assert_webhook_post(&world, url.path(), axum::http::StatusCode::NOT_FOUND).await;
    let rows = owner.list_webhooks(None).await.unwrap();
    assert!(
        rows.iter()
            .find(|row| row.id == created.id)
            .unwrap()
            .revoked_at
            .is_some()
    );
    assert_webhook_permission_loss(&owner, &guest).await;
    let (wrong_port, wrong_task) = https(&world, true).await;
    let mut address = world.address.clone();
    address.https_port = wrong_port;
    let wrong = Client::connect_with_storage(
        address,
        Credentials::Saved,
        world.pins.clone(),
        world.storage.clone(),
    )
    .await
    .unwrap();
    assert!(matches!(
        wrong.list_webhooks(None).await,
        Err(Error::Http(_))
    ));
    task.abort();
    wrong_task.abort();
}
#[tokio::test]
async fn a_post_is_previewed_and_tested_over_the_approved_connection() {
    use ss_client_core::{PostCheck, TestPost};
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    let channel = named(&owner.state().read(), "general", v1::ChannelKind::Text);
    let command = v1::CreateWebhook {
        channel_id: wire(channel),
        name: "Jellyfin".into(),
    };
    let webhook = owner.create_webhook_url(command).await.unwrap().id;
    let good = serde_json::json!({
        "content": "Season 2 is ready",
        "card": [{"text": "The Last Ferry", "as": "title"}, {"text": ""}],
    })
    .to_string();
    let PostCheck::Shown(shown) = owner
        .preview_webhook_post(webhook, good.clone())
        .await
        .unwrap()
    else {
        panic!("the post was refused");
    };
    assert_eq!(
        (shown.name.as_str(), shown.content.as_str()),
        ("Jellyfin", "Season 2 is ready")
    );
    assert_eq!(shown.card.len(), 1);
    assert_eq!(shown.changes[0].at, "card[1]");
    assert_eq!(shown.changes[0].note, "left out, empty");

    let bad = r#"{"content": "x", "card": [{"button": "Open", "link": "http://a.example"}]}"#;
    let large = format!(r#"{{"content": "{}"}}"#, "x".repeat(64 * 1024));
    for (post, at) in [
        (bad, "card[0].link"),
        ("{", "body"),
        (large.as_str(), "body"),
    ] {
        let checked = owner.preview_webhook_post(webhook, post.into()).await;
        let Ok(PostCheck::Problems(problems)) = checked else {
            panic!("{at} was accepted");
        };
        assert_eq!(problems[0].at, at);
    }
    // Refusals are errors, so the app can say that nothing was sent.
    assert!(matches!(
        owner.test_webhook_post(webhook, bad.into()).await,
        Err(Error::Http(_))
    ));
    assert!(matches!(
        guest.test_webhook_post(webhook, good.clone()).await,
        Err(Error::Http(_))
    ));
    assert!(
        guest
            .preview_webhook_post(webhook, good.clone())
            .await
            .is_err()
    );
    let page = owner.load_older(channel, None).await.unwrap();
    assert_eq!(page.len(), 0);

    assert_eq!(
        owner
            .test_webhook_post(webhook, good.clone())
            .await
            .unwrap(),
        TestPost::Sent
    );
    let page = guest.load_older(channel, None).await.unwrap();
    assert_eq!(page.len(), 1);
    assert!(page[0].test);

    // Nothing listens any more, so nothing can have been posted.
    task.abort();
    let _ = task.await;
    assert!(owner.test_webhook_post(webhook, good).await.is_err());
}

#[tokio::test]
async fn a_test_without_an_answer_may_have_been_sent() {
    use tokio::io::AsyncReadExt;
    let mut world = World::new().await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    world.address.https_port = listener.local_addr().unwrap().port();
    let acceptor = acceptor(&world, false).await;
    // Reads each request, then hangs up.
    let requests = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let seen = Arc::clone(&requests);
    let task = tokio::spawn(async move {
        loop {
            let (socket, _) = listener.accept().await.unwrap();
            let mut stream = acceptor.accept(socket).await.unwrap();
            let mut request = [0; 4096];
            if stream.read(&mut request).await.unwrap() > 0 {
                seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }
        }
    });
    let owner = world.owner().await;
    requests.store(0, std::sync::atomic::Ordering::SeqCst);
    let outcome = owner
        .test_webhook_post(Id::generate(), r#"{"content": "x"}"#.into())
        .await
        .unwrap();
    assert_eq!(outcome, ss_client_core::TestPost::Unsure);
    // It isn't sent again.
    assert_eq!(requests.load(std::sync::atomic::Ordering::SeqCst), 1);
    task.abort();
}
async fn assert_webhook_permission_loss(owner: &Client, guest: &Client) {
    for allowed in [true, false] {
        owner
            .update_role(v1::UpdateRole {
                role_id: wire(db::EVERYONE_ROLE_ID),
                permissions: Some(
                    if allowed {
                        Permissions::EVERYONE | Permissions::MANAGE_SERVER
                    } else {
                        Permissions::EVERYONE
                    }
                    .bits(),
                ),
                ..Default::default()
            })
            .await
            .unwrap();
        assert_eq!(guest.list_webhooks(None).await.is_ok(), allowed);
    }
}
async fn assert_webhook_post(world: &World, path: &str, expected: axum::http::StatusCode) {
    webhook_post(world, path, r#"{"content":"build passed"}"#, expected).await;
}
async fn webhook_post(
    world: &World,
    path: &str,
    body: &'static str,
    expected: axum::http::StatusCode,
) {
    use axum::{body::Body, http::Request};
    use tower::ServiceExt;
    let response = world
        .server
        .public_routes()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(path)
                .header("content-type", "application/json")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), expected);
}
async fn assert_webhook_metadata(world: &World, url: &reqwest::Url) {
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use tower::ServiceExt;
    let token = world
        .storage
        .session(&world.address.id().unwrap())
        .unwrap()
        .unwrap();
    for (query, authenticated, expected) in [
        ("", false, StatusCode::UNAUTHORIZED),
        ("limit=1", true, StatusCode::OK),
        ("limit=0", true, StatusCode::BAD_REQUEST),
        ("limit=101", true, StatusCode::BAD_REQUEST),
        ("before=invalid", true, StatusCode::BAD_REQUEST),
    ] {
        let mut request = Request::builder().uri(format!("/api/v1/webhooks?{query}"));
        if authenticated {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        let response = world
            .server
            .public_routes()
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), expected);
        if expected == StatusCode::OK {
            let bytes = axum::body::to_bytes(response.into_body(), 4096)
                .await
                .unwrap();
            let rows: Vec<serde_json::Value> = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(rows.len(), 1);
            for field in ["token", "tokenHash", "token_hash", "url"] {
                assert!(rows[0].get(field).is_none());
            }
            let credential = url.path_segments().unwrap().next_back().unwrap();
            assert!(
                !String::from_utf8(bytes.to_vec())
                    .unwrap()
                    .contains(credential)
            );
        }
    }
}

#[tokio::test]
async fn default_roles_preview_mod_with_live_overrides_and_explicit_assignment() {
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    let member = own_id(&guest);
    let channel = named(&owner.state().read(), "general", v1::ChannelKind::Text);
    let moderator = {
        let store = owner.state();
        let state = store.read();
        assert_eq!(state.roles.len(), 3);
        assert_eq!(state.roles[&db::EVERYONE_ROLE_ID].name, "User");
        state
            .roles
            .iter()
            .find(|(_, r)| r.name == "Mod")
            .unwrap()
            .0
            .to_owned()
    };
    let private = owner
        .create_private_channel(v1::CreateChannel {
            name: "Staff".into(),
            kind: v1::ChannelKind::Text.into(),
            ..Default::default()
        })
        .await
        .unwrap();
    let assigned = [moderator.to_string()];
    assert!(guest.role_access(member, &assigned, None).await.is_err());
    let preview = owner.role_access(member, &assigned, None).await.unwrap();
    let combined = Permissions::EVERYONE | Permissions::MODERATOR;
    assert_eq!(preview.server, combined.bits().to_string());
    assert_eq!(preview.channels[&channel.to_string()], preview.server);
    assert_eq!(preview.channels[&private.to_string()], "0");
    assert!(preview.reasons[&private.to_string()].invite_required);
    assert_eq!(
        guest.state().read().permissions(channel),
        Some(Permissions::EVERYONE)
    );
    owner
        .set_channel_override(v1::SetChannelOverride {
            expected: None,
            channel_id: wire(channel),
            role_id: wire(moderator),
            allow: 0,
            deny: Permissions::VIEW_CHANNEL.bits(),
        })
        .await
        .unwrap();
    let blocked = owner.role_access(member, &assigned, None).await.unwrap();
    assert_eq!(blocked.channels[&channel.to_string()], "0");
    assert_eq!(
        owner.role_access(member, &[], None).await.unwrap().channels[&channel.to_string()],
        Permissions::EVERYONE.bits().to_string()
    );
    owner
        .set_user_roles(v1::SetUserRoles {
            expected: None,
            user_id: wire(member),
            role_ids: vec![wire(moderator)],
        })
        .await
        .unwrap();
    assert!(
        guest
            .set_user_roles(v1::SetUserRoles {
                expected: None,
                user_id: wire(member),
                role_ids: vec![wire(db::ADMIN_ROLE_ID)],
            })
            .await
            .is_err()
    );
    owner
        .set_user_roles(v1::SetUserRoles {
            expected: None,
            user_id: wire(member),
            role_ids: vec![],
        })
        .await
        .unwrap();
    owner
        .delete_role(v1::DeleteRole {
            role_id: wire(moderator),
        })
        .await
        .unwrap();
    let create = v1::CreateRole {
        name: "Mod".into(),
        color: None,
        permissions: Permissions::MODERATOR.bits(),
        position: 1,
    };
    let (one, two) = tokio::join!(owner.create_role(create.clone()), owner.create_role(create));
    assert_ne!(one.is_ok(), two.is_ok());
    task.abort();
}

#[tokio::test]
async fn channel_override_reads_require_visible_guild_channels_and_management() {
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use tower::ServiceExt;
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    let channel = named(&owner.state().read(), "general", v1::ChannelKind::Text);
    assert!(guest.channel_overrides(channel).await.is_err());
    owner
        .set_channel_override(v1::SetChannelOverride {
            expected: None,
            channel_id: wire(channel),
            role_id: wire(db::EVERYONE_ROLE_ID),
            allow: Permissions::ATTACH_FILES.bits(),
            deny: Permissions::SEND_MESSAGES.bits(),
        })
        .await
        .unwrap();
    let rows = owner.channel_overrides(channel).await.unwrap();
    let row = rows
        .iter()
        .find(|r| r.role_id == db::EVERYONE_ROLE_ID.to_string())
        .unwrap();
    assert_eq!(row.allow, Permissions::ATTACH_FILES.bits().to_string());
    assert_eq!(row.deny, Permissions::SEND_MESSAGES.bits().to_string());
    owner
        .update_role(v1::UpdateRole {
            role_id: wire(db::EVERYONE_ROLE_ID),
            permissions: Some((Permissions::EVERYONE | Permissions::MANAGE_CHANNELS).bits()),
            ..Default::default()
        })
        .await
        .unwrap();
    assert!(guest.channel_overrides(channel).await.is_ok());
    owner
        .set_channel_override(v1::SetChannelOverride {
            expected: None,
            channel_id: wire(channel),
            role_id: wire(db::EVERYONE_ROLE_ID),
            allow: 0,
            deny: Permissions::VIEW_CHANNEL.bits(),
        })
        .await
        .unwrap();
    assert!(guest.channel_overrides(channel).await.is_err());
    let guest_id = id_from_bytes(&guest.state().read().own_user.as_ref().unwrap().id).unwrap();
    let dm = owner
        .create_dm(v1::CreateDm {
            user_ids: vec![wire(guest_id)],
        })
        .await
        .unwrap();
    assert!(
        owner
            .channel_overrides(id_from_bytes(&dm.id).unwrap())
            .await
            .is_err()
    );
    assert!(owner.channel_overrides(Id::generate()).await.is_err());
    let response = world
        .server
        .public_routes()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/channels/{channel}/overrides"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let (wrong_port, wrong_task) = https(&world, true).await;
    let mut address = world.address.clone();
    address.https_port = wrong_port;
    let wrong = Client::connect_with_storage(
        address,
        Credentials::Saved,
        world.pins.clone(),
        world.storage.clone(),
    )
    .await
    .unwrap();
    assert!(matches!(
        wrong.channel_overrides(channel).await,
        Err(Error::Http(_))
    ));
    wrong.close().await;
    guest.close().await;
    owner.close().await;
    wrong_task.abort();
    task.abort();
}

fn settings_icon() -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(2, 2, image::Rgba([40, 180, 160, 255]));
    let mut bytes = std::io::Cursor::new(Vec::new());
    image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    bytes.into_inner()
}
fn icon_with_profile(profile: Vec<u8>) -> Vec<u8> {
    let mut info = png::Info::with_size(2, 2);
    info.color_type = png::ColorType::Rgb;
    info.icc_profile = Some(profile.into());
    let mut out = Vec::new();
    let mut writer = png::Encoder::with_info(&mut out, info)
        .unwrap()
        .write_header()
        .unwrap();
    writer.write_image_data(&[0x80; 12]).unwrap();
    writer.finish().unwrap();
    out
}

#[tokio::test]
async fn a_server_icon_may_have_a_colour_profile() {
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let display_p3 = moxcms::ColorProfile::new_display_p3().encode().unwrap();
    owner
        .upload_server_icon(icon_with_profile(display_p3))
        .await
        .unwrap();
    owner.close().await;
    task.abort();
}

#[tokio::test]
async fn public_logo_is_scoped_to_the_current_opted_in_icon() {
    use axum::{
        body::{Body, to_bytes},
        http::{Request, StatusCode},
    };
    use tower::ServiceExt;
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let app = world
        .server
        .public_routes()
        .merge(ss_server::http::info::router(
            world.pool.clone(),
            Arc::new(arc_swap::ArcSwap::new(Arc::new(
                world.pins.get(&world.address.id().unwrap()).unwrap(),
            ))),
        ));
    let visit = |path: &str| {
        app.clone()
            .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
    };
    let metadata = || async {
        let res = visit("/api/v1/server").await.unwrap();
        serde_json::from_slice::<serde_json::Value>(
            &to_bytes(res.into_body(), 16384).await.unwrap(),
        )
        .unwrap()
    };
    let route = "/api/v1/server/icon";
    let bytes = settings_icon();
    let icon = owner.upload_server_icon(bytes.clone()).await.unwrap();
    let mut settings = owner.server_settings().await.unwrap().settings;
    assert!(!settings.public_icon);
    settings.icon_id = Some(icon.clone());
    settings = owner
        .save_server_settings(&settings)
        .await
        .unwrap()
        .settings;
    assert!(metadata().await.get("iconUrl").is_none());
    assert_eq!(visit(route).await.unwrap().status(), StatusCode::NOT_FOUND);

    settings.public_icon = true;
    settings = owner
        .save_server_settings(&settings)
        .await
        .unwrap()
        .settings;
    let public = metadata().await;
    assert_eq!(public["registrationMode"], "invite");
    assert_eq!(public["iconUrl"], route);
    let response = visit(route).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["content-type"], "image/png");
    assert_eq!(response.headers()["cache-control"], "no-store");
    assert_eq!(
        &to_bytes(response.into_body(), 8192).await.unwrap()[..],
        &bytes
    );
    let private = format!("/api/v1/attachments/{icon}/server-icon");
    assert!(!visit(&private).await.unwrap().status().is_success());

    settings.public_icon = false;
    settings = owner
        .save_server_settings(&settings)
        .await
        .unwrap()
        .settings;
    assert!(metadata().await.get("iconUrl").is_none());
    assert_eq!(visit(route).await.unwrap().status(), StatusCode::NOT_FOUND);
    settings.public_icon = true;
    settings.icon_id = None;
    owner.save_server_settings(&settings).await.unwrap();
    assert!(metadata().await.get("iconUrl").is_none());
    assert_eq!(visit(route).await.unwrap().status(), StatusCode::NOT_FOUND);
    owner.close().await;
    task.abort();
}

#[path = "client_core/live_settings.rs"]
mod live_settings;
#[path = "client_core/role_access.rs"]
mod role_access;
#[path = "client_core/server_access.rs"]
mod server_access;

#[tokio::test]
async fn server_settings_are_authorized_atomic_audited_and_pin_checked() {
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    assert!(guest.server_settings().await.is_err());
    assert!(guest.upload_server_icon(settings_icon()).await.is_err());
    let mut original = owner.server_settings().await.unwrap().settings;
    assert!(guest.save_server_settings(&original).await.is_err());
    original.name = "Community".into();
    original.description = "A place for friends".into();
    assert!(
        owner
            .upload_server_icon(b"<svg>not a raster</svg>".to_vec())
            .await
            .is_err()
    );
    let icon = owner.upload_server_icon(settings_icon()).await.unwrap();
    original.icon_id = Some(icon.clone());
    let saved = owner.save_server_settings(&original).await.unwrap();
    assert_eq!(saved.settings.name, "Community");
    assert_eq!(saved.settings.icon_id, Some(icon));
    assert_eq!(saved.icon_mime.as_deref(), Some("image/png"));
    assert!(
        matches!(owner.save_server_settings(&original).await,Err(Error::Server{code, message, ..}) if code == i32::from(v1::ErrorCode::Conflict) && message.contains("Reload"))
    );
    let mut bad = saved.settings.clone();
    bad.registration_mode = "unknown".into();
    assert!(owner.save_server_settings(&bad).await.is_err());
    bad = saved.settings.clone();
    bad.name = " ".into();
    assert!(owner.save_server_settings(&bad).await.is_err());
    bad = saved.settings.clone();
    bad.description = "x".repeat(2049);
    assert!(owner.save_server_settings(&bad).await.is_err());
    assert_eq!(
        owner.server_settings().await.unwrap().settings.revision,
        saved.settings.revision
    );
    let mut clear = saved.settings;
    clear.icon_id = None;
    clear.description.clear();
    let cleared = owner.save_server_settings(&clear).await.unwrap();
    assert!(cleared.settings.icon_id.is_none());
    assert_eq!(cleared.settings.description, "");
    let rows = owner
        .audit_page(
            None,
            &ss_client_core::AuditFilter {
                action: Some("server.update".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(rows.len(), 2);
    let (wrong_port, wrong_task) = https(&world, true).await;
    let mut address = world.address.clone();
    address.https_port = wrong_port;
    let wrong = Client::connect_with_storage(
        address,
        Credentials::Saved,
        world.pins.clone(),
        world.storage.clone(),
    )
    .await
    .unwrap();
    assert!(matches!(wrong.server_settings().await, Err(Error::Http(_))));
    wrong.close().await;
    guest.close().await;
    owner.close().await;
    wrong_task.abort();
    task.abort();
}
#[tokio::test]
async fn closed_registration_rejects_invites_but_preserves_existing_accounts() {
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let invite = owner
        .create_invite(v1::CreateInvite::default())
        .await
        .unwrap();
    let mut profile = owner.server_settings().await.unwrap().settings;
    profile.registration_mode = "closed".into();
    let saved = owner.save_server_settings(&profile).await.unwrap();
    let rejected = Client::connect_with_storage(
        world.address.clone(),
        common::credentials(&world.address, "newcomer", &invite.code),
        world.pins.clone(),
        Arc::new(MemoryStorage::default()),
    )
    .await;
    assert!(rejected.is_err());
    let login = Client::connect_with_storage(
        world.address.clone(),
        Credentials::Saved,
        world.pins.clone(),
        world.storage.clone(),
    )
    .await
    .unwrap();
    assert_eq!(
        login.state().read().server.as_ref().unwrap().name,
        saved.settings.name
    );
    let mut profile = saved.settings;
    profile.registration_mode = "invite".into();
    owner.save_server_settings(&profile).await.unwrap();
    let newcomer = Client::connect_with_storage(
        world.address.clone(),
        common::credentials(&world.address, "newcomer", &invite.code),
        world.pins.clone(),
        Arc::new(MemoryStorage::default()),
    )
    .await
    .unwrap();
    newcomer.close().await;
    login.close().await;
    owner.close().await;
    task.abort();
}

#[tokio::test]
async fn moderation_admin_reads_are_scoped_and_mutations_remain_authoritative() {
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    let guest_id = id_from_bytes(&guest.state().read().own_user.as_ref().unwrap().id).unwrap();
    assert!(guest.moderation_page(false, None, "").await.is_err());
    assert!(guest.moderation_page(true, None, "").await.is_err());
    moderation_kick_only_scope(&owner, &guest).await;
    let page = owner.moderation_page(false, None, "").await.unwrap();
    assert_eq!(page.members.len(), 2);
    let own = page.members.iter().find(|m| m.username == "owner").unwrap();
    assert!(!own.can_kick && !own.can_ban);
    let other = page.members.iter().find(|m| m.username == "guest").unwrap();
    assert!(other.can_kick && other.can_ban);
    assert!(other.last_session_at.is_some());
    assert!(other.roles.iter().any(|role| role == "User"));
    assert_eq!(
        owner
            .moderation_page(false, None, "%")
            .await
            .unwrap()
            .members
            .len(),
        0
    );
    assert_eq!(
        owner
            .moderation_page(false, None, "GUEST")
            .await
            .unwrap()
            .members
            .len(),
        1
    );
    let serialized = serde_json::to_string(&page).unwrap();
    assert!(!serialized.contains("password") && !serialized.contains("token"));
    let expiry = ss_core::Timestamp::now().as_millis() + 3_600_000;
    owner
        .ban_user(v1::BanUser {
            user_id: wire(guest_id),
            reason: "test reason <script>".into(),
            expires_at: Some(expiry),
        })
        .await
        .unwrap();
    let bans = owner.moderation_page(true, None, "guest").await.unwrap();
    assert_eq!(bans.bans.len(), 1);
    assert_eq!(bans.bans[0].reason, "test reason <script>");
    assert_eq!(bans.bans[0].expires_at, Some(expiry.to_string()));
    assert!(bans.bans[0].can_unban);
    let banned = owner.moderation_page(false, None, "guest").await.unwrap();
    assert!(banned.members[0].banned);
    assert!(!banned.members[0].can_kick && !banned.members[0].can_ban);
    owner
        .unban_user(v1::UnbanUser {
            user_id: wire(guest_id),
        })
        .await
        .unwrap();
    assert_eq!(
        owner
            .moderation_page(true, None, "")
            .await
            .unwrap()
            .bans
            .len(),
        0
    );
    assert!(
        owner
            .unban_user(v1::UnbanUser {
                user_id: wire(guest_id)
            })
            .await
            .is_err()
    );
    guest.close().await;
    owner.close().await;
    task.abort();
}

#[tokio::test]
async fn moderation_admin_pages_are_bounded_and_expired_bans_are_omitted() {
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let owner_id = id_from_bytes(&owner.state().read().own_user.as_ref().unwrap().id).unwrap();
    {
        let mut conn = world.pool.write().await;
        for index in 0..55 {
            let user = db::users::insert(
                &mut conn,
                db::users::NewUser {
                    id: Id::generate(),
                    username: format!("paged{index:02}"),
                    display_name: "Paged member".into(),
                    kind: ss_core::UserKind::User,
                },
            )
            .await
            .unwrap();
            db::bans::insert(
                &mut conn,
                db::bans::NewBan {
                    id: Id::generate(),
                    user_id: user.id,
                    banned_by: owner_id,
                    reason: None,
                    expires_at: None,
                },
            )
            .await
            .unwrap();
        }
    }
    for bans in [false, true] {
        let first = owner.moderation_page(bans, None, "paged").await.unwrap();
        let cursor = first.next_cursor.as_ref().unwrap().parse().unwrap();
        let second = owner
            .moderation_page(bans, Some(cursor), "paged")
            .await
            .unwrap();
        assert!(second.next_cursor.is_none());
        if bans {
            assert_eq!(first.bans.len(), 50);
            assert_eq!(second.bans.len(), 5);
            assert!(
                first
                    .bans
                    .iter()
                    .all(|a| second.bans.iter().all(|b| a.id != b.id))
            );
        } else {
            assert_eq!(first.members.len(), 50);
            assert_eq!(second.members.len(), 5);
            assert!(
                first
                    .members
                    .iter()
                    .all(|a| second.members.iter().all(|b| a.id != b.id))
            );
        }
    }
    {
        let mut conn = world.pool.write().await;
        sqlx::query("UPDATE bans SET expires_at = 1")
            .execute(&mut *conn)
            .await
            .unwrap();
    }
    assert_eq!(
        owner
            .moderation_page(true, None, "")
            .await
            .unwrap()
            .bans
            .len(),
        0
    );
    assert!(
        !owner
            .moderation_page(false, None, "paged")
            .await
            .unwrap()
            .members[0]
            .banned
    );
    assert!(
        owner
            .moderation_page(false, None, &"a".repeat(101))
            .await
            .is_err()
    );
    owner.close().await;
    task.abort();
}

async fn moderation_kick_only_scope(owner: &Client, guest: &Client) {
    owner
        .update_role(v1::UpdateRole {
            role_id: wire(db::EVERYONE_ROLE_ID),
            permissions: Some((Permissions::EVERYONE | Permissions::KICK_MEMBERS).bits()),
            ..Default::default()
        })
        .await
        .unwrap();
    let limited = guest.moderation_page(false, None, "").await.unwrap();
    assert!(!limited.can_ban);
    assert!(limited.members.iter().all(|m| !m.can_ban && !m.can_kick));
    assert!(guest.moderation_page(true, None, "").await.is_err());
    let owner_id = id_from_bytes(&owner.state().read().own_user.as_ref().unwrap().id).unwrap();
    assert!(
        guest
            .kick_user(v1::KickUser {
                user_id: wire(owner_id),
                reason: String::new()
            })
            .await
            .is_err()
    );
    owner
        .update_role(v1::UpdateRole {
            role_id: wire(db::EVERYONE_ROLE_ID),
            permissions: Some(Permissions::EVERYONE.bits()),
            ..Default::default()
        })
        .await
        .unwrap();
    assert!(guest.moderation_page(false, None, "").await.is_err());
}

// Keep the authenticated visibility transitions in one real connection scenario.
#[allow(clippy::too_many_lines)]
#[tokio::test]
async fn search_https_scopes_permissions_and_private_messages() {
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use ss_client_core::search::SearchRequest;
    use tower::ServiceExt;
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    let mut events = guest.subscribe();
    let channel = named(&owner.state().read(), "general", v1::ChannelKind::Text);
    let message = owner
        .send_message(post(channel, "launch searchable café"))
        .await
        .unwrap();
    let query = SearchRequest {
        q: "launch cafe".into(),
        ..Default::default()
    };
    let page = guest.search_messages(&query).await.unwrap();
    assert_eq!(page.len(), 1);
    assert_eq!(page[0].id, message.to_string());
    let detached = guest.search_session().await.unwrap();
    owner
        .set_channel_override(v1::SetChannelOverride {
            expected: None,
            channel_id: wire(channel),
            role_id: wire(db::EVERYONE_ROLE_ID),
            allow: 0,
            deny: Permissions::VIEW_CHANNEL.bits(),
        })
        .await
        .unwrap();
    until(&guest, &mut events, |s| !s.channels.contains_key(&channel)).await;
    assert!(detached.search_messages(&query).await.unwrap().is_empty());
    assert_eq!(owner.search_messages(&query).await.unwrap().len(), 1);
    let guest_id = id_from_bytes(&guest.state().read().own_user.as_ref().unwrap().id).unwrap();
    let dm = owner
        .create_dm(v1::CreateDm {
            user_ids: vec![wire(guest_id)],
        })
        .await
        .unwrap();
    let dm = id_from_bytes(&dm.id).unwrap();
    until(&guest, &mut events, |s| s.direct_messages.contains_key(&dm)).await;
    let _ = owner
        .send_message(post(dm, "launch private café"))
        .await
        .unwrap();
    let mut dm_query = query.clone();
    dm_query.channel = Some(dm.to_string());
    assert_eq!(guest.search_messages(&dm_query).await.unwrap().len(), 1);
    let invite = owner
        .create_invite(v1::CreateInvite {
            max_uses: Some(1),
            expires_at: None,
        })
        .await
        .unwrap();
    let third = Client::connect(
        world.address.clone(),
        common::credentials(&world.address, "third", &invite.code),
        world.pins.clone(),
    )
    .await
    .unwrap();
    let third_id = id_from_bytes(&third.state().read().own_user.as_ref().unwrap().id).unwrap();
    let self_dm = guest
        .create_dm(v1::CreateDm {
            user_ids: vec![wire(third_id)],
        })
        .await
        .unwrap();
    let self_dm = id_from_bytes(&self_dm.id).unwrap();
    let _ = guest
        .send_message(post(self_dm, "launch secret café"))
        .await
        .unwrap();
    dm_query.channel = Some(self_dm.to_string());
    assert!(owner.search_messages(&dm_query).await.unwrap().is_empty());
    assert!(
        guest
            .search_messages(&SearchRequest {
                q: "\"***".into(),
                ..Default::default()
            })
            .await
            .is_err()
    );
    let response = world
        .server
        .public_routes()
        .oneshot(
            Request::builder()
                .uri("/api/v1/search?q=launch")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    task.abort();
}

#[path = "client_core/profile_sync.rs"]
mod profile_sync;

#[path = "client_core/profile_devices.rs"]
mod profile_devices;

#[path = "client_core/voice_room_chat.rs"]
mod voice_room_chat;

#[path = "client_core/pins.rs"]
mod pins;

#[path = "client_core/catch_up.rs"]
mod catch_up;

#[path = "client_core/revisions.rs"]
mod revisions;

#[tokio::test]
#[allow(
    clippy::too_many_lines,
    reason = "one connected multi-member delegation lifecycle"
)]
async fn room_delegation_survives_sign_in_and_revokes_live() {
    let mut world = World::new().await;
    let (port, https_task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let creator = world.guest(&owner).await;
    let delegate = world.named_guest(&owner, "delegate").await;
    let ordinary = world.named_guest(&owner, "ordinary").await;
    let mut creator_events = creator.subscribe();
    let mut delegate_events = delegate.subscribe();
    let old = named(&owner.state().read(), "general", v1::ChannelKind::Text);
    let create = |name: &str, kind: v1::ChannelKind| v1::CreateChannel {
        name: name.into(),
        kind: kind.into(),
        ..Default::default()
    };
    let edit = |room: Id| v1::UpdateChannel {
        channel_id: wire(room),
        topic: Some("Soundcheck".into()),
        ..Default::default()
    };
    let grant = |room, user, appointed| v1::SetChannelAdmin {
        channel_id: wire(room),
        user_id: wire(user),
        appointed,
    };
    let delete = |room| v1::DeleteChannel {
        channel_id: wire(room),
    };
    let access_rule = |room, deny: Permissions| v1::SetChannelOverride {
        expected: None,
        channel_id: wire(room),
        role_id: wire(db::EVERYONE_ROLE_ID),
        allow: 0,
        deny: deny.bits(),
    };
    let role = owner
        .create_role(v1::CreateRole {
            name: "Creators".into(),
            permissions: Permissions::CREATE_CHANNELS.bits(),
            position: 1,
            ..Default::default()
        })
        .await
        .unwrap();
    owner
        .set_user_roles(v1::SetUserRoles {
            expected: None,
            user_id: wire(own_id(&creator)),
            role_ids: vec![role.id],
        })
        .await
        .unwrap();
    assert!(
        ordinary
            .create_channel(create("Ordinary", v1::ChannelKind::Text))
            .await
            .is_err()
    );
    assert!(
        creator
            .create_channel(create("Category", v1::ChannelKind::Category))
            .await
            .is_err()
    );
    let room = creator
        .create_channel(create("Green Room", v1::ChannelKind::Voice))
        .await
        .unwrap();
    until(&creator, &mut creator_events, |s| {
        s.channels.get(&room).is_some_and(|c| c.can_manage_room)
    })
    .await;
    assert_eq!(
        owner.room_admins(room).await.unwrap(),
        [own_id(&creator).to_string()]
    );
    creator.update_channel(edit(room)).await.unwrap();
    assert!(creator.update_channel(edit(old)).await.is_err());
    assert!(
        creator
            .update_channel(v1::UpdateChannel {
                position: Some(2),
                ..edit(room)
            })
            .await
            .is_err()
    );
    assert!(
        creator
            .update_channel(v1::UpdateChannel {
                kind: Some(v1::ChannelKind::Category.into()),
                ..edit(room)
            })
            .await
            .is_err()
    );
    assert!(
        creator
            .move_channel(v1::MoveChannel {
                channel_id: wire(room),
                ..Default::default()
            })
            .await
            .is_err()
    );
    assert!(
        creator
            .set_channel_admin(grant(room, own_id(&delegate), true))
            .await
            .is_err()
    );
    assert!(creator.room_admins(room).await.is_err());
    assert!(ordinary.channel_overrides(room).await.is_err());
    creator
        .set_channel_override(access_rule(room, Permissions::STREAM))
        .await
        .unwrap();
    assert_eq!(
        creator.channel_overrides(room).await.unwrap()[0].deny,
        Permissions::STREAM.bits().to_string()
    );
    assert!(
        creator
            .set_channel_override(access_rule(room, Permissions::BAN_MEMBERS))
            .await
            .is_err()
    );
    assert!(ordinary.delete_channel(delete(room)).await.is_err());

    // Appoint on an existing room and compare both rooms on the same live client.
    owner
        .set_channel_admin(grant(old, own_id(&delegate), true))
        .await
        .unwrap();
    until(&delegate, &mut delegate_events, |s| {
        s.channels.get(&old).is_some_and(|c| c.can_manage_room)
    })
    .await;
    delegate.update_channel(edit(old)).await.unwrap();
    assert!(delegate.delete_channel(delete(room)).await.is_err());
    owner
        .set_channel_admin(grant(old, own_id(&delegate), false))
        .await
        .unwrap();
    assert!(delegate.update_channel(edit(old)).await.is_err());
    until(&delegate, &mut delegate_events, |s| {
        s.channels.get(&old).is_some_and(|c| !c.can_manage_room)
    })
    .await;
    assert!(delegate.channel_overrides(old).await.is_err());

    // Recover the creator's room with the creator offline.
    creator.close().await;
    owner
        .set_channel_admin(grant(room, own_id(&delegate), true))
        .await
        .unwrap();
    delegate.close().await;
    let returning = Client::connect(
        world.address.clone(),
        common::credentials(&world.address, "delegate", ""),
        world.pins.clone(),
    )
    .await
    .unwrap();
    assert!(returning.state().read().channels[&room].can_manage_room);
    assert!(!returning.state().read().channels[&old].can_manage_room);
    returning.delete_channel(delete(room)).await.unwrap();
    owner.update_channel(edit(old)).await.unwrap();
    https_task.abort();
}

#[tokio::test]
#[allow(
    clippy::too_many_lines,
    reason = "two connected members exercise private text and voice admission across a restart"
)]
async fn private_rooms_grant_immediate_access_and_evict_live() {
    use ss_client_core::search::SearchRequest;
    let mut world = World::new().await;
    let (port, https_task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let creator = world.guest(&owner).await;
    let member = world.named_guest(&owner, "owen").await;
    let outsider = world.named_guest(&owner, "observer").await;
    let mut member_events = member.subscribe();
    let mut owner_events = owner.subscribe();
    let role = owner
        .create_role(v1::CreateRole {
            name: "Room creators".into(),
            permissions: Permissions::CREATE_CHANNELS.bits(),
            position: 1,
            ..Default::default()
        })
        .await
        .unwrap();
    owner
        .set_user_roles(v1::SetUserRoles {
            expected: None,
            user_id: wire(own_id(&creator)),
            role_ids: vec![role.id],
        })
        .await
        .unwrap();
    let create = |name: &str, kind: v1::ChannelKind| v1::CreateChannel {
        name: name.into(),
        kind: kind.into(),
        ..Default::default()
    };
    let text = creator
        .create_private_channel(create("Set notes", v1::ChannelKind::Text))
        .await
        .unwrap();
    let voice = creator
        .create_private_channel(create("Green Room", v1::ChannelKind::Voice))
        .await
        .unwrap();
    let user = own_id(&member);
    let invitation = |room, invited| v1::SetRoomInvitation {
        channel_id: wire(room),
        user_id: wire(user),
        invited,
    };
    let join = || v1::JoinVoice {
        channel_id: wire(voice),
        self_mute: true,
        self_deaf: false,
    };
    let seated = |state: &State| {
        state
            .voice_states
            .values()
            .any(|seat| seat.user_id == wire(user) && seat.channel_id == Some(wire(voice)))
    };
    let query = SearchRequest {
        q: "soundcheck".into(),
        ..Default::default()
    };
    until(&owner, &mut owner_events, |s| {
        s.channels.get(&voice).is_some_and(|c| c.invite_only)
    })
    .await;
    assert!(!member.state().read().channels.contains_key(&text));
    assert!(!member.state().read().channels.contains_key(&voice));
    assert!(member.join_voice(join()).await.is_err());
    assert!(member.room_access(text).await.is_err());
    assert!(
        member
            .set_room_invitation(invitation(text, true))
            .await
            .is_err()
    );
    let _ = creator
        .send_message(post(text, "soundcheck notes"))
        .await
        .unwrap();
    assert!(member.load_older(text, None).await.is_err());
    assert!(member.search_messages(&query).await.unwrap().is_empty());
    creator
        .set_room_invitation(invitation(text, true))
        .await
        .unwrap();
    until(&member, &mut member_events, |s| {
        s.channels
            .get(&text)
            .is_some_and(|c| c.invite_only && !c.can_manage_room)
    })
    .await;
    assert!(!member.state().read().channels.contains_key(&voice));
    assert_eq!(member.search_messages(&query).await.unwrap().len(), 1);
    // Admission preserves role overrides for actions inside a visible room.
    let send_rule = |deny| v1::SetChannelOverride {
        expected: None,
        channel_id: wire(text),
        role_id: wire(db::EVERYONE_ROLE_ID),
        allow: 0,
        deny,
    };
    creator
        .set_channel_override(send_rule(Permissions::SEND_MESSAGES.bits()))
        .await
        .unwrap();
    assert!(member.send_message(post(text, "read only")).await.is_err());
    owner.set_channel_override(send_rule(0)).await.unwrap();
    let _ = member.send_message(post(text, "I'm here")).await.unwrap();
    assert!(outsider.search_messages(&query).await.unwrap().is_empty());
    owner
        .set_room_invitation(invitation(voice, true))
        .await
        .unwrap();
    until(&member, &mut member_events, |s| {
        s.channels.contains_key(&voice)
    })
    .await;
    let access = creator.room_access(voice).await.unwrap();
    assert_eq!(access.invited, [user.to_string()]);
    assert!(
        access
            .administrators
            .contains(&own_id(&creator).to_string())
    );
    assert!(access.administrators.contains(&own_id(&owner).to_string()));
    assert!(!seated(&owner.state().read()));
    member.join_voice(join()).await.unwrap();
    until(&owner, &mut owner_events, seated).await;
    let track = member
        .start_stream(v1::StartStream {
            kind: v1::TrackKind::Screen.into(),
            codec: Some(v1::Codec {
                name: "avc1.64001f".into(),
                ..Default::default()
            }),
            ..Default::default()
        })
        .await
        .unwrap();
    until(&owner, &mut owner_events, |s| s.tracks.contains_key(&track)).await;
    assert!(!outsider.state().read().tracks.contains_key(&track));
    assert!(
        outsider
            .subscribe_track(v1::SubscribeTrack {
                track_id: track,
                renditions: false,
                ..Default::default()
            })
            .await
            .is_err()
    );
    creator
        .set_room_invitation(invitation(text, false))
        .await
        .unwrap();
    until(&member, &mut member_events, |s| {
        !s.channels.contains_key(&text) && !s.messages.contains_key(&text)
    })
    .await;
    assert!(
        member
            .send_message(post(text, "after removal"))
            .await
            .is_err()
    );
    assert!(member.load_older(text, None).await.is_err());
    assert!(member.search_messages(&query).await.unwrap().is_empty());
    assert!(seated(&owner.state().read()));
    creator
        .set_room_invitation(invitation(voice, false))
        .await
        .unwrap();
    until(&member, &mut member_events, |s| {
        !s.channels.contains_key(&voice)
    })
    .await;
    until(&owner, &mut owner_events, |s| !seated(s)).await;
    assert!(member.join_voice(join()).await.is_err());
    // A separately appointed room admin can manage this room after restart.
    owner
        .set_channel_admin(v1::SetChannelAdmin {
            channel_id: wire(text),
            user_id: wire(own_id(&outsider)),
            appointed: true,
        })
        .await
        .unwrap();
    world.restart().await;
    let reconnect = |name: &str| {
        Client::connect(
            world.address.clone(),
            common::credentials(&world.address, name, ""),
            world.pins.clone(),
        )
    };
    let returning = reconnect("owen").await.unwrap();
    assert!(!returning.state().read().channels.contains_key(&voice));
    assert!(!returning.state().read().channels.contains_key(&text));
    let appointed = reconnect("observer").await.unwrap();
    assert!(appointed.state().read().channels[&text].can_manage_room);
    assert!(!appointed.state().read().channels.contains_key(&voice));
    appointed
        .set_room_invitation(invitation(text, true))
        .await
        .unwrap();
    let mut returning_events = returning.subscribe();
    until(&returning, &mut returning_events, |s| {
        s.channels.contains_key(&text)
    })
    .await;
    https_task.abort();
}

// A 10 ms quantum contains five left cycles and fifteen right cycles. Compare
// energy at both frequencies so Opus delay and phase do not affect the test.
fn stereo_power(samples: &[f32], channel: usize, cycles: f32) -> f32 {
    let (mut x, mut y) = (0_f32, 0_f32);
    for (i, frame) in samples.as_chunks::<2>().0.iter().enumerate() {
        let phase = std::f32::consts::TAU * cycles * f32::from(u16::try_from(i).unwrap()) / 480.0;
        x += frame[channel] * phase.cos();
        y += frame[channel] * phase.sin();
    }
    x * x + y * y
}

#[tokio::test]
async fn app_audio_stereo_crosses_quic_without_entering_room_voice() {
    let world = World::new().await;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    let room = named(&owner.state().read(), "General", v1::ChannelKind::Voice);
    let mut own_events = owner.subscribe();
    let mut guest_events = guest.subscribe();
    owner
        .join_voice(v1::JoinVoice {
            channel_id: wire(room),
            self_mute: true,
            self_deaf: false,
        })
        .await
        .unwrap();
    let voice = VoiceSession::start(&guest, room, silent()).await.unwrap();
    let track = owner
        .start_stream(v1::StartStream {
            kind: i32::from(v1::TrackKind::Screen),
            codec: Some(v1::Codec {
                name: "avc1.64001f".into(),
                ..Default::default()
            }),
            app_audio: true,
            ..Default::default()
        })
        .await
        .unwrap();
    until(&owner, &mut own_events, |s| s.tracks.contains_key(&track)).await;
    until(&guest, &mut guest_events, |s| s.tracks.contains_key(&track)).await;
    let (mut input, mut sender) = owner.app_audio_sender(track).unwrap();
    assert!(guest.app_audio_sender(track).is_err());
    let subscription = guest.prepare_video(track).unwrap();
    subscription.subscribe().await.unwrap();

    let mut tone = [0.0_f32; 1920];
    for (i, frame) in tone.as_chunks_mut::<2>().0.iter_mut().enumerate() {
        let phase = std::f32::consts::TAU * f32::from(u16::try_from(i).unwrap()) / 96.0;
        frame[0] = 0.35 * phase.sin();
        frame[1] = 0.35 * (phase * 3.0).sin();
    }
    let start = u32::MAX - 959;
    let mut output = [0.0; 960];
    let mut heard = 0;
    let mut tick = tokio::time::interval(Duration::from_millis(10));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    for quantum in 0..60 {
        tick.tick().await;
        if quantum % 2 == 0 {
            let timestamp = start.wrapping_add(480 * quantum);
            assert!(input.push(timestamp, &tone[..1024]));
            assert!(input.push(timestamp.wrapping_add(512), &tone[1024..]));
            assert_eq!(sender.send_pending(timestamp.wrapping_add(960)).unwrap(), 1);
        }
        if let Some(clock) = subscription
            .render_app_audio(std::time::Instant::now(), &mut output)
            .unwrap()
        {
            assert_eq!(clock.timestamp.wrapping_sub(start) % 480, 0);
            if stereo_power(&output, 0, 5.0) > 1000.0
                && stereo_power(&output, 1, 15.0) > 1000.0
                && stereo_power(&output, 0, 15.0) < 100.0
                && stereo_power(&output, 1, 5.0) < 100.0
            {
                heard += 1;
            }
        }
    }
    assert!(heard > 20, "only {heard} stereo quanta");
    assert!(voice.stats().output_rms < 0.001);
    assert!(!voice.speaking_users().contains(&own_id(&owner)));
    // No await. The local gate has to silence queued PCM immediately.
    let pending = voice.set_self_deaf(true);
    assert!(
        subscription
            .render_app_audio(std::time::Instant::now(), &mut output)
            .unwrap()
            .is_none()
    );
    assert!(output.iter().all(|sample| *sample == 0.0));
    pending.await.unwrap();
    voice.set_self_deaf(false).await.unwrap();
    subscription.pause().await.unwrap();
    assert!(
        subscription
            .render_app_audio(std::time::Instant::now(), &mut output)
            .unwrap()
            .is_none()
    );
    assert!(output.iter().all(|sample| *sample == 0.0));
    owner.stop_stream(v1::StopStream {}).await.unwrap();
    until(&owner, &mut own_events, |s| !s.tracks.contains_key(&track)).await;
    assert!(input.push(123, &tone));
    assert_eq!(sender.send_pending(1083).unwrap(), 0);
    voice.leave().await.unwrap();
}

async fn measure_share_levels(
    input: &mut ss_client_core::media::AppAudioInput,
    sender: &mut ss_client_core::media::AppAudioSender,
    timestamp: &mut u32,
    a: &VoiceSession,
    b: &VoiceSession,
) -> (f32, f32) {
    let tone: [f32; 1920] = std::array::from_fn(|i| {
        let phase = std::f32::consts::TAU * f32::from(u16::try_from(i / 2).unwrap()) / 96.;
        0.35 * phase.sin()
    });
    let mut tick = tokio::time::interval(Duration::from_millis(20));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    // Stats are published every 500 ms. Let the jitter buffer prime and
    // wait for a fresh snapshot before sampling the steady signal.
    let mut levels = (0_f32, 0_f32);
    for packet in 0..63 {
        tick.tick().await;
        assert!(input.push(*timestamp, &tone));
        *timestamp = timestamp.wrapping_add(960);
        assert_eq!(sender.send_pending(*timestamp).unwrap(), 1);
        if packet >= 35 {
            levels.0 = levels.0.max(a.stats().output_rms);
            levels.1 = levels.1.max(b.stats().output_rms);
        }
    }
    levels
}

fn check_focus_mix(
    first: &ss_client_core::media::VideoSubscription,
    other: &ss_client_core::media::VideoSubscription,
) {
    let mix = first.share_mix().unwrap();
    let muted = other.share_mix().unwrap();
    let quarter = ss_client_core::media::ShareMix { volume: 25, ..mix };
    // Automatic focus follows the selected picture. Explicit unmute on
    // the first share preserves the mix, even after hiding and restoring it.
    first.focus_share_sound(false);
    other.focus_share_sound(true);
    assert_eq!(first.share_mix(), Some(mix));
    assert_eq!(other.share_mix(), Some(mix));
    other.set_share_mix(quarter).unwrap();
    other.focus_share_sound(false);
    assert_eq!(
        other.share_mix(),
        Some(ss_client_core::media::ShareMix {
            muted: true,
            ..quarter
        })
    );
    other.focus_share_sound(true);
    assert_eq!(other.share_mix(), Some(quarter));
    other.set_share_mix(muted).unwrap();
    other.focus_share_sound(false);
    other.focus_share_sound(true);
    assert_eq!(other.share_mix(), Some(muted));
}

#[tokio::test]
async fn app_audio_uses_one_voice_output_per_viewer_and_preserves_each_mix() {
    let world = World::new().await;
    let owner = world.owner().await;
    let anna = world.named_guest(&owner, "anna").await;
    let ben = world.named_guest(&owner, "ben").await;
    let room = named(&owner.state().read(), "General", v1::ChannelKind::Voice);
    let mut owner_events = owner.subscribe();
    let mut anna_events = anna.subscribe();
    let mut ben_events = ben.subscribe();
    let publisher = VoiceSession::start(&owner, room, silent()).await.unwrap();
    publisher.set_self_mute(true).await.unwrap();
    let a = VoiceSession::start(&anna, room, silent()).await.unwrap();
    let b = VoiceSession::start(&ben, room, silent()).await.unwrap();
    let screen = || v1::StartStream {
        kind: i32::from(v1::TrackKind::Screen),
        codec: Some(v1::Codec {
            name: "avc1.64001f".into(),
            ..Default::default()
        }),
        app_audio: true,
        ..Default::default()
    };
    let track = owner.start_stream(screen()).await.unwrap();
    until(&owner, &mut owner_events, |s| s.tracks.contains_key(&track)).await;
    until(&anna, &mut anna_events, |s| s.tracks.contains_key(&track)).await;
    until(&ben, &mut ben_events, |s| s.tracks.contains_key(&track)).await;

    let first = Arc::new(anna.prepare_video(track).unwrap());
    let second = Arc::new(ben.prepare_video(track).unwrap());
    first.subscribe().await.unwrap();
    second.subscribe().await.unwrap();
    let mix = first.enable_share_sound().unwrap();
    assert_eq!(
        (mix.volume, mix.muted, mix.lower_during_speech),
        (50, false, false)
    );
    assert_eq!(second.enable_share_sound(), Some(mix));
    let mut quarter = mix;
    quarter.volume = 25;
    second.set_share_mix(quarter).unwrap();
    assert_eq!(second.enable_share_sound(), Some(quarter));
    assert_eq!(first.share_mix(), Some(mix));
    assert!(
        first
            .render_app_audio(std::time::Instant::now(), &mut [0.; 960])
            .is_err()
    );
    a.set_user_volume(own_id(&owner), 0).await.unwrap();
    a.set_user_muted(own_id(&owner), true).await.unwrap();
    a.set_self_mute(true).await.unwrap();
    b.set_ptt(true);

    let (mut input, mut sender) = owner.app_audio_sender(track).unwrap();
    let mut timestamp = u32::MAX - 959;
    let mut level =
        async || measure_share_levels(&mut input, &mut sender, &mut timestamp, &a, &b).await;
    let (left, right) = level().await;
    assert!(
        left > 0.08 && (1.7..2.3).contains(&(left / right)),
        "{left} / {right}"
    );
    assert!(first.audio_clock().is_some());
    assert!(!a.speaking_users().contains(&own_id(&owner)));
    b.release_ptt();
    let mut muted = mix;
    muted.muted = true;
    first.set_share_mix(muted).unwrap();
    let (left, right) = level().await;
    assert!(left < 0.001 && right > 0.04);
    assert!(first.audio_clock().is_none());

    first.set_share_mix(mix).unwrap();
    b.set_self_deaf(true).await.unwrap();
    let (left, right) = level().await;
    assert!(left > 0.08 && right < 0.001);
    b.set_self_deaf(false).await.unwrap();
    first.pause().await.unwrap();
    assert!(first.audio_clock().is_none());
    let (left, right) = level().await;
    assert!(left < 0.001 && right > 0.04);
    first.subscribe().await.unwrap();
    assert_eq!(first.share_mix(), Some(mix));
    assert_eq!(second.share_mix(), Some(quarter));

    let next = ben.start_stream(screen()).await.unwrap();
    until(&anna, &mut anna_events, |s| s.tracks.contains_key(&next)).await;
    let other = Arc::new(anna.prepare_video(next).unwrap());
    other.subscribe().await.unwrap();
    assert_eq!(other.enable_share_sound(), Some(muted));
    check_focus_mix(&first, &other);
    drop(first);
    let (left, right) = level().await;
    assert!(left < 0.001 && right > 0.04);
    assert_eq!(other.share_mix(), Some(muted));
    owner.stop_stream(v1::StopStream {}).await.unwrap();
    ben.stop_stream(v1::StopStream {}).await.unwrap();
    a.leave().await.unwrap();
    b.leave().await.unwrap();
    publisher.leave().await.unwrap();
}

#[tokio::test]
async fn app_audio_publisher_pause_discards_queued_sound_and_keeps_two_mixes() {
    let world = World::new().await;
    let owner = world.owner().await;
    let anna = world.named_guest(&owner, "anna").await;
    let ben = world.named_guest(&owner, "ben").await;
    let room = named(&owner.state().read(), "General", v1::ChannelKind::Voice);
    let mut owner_events = owner.subscribe();
    let mut anna_events = anna.subscribe();
    let mut ben_events = ben.subscribe();
    let publisher = VoiceSession::start(&owner, room, silent()).await.unwrap();
    publisher.set_self_mute(true).await.unwrap();
    let a = VoiceSession::start(&anna, room, silent()).await.unwrap();
    let b = VoiceSession::start(&ben, room, silent()).await.unwrap();
    let screen = || v1::StartStream {
        kind: i32::from(v1::TrackKind::Screen),
        codec: Some(v1::Codec {
            name: "avc1.64001f".into(),
            ..Default::default()
        }),
        app_audio: true,
        ..Default::default()
    };
    let track = owner.start_stream(screen()).await.unwrap();
    until(&owner, &mut owner_events, |s| s.tracks.contains_key(&track)).await;
    until(&anna, &mut anna_events, |s| s.tracks.contains_key(&track)).await;
    until(&ben, &mut ben_events, |s| s.tracks.contains_key(&track)).await;

    let first = Arc::new(anna.prepare_video(track).unwrap());
    let second = Arc::new(ben.prepare_video(track).unwrap());
    first.subscribe().await.unwrap();
    second.subscribe().await.unwrap();
    let mix = first.enable_share_sound().unwrap();
    assert_eq!(
        (mix.volume, mix.muted, mix.lower_during_speech),
        (50, false, false)
    );
    assert_eq!(second.enable_share_sound(), Some(mix));
    let mut quarter = mix;
    quarter.volume = 25;
    second.set_share_mix(quarter).unwrap();
    assert_eq!(second.enable_share_sound(), Some(quarter));
    assert_eq!(first.share_mix(), Some(mix));

    let (mut input, mut old) = owner.app_audio_sender(track).unwrap();
    let mut time = 0;
    let (left, right) = measure_share_levels(&mut input, &mut old, &mut time, &a, &b).await;
    assert!(left > 0.08 && right > 0.04);
    owner
        .pause_stream(v1::PauseStream { track_id: track })
        .await
        .unwrap();
    until(&owner, &mut owner_events, |s| {
        s.tracks[&track].media_id == 0
    })
    .await;
    until(&anna, &mut anna_events, |s| s.tracks[&track].media_id == 0).await;
    until(&ben, &mut ben_events, |s| s.tracks[&track].media_id == 0).await;
    assert!(first.audio_clock().is_none() && second.audio_clock().is_none());
    assert!(owner.app_audio_sender(track).is_err());
    assert!(input.push(time, &[0.4; 1920]));
    assert_eq!(old.send_pending(time + 960).unwrap(), 0);
    tokio::time::sleep(Duration::from_millis(1100)).await;
    assert!(a.stats().output_rms < 0.001 && b.stats().output_rms < 0.001);
    let resumed = owner
        .start_stream(v1::StartStream {
            update_track_id: track,
            resume: true,
            ..screen()
        })
        .await
        .unwrap();
    assert_eq!(resumed, track);
    until(&owner, &mut owner_events, |s| {
        s.tracks[&track].media_id != 0
    })
    .await;
    until(&anna, &mut anna_events, |s| s.tracks[&track].media_id != 0).await;
    until(&ben, &mut ben_events, |s| s.tracks[&track].media_id != 0).await;
    assert!(input.push(time + 960, &[0.4; 1920]));
    assert_eq!(old.send_pending(time + 1920).unwrap(), 0);
    let (mut input, mut new) = owner.app_audio_sender(track).unwrap();
    let (left, right) = measure_share_levels(&mut input, &mut new, &mut time, &a, &b).await;
    assert!(
        left > 0.08 && (1.7..2.3).contains(&(left / right)),
        "{left} / {right}"
    );
    assert_eq!(first.share_mix(), Some(mix));
    assert_eq!(second.share_mix(), Some(quarter));
    owner.stop_stream(v1::StopStream {}).await.unwrap();
    a.leave().await.unwrap();
    b.leave().await.unwrap();
    publisher.leave().await.unwrap();
}

#[tokio::test]
async fn text_stats_count_real_messages_replies_and_reactions() {
    use ss_client_core::stats::TextRoomKind;
    let mut world = World::new().await;
    let (port, task) = https(&world, false).await;
    world.address.https_port = port;
    let owner = world.owner().await;
    let guest = world.guest(&owner).await;
    let general = named(&owner.state().read(), "general", v1::ChannelKind::Text);
    let asked = owner.send_message(post(general, "see you at 8?")).await;
    let asked = asked.unwrap();
    let mut answer = post(general, "yes https://example.org");
    answer.reply_to = Some(wire(asked));
    let answer = guest.send_message(answer).await.unwrap();
    let dm = owner
        .create_dm(v1::CreateDm {
            user_ids: vec![wire(own_id(&guest))],
        })
        .await
        .unwrap();
    let dm = id_from_bytes(&dm.id).unwrap();
    let _ = owner.send_message(post(dm, "psst")).await.unwrap();
    let thumbs = v1::ReactionEmoji {
        kind: Some(v1::reaction_emoji::Kind::Unicode("👍".into())),
    };
    owner
        .add_reaction(v1::AddReaction {
            message_id: wire(answer),
            emoji: Some(thumbs),
        })
        .await
        .unwrap();
    let now = i64::try_from(answer.timestamp_ms()).unwrap();
    let day = 24 * 60 * 60 * 1000;
    let time = now - day..now + day;
    let mine = owner.text_stats(time.clone()).await.unwrap().unwrap();
    let total = |room: &Id| {
        let quarters = mine.rooms[room].quarters.values();
        quarters.fold([0; 6], |sum, counts| {
            std::array::from_fn(|i| sum[i] + counts[i])
        })
    };
    assert_eq!(total(&general), [1, 4, 0, 0, 0, 0]);
    assert_eq!(mine.rooms[&general].kind, TextRoomKind::Channel);
    assert_eq!(total(&dm), [1, 1, 0, 0, 0, 0]);
    assert_eq!(mine.rooms[&dm].kind, TextRoomKind::Direct);
    assert_eq!(mine.rooms[&dm].person, Some(own_id(&guest)));
    assert_eq!(mine.replied_by, [(own_id(&guest), 1)].into());
    assert_eq!(mine.given.emoji["👍"].count, 1);
    assert_eq!(mine.given.people, [(own_id(&guest), 1)].into());

    // Every member only gets their own.
    let theirs = guest.text_stats(time).await.unwrap().unwrap();
    assert_eq!(theirs.rooms.keys().collect::<Vec<_>>(), [&general]);
    assert_eq!(theirs.replied_to, [(own_id(&owner), 1)].into());
    assert_eq!(theirs.received.people, [(own_id(&owner), 1)].into());
    assert_eq!((theirs.top[0].id, theirs.top[0].reactions), (answer, 1));
    assert!(owner.text_stats(0..33 * day).await.is_err());
    task.abort();
}

#[path = "client_core/accounts.rs"]
mod accounts;
