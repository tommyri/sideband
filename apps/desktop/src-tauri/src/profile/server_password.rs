//! A server password is a device-local convenience, separate from profile credentials.
//! Only the native connection worker can read it, after a verified server challenge.
use super::{ApiError, AppState, Vault, Zeroizing, vault::System};
use crate::{persistence::DesktopStorage, state::lock};
use ss_net::pins::ServerId;
use std::{path::Path, sync::Mutex};

pub(crate) const PREFIX: &str = "server-password/";
pub(crate) fn valid_length(id: &str, len: usize) -> bool {
    if id.starts_with(PREFIX) {
        (1..=256).contains(&len)
    } else {
        len == 64
    }
}

pub(crate) struct Password {
    slot: String,
    item: String,
    typed: Mutex<Option<Zeroizing<String>>>,
    remember: bool,
    requested: std::sync::atomic::AtomicBool,
}

fn unavailable() -> ApiError {
    ApiError::new(
        "password_store",
        "Could not update the server password on this computer. Check your system credential store.",
    )
}

impl Password {
    pub fn new(
        path: &Path,
        slot: &str,
        server: &ServerId,
        typed: Option<String>,
        remember: bool,
    ) -> Result<Self, ApiError> {
        let profile = super::record(path)?
            .ok_or_else(super::catalog::missing)?
            .profile;
        // Use the installation-specific key ID, so replacing a local profile
        // in the same slot cannot reuse another member's remembered password.
        let item = format!("{PREFIX}{}/{}", profile.key_id, server.as_str());
        Ok(Self {
            slot: slot.into(),
            item,
            typed: Mutex::new(typed.map(Zeroizing::new)),
            remember,
            requested: false.into(),
        })
    }
    pub fn answer(
        &self,
        storage: &DesktopStorage,
        server: &ServerId,
        reconnect: bool,
    ) -> Option<String> {
        self.challenge(storage, server, reconnect, &System)
    }
    pub fn accept(&self, storage: &DesktopStorage, server: &ServerId) -> Result<(), ApiError> {
        self.finish(storage, server, &System)
    }
    fn challenge(
        &self,
        storage: &DesktopStorage,
        server: &ServerId,
        reconnect: bool,
        vault: &impl Vault,
    ) -> Option<String> {
        if !reconnect && let Some(password) = lock(&self.typed).as_ref() {
            self.requested
                .store(true, std::sync::atomic::Ordering::Release);
            return Some(password.to_string());
        }
        if storage.password_item(server, &self.slot).as_deref() != Some(&self.item) {
            return None;
        }
        let bytes = vault.read(&self.item).ok()?;
        if !valid_length(&self.item, bytes.len()) {
            return None;
        }
        std::str::from_utf8(&bytes).ok().map(str::to_owned)
    }
    fn finish(
        &self,
        storage: &DesktopStorage,
        server: &ServerId,
        vault: &impl Vault,
    ) -> Result<(), ApiError> {
        let Some(typed) = lock(&self.typed).take() else {
            return Ok(());
        };
        if !self.requested.load(std::sync::atomic::Ordering::Acquire) {
            return Ok(());
        }
        if !self.remember {
            return forget(storage, server, &self.slot, vault);
        }
        vault
            .put(&self.item, typed.as_bytes())
            .map_err(|_| unavailable())?;
        if storage
            .set_password_item(server, &self.slot, Some(self.item.clone()))
            .is_err()
        {
            let _ = vault.remove(&self.item);
            return Err(unavailable());
        }
        Ok(())
    }
}

fn forget(
    storage: &DesktopStorage,
    server: &ServerId,
    profile_id: &str,
    vault: &impl Vault,
) -> Result<(), ApiError> {
    if let Some(item) = storage.password_item(server, profile_id) {
        if !item.starts_with(PREFIX) {
            return Err(unavailable());
        }
        vault.remove(&item).map_err(|_| unavailable())?;
        storage
            .set_password_item(server, profile_id, None)
            .map_err(|_| unavailable())?;
    }
    Ok(())
}

pub(crate) async fn clear(
    state: &AppState,
    server: ServerId,
    profile: Option<String>,
) -> Result<(), ApiError> {
    let storage = state.storage.clone();
    tokio::task::spawn_blocking(move || {
        if let Some(id) = profile {
            forget(&storage, &server, &id, &System)?;
        } else {
            for id in storage.password_profiles(&server) {
                forget(&storage, &server, &id, &System)?;
            }
        }
        Ok(())
    })
    .await
    .map_err(|_| unavailable())?
}

#[tauri::command]
pub async fn forget_server_password(
    state: tauri::State<'_, AppState>,
    server_id: String,
    profile_id: String,
) -> Result<(), ApiError> {
    let _operation = state.profile_writes.lock().await;
    let server = crate::commands::parse_server_id(&server_id)?;
    clear(&state, server, Some(profile_id)).await?;
    state.directory_changed();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::tests::MemoryVault;

    fn password(slot: &str, key: &str, typed: Option<&str>, remember: bool) -> Password {
        Password {
            slot: slot.to_owned(),
            item: format!("{PREFIX}{key}/one.example:443"),
            typed: Mutex::new(typed.map(|p| Zeroizing::new(p.to_owned()))),
            remember,
            requested: false.into(),
        }
    }

    #[test]
    fn remembered_only_after_challenge_and_success_in_the_same_installation() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sessions.json");
        let storage = DesktopStorage::open(&path).unwrap();
        let vault = MemoryVault::default();
        let server = ServerId::new("one.example", 443).unwrap();
        let other = ServerId::new("two.example", 443).unwrap();
        let unrequested = password("primary", "local", Some("unused"), true);
        unrequested.finish(&storage, &server, &vault).unwrap();
        assert!(vault.read(&unrequested.item).is_err());
        let p = password("primary", "local", Some("only in vault"), true);
        assert_eq!(
            p.challenge(&storage, &server, false, &vault).as_deref(),
            Some("only in vault")
        );
        assert!(vault.read(&p.item).is_err());
        p.finish(&storage, &server, &vault).unwrap();
        assert!(
            !std::fs::read_to_string(&path)
                .unwrap()
                .contains("only in vault")
        );
        let storage = DesktopStorage::open(&path).unwrap();
        let next = password("primary", "local", None, false);
        assert_eq!(
            next.challenge(&storage, &server, true, &vault).as_deref(),
            Some("only in vault")
        );
        assert!(next.challenge(&storage, &other, true, &vault).is_none());
        for unrelated in [
            password("second", "local", None, false),
            password("primary", "replaced", None, false),
        ] {
            assert!(
                unrelated
                    .challenge(&storage, &server, false, &vault)
                    .is_none()
            );
        }
        forget(&storage, &server, "primary", &vault).unwrap();
        assert!(vault.read(&p.item).is_err());
        assert_eq!(storage.password_profiles(&server), Vec::<String>::new());
        let once = password("primary", "local", Some("one time"), false);
        assert!(once.challenge(&storage, &server, false, &vault).is_some());
        once.finish(&storage, &server, &vault).unwrap();
        assert!(once.challenge(&storage, &server, true, &vault).is_none());
        assert!(vault.read(&p.item).is_err());
    }
}
