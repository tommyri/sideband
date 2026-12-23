//! Profile sign-in for the integration tests.
//!
//! A member's keys are derived from the username and the test server's
//! address, so the same name always signs in as the same profile and device.
//!
//! A profile proof is bound to one connection's TLS exporter, so a `Hello`
//! cannot be signed before its connection exists. [`member`] therefore builds
//! an unsigned `Hello` that only names the member and the invite. It is
//! signed when it is used: by [`Stream::signed`] for the connection it is
//! sent on, or by [`enroll`] for a direct call into [`Auth`].
#![allow(
    dead_code,
    reason = "each test binary uses a different part of this module"
)]

use std::{
    net::IpAddr,
    ops::{Deref, DerefMut},
    sync::Arc,
};

use ss_client_core::{Credentials, ServerAddr, profile::ProfileCredentials};
use ss_net::{control::ClientStream, pins::ServerId, tls};
use ss_proto::v1;
use ss_server::{
    auth::{self, Auth, Authenticated},
    db,
};

/// The exporter value [`enroll`] signs for. No real connection has it.
pub const DIRECT: [u8; 32] = [0x0f; 32];

/// The port for tests that call [`Auth`] directly and run no server.
pub const NO_SERVER: u16 = 1;

/// The address tests register from when they call [`Auth`] directly.
pub const PEER: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(203, 0, 113, 9));

fn server(port: u16) -> ServerId {
    ServerId::new("127.0.0.1", port).unwrap()
}

/// `profile` names the person: it seeds the keys. `username` is the name
/// they ask this server for, normally the same.
fn keys(port: u16, profile: &[u8], username: &str, invite: &str) -> ProfileCredentials {
    let mut root = [0x5b; 32];
    for (slot, byte) in root.iter_mut().zip(profile) {
        *slot ^= byte;
    }
    ProfileCredentials::new(
        &root,
        &root,
        &server(port),
        username.to_owned(),
        invite.to_owned(),
    )
    .unwrap()
}

/// Credentials for [`ss_client_core::Client`]: registers `username` with
/// `invite` when the account is new and signs in to it otherwise.
pub fn credentials(address: &ServerAddr, username: &str, invite: &str) -> Credentials {
    Credentials::Profile(Box::new(keys(
        address.port,
        username.as_bytes(),
        username,
        invite,
    )))
}

/// An unsigned profile `Hello` for `username`. `invite` is read only when the
/// account does not exist yet; pass `""` to sign in.
pub fn member(username: &str, invite: &str, client_name: &str) -> v1::Hello {
    v1::Hello {
        protocol_version: ss_proto::PROTOCOL_VERSION,
        client_name: client_name.into(),
        auth: Some(v1::hello::Auth::Profile(v1::ProfileAuth {
            register: Some(v1::ProfileRegister {
                username: username.into(),
                invite_code: invite.into(),
                ..Default::default()
            }),
            ..Default::default()
        })),
        ..Default::default()
    }
}

/// [`member`], for the person `profile` asking for the name `username`. Use
/// it when somebody else already holds that name.
pub fn member_as(profile: &str, username: &str, invite: &str, client_name: &str) -> v1::Hello {
    let mut hello = member(username, invite, client_name);
    if let Some(v1::hello::Auth::Profile(auth)) = &mut hello.auth {
        // An unsigned Hello carries the profile's name where the key will go.
        auth.membership_key = profile.as_bytes().to_vec().into();
    }
    hello
}

/// Signs a [`member`] `Hello` for the connection with exporter `binding`.
/// Any other `Hello` is returned as it is.
pub fn sign(mut hello: v1::Hello, port: u16, binding: &[u8; 32]) -> v1::Hello {
    if let Some(v1::hello::Auth::Profile(auth)) = &hello.auth
        && auth.device_signature.is_empty()
        && let Some(register) = &auth.register
    {
        let profile = if auth.membership_key.is_empty() {
            register.username.as_bytes()
        } else {
            auth.membership_key.as_ref()
        };
        hello.auth = Some(
            keys(port, profile, &register.username, &register.invite_code)
                .hello(&server(port), binding)
                .unwrap(),
        );
    }
    hello
}

