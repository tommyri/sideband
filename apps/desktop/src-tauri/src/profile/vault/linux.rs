//! One item per installation, identified by the random id in profile.json.
//! Queries never unlock the keyring. The user can unlock it and retry.
use super::{ApiError, Native, Vault, Zeroizing};
use secret_service::{
    EncryptionType, Error,
    blocking::{Collection, Item, SecretService},
};
use std::collections::HashMap;

fn unavailable() -> ApiError {
    ApiError::new(
        "profile_unavailable",
        "Start a Secret Service provider such as GNOME Keyring, then try again.",
    )
}

fn locked() -> ApiError {
    ApiError::new(
        "profile_locked",
        "Unlock your system keyring, then try again.",
    )
}

// Never forward a provider's error payload or any part of the item to IPC.
fn failure(error: &Error) -> ApiError {
    match error {
        Error::Locked => locked(),
        Error::Prompt => ApiError::new(
            "profile_cancelled",
            "Access to your profile was cancelled. Try again when you’re ready.",
        ),
        Error::Unavailable => unavailable(),
        _ => super::super::storage_error("Secret Service"),
    }
}

fn connect() -> Result<SecretService<'static>, ApiError> {
    SecretService::connect(EncryptionType::Dh).map_err(|_| unavailable())
}

fn attributes(id: &str) -> HashMap<&str, &str> {
    HashMap::from([("application", "Sideband/local-profile/v1"), ("id", id)])
}

fn writable<'a>(service: &'a SecretService<'_>) -> Result<Collection<'a>, ApiError> {
    let collection = service
        .get_default_collection()
        .map_err(|_| unavailable())?;
    // A session collection loses its keys on logout, even when aliased as default.
    match service.get_collection_by_alias("session") {
        Ok(session) if session.collection_path == collection.collection_path => {
            return Err(unavailable());
        }
        Ok(_) | Err(Error::NoResult) => {}
        Err(error) => return Err(failure(&error)),
    }
    collection.ensure_unlocked().map_err(|e| failure(&e))?;
    Ok(collection)
}

fn find<'a>(service: &'a SecretService<'_>, id: &str) -> Result<Item<'a>, ApiError> {
    let mut matches = service
        .search_items(attributes(id))
        .map_err(|e| failure(&e))?;
    if !matches.locked.is_empty() {
        return Err(locked());
    }
    match matches.unlocked.len() {
        1 => Ok(matches.unlocked.remove(0)),
        0 => {
            // Some providers hide even an item's attributes while locked.
            writable(service)?;
            Err(ApiError::new(
                "profile_key_missing",
                "Your profile key is missing. Check that you’re using the right system keyring, then try again.",
            ))
        }
        _ => Err(super::super::storage_error("ambiguous profile key")),
    }
}

pub(in crate::profile) fn available(id: Option<&str>) -> Result<(), ApiError> {
    let service = connect()?;
    if let Some(id) = id {
        find(&service, id)?;
    } else {
        writable(&service)?;
    }
    Ok(())
}

impl Vault for Native {
    fn put(&self, id: &str, secret: &[u8]) -> Result<(), ApiError> {
        let service = connect()?;
        let password = id.starts_with(super::super::server_password::PREFIX);
        writable(&service)?
            .create_item(
                if password {
                    "Sideband server password"
                } else {
                    "Sideband profile"
                },
                attributes(id),
                secret,
                password,
                "application/octet-stream",
            )
            .map_err(|e| failure(&e))?;
        Ok(())
    }

    fn read(&self, id: &str) -> Result<Zeroizing<Vec<u8>>, ApiError> {
        let service = connect()?;
        let bytes = Zeroizing::new(find(&service, id)?.get_secret().map_err(|e| failure(&e))?);
        if !super::super::server_password::valid_length(id, bytes.len()) {
            return Err(super::super::storage_error("invalid profile key"));
        }
        Ok(bytes)
    }

