use super::{Client, Credentials, World, sign_in_profile, v1};
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use ss_client_core::{
    profile::ProfileCredentials,
    profile_sync::{RelayKey, STATS_FULL},
    stats::{Month, PartId},
    storage::Storage,
};
use ss_server::{
    config::Config,
    http::{hardening, info},
    tls,
};
use tokio::task::JoinHandle;
use tower::ServiceExt;

async fn start_https(world: &mut World) -> JoinHandle<()> {
    let identity = tls::prepare(&Config::default(), world.dir.path())
        .await
        .unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    world.address.https_port = listener.local_addr().unwrap().port();
    let router = world.server.public_routes().merge(info::router(
        world.pool.clone(),
        identity.fingerprint_slot(),
    ));
    tokio::spawn(hardening::serve_tls(
        listener,
        router,
        identity.https_config(),
        std::future::pending(),
    ))
}

async fn advertised(world: &World) -> bool {
    use ss_net::pins::PinStore;
    let trust = world
        .pins
        .policy(&world.address.id().unwrap())
        .unwrap()
        .unwrap();
    let http = reqwest::Client::builder()
        .use_preconfigured_tls(ss_net::client::tls_config(trust).unwrap())
        .no_proxy()
        .build()
        .unwrap();
    let json = http
        .get(format!(
            "https://127.0.0.1:{}/api/v1/server",
            world.address.https_port
        ))
        .send()
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    let meta: serde_json::Value = serde_json::from_slice(&json).unwrap();
    meta["capabilities"]
        .as_array()
        .unwrap()
        .iter()
        .any(|value| value == "profileSync")
}

#[tokio::test]
async fn a_recovered_device_can_read_the_original_members_relay_copy() {
    let mut world = World::new().await;
    let https = start_https(&mut world).await;
    let original = super::sign_in_profile(&world, 2, &world.invite)
        .await
        .unwrap();
    let member = super::own_id(&original);
    let keys = super::backup_keys(&world, 2);
    let mut settings = original.server_settings().await.unwrap().settings;
    settings.profile_sync = true;
    original.save_server_settings(&settings).await.unwrap();
    let relay = RelayKey::new(&[1; 32], world.address.id().unwrap()).unwrap();
    let portable = serde_json::to_vec(&serde_json::json!({
        "name": "Jules",
        "memberships": [{
            "name": "Friday Games", "host": world.address.host, "port": world.address.port,
            "httpsPort": world.address.https_port, "username": "profile_owner",
            "userId": member.to_string(), "trust": original.verified_trust().unwrap()
        }]
    }))
    .unwrap();
    original
        .write_relay_copy(&relay, None, relay.seal(&portable).unwrap())
        .await
        .unwrap();
    let grant = keys.recovery_grant(member, 0);
    original.close().await;
    https.abort();
    let _ = https.await;

    world.restart().await;
    let https = start_https(&mut world).await;
    let new_device = super::recover_profile(&world, 3, member, grant)
        .await
        .unwrap();
    assert_eq!(super::own_id(&new_device), member);
    let mut copy = new_device.relay_copy(&relay).await.unwrap().unwrap();
    assert_eq!(relay.open(&mut copy.ciphertext).unwrap(), portable);
    new_device.close().await;
    https.abort();
}