/// A [`member`] `Hello` signed for the exporter value `binding` and without
/// its registration: it can only sign in to an existing account.
pub fn sign_in_only(hello: v1::Hello, port: u16, binding: &[u8; 32]) -> v1::Hello {
    let mut signed = sign(hello, port, binding);
    if let Some(v1::hello::Auth::Profile(auth)) = &mut signed.auth {
        auth.register = None;
    }
    signed
}

/// Runs a [`member`] `Hello` through `auth` without a connection: registers
/// the account or signs in to it, and returns the new session.
pub async fn try_enroll(
    auth: &Auth,
    port: u16,
    hello: &v1::Hello,
) -> Result<Authenticated, auth::Error> {
    try_enroll_from(auth, port, hello, PEER).await
}

/// [`try_enroll`] from the address `peer`.
pub async fn try_enroll_from(
    auth: &Auth,
    port: u16,
    hello: &v1::Hello,
    peer: IpAddr,
) -> Result<Authenticated, auth::Error> {
    direct(auth, &sign(hello.clone(), port, &DIRECT), peer, &DIRECT).await
}

/// Hands an already signed profile `Hello` to `auth` as if it arrived on the
/// connection whose exporter value is `binding`.
pub async fn direct(
    auth: &Auth,
    signed: &v1::Hello,
    peer: IpAddr,
    binding: &[u8; 32],
) -> Result<Authenticated, auth::Error> {
    let Some(v1::hello::Auth::Profile(proof)) = &signed.auth else {
        panic!("expected a profile Hello");
    };
    auth.profile_hello(signed, proof, peer, binding)
        .await
        .map(|(authenticated, _)| authenticated)
}

/// [`try_enroll`] on a fresh [`Auth`], which has an unspent sign-in quota.
pub async fn enroll(pool: &Arc<db::Pool>, port: u16, hello: &v1::Hello) -> Authenticated {
    try_enroll(&Auth::new(Arc::clone(pool)), port, hello)
        .await
        .unwrap()
}

/// A control stream that remembers its connection's exporter, so a
/// [`member`] `Hello` can be signed for it. Dereferences to the stream.
pub struct Stream {
    inner: ClientStream,
    binding: [u8; 32],
    port: u16,
}

impl Stream {
    /// Opens the control stream of `connection`.
    pub async fn open(connection: &mut ss_net::Connection) -> Self {
        let mut binding = [0; 32];
        connection
            .quic()
            .export_keying_material(&mut binding, ss_proto::profile::EXPORTER_LABEL, &[])
            .unwrap();
        Self {
            port: connection.quic().remote_address().port(),
            inner: connection.open_control().await.unwrap(),
            binding,
        }
    }

    /// `hello`, signed for this connection when it is a [`member`] `Hello`.
    pub fn signed(&self, hello: v1::Hello) -> v1::Hello {
        sign(hello, self.port, &self.binding)
    }

    /// The plain control stream.
    pub fn into_inner(self) -> ClientStream {
        self.inner
    }
}

impl Deref for Stream {
    type Target = ClientStream;

    fn deref(&self) -> &ClientStream {
        &self.inner
    }
}

impl DerefMut for Stream {
    fn deref_mut(&mut self) -> &mut ClientStream {
        &mut self.inner
    }
}

/// The public routes over TLS, with the self-signed certificate in `dir`.
pub async fn https(
    server: &Arc<ss_server::connection::Server>,
    dir: &std::path::Path,
) -> (u16, tokio::task::JoinHandle<()>) {
    let identity = tls::generate_self_signed(dir).await.unwrap();
    let config = rustls::ServerConfig::builder_with_provider(tls::crypto_provider())
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(identity.certificates, identity.private_key)
        .unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let app = ss_server::http::hardening::harden(server.public_routes());
    let task = tokio::spawn(ss_server::http::hardening::serve_tls(
        listener,
        app,
        Arc::new(config),
        std::future::pending(),
    ));
    (port, task)
}
