//! Shared native integration-test relay with ephemeral HTTPS and QUIC listeners.
use crate::types::ProbeInput;
use ss_client_core::ServerAddr;
use std::sync::Arc;

pub(super) struct LoopbackRelay {
    _dir: tempfile::TempDir,
    endpoint: ss_net::server::Endpoint,
    quic: tokio::task::JoinHandle<()>,
    https: tokio::task::JoinHandle<()>,
    server: Arc<ss_server::connection::Server>,
    identity: ss_server::tls::Identity,
    pub(super) target: ProbeInput,
    pub(super) address: ServerAddr,
    pub(super) invite: String,
    pub(super) pool: Arc<ss_server::db::Pool>,
}
impl LoopbackRelay {
    pub(super) async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let pool = Arc::new(
            ss_server::db::Pool::open(dir.path().join("relay.db"))
                .await
                .unwrap(),
        );
        let invite = ss_server::auth::ensure_owner_invite(&pool)
            .await
            .unwrap()
            .unwrap();
        let identity = ss_server::tls::prepare(&ss_server::config::Config::default(), dir.path())
            .await
            .unwrap();
        let endpoint = ss_net::server::Endpoint::bind_resolver(
            "127.0.0.1:0".parse().unwrap(),
            identity.resolver(),
        )
        .unwrap();
        let server = Arc::new(
            ss_server::connection::Server::open(pool.clone())
                .await
                .unwrap(),
        );
        let quic = tokio::spawn(server.clone().run(endpoint.clone()));
        let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let target = ProbeInput {
            host: "127.0.0.1".into(),
            port: endpoint.local_addr().unwrap().port(),
            https_port: tcp.local_addr().unwrap().port(),
        };
        let mut address = ServerAddr::new(&target.host, target.port).unwrap();
        address.https_port = target.https_port;
        let https = tokio::spawn(ss_server::http::hardening::serve_tls(
            tcp,
            ss_server::http::info::router(pool.clone(), identity.fingerprint_slot())
                .merge(server.public_routes()),
            identity.https_config(),
            std::future::pending(),
        ));
        Self {
            _dir: dir,
            endpoint,
            quic,
            https,
            target,
            address,
            invite,
            pool,
            server,
            identity,
        }
    }

    /// Stop answering HTTPS, as an unreachable server would.
    pub(super) fn pause_https(&self) {
        self.https.abort();
    }

    /// Answer HTTPS again on the same port.
    pub(super) async fn resume_https(&mut self) {
        let tcp = tokio::net::TcpListener::bind(("127.0.0.1", self.target.https_port))
            .await
            .unwrap();
        self.https = tokio::spawn(ss_server::http::hardening::serve_tls(
            tcp,
            ss_server::http::info::router(self.pool.clone(), self.identity.fingerprint_slot())
                .merge(self.server.public_routes()),
            self.identity.https_config(),
            std::future::pending(),
        ));
    }
}
impl Drop for LoopbackRelay {
    fn drop(&mut self) {
        self.endpoint.close(0, b"done");
        self.https.abort();
        self.quic.abort();
    }
}
