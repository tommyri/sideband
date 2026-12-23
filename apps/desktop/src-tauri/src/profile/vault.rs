use super::{ApiError, Vault, Zeroizing};

#[derive(Clone, Copy)]
struct Native;

/// PROOF OF CONCEPT: keys live in the throwaway folder, never in the real store.
#[derive(Clone, Copy)]
pub(super) struct System;
fn file(id: &str) -> std::path::PathBuf {
    use sha2::{Digest, Sha256};
    let name: String = Sha256::digest(id).iter().take(12).map(|b| format!("{b:02x}")).collect();
    crate::apps::home().join("keys").join(name)
}
impl Vault for System {
    fn put(&self, id: &str, secret: &[u8]) -> Result<(), ApiError> {
        let _ = Native;
        let path = file(id);
        std::fs::create_dir_all(path.parent().expect("in keys"))
            .and_then(|()| std::fs::write(path, secret))
            .map_err(|_| super::locked())
    }
    fn read(&self, id: &str) -> Result<Zeroizing<Vec<u8>>, ApiError> {
        std::fs::read(file(id)).map(Zeroizing::new).map_err(|_| super::locked())
    }
    fn remove(&self, id: &str) -> Result<(), ApiError> {
        let _ = std::fs::remove_file(file(id));
        Ok(())
    }
}

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub(super) use linux::available;

#[cfg(not(target_os = "linux"))]
pub(super) fn available(_: Option<&str>) -> Result<(), ApiError> {
    if cfg!(any(target_os = "macos", target_os = "windows")) {
        Ok(())
    } else {
        Err(unsupported())
    }
}

#[cfg(not(target_os = "linux"))]
fn unsupported() -> ApiError {
    ApiError::new(
        "profile_unsupported",
        "Use Sideband on macOS, Windows or Linux with a Secret Service keyring to open your profile.",
    )
}

#[cfg(target_os = "macos")]
impl Vault for Native {
    fn put(&self, id: &str, secret: &[u8]) -> Result<(), ApiError> {
        security_framework::passwords::set_generic_password("Sideband/local-profile/v1", id, secret)
            .map_err(|_| super::locked())
    }
    fn read(&self, id: &str) -> Result<Zeroizing<Vec<u8>>, ApiError> {
        security_framework::passwords::get_generic_password("Sideband/local-profile/v1", id)
            .map(Zeroizing::new)
            .map_err(|_| super::locked())
    }
    fn remove(&self, id: &str) -> Result<(), ApiError> {
        match security_framework::passwords::delete_generic_password(
            "Sideband/local-profile/v1",
            id,
        ) {
            Ok(()) => Ok(()),
            Err(e) if e.code() == -25300 => Ok(()), // errSecItemNotFound during resumed cleanup
            Err(_) => Err(super::locked()),
        }
    }
}

#[cfg(target_os = "windows")]
#[allow(
    unsafe_code,
    reason = "Windows Credential Manager's buffer allocation and UTF-16 APIs require FFI."
)]
mod windows_store {
    use super::{ApiError, Native, Vault, Zeroizing};
    use windows::{
        Win32::Security::Credentials::{
            CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree,
            CredReadW, CredWriteW,
        },
        core::{HSTRING, PWSTR},
    };

    fn target(id: &str) -> HSTRING {
        HSTRING::from(format!("Sideband/local-profile/v1/{id}"))
    }

    impl Vault for Native {
        fn put(&self, id: &str, secret: &[u8]) -> Result<(), ApiError> {
            let name = target(id);
            let credential = CREDENTIALW {
                Type: CRED_TYPE_GENERIC,
                TargetName: PWSTR(name.as_ptr().cast_mut()),
                CredentialBlobSize: u32::try_from(secret.len())
                    .map_err(|_| super::super::locked())?,
                CredentialBlob: secret.as_ptr().cast_mut(),
                Persist: CRED_PERSIST_LOCAL_MACHINE,
                ..Default::default()
            };
            // SAFETY: CredWriteW only reads this structure and its buffers,
            // both of which remain live for the entire call.
            unsafe { CredWriteW(&raw const credential, 0) }.map_err(|_| super::super::locked())
        }

        fn read(&self, id: &str) -> Result<Zeroizing<Vec<u8>>, ApiError> {
            let mut ptr = std::ptr::null_mut();
            // SAFETY: on success Windows initializes ptr with one allocation
            // containing both the credential and its blob, freed once below.
            unsafe { CredReadW(&target(id), CRED_TYPE_GENERIC, None, &raw mut ptr) }
                .map_err(|_| super::super::locked())?;
            unsafe {
                let credential = &*ptr;
                let data = if super::super::server_password::valid_length(
                    id,
                    credential.CredentialBlobSize as usize,
                ) && !credential.CredentialBlob.is_null()
                {
                    Ok(Zeroizing::new(
                        std::slice::from_raw_parts(
                            credential.CredentialBlob,
                            credential.CredentialBlobSize as usize,
                        )
                        .to_vec(),
                    ))
                } else {
                    Err(super::super::locked())
                };
                CredFree(ptr.cast());
                data
            }
        }

        fn remove(&self, id: &str) -> Result<(), ApiError> {
            // SAFETY: the temporary owns the terminated UTF-16 name for this call.
            match unsafe { CredDeleteW(&target(id), CRED_TYPE_GENERIC, None) } {
                Ok(()) => Ok(()),
                Err(e) if e.code() == windows::core::HRESULT::from_win32(1168) => Ok(()), // ERROR_NOT_FOUND
                Err(_) => Err(super::super::locked()),
            }
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
impl Vault for Native {
    fn put(&self, _: &str, _: &[u8]) -> Result<(), ApiError> {
        available(None)
    }
    fn read(&self, _: &str) -> Result<Zeroizing<Vec<u8>>, ApiError> {
        Err(unsupported())
    }
    fn remove(&self, _: &str) -> Result<(), ApiError> {
        available(None)
    }
}
