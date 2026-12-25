use super::*;
use crate::profile::{catalog::Membership, tests::MemoryVault};
use ss_net::pins::TrustPolicy;

const WORDS: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

fn sample() -> Body {
    let member = Membership {
        host: "friends.example".into(),
        port: 443,
        https_port: 8443,
        name: "Friday Games".into(),
        username: "sam".into(),
        user_id: Id::from_bytes([1; 16]).to_string(),
        trust: TrustPolicy::PinnedCertificate {
            fingerprint: "ab".repeat(32).try_into().unwrap(),
        },
    };
    let server = member.server_id().unwrap();
    let proof = ProfileCredentials::new(&[7; 32], &[9; 32], &server, String::new(), String::new())
        .unwrap()
        .recovery_grant(member.user_id.parse().unwrap(), 0);
    Body {
        profile: PortableProfile {
            preferences: std::collections::BTreeMap::new(),
            names: std::collections::BTreeMap::new(),
            photo: None,
            photo_revision: None,
            name: "Sam".into(),
            memberships: vec![member],
            roster: std::collections::BTreeMap::new(),
            relays: None,
            devices: std::collections::BTreeMap::new(),
            stats_cleared: None,
        },
        relay: None,
        stats: Vec::new(),
        grants: BTreeMap::from([(
            server.as_str().to_owned(),
            Grant {
                source: proof.source.to_vec(),
                authorization: proof.authorization.to_vec(),
                generation: 0,
            },
        )]),
    }
}

#[test]
fn linux_v3_backup_restores_the_membership_name_and_recovery_grant() {
    let mut body = sample();
    let server = body.profile.memberships[0].server_id().unwrap();
    let writer = crate::profile::selection::actor("linux-fixture");
    body.profile.names.insert(
        server.as_str().to_owned(),
        serde_json::from_value(serde_json::json!({
            "clock": { (writer.clone()): 1 },
            "live": { (writer): "Friday on Linux" },
        }))
        .unwrap(),
    );
    // Only the synthetic fixture uses fixed entropy and a fixed nonce.
    let (bytes, words) = format::seal_with(&[7; 32], &body, &[0; 16], [5; 12]).unwrap();
    assert_eq!(words, WORDS);
    let reference = include_bytes!("fixtures/linux-v3.sideband-backup");
    assert_eq!(bytes.as_slice(), reference);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("profile.json");
    let vault = MemoryVault::default();
    restore(&path, reference, WORDS, &vault).unwrap();
    let (again, recovery) = export(&path, &vault).unwrap();
    let (_, restored) = format::open(&again, &recovery).unwrap();
    assert_eq!(restored.profile, body.profile);
    assert_eq!(restored.grants, body.grants);
}

#[test]
fn v1_backup_interchanges_across_platforms_and_restores_offline() {
    let body = sample();
    let (bytes, words) = format::seal_with(&[7; 32], &body, &[0; 16], [4; 12]).unwrap();
    assert_eq!(words, WORDS);
    // Exported by the production encoder on macOS. Every desktop target
    // reads these exact bytes before unlocking and reinstalling the profile.
    let reference = include_bytes!("fixtures/v1.sideband-backup");
    assert_eq!(bytes.as_slice(), reference);
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("Test.sideband-backup");
    save_new(&file, reference).unwrap();
    assert_eq!(
        save_new(&file, b"replacement").unwrap_err().code,
        "backup_exists"
    );
    let bytes = fs::read(file).unwrap();
    let new = dir.path().join("new/profile.json");
    let vault = MemoryVault::default();
    assert_eq!(restore(&new, &bytes, WORDS, &vault).unwrap(), "Sam");
    assert_eq!(catalog::snapshot(&new).unwrap(), body.profile);
    let record = super::record(&new).unwrap().unwrap();
    let roots = vault.read(&record.profile.key_id).unwrap();
    assert_eq!(&roots[..32], &[7; 32]);
    assert_ne!(&roots[32..], &[9; 32]);
    let serialized = fs::read(&new).unwrap();
    assert!(
        String::from_utf8(serialized)
            .unwrap()
            .contains("Friday Games")
    );
    // Before this installation ever reaches the server it can export again.
    let (again, next_words) = export(&new, &vault).unwrap();
    let (root, next) = format::open(&again, &next_words).unwrap();
    assert_eq!(root.as_ref(), &[7; 32]);
    assert_eq!(next.profile, body.profile);
    assert_eq!(
        next.grants.values().next().unwrap().source,
        body.grants.values().next().unwrap().source
    );
    assert_ne!(next_words, words);
}

