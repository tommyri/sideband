//! Saved passwords of servers that are removed here or on another computer.
//! Every test uses a vault in memory, never this computer's credential store.
use super::*;
use crate::{
    onboarding,
    profile::{catalog, create, selection, tests::MemoryVault},
};
use ss_client_core::{ServerAddr, storage::Storage as _};
use ss_net::pins::TrustPolicy;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

/// A credential store that the person can lock.
#[derive(Clone, Default)]
struct Keyring {
    items: MemoryVault,
    locked: Arc<AtomicBool>,
    refusals: Arc<AtomicUsize>,
}
impl Keyring {
    fn lock(&self, locked: bool) {
        self.locked.store(locked, Ordering::Relaxed);
    }
    fn refusals(&self) -> usize {
        self.refusals.load(Ordering::Relaxed)
    }
    fn open(&self) -> Result<&MemoryVault, ApiError> {
        if self.locked.load(Ordering::Relaxed) {
            self.refusals.fetch_add(1, Ordering::Relaxed);
            return Err(crate::profile::locked());
        }
        Ok(&self.items)
    }
    fn holds(&self, item: &str) -> bool {
        self.items.read(item).is_ok()
    }
}
impl Vault for Keyring {
    fn put(&self, id: &str, secret: &[u8]) -> Result<(), ApiError> {
        self.open()?.put(id, secret)
    }
    fn read(&self, id: &str) -> Result<Zeroizing<Vec<u8>>, ApiError> {
        self.open()?.read(id)
    }
    fn remove(&self, id: &str) -> Result<(), ApiError> {
        self.open()?.remove(id)
    }
}

struct Computer {
    dir: tempfile::TempDir,
    state: AppState,
    keyring: Keyring,
}
impl Computer {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::open(dir.path()).unwrap();
        let keyring = Keyring::default();
        create(&state.profile_path, "Sam", &keyring).unwrap();
        Self {
            dir,
            state,
            keyring,
        }
    }
    fn restart(&mut self) {
        self.state = AppState::open(self.dir.path()).unwrap();
    }
    fn path(&self, slot: &str) -> std::path::PathBuf {
        selection::path_for(&self.state.profile_path, slot).unwrap()
    }
    /// Join as a sign-in does, and remember the server password.
    fn join(&self, slot: &str, host: &str, secret: &str) -> (ServerId, String) {
        let member = catalog::Membership {
            host: host.into(),
            port: 443,
            https_port: 443,
            name: "Tape Loop".into(),
            username: "sam".into(),
            user_id: ss_core::Id::generate().to_string(),
            trust: TrustPolicy::PublicCertificate,
        };
        let id = member.server_id().unwrap();
        catalog::remember(&self.path(slot), member).unwrap();
        let address = ServerAddr::new(host, 443).unwrap();
        self.state.storage.save_last_server(&address).unwrap();
        let item = remember(&self.state, slot, &id, secret, &self.keyring).unwrap();
        (id, item)
    }
    /// What a sync does after another computer removed the server.
    async fn removed_elsewhere(&self, slot: &str, id: &ServerId) {
        catalog::forget(&self.path(slot), id).unwrap();
        onboarding::forget_removed_server(&self.state, id)
            .await
            .unwrap();
        self.clear().await;
    }
    async fn removed_here(&self, id: &ServerId, local: bool) {
        onboarding::remove(&self.state, id.as_str().into(), local)
            .await
            .unwrap();
        self.clear().await;
    }
    async fn clear(&self) {
        clear_forgotten(&self.state, self.keyring.clone()).await;
    }
    fn listed(&self, id: &ServerId) -> bool {
        self.state
            .storage
            .servers()
            .iter()
            .any(|s| s.id == id.as_str())
    }
    fn saved(&self, slot: &str, id: &ServerId) -> Option<String> {
        self.state.storage.password_item(id, slot)
    }
    /// What a reconnect would send to the server.
    fn answer(&self, slot: &str, id: &ServerId) -> Option<String> {
        Password::new(&self.path(slot), slot, id, None, false)
            .unwrap()
            .challenge(&self.state.storage, id, true, &self.keyring)
    }
}

#[tokio::test]
async fn passwords_stay_until_the_last_local_profile_leaves_the_server() {
    let pc = Computer::new();
    let (slot, path) = selection::new_slot(&pc.state.profile_path);
    create(&path, "Studio", &pc.keyring).unwrap();
    let (tape, first) = pc.join("primary", "tape.example", "first");
    // The second profile wrote the same address differently.
    let (alias, second) = pc.join(&slot, "TAPE.example.", "second");
    assert_eq!(tape, alias);
    // Another address is another server, even if it leads to the same one.
    let (direct, direct_item) = pc.join("primary", "direct.tape.example", "direct");

    pc.removed_elsewhere("primary", &tape).await;
    assert!(pc.listed(&tape));
    assert_eq!(pc.state.storage.forgotten_passwords(), Vec::<String>::new());
    assert!(pc.keyring.holds(&first) && pc.keyring.holds(&second));
    assert_eq!(pc.answer(&slot, &tape).as_deref(), Some("second"));

    pc.removed_elsewhere(&slot, &tape).await;
    assert!(!pc.listed(&tape));
    assert!(!pc.keyring.holds(&first) && !pc.keyring.holds(&second));
    assert_eq!(pc.saved("primary", &tape), None);
    assert_eq!(pc.saved(&slot, &tape), None);
    assert!(pc.listed(&direct) && pc.keyring.holds(&direct_item));
    assert_eq!(pc.answer("primary", &direct).as_deref(), Some("direct"));
}