async fn incomplete_upload_keeps_existing_copy(
    world: &World,
    owner: &Client,
    key: &RelayKey,
    copy: &[u8],
) {
    let id = world.address.id().unwrap();
    let token = world.storage.session(&id).unwrap().unwrap();
    let app = world.server.public_routes();
    let route = "/api/v1/profile-sync/copy";
    let unauth = app
        .clone()
        .oneshot(Request::get(route).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);
    let over = app
        .clone()
        .oneshot(
            Request::put(route)
                .header("Authorization", format!("Bearer {token}"))
                .body(Body::from(vec![1; 512 * 1024 + 1]))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(over.status(), StatusCode::PAYLOAD_TOO_LARGE);
    let interrupted = Body::from_stream(futures::stream::iter([
        Ok(axum::body::Bytes::from_static(&[1; 64])),
        Err(std::io::Error::other("client disconnected")),
    ]));
    let partial = app
        .oneshot(
            Request::put(route)
                .header("Authorization", format!("Bearer {token}"))
                .body(interrupted)
                .unwrap(),
        )
        .await
        .unwrap();
    assert!(!partial.status().is_success());
    assert_eq!(
        owner.relay_copy(key).await.unwrap().unwrap().ciphertext,
        copy
    );
}

#[tokio::test]
async fn encrypted_copy_is_member_private_atomic_and_survives_restart() {
    let mut world = World::new().await;
    let http = start_https(&mut world).await;
    let id = world.address.id().unwrap();
    let key = RelayKey::new(&[1; 32], id.clone()).unwrap();
    let owner = sign_in_profile(&world, 2, &world.invite).await.unwrap();
    let mut fields = owner.server_settings().await.unwrap().settings;
    assert!(!fields.profile_sync);
    assert!(!advertised(&world).await);
    assert!(!owner.relay_eligible(&key).await.unwrap());
    fields.profile_sync = true;
    let saved = owner.save_server_settings(&fields).await.unwrap();
    assert!(!saved.settings.public_icon);
    assert!(advertised(&world).await);
    assert!(owner.relay_eligible(&key).await.unwrap());
    let copy = key.seal(b"member's private community").unwrap();
    owner
        .write_relay_copy(&key, None, copy.clone())
        .await
        .unwrap();
    // Simulate losing the acknowledgement. The retry succeeds without replacing the copy.
    owner
        .write_relay_copy(&key, None, copy.clone())
        .await
        .unwrap();
    assert!(
        owner
            .write_relay_copy(&key, None, key.seal(b"stale").unwrap())
            .await
            .is_err()
    );
    assert_eq!(
        owner.relay_copy(&key).await.unwrap().unwrap().ciphertext,
        copy
    );
    let outsider = world.guest(&owner).await;
    assert!(!outsider.relay_eligible(&key).await.unwrap());
    assert!(outsider.relay_copy(&key).await.is_err());
    let invite = owner
        .create_invite(v1::CreateInvite::default())
        .await
        .unwrap();
    let other = Client::connect(
        world.address.clone(),
        Credentials::Profile(Box::new(
            ProfileCredentials::new(&[9; 32], &[8; 32], &id, "second_member".into(), invite.code)
                .unwrap(),
        )),
        world.pins.clone(),
    )
    .await
    .unwrap();
    let other_key = RelayKey::new(&[9; 32], id.clone()).unwrap();
    assert!(other.relay_eligible(&other_key).await.unwrap());
    assert!(!other.relay_eligible(&key).await.unwrap());
    assert!(other.relay_copy(&other_key).await.unwrap().is_none());
    assert!(
        other
            .write_relay_copy(&key, None, copy.clone())
            .await
            .is_err()
    );
    // Upgraded operator UI cannot be used by members to enable/disable hosting.
    assert!(other.save_server_settings(&saved.settings).await.is_err());
    incomplete_upload_keeps_existing_copy(&world, &owner, &key, &copy).await;
    owner.close().await;
    outsider.close().await;
    other.close().await;
    http.abort();
    world.restart().await;
    let http = start_https(&mut world).await;
    let owner = sign_in_profile(&world, 2, "").await.unwrap();
    let mut stored = owner.relay_copy(&key).await.unwrap().unwrap();
    assert_eq!(
        key.open(&mut stored.ciphertext).unwrap(),
        b"member's private community"
    );
    owner
        .write_relay_copy(&key, Some(&stored.etag), key.seal(b"new revision").unwrap())
        .await
        .unwrap();
    assert!(
        owner
            .write_relay_copy(&key, Some(&stored.etag), copy)
            .await
            .is_err()
    );
    let mut fields = owner.server_settings().await.unwrap().settings;
    fields.profile_sync = false;
    owner.save_server_settings(&fields).await.unwrap();
    assert!(!advertised(&world).await);
    assert!(owner.relay_copy(&key).await.is_err());
    assert!(
        owner
            .write_relay_copy(&key, None, key.seal(b"forbidden").unwrap())
            .await
            .is_err()
    );
    http.abort();
}

#[tokio::test]
async fn a_removed_device_cannot_replace_the_copy_its_paired_device_keeps_syncing() {
    let mut world = World::new().await;
    let http = start_https(&mut world).await;
    let key = RelayKey::new(&[1; 32], world.address.id().unwrap()).unwrap();
    let removed = sign_in_profile(&world, 2, &world.invite).await.unwrap();
    let member = super::own_id(&removed);
    let mut fields = removed.server_settings().await.unwrap().settings;
    fields.profile_sync = true;
    removed.save_server_settings(&fields).await.unwrap();
    let copy = key.seal(b"memberships after removing the PC").unwrap();
    removed
        .write_relay_copy(&key, None, copy.clone())
        .await
        .unwrap();
    let pc = super::auth::list_profile_devices(&world.pool, "profile_owner")
        .await
        .unwrap()
        .remove(0)
        .id;
    let grant = super::backup_keys(&world, 2).recovery_grant(member, 0);
    let kept = super::recover_profile(&world, 3, member, grant)
        .await
        .unwrap();
    let etag = kept.relay_copy(&key).await.unwrap().unwrap().etag;
    super::auth::revoke_profile_device(&world.pool, "profile_owner", pc)
        .await
        .unwrap();

    // The removed device's queued update is refused, even with a current revision.
    for previous in [None, Some(etag.as_str())] {
        assert!(
            removed
                .write_relay_copy(&key, previous, key.seal(b"stale").unwrap())
                .await
                .is_err()
        );
    }
    assert!(removed.relay_copy(&key).await.is_err());
    assert!(
        removed
            .relay_access()
            .unwrap()
            .delete_copy(&key, &etag)
            .await
            .is_err()
    );
    let current = kept.relay_copy(&key).await.unwrap().unwrap();
    assert_eq!(current.ciphertext, copy);
    kept.write_relay_copy(&key, Some(&current.etag), key.seal(b"next").unwrap())
        .await
        .unwrap();
    let access = kept.relay_access().unwrap();
    assert!(access.delete_copy(&key, &current.etag).await.is_err());
    assert!(access.delete_copy(&key, "*").await.is_err());
    let fresh = access.read(&key).await.unwrap().unwrap();
    access.delete_copy(&key, &fresh.etag).await.unwrap();
    assert!(access.read(&key).await.unwrap().is_none());
    removed.close().await;
    kept.close().await;
    http.abort();
}

fn part(month: &str) -> PartId {
    PartId::new(&"ab".repeat(32), month).unwrap()
}

#[tokio::test]
async fn stats_are_member_private_and_go_with_the_copy() {
    let mut world = World::new().await;
    let http = start_https(&mut world).await;
    let id = world.address.id().unwrap();
    let key = RelayKey::new(&[1; 32], id.clone()).unwrap();
    let owner = sign_in_profile(&world, 2, &world.invite).await.unwrap();
    let mut fields = owner.server_settings().await.unwrap().settings;
    fields.profile_sync = true;
    owner.save_server_settings(&fields).await.unwrap();
    let access = owner.relay_access().unwrap();
    let january = part("2027-01");
    let name = key.part_name(&january);
    let sealed = || key.seal_part(&january, &Month::default()).unwrap();
    // Stats are only kept next to a profile copy.
    assert!(
        access
            .write_part(&key, &name, None, sealed())
            .await
            .is_err()
    );
    let copy = key.seal(b"profile").unwrap();
    owner.write_relay_copy(&key, None, copy).await.unwrap();
    let first = access
        .write_part(&key, &name, None, sealed())
        .await
        .unwrap();
    let list = access.stats_parts(&key).await.unwrap();
    assert_eq!(
        (&list[0].name, &list[0].etag, list.len()),
        (&name, &first, 1)
    );
    // Another computer wrote in between.
    let second = access
        .write_part(&key, &name, Some(&first), sealed())
        .await
        .unwrap();
    for stale in [None, Some(first.as_str())] {
        assert!(
            access
                .write_part(&key, &name, stale, sealed())
                .await
                .is_err()
        );
    }
    assert!(access.delete_part(&key, &name, &first).await.is_err());
    let read = access.read_part(&key, &name).await.unwrap().unwrap();
    assert_eq!(read.etag, second);
    assert_eq!(
        key.open_part(&name, read.ciphertext),
        Ok((january.clone(), Month::default()))
    );

    let invite = owner
        .create_invite(v1::CreateInvite::default())
        .await
        .unwrap();
    let other = Client::connect(
        world.address.clone(),
        Credentials::Profile(Box::new(
            ProfileCredentials::new(&[9; 32], &[8; 32], &id, "second_member".into(), invite.code)
                .unwrap(),
        )),
        world.pins.clone(),
    )
    .await
    .unwrap();
    let theirs = RelayKey::new(&[9; 32], id).unwrap();
    let reach = other.relay_access().unwrap();
    assert_eq!(reach.stats_parts(&theirs).await.unwrap(), []);
    assert!(reach.read_part(&theirs, &name).await.unwrap().is_none());
    assert!(reach.stats_parts(&key).await.is_err());
    // Deleting nothing succeeds and changes nothing for the owner.
    reach.delete_part(&theirs, &name, &second).await.unwrap();
    assert_eq!(access.stats_parts(&key).await.unwrap().len(), 1);

    let saved = owner.relay_copy(&key).await.unwrap().unwrap();
    access.delete_copy(&key, &saved.etag).await.unwrap();
    assert_eq!(access.stats_parts(&key).await.unwrap(), []);
    owner.close().await;
    other.close().await;
    http.abort();
}

#[tokio::test]
async fn stats_have_a_limit_for_each_member() {
    let mut world = World::new().await;
    let http = start_https(&mut world).await;
    let key = RelayKey::new(&[1; 32], world.address.id().unwrap()).unwrap();
    let owner = sign_in_profile(&world, 2, &world.invite).await.unwrap();
    let mut fields = owner.server_settings().await.unwrap().settings;
    fields.profile_sync = true;
    owner.save_server_settings(&fields).await.unwrap();
    let copy = key.seal(b"profile").unwrap();
    owner.write_relay_copy(&key, None, copy).await.unwrap();
    let access = owner.relay_access().unwrap();
    let names: Vec<_> = (0..17)
        .map(|i| key.part_name(&part(&format!("20{i:02}-01"))))
        .collect();
    let full = vec![1; 512 * 1024];
    let mut etag = String::new();
    for name in &names[..16] {
        etag = access
            .write_part(&key, name, None, full.clone())
            .await
            .unwrap();
    }
    let small = vec![1; 4096];
    let refused = access
        .write_part(&key, &names[16], None, small.clone())
        .await
        .unwrap_err();
    assert!(refused.to_string().contains(STATS_FULL), "{refused}");
    // A part that is already there can still change.
    access
        .write_part(&key, &names[15], Some(&etag), small.clone())
        .await
        .unwrap();
    access
        .write_part(&key, &names[16], None, small)
        .await
        .unwrap();
    for invalid in [vec![1; 4095], vec![2; 4096]] {
        assert!(
            access
                .write_part(&key, &names[16], None, invalid)
                .await
                .is_err()
        );
    }
    owner.close().await;
    http.abort();
}
