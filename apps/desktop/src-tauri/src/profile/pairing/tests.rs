use super::*;
use crate::profile::{self, Vault, tests::MemoryVault};
use zeroize::Zeroizing;

#[test]
fn only_the_reviewed_transcript_and_requester_can_open_the_transfer() {
    let owner = Invitation::new(false).unwrap();
    let guest = Invitation::parse(&owner.code().to_ascii_lowercase()).unwrap();
    let slot = owner.slot("relay|443|public");
    assert_ne!(slot, owner.slot("relay|8443|public"));
    let a = Exchange::new().unwrap();
    let b = Exchange::new().unwrap();
    let offer = owner.offer(&slot, a.public);
    let claim = guest.claim(&slot, b.public, &[1; 32], "Windows PC".into());
    let replaced = Exchange::new().unwrap();
    let other = guest.claim(&slot, replaced.public, &[2; 32], "Windows PC".into());
    for altered in [
        Claim {
            name: "Different PC".into(),
            ..claim.clone()
        },
        Claim {
            reader: [0; 32],
            ..claim.clone()
        },
        Claim {
            key: other.key,
            ..claim.clone()
        },
    ] {
        assert!(owner.verify(&slot, &offer, &altered).is_err());
    }
    assert!(
        guest
            .verify(
                &slot,
                &Offer {
                    key: other.key,
                    ..offer.clone()
                },
                &claim
            )
            .is_err()
    );
    let send = a.finish(&owner, &slot, &offer, &claim, claim.key).unwrap();
    let receive = b.finish(&guest, &slot, &offer, &claim, offer.key).unwrap();
    let wrong = replaced
        .finish(&guest, &slot, &offer, &other, offer.key)
        .unwrap();
    assert_eq!(send.phrase, receive.phrase);
    let source = tempfile::tempdir().unwrap();
    let dest = tempfile::tempdir().unwrap();
    let old = source.path().join("profile.json");
    let new = dest.path().join("profile.json");
    let vault = MemoryVault::default();
    profile::create(&old, "Sam", &vault).unwrap();
    let bytes = backup::transfer(&old, &vault).unwrap();
    let encrypted = send.seal(bytes).unwrap();
    assert!(wrong.open(&encrypted).is_err());
    assert!(receive.open(&(encrypted.clone() + "x")).is_err());
    let mut clear = receive.open(&encrypted).unwrap();
    assert_eq!(
        backup::install_transfer(&new, &clear, &vault).unwrap(),
        "Sam"
    );
    assert!(backup::install_transfer(&new, &clear, &vault).is_err());
    clear.fill(0);
    let secrets = |p| {
        vault
            .read(&record(p).unwrap().unwrap().profile.key_id)
            .unwrap()
    };
    let (first, second) = (secrets(&old), secrets(&new));
    assert_eq!(&first[..32], &second[..32]);
    assert_ne!(&first[32..], &second[32..]);
    assert!(
        send.seal(Zeroizing::new(vec![0; ss_core::pairing::MAX_DELIVERY]))
            .is_err()
    );
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
mod desktop {
    use super::*;
    use ss_client_core::storage::Storage;
    use ss_net::pins::PinStore;
    use tauri::{
        App, Manager,
        test::{MockRuntime, mock_app},
    };

    // Remove both independently generated credential-store items, also on unwind.
    struct Computer {
        app: App<MockRuntime>,
        dir: tempfile::TempDir,
    }
    impl Computer {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let app = mock_app();
            app.manage(AppState::open(dir.path()).unwrap());
            app.manage(Pairings::default());
            Self { app, dir }
        }
        fn state(&self) -> State<'_, AppState> {
            self.app.state()
        }
        async fn action(&self, action: PairAction) -> Result<PairView, ApiError> {
            pair_update(self.state(), self.app.state(), "dialog".into(), action).await
        }
        async fn join(&self, target: &ProbeInput, code: String) -> Result<PairView, ApiError> {
            pair_join(
                self.state(),
                self.app.state(),
                "dialog".into(),
                target.clone(),
                code,
                "Windows PC".into(),
            )
            .await
        }
        async fn invite(&self) -> String {
            let PairView::Invite { code, .. } =
                pair_start(self.state(), self.app.state(), "dialog".into(), None)
                    .await
                    .unwrap()
            else {
                panic!("expected invitation")
            };
            code
        }
        async fn connect(
            &self,
            address: &ProbeInput,
            mode: &str,
            username: &str,
            invite: String,
        ) -> Client {
            let input = crate::types::ConnectInput {
                server_password: None,
                remember_password: None,
                invitation_identity: None,
                profile_id: None,
                remember_revision: None,
                default_revision: None,
                startup: None,
                host: address.host.clone(),
                port: address.port,
                https_port: address.https_port,
                mode: mode.into(),
                username: username.into(),
                invite_code: invite,
            };
            crate::commands::connect_client(&self.state(), input)
                .await
                .unwrap()
                .0
        }
    }
    impl Drop for Computer {
        fn drop(&mut self) {
            if let Ok(Some(rec)) = record(&self.dir.path().join("profile.json")) {
                // Drop can run on the test's only async worker. Keep blocking
                // keyring I/O off that worker, including during unwinding.
                let _ =
                    std::thread::spawn(move || vault::System.remove(&rec.profile.key_id)).join();
            }
        }
    }
    use crate::profile::loopback_relay::LoopbackRelay as World;

    impl World {
        async fn enroll(&self, mac: &Computer) {
            let state = mac.state();
            profile::create_local_profile(mac.state(), "Sam".into())
                .await
                .unwrap();
            let probe = onboarding::probe(self.target.clone(), state.pins.clone())
                .await
                .unwrap();
            let id = self.address.id().unwrap();
            state
                .pins
                .set(&id, Fingerprint::try_from(probe.fingerprint).unwrap())
                .unwrap();
            let client = mac
                .connect(&self.target, "profile", "sam", self.invite.clone())
                .await;
            let mut settings = client.server_settings().await.unwrap().settings;
            settings.profile_sync = true;
            client.save_server_settings(&settings).await.unwrap();
            state.clients().insert(client).unwrap();
            relay::choose_sync_server(mac.state(), id.as_str().into(), None, false)
                .await
                .unwrap();
        }
    }
    fn assert_separate_sessions(
        mac: &Computer,
        pc: &Computer,
        id: &ss_net::pins::ServerId,
        member: &ss_client_core::v1::User,
    ) {
        let user = ss_core::Id::from_bytes(member.id.as_ref().try_into().unwrap()).to_string();
        let pc_token = pc
            .state()
            .storage
            .profile_session(
                id,
                &record(&pc.state().profile_path)
                    .unwrap()
                    .unwrap()
                    .profile
                    .key_id,
                &user,
            )
            .unwrap();
        let mac_token = mac
            .state()
            .storage
            .profile_session(
                id,
                &record(&mac.state().profile_path)
                    .unwrap()
                    .unwrap()
                    .profile
                    .key_id,
                &user,
            )
            .unwrap();
        assert_ne!(pc_token, mac_token);
        assert!(pc.state().storage.session(id).unwrap().is_none());
    }
    #[tokio::test]
    #[ignore = "uses temporary entries in the real OS credential store and a loopback relay"]
    async fn two_desktop_installations_pair_and_enroll_as_the_same_server_member() {
        let world = World::new().await;
        let mac = Computer::new();
        let pc = Computer::new();
        world.enroll(&mac).await;
        let stale = mac.invite().await;
        let denied = mac.invite().await;
        assert!(pc.join(&world.target, stale).await.is_err());
        pc.join(&world.target, denied.clone()).await.unwrap();
        assert!(matches!(
            mac.action(PairAction::Check).await.unwrap(),
            PairView::Review { .. }
        ));
        mac.action(PairAction::Cancel).await.unwrap();
        assert!(pc.action(PairAction::Check).await.is_err());
        assert!(pc.join(&world.target, denied).await.is_err());
        assert!(!pc.state().profile_path.exists());
        pc.join(&world.target, mac.invite().await).await.unwrap();
        pc.action(PairAction::Cancel).await.unwrap();
        assert!(mac.action(PairAction::Check).await.is_err());
        let code = mac.invite().await;
        let PairView::Compare { phrase, .. } = pc.join(&world.target, code.clone()).await.unwrap()
        else {
            panic!("missing phrase")
        };
        assert!(matches!(
            pc.action(PairAction::Check).await.unwrap(),
            PairView::Waiting
        ));
        assert!(mac.action(PairAction::Approve).await.is_err());
        let PairView::Review {
            phrase: other,
            device,
            memberships,
        } = mac.action(PairAction::Check).await.unwrap()
        else {
            panic!("missing review")
        };
        assert_eq!(
            (phrase, device.as_str(), memberships),
            (other, "Windows PC", 1)
        );
        assert!(!pc.state().profile_path.exists());
        mac.action(PairAction::Approve).await.unwrap();
        assert!(matches!(
            pc.action(PairAction::Check).await.unwrap(),
            PairView::Ready
        ));
        assert!(
            matches!(pc.action(PairAction::Install).await.unwrap(),PairView::Linked{name} if name=="Sam")
        );
        assert!(Computer::new().join(&world.target, code).await.is_err());
        let id = world.address.id().unwrap();
        assert!(pc.state().storage.session(&id).unwrap().is_none());
        let snapshot = crate::commands::get_snapshot(pc.state()).await.unwrap();
        let [saved] = &snapshot.servers[..] else {
            panic!("expected the linked membership on the new computer");
        };
        assert!(matches!(
            saved.status,
            crate::types::ConnectionStatus::Disconnected
        ));
        assert_eq!(saved.profile_username.as_deref(), Some("sam"));
        assert_eq!(saved.port, world.target.port);
        assert_eq!(saved.https_port, world.target.https_port);
        let address = ProbeInput {
            host: saved.host.clone(),
            port: saved.port,
            https_port: saved.https_port,
        };
        let new = pc
            .connect(&address, "linkedProfile", "", String::new())
            .await;
        let old = mac.state().client(&id).unwrap();
        let member = |c: &Client| c.state().read().own_user.clone().unwrap();
        assert_eq!(member(&new).id, member(&old).id);
        new.server_settings().await.unwrap(); // Both sessions retain manager access.
        assert_separate_sessions(&mac, &pc, &id, &member(&new));
        pc.state().clients().insert(new).unwrap();
        let view = crate::voice::get_server_view(pc.state(), saved.id.clone())
            .await
            .unwrap();
        assert!(view.channels.iter().any(|channel| channel.kind
            == ss_client_core::v1::ChannelKind::Text as i32
            && channel.name == "general"));
        assert!(view.channels.iter().any(|channel| channel.kind
            == ss_client_core::v1::ChannelKind::Voice as i32
            && channel.can_join));
        assert!(view.active_voice.is_none());
        let client = pc.state().clients().remove(&id).unwrap();
        crate::state::close(client).await;
        assert_reopened(&pc, address, &member(&old)).await;
    }

    async fn assert_reopened(
        pc: &Computer,
        address: ProbeInput,
        expected: &ss_client_core::v1::User,
    ) {
        // Reopen from the same on-disk descriptor with a fresh client map
        // and no cached keys. Authentication must keep the linked identity.
        let reopened = AppState::open(pc.dir.path()).unwrap();
        let input = crate::types::ConnectInput {
            server_password: None,
            remember_password: None,
            invitation_identity: None,
            host: address.host,
            port: address.port,
            https_port: address.https_port,
            mode: "linkedProfile".into(),
            username: String::new(),
            invite_code: String::new(),
            profile_id: None,
            remember_revision: None,
            default_revision: None,
            startup: None,
        };
        let (again, _) = crate::commands::connect_client(&reopened, input)
            .await
            .unwrap();
        assert_eq!(
            again.state().read().own_user.as_ref().unwrap().id,
            expected.id
        );
        again.close().await;
    }
}