#[tokio::test]
async fn removing_a_server_here_forgets_the_password_of_every_local_profile() {
    for local in [false, true] {
        let pc = Computer::new();
        let (slot, path) = selection::new_slot(&pc.state.profile_path);
        create(&path, "Studio", &pc.keyring).unwrap();
        let (tape, first) = pc.join("primary", "tape.example", "first");
        let (_, second) = pc.join(&slot, "tape.example", "second");
        let (night, kept) = pc.join("primary", "night.example", "night");
        pc.removed_here(&tape, local).await;
        assert!(!pc.listed(&tape));
        assert!(!pc.keyring.holds(&first) && !pc.keyring.holds(&second));
        assert!(pc.listed(&night) && pc.keyring.holds(&kept));
    }
}

#[tokio::test]
async fn a_locked_store_never_blocks_a_removal_and_is_cleared_later() {
    for here in [false, true] {
        let mut pc = Computer::new();
        let (tape, item) = pc.join("primary", "tape.example", "only in vault");
        pc.keyring.lock(true);
        if here {
            pc.removed_here(&tape, false).await;
        } else {
            pc.removed_elsewhere("primary", &tape).await;
        }
        assert!(!pc.listed(&tape));
        assert_eq!(pc.saved("primary", &tape), None);
        assert!(pc.keyring.holds(&item));
        // The background pass does not ask a locked store again and again.
        assert_eq!(pc.keyring.refusals(), 1);
        pc.clear().await;
        assert_eq!(pc.keyring.refusals(), 1);

        // Still locked after a restart, which asks once more.
        pc.restart();
        pc.clear().await;
        assert_eq!(pc.keyring.refusals(), 2);
        assert_eq!(
            pc.state.storage.forgotten_passwords(),
            std::slice::from_ref(&item)
        );
        let file = std::fs::read_to_string(pc.dir.path().join("sessions.json")).unwrap();
        assert!(!file.contains("only in vault"));

        // Unlocked: the next restart or local change deletes it.
        pc.keyring.lock(false);
        if here {
            pc.restart();
        } else {
            pc.state.profile_sync.nudge();
        }
        pc.clear().await;
        assert!(!pc.keyring.holds(&item));
        pc.restart();
        assert_eq!(pc.state.storage.forgotten_passwords(), Vec::<String>::new());
    }
}

#[tokio::test]
async fn a_pending_deletion_spares_a_password_saved_again() {
    let mut pc = Computer::new();
    let (tape, item) = pc.join("primary", "tape.example", "old");
    pc.keyring.lock(true);
    pc.removed_elsewhere("primary", &tape).await;
    pc.keyring.lock(false);
    pc.state.profile_sync.nudge();

    // The old password is never sent once the server was removed.
    assert_eq!(pc.answer("primary", &tape), None);
    // A clear that starts during the sign-in waits until it has saved.
    let saving = pc.state.profile_writes.lock().await;
    let mut clearing = Box::pin(pc.clear());
    let moment = std::time::Duration::from_millis(50);
    assert!(tokio::time::timeout(moment, &mut clearing).await.is_err());
    let (_, again) = pc.join("primary", "tape.example", "new");
    assert_eq!(item, again);
    drop(saving);
    clearing.await;
    assert_eq!(pc.answer("primary", &tape).as_deref(), Some("new"));

    pc.restart();
    pc.clear().await;
    assert_eq!(pc.answer("primary", &tape).as_deref(), Some("new"));
}

#[tokio::test]
async fn a_server_added_again_before_the_removal_is_applied_keeps_its_password() {
    let pc = Computer::new();
    let (tape, item) = pc.join("primary", "tape.example", "old");
    catalog::forget(&pc.path("primary"), &tape).unwrap();
    pc.join("primary", "tape.example", "new");
    onboarding::forget_removed_server(&pc.state, &tape)
        .await
        .unwrap();
    pc.clear().await;
    assert!(pc.listed(&tape) && pc.keyring.holds(&item));
    assert_eq!(pc.answer("primary", &tape).as_deref(), Some("new"));
}

#[tokio::test]
async fn a_damaged_list_cannot_delete_a_profile_key() {
    let pc = Computer::new();
    let (tape, _) = pc.join("primary", "tape.example", "secret");
    let key = crate::profile::record(&pc.state.profile_path)
        .unwrap()
        .unwrap()
        .profile
        .key_id;
    pc.state
        .storage
        .set_password_item(&tape, "primary", Some(key.clone()))
        .unwrap();
    pc.removed_here(&tape, false).await;
    assert!(pc.keyring.holds(&key));
    assert_eq!(pc.state.storage.forgotten_passwords(), Vec::<String>::new());
}