#[tokio::test]
async fn edited_appearance_survives_reopening_backup_and_transfer_without_renaming_memberships() {
    use crate::profile::{edit_local_profile, get_profile_details};
    use tauri::{Manager, test::mock_app};

    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("profile.json");
    let vault = MemoryVault::default();
    restore(
        &source,
        include_bytes!("fixtures/v1.sideband-backup"),
        WORDS,
        &vault,
    )
    .unwrap();
    let open = || {
        let app = mock_app();
        app.manage(AppState::open(dir.path()).unwrap());
        app
    };
    let app = open();
    let old = get_profile_details(app.state(), None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(old.name, "Sam");
    assert!(old.photo.is_none());

    let mut expected = sample().profile;
    expected.name = "New profile name".into();
    expected.photo = Some(crate::profile::tests::sample_photo());
    let saved = edit_local_profile(
        app.state(),
        expected.name.clone(),
        expected.photo.clone(),
        "primary".into(),
        old.editor_revision,
        Some(crate::profile::photos::Action::Publish),
    )
    .await
    .unwrap();
    expected.photo_revision = saved.photo_revision;
    drop(app);
    let reopened = open();
    let loaded = get_profile_details(reopened.state(), None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (loaded.name, loaded.photo),
        (expected.name.clone(), expected.photo.clone())
    );

    for invalid in [
        "https://example.com/photo.jpg",
        "data:image/jpeg;base64,bm90IGFuIGltYWdl",
    ] {
        let result = edit_local_profile(
            reopened.state(),
            "Unsaved name".into(),
            Some(invalid.into()),
            "primary".into(),
            loaded.editor_revision.clone(),
            Some(crate::profile::photos::Action::Publish),
        )
        .await;
        assert_eq!(result.err().unwrap().code, "invalid_photo");
    }
    let recovered = dir.path().join("recovered/profile.json");
    let (file, words) = export(&source, &vault).unwrap();
    restore(&recovered, &file, &words, &vault).unwrap();
    assert_eq!(catalog::snapshot(&recovered).unwrap(), expected);
    let slot = Id::generate().to_string();
    let paired = dir
        .path()
        .join("profile-slots")
        .join(&slot)
        .join("profile.json");
    install_transfer(&paired, &transfer(&source, &vault).unwrap(), &vault).unwrap();
    assert_eq!(catalog::snapshot(&paired).unwrap(), expected);

    let removed = edit_local_profile(
        reopened.state(),
        expected.name.clone(),
        None,
        "primary".into(),
        loaded.editor_revision,
        Some(crate::profile::photos::Action::Remove),
    )
    .await
    .unwrap();
    let linked = get_profile_details(reopened.state(), Some(slot))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(linked.photo, expected.photo);
    expected.photo = None;
    expected.photo_revision = removed.photo_revision;
    assert_eq!(catalog::snapshot(&source).unwrap(), expected);
}

#[test]
fn rejected_restores_preserve_local_state_and_report_the_remedy() {
    let body = sample();
    let (bytes, words) = format::seal(&[7; 32], &body).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let profile = dir.path().join("profile.json");
    let vault = MemoryVault::default();
    assert_eq!(
        restore(&profile, &bytes, WORDS, &vault).unwrap_err().code,
        "backup_key"
    );
    let mut broken = bytes.clone();
    broken[33] ^= 0x40;
    assert_eq!(
        restore(&profile, &broken, &words, &vault).unwrap_err().code,
        "backup_damaged"
    );
    // Even a recomputed unkeyed transport checksum cannot authenticate changed ciphertext.
    let end = broken.len() - 32;
    let sum = ring::digest::digest(&ring::digest::SHA256, &broken[..end]);
    broken[end..].copy_from_slice(sum.as_ref());
    assert_eq!(
        restore(&profile, &broken, &words, &vault).unwrap_err().code,
        "backup_key"
    );
    assert!(!profile.exists());
    crate::profile::create(&profile, "Existing", &vault).unwrap();
    let original = fs::read(&profile).unwrap();
    assert_eq!(
        restore(&profile, &bytes, &words, &vault).unwrap(),
        body.profile.name
    );
    assert_eq!(crate::profile::selection::paths(&profile).unwrap().len(), 2);
    assert_eq!(
        restore(&profile, &bytes, &words, &vault).unwrap_err().code,
        "profile_exists"
    );
    assert_eq!(fs::read(profile).unwrap(), original);
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[test]
#[ignore = "creates and removes a temporary item in the real OS credential store"]
fn restore_and_export_the_interoperability_fixture_with_system_credentials() {
    for reference in [
        include_bytes!("fixtures/v1.sideband-backup").as_slice(),
        include_bytes!("fixtures/linux-v3.sideband-backup").as_slice(),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("profile.json");
        let (_, expected) = format::open(reference, WORDS).unwrap();
        restore(&path, reference, WORDS, &vault::System).unwrap();
        let item = record(&path).unwrap().unwrap().profile.key_id;
        let exported = export(&path, &vault::System);
        vault::System.remove(&item).unwrap();
        let (file, words) = exported.unwrap();
        let (_, contents) = format::open(&file, &words).unwrap();
        assert_eq!(contents.profile, expected.profile);
        assert_eq!(contents.grants, expected.grants);
    }
}

#[test]
fn a_link_preview_respects_restored_membership_without_writing_device_trust() {
    use ss_net::pins::PinStore;
    let dir = tempfile::tempdir().unwrap();
    let app = AppState::open(dir.path()).unwrap();
    let backup = sample();
    let member = backup.profile.memberships[0].clone();
    let server = member.server_id().unwrap();
    install_portable(&app.profile_path, &[7; 32], backup, &MemoryVault::default()).unwrap();
    let preview = crate::onboarding::profile_pins(&app, &server, true).unwrap();
    assert_eq!(preview.policy(&server).unwrap(), Some(member.trust));
    assert_eq!(app.pins.policy(&server).unwrap(), None);
    crate::onboarding::profile_pins(&app, &server, false).unwrap();
    assert_eq!(app.pins.policy(&server).unwrap(), Some(member.trust));
}

#[tokio::test]
async fn a_refused_reconnect_cannot_persist_a_requested_default() {
    use crate::profile::selection::{choices, choose, import_path, paths};
    let dir = tempfile::tempdir().unwrap();
    let app = AppState::open(dir.path()).unwrap();
    let path = &app.profile_path;
    let vault = MemoryVault::default();
    let body = sample();
    let member = body.profile.memberships[0].clone();
    let server = member.server_id().unwrap();
    install_portable(path, &[7; 32], body, &vault).unwrap();
    let other = import_path(path, &[8; 32], &vault).unwrap();
    crate::profile::create(&other, "Studio", &vault).unwrap();
    let revision = choices(path, &server).unwrap().revision;
    choose(path, &server, Some("primary"), &revision).unwrap();
    let before = choices(path, &server).unwrap();
    assert_eq!(before.default_id.as_deref(), Some("primary"));

    // Studio has no saved membership. The command refuses the reconnect
    // before opening the OS vault or contacting a server.
    let input = crate::types::ConnectInput {
        server_password: None,
        remember_password: None,
        invitation_identity: None,
        host: member.host,
        port: member.port,
        https_port: member.https_port,
        mode: "linkedProfile".into(),
        username: String::new(),
        invite_code: String::new(),
        profile_id: Some(paths(path).unwrap()[1].0.clone()),
        remember_revision: Some(before.revision.clone()),
        default_revision: None,
        startup: None,
    };
    let result = crate::commands::connect_client(&app, input).await;
    assert_eq!(result.err().unwrap().code, "membership_missing");
    assert_eq!(choices(path, &server).unwrap(), before);
}

#[test]
fn paired_profiles_resolve_offline_choices_and_v2_restores_only_its_own_claim() {
    use crate::profile::selection::{Names, choices, choose, paths, receive};
    let dir = tempfile::tempdir().unwrap();
    let mac = dir.path().join("mac/profile.json");
    let pc = dir.path().join("pc/profile.json");
    let studio = dir.path().join("source/profile.json");
    let vault = MemoryVault::default();
    let mut a = sample();
    a.profile.name = "Tommy".into();
    let server = a.profile.memberships[0].server_id().unwrap();
    install_portable(&mac, &[7; 32], a, &vault).unwrap();
    let mut b = sample();
    b.profile.name = "Studio".into();
    let username = format!("Åse.{}", "👩🏾‍💻".repeat(28));
    b.profile.memberships[0].username.clone_from(&username);
    b.profile.memberships[0].user_id = Id::generate().to_string();
    install_portable(&studio, &[8; 32], b, &vault).unwrap();
    let bytes = transfer(&studio, &vault).unwrap();
    install_transfer(&mac, &bytes, &vault).unwrap();
    install_transfer(&pc, &transfer(&mac, &vault).unwrap(), &vault).unwrap();
    install_transfer(&pc, &bytes, &vault).unwrap();
    assert!(install_transfer(&pc, &bytes, &vault).is_err());
    let a = paths(&mac).unwrap();
    let b = paths(&pc).unwrap();
    assert_eq!(a.len(), 2);
    assert_ne!(a[1].0, b[1].0);
    let choose_at = |dev: &Path, id: Option<&str>| {
        let c = choices(dev, &server).unwrap();
        choose(dev, &server, id, &c.revision).unwrap();
    };
    let exchange = || {
        for ((_, p), (_, q)) in a.iter().zip(&b) {
            let left = catalog::snapshot(p).unwrap().preferences;
            let right = catalog::snapshot(q).unwrap().preferences;
            receive(p, &right, &Names::new()).unwrap();
            receive(q, &left, &Names::new()).unwrap();
        }
    };
    assert!(choices(&mac, &server).unwrap().default_id.is_none());
    choose_at(&mac, Some("primary"));
    choose_at(&pc, Some(&b[1].0));
    exchange();
    exchange();
    let conflict = choices(&mac, &server).unwrap();
    assert!(conflict.conflict && conflict.default_id.is_none());
    assert!(choices(&pc, &server).unwrap().conflict);
    choose_at(&mac, Some(&a[1].0));
    exchange();
    assert_eq!(
        choices(&pc, &server).unwrap().default_id.as_ref(),
        Some(&b[1].0)
    );
    assert!(choose(&mac, &server, None, &conflict.revision).is_err());
    let (file, words) = export(&a[1].1, &vault).unwrap();
    assert!(file.starts_with(b"Sideband backup\0\x02"));
    let restored = dir.path().join("restored/profile.json");
    restore(&restored, &file, &words, &vault).unwrap();
    let restored = choices(&restored, &server).unwrap();
    assert_eq!(restored.profiles.len(), 1);
    assert_eq!(restored.profiles[0].username.as_ref(), Some(&username));
    assert_eq!(restored.default_id.as_deref(), Some("primary"));
    check_relink(&mac, &server, &a[1].1, &b[1].1, &vault, dir.path());
    choose_at(&pc, None);
    choose_at(&mac, Some(&a[1].0));
    exchange();
    assert!(choices(&pc, &server).unwrap().conflict);
    choose_at(&pc, None);
    exchange();
    assert!(!choices(&mac, &server).unwrap().conflict);
    assert!(choices(&mac, &server).unwrap().default_id.is_none());
    assert!(
        choices(
            &mac,
            &ss_net::pins::ServerId::new("friends.example", 8443).unwrap()
        )
        .unwrap()
        .default_id
        .is_none()
    );
}

fn check_relink(
    mac: &Path,
    server: &ss_net::pins::ServerId,
    local: &Path,
    paired: &Path,
    vault: &MemoryVault,
    folder: &Path,
) {
    use crate::profile::selection::{choices, path_for};
    // Keep the local remembered choice if its descriptor goes away. An explicit
    // re-link recovers that same identity even when it gets a new local slot.
    fs::rename(local, folder.join("removed-slot.json")).unwrap();
    let missing = choices(mac, server).unwrap();
    assert!(missing.unavailable && missing.default_id.is_none());
    assert_eq!(missing.unavailable_name.as_deref(), Some("Studio"));
    install_transfer(mac, &transfer(paired, vault).unwrap(), vault).unwrap();
    let relinked = choices(mac, server).unwrap();
    let studio_id = relinked
        .profiles
        .iter()
        .find(|p| p.name == "Studio")
        .unwrap()
        .id
        .clone();
    assert_eq!(relinked.default_id.as_deref(), Some(studio_id.as_str()));
    // Resume the same two-device scenario using the original slot.
    let replacement = path_for(mac, &studio_id).unwrap();
    fs::rename(replacement, folder.join("relinked-slot.json")).unwrap();
    fs::rename(folder.join("removed-slot.json"), local).unwrap();
}

#[test]
fn grants_keep_their_original_shape_until_a_device_is_removed() {
    let grant = Grant {
        source: vec![1; 32],
        authorization: vec![2; 64],
        generation: 0,
    };
    let original = serde_json::to_value(&grant).unwrap();
    assert!(
        original.get("generation").is_none(),
        "older readers accept it"
    );
    let reissued = Grant {
        generation: 2,
        ..grant
    };
    let json = serde_json::to_value(&reissued).unwrap();
    assert_eq!(json["generation"], 2);
    let read: Grant = serde_json::from_value(json).unwrap();
    assert_eq!(read, reissued);
    assert_eq!(read.to_wire().generation, 2);
}

#[test]
fn server_names_follow_the_profile_converge_and_travel_in_v3_backups() {
    use crate::profile::selection::{read, receive, rename, server_name};
    assert_eq!(server_name(Some("  ")).unwrap(), None);
    assert_eq!(
        server_name(Some(" Crew ")).unwrap().as_deref(),
        Some("Crew")
    );
    assert!(server_name(Some(&"x".repeat(65))).is_err());
    assert!(server_name(Some("a\nb")).is_err());

    let dir = tempfile::tempdir().unwrap();
    let mac = dir.path().join("mac/profile.json");
    let pc = dir.path().join("pc/profile.json");
    let vault = MemoryVault::default();
    let a = sample();
    let server = a.profile.memberships[0].server_id().unwrap();
    install_portable(&mac, &[7; 32], a, &vault).unwrap();
    install_transfer(&pc, &transfer(&mac, &vault).unwrap(), &vault).unwrap();
    let exchange = || {
        let left = catalog::snapshot(&mac).unwrap();
        let right = catalog::snapshot(&pc).unwrap();
        receive(&mac, &right.preferences, &right.names).unwrap();
        receive(&pc, &left.preferences, &left.names).unwrap();
    };
    let name = |dev: &Path| {
        read(dev)
            .unwrap()
            .server_name(&server, Some("on this computer".into()))
    };
    assert!(read(&pc).unwrap().names_sync(&server));
    // Clearing a name that was never set leaves the profile without names.
    assert!(!rename(&mac, &server, None).unwrap());
    assert!(catalog::snapshot(&mac).unwrap().names.is_empty());
    assert!(rename(&mac, &server, Some("Tuesday crew")).unwrap());
    assert_eq!(name(&pc).as_deref(), Some("on this computer"));
    exchange();
    assert_eq!(name(&pc).as_deref(), Some("Tuesday crew"));

    // Renames made apart settle on the same name on both computers.
    rename(&mac, &server, Some("Mac name")).unwrap();
    rename(&pc, &server, Some("PC name")).unwrap();
    exchange();
    exchange();
    assert!(name(&mac).is_some());
    assert_eq!(name(&mac), name(&pc));

    // A later clear returns both to the server's own name.
    rename(&pc, &server, None).unwrap();
    exchange();
    // An explicit clear also hides a name kept outside the profile.
    assert_eq!(name(&mac), None);

    rename(&mac, &server, Some("Tuesday crew")).unwrap();
    let (file, words) = export(&mac, &vault).unwrap();
    assert!(file.starts_with(b"Sideband backup\0\x03"));
    let restored = dir.path().join("restored/profile.json");
    restore(&restored, &file, &words, &vault).unwrap();
    assert_eq!(name(&restored).as_deref(), Some("Tuesday crew"));
}
