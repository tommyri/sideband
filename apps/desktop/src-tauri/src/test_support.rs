//! Fixtures shared by this crate's tests.

use ss_client_core::{Credentials, ServerAddr, profile::ProfileCredentials};

/// Profile credentials for `username` on the server at `address`. The keys
/// depend only on the name and the address, so the same call signs in again.
/// `invite` is read only when the account does not exist yet.
pub(crate) fn member(address: &ServerAddr, username: &str, invite: &str) -> Credentials {
    let mut root = [0x5b; 32];
    for (slot, byte) in root.iter_mut().zip(username.bytes()) {
        *slot ^= byte;
    }
    Credentials::Profile(Box::new(
        ProfileCredentials::new(
            &root,
            &root,
            &address.id().unwrap(),
            username.to_owned(),
            invite.to_owned(),
        )
        .unwrap(),
    ))
}
