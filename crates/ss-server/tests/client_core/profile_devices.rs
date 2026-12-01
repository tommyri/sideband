use super::{
    World, assert_profile_refused, backup_keys, https, own_id, recover_profile, sign_in_profile,
    until, v1,
};
use ss_client_core::ConnectionState;

#[tokio::test]
async fn a_linked_computer_removes_the_lost_mac_and_its_connection_ends_at_once() {
    let mut world = World::new().await;
    let (port, listener) = https(&world, false).await;
    world.address.https_port = port;
    let mac = sign_in_profile(&world, 2, &world.invite).await.unwrap();
    let user = own_id(&mac);
    let pc = recover_profile(
        &world,
        3,
        user,
        backup_keys(&world, 2).recovery_grant(user, 0),
    )
    .await
    .unwrap();
    assert!(
        pc.state()
            .read()
            .server
            .as_ref()
            .unwrap()
            .features
            .iter()
            .any(|f| f == "profileDevices")
    );

    let listed = pc.profile_devices().await.unwrap();
    assert_eq!(listed.len(), 2);
    assert_eq!(listed.iter().filter(|d| d.current).count(), 1);
    let own: [u8; 32] = listed.iter().find(|d| d.current).unwrap().key[..]
        .try_into()
        .unwrap();
    let lost: [u8; 32] = mac
        .profile_devices()
        .await
        .unwrap()
        .iter()
        .find(|d| d.current)
        .unwrap()
        .key[..]
        .try_into()
        .unwrap();
    assert_ne!(own, lost);
    assert!(listed.iter().all(|d| d.enrolled_at > 0));
    assert!(
        pc.remove_profile_device(Some(&own)).await.is_err(),
        "not this computer"
    );

    let mut events = mac.subscribe();
    assert_eq!(pc.remove_profile_device(Some(&lost)).await.unwrap(), 1);
    until(&mac, &mut events, |s| {
        !matches!(s.connection, ConnectionState::Connected)
    })
    .await;
    assert!(mac.profile_devices().await.is_err());
    assert_eq!(pc.profile_devices().await.unwrap().len(), 1);
    // A lost reply is safe to retry. It cancels no further grants.
    assert_eq!(pc.remove_profile_device(Some(&lost)).await.unwrap(), 1);
    // A key this membership never enrolled isn't recorded, but every grant
    // the lost computer could have read for this server is cancelled.
    assert_eq!(pc.remove_profile_device(Some(&[7; 32])).await.unwrap(), 2);
    // Without a key, a removal also cancels the outstanding grants.
    assert_eq!(pc.remove_profile_device(None).await.unwrap(), 3);
    assert_profile_refused(
        recover_profile(
            &world,
            2,
            user,
            backup_keys(&world, 3).recovery_grant(user, 2),
        )
        .await,
        v1::ErrorCode::Unauthenticated,
    );
    // Another member sees and manages only their own membership's devices.
    let guest = world.guest(&pc).await;
    let theirs = guest.profile_devices().await.unwrap();
    assert_eq!(theirs.len(), 1);
    assert!(theirs.iter().all(|d| d.current && d.key[..] != own[..]));
    guest.remove_profile_device(Some(&own)).await.unwrap();
    assert_eq!(pc.profile_devices().await.unwrap().len(), 1);
    guest.close().await;
    pc.close().await;
    mac.close().await;
    listener.abort();
}