    fn remove(&self, id: &str) -> Result<(), ApiError> {
        let service = connect()?;
        match find(&service, id) {
            Ok(item) => item.delete().map_err(|e| failure(&e)),
            Err(e) if e.code == "profile_key_missing" => Ok(()),
            Err(e) => Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::{create, local_identity, record};
    use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};

    fn test_path() -> std::path::PathBuf {
        std::env::var_os("SIDEBAND_TEST_PROFILE")
            .expect("run scripts/test-linux-profile.sh")
            .into()
    }

    #[test]
    #[ignore = "requires an absent session bus"]
    fn linux_profile_no_provider() {
        assert_eq!(available(None).unwrap_err().code, "profile_unavailable");
    }

    #[test]
    #[ignore = "requires an isolated locked keyring"]
    fn linux_profile_locked_provider() {
        assert_eq!(available(None).unwrap_err().code, "profile_locked");
        let current = record(&test_path()).unwrap().unwrap().profile;
        assert_eq!(
            available(Some(&current.key_id)).unwrap_err().code,
            "profile_locked"
        );
        assert_eq!(
            Native.read(&current.key_id).unwrap_err().code,
            "profile_locked"
        );
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("profile.json");
        assert_eq!(
            create(&path, "River", &Native).unwrap_err().code,
            "profile_locked"
        );
        assert!(!path.exists());
    }

    #[test]
    fn provider_failures_are_distinct_and_redacted() {
        assert_eq!(failure(&Error::Locked).code, "profile_locked");
        assert_eq!(failure(&Error::Prompt).code, "profile_cancelled");
        assert_eq!(failure(&Error::Unavailable).code, "profile_unavailable");
        let error = failure(&Error::Crypto("sensitive data"));
        assert!(
            !serde_json::to_string(&error)
                .unwrap()
                .contains("sensitive data")
        );
    }

    #[test]
    fn a_cancelled_install_never_replaces_the_existing_identity() {
        use crate::profile::{backup, catalog, install, tests::MemoryVault};
        struct Cancelled;
        impl Vault for Cancelled {
            fn put(&self, _: &str, _: &[u8]) -> Result<(), ApiError> {
                Err(failure(&Error::Prompt))
            }
            fn read(&self, _: &str) -> Result<Zeroizing<Vec<u8>>, ApiError> {
                panic!("an install must not open the previous key")
            }
            fn remove(&self, _: &str) -> Result<(), ApiError> {
                panic!("no new key was created")
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("profile.json");
        let original = MemoryVault::default();
        create(&path, "River", &original).unwrap();
        let before = std::fs::read(&path).unwrap();
        let error = install(
            &path,
            catalog::snapshot(&path).unwrap(),
            backup::Grants::new(),
            None,
            &[7; 64],
            &Cancelled,
        )
        .unwrap_err();
        assert_eq!(error.code, "profile_cancelled");
        assert_eq!(std::fs::read(&path).unwrap(), before);
        let saved = record(&path).unwrap().unwrap().profile;
        let roots = original.read(&saved.key_id).unwrap();
        assert_eq!(saved.identity, Some(local_identity(&roots[..32])));
    }

    #[test]
    #[ignore = "use scripts/test-linux-profile.sh with an isolated Secret Service"]
    fn linux_profile_create() {
        let path = test_path();
        assert!(record(&path).unwrap().is_none());
        available(None).unwrap();
        let response = create(&path, "River", &Native).unwrap();
        let key_id = record(&path).unwrap().unwrap().profile.key_id;
        available(Some(&key_id)).unwrap();
        let first = Native.read(&key_id).unwrap();
        assert_eq!(first.len(), 64);
        // Don't print the key even on a failed assertion.
        assert!(
            Native
                .read(&key_id)
                .unwrap()
                .as_slice()
                .eq(first.as_slice())
        );
        let descriptor = std::fs::read(&path).unwrap();
        let payload = serde_json::to_vec(&response).unwrap();
        for seed in [first.as_slice(), &first[..32], &first[32..]] {
            let encoded = Zeroizing::new(URL_SAFE_NO_PAD.encode(seed));
            for bytes in [&descriptor, &payload] {
                assert!(!bytes.windows(seed.len()).any(|w| w == seed));
                assert!(
                    !bytes
                        .windows(encoded.len())
                        .any(|w| w == encoded.as_bytes())
                );
            }
        }
    }

    #[test]
    #[ignore = "run after locking and unlocking the test keyring"]
    fn linux_profile_reopen() {
        let path = test_path();
        let current = record(&path).unwrap().unwrap().profile;
        let key_id = current.key_id;
        available(Some(&key_id)).unwrap();
        let roots = Native.read(&key_id).unwrap();
        assert_eq!(current.identity, Some(local_identity(&roots[..32])));
        let descriptor = std::fs::read(&path).unwrap();
        Native.remove(&key_id).unwrap();
        assert_eq!(
            available(Some(&key_id)).unwrap_err().code,
            "profile_key_missing"
        );
        assert_eq!(std::fs::read(&path).unwrap(), descriptor);
    }
}
