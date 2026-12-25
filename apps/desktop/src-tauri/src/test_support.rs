//! Fixtures shared by this crate's tests.

use crate::{state::AppState, types::ConnectInput};
use ss_client_core::{
    AudioConfig, AudioSource, Client, ConnectionState, Credentials, ServerAddr, StateStore,
    profile::ProfileCredentials, v1,
};
use ss_net::{
    pins::{PinStore, ServerId},
    server::Endpoint,
    tls,
};
use std::{
    collections::{HashMap, hash_map::Entry},
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::{net::UdpSocket, sync::watch};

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

/// A server the desktop reaches through a UDP proxy that can go silent.
pub(crate) struct World {
    _dir: tempfile::TempDir,
    pub(crate) endpoint: Endpoint,
    pub(crate) server: Arc<ss_server::connection::Server>,
    tasks: Vec<tokio::task::JoinHandle<()>>,
    pub(crate) silent: Arc<AtomicBool>,
    withheld: watch::Sender<bool>,
    pub(crate) key: ServerId,
    address: ServerAddr,
    fingerprint: tls::Fingerprint,
    pub(crate) store: StateStore,
    pub(crate) voice: ss_core::Id,
}

impl World {
    /// Start a server and add its signed-in client to `state`.
    pub(crate) async fn join(state: &AppState) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let pool = Arc::new(
            ss_server::db::Pool::open(dir.path().join("server.db"))
                .await
                .unwrap(),
        );
        let invite = ss_server::auth::ensure_owner_invite(&pool)
            .await
            .unwrap()
            .unwrap();
        let identity = tls::generate_self_signed(dir.path()).await.unwrap();
        let fingerprint = tls::fingerprint(identity.certificates[0].as_ref());
        let endpoint = Endpoint::bind("127.0.0.1:0".parse().unwrap(), identity).unwrap();
        let server = Arc::new(ss_server::connection::Server::open(pool).await.unwrap());
        let silent = Arc::new(AtomicBool::new(false));
        let (withheld, answers) = watch::channel(false);
        let (port, proxy) = proxy(endpoint.local_addr().unwrap(), silent.clone(), answers).await;
        let tasks = vec![tokio::spawn(server.clone().run(endpoint.clone())), proxy];
        let address = ServerAddr::new("127.0.0.1", port).unwrap();
        let key = address.id().unwrap();
        state.pins.set(&key, fingerprint).unwrap();
        let client = Client::connect_with_storage(
            address.clone(),
            member(&address, "owner", &invite),
            state.pins.clone(),
            state.storage.clone(),
        )
        .await
        .unwrap();
        let store = client.state();
        let voice = *store
            .read()
            .channels
            .iter()
            .find(|(_, c)| c.kind == v1::ChannelKind::Voice as i32)
            .unwrap()
            .0;
        state.clients().insert(client).unwrap();
        Self {
            _dir: dir,
            endpoint,
            server,
            tasks,
            silent,
            withheld,
            key,
            address,
            fingerprint,
            store,
            voice,
        }
    }

    /// Add another member's desktop, signed in through the same proxy.
    pub(crate) async fn join_as_guest(&self, owner: &Client, state: &AppState) {
        let invite = owner
            .create_invite(v1::CreateInvite {
                max_uses: Some(1),
                expires_at: None,
            })
            .await
            .unwrap();
        state.pins.set(&self.key, self.fingerprint).unwrap();
        let client = Client::connect_with_storage(
            self.address.clone(),
            member(&self.address, "guest", &invite.code),
            state.pins.clone(),
            state.storage.clone(),
        )
        .await
        .unwrap();
        state.clients().insert(client).unwrap();
    }

    pub(crate) async fn join_voice(&self, state: &AppState) {
        let config = AudioConfig {
            source: AudioSource::Test,
            ..AudioConfig::default()
        };
        crate::voice::join_with_config(
            state,
            self.key.as_str().into(),
            self.voice.to_string(),
            config,
            None,
        )
        .await
        .unwrap();
        assert_eq!(self.server.voice_members(), 1);
    }

    /// From now on the server receives and handles every request, but its
    /// answers wait until [`Self::answer`].
    pub(crate) fn withhold_answers(&self) {
        self.withheld.send_replace(true);
    }

    /// Deliver the answers that waited, in order, and all later ones at once.
    pub(crate) fn answer(&self) {
        self.withheld.send_replace(false);
    }

    /// Wait until the server has `count` voice members. While answers are
    /// withheld, this is how a test knows that a request arrived.
    pub(crate) async fn voice_members(&self, count: usize) {
        tokio::time::timeout(Duration::from_secs(5), async {
            while self.server.voice_members() != count {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("{} voice members, not {count}", self.server.voice_members()));
    }

    pub(crate) fn disconnected(&self) -> bool {
        self.store.read().connection == ConnectionState::Disconnected
    }

    /// Reconnects the session saved when this world was joined. It needs no
    /// profile, and so no credential store.
    pub(crate) fn saved_session(&self) -> ConnectInput {
        ConnectInput {
            host: "127.0.0.1".into(),
            port: self.address.port,
            https_port: self.address.https_port,
            username: String::new(),
            mode: "saved".into(),
            invite_code: String::new(),
            server_password: None,
            remember_password: None,
            invitation_identity: None,
            profile_id: None,
            remember_revision: None,
            default_revision: None,
            startup: None,
        }
    }

    /// Wait until the server has `count` signed-in connections. A client that
    /// was only dropped or lost would stay for the 30 s idle timeout.
    pub(crate) async fn connections(&self, count: usize) {
        tokio::time::timeout(Duration::from_secs(5), async {
            while self.server.registry().connection_count() != count {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap_or_else(|_| {
            panic!(
                "{} connections, not {count}",
                self.server.registry().connection_count()
            )
        });
    }

    /// Well under the 30 s idle timeout and the 60 s resume period.
    pub(crate) async fn seat_is_freed(&self) {
        tokio::time::timeout(Duration::from_secs(2), async {
            while self.server.voice_members() != 0 {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("the server kept the voice seat");
    }
}

impl Drop for World {
    fn drop(&mut self) {
        self.endpoint.close(0, b"done");
        for task in &self.tasks {
            task.abort();
        }
    }
}

/// Forward datagrams between the clients and `server` until `silent`. Those
/// from the server queue here while they are `withheld`.
async fn proxy(
    server: SocketAddr,
    silent: Arc<AtomicBool>,
    withheld: watch::Receiver<bool>,
) -> (u16, tokio::task::JoinHandle<()>) {
    let near = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
    let port = near.local_addr().unwrap().port();
    let task = tokio::spawn(async move {
        let mut clients = HashMap::<SocketAddr, Arc<UdpSocket>>::new();
        // Dropped, and so stopped, with this task.
        let mut answers = tokio::task::JoinSet::new();
        let mut up = vec![0; 65_536];
        while let Ok((len, client)) = near.recv_from(&mut up).await {
            if silent.load(Ordering::Relaxed) {
                continue;
            }
            if let Entry::Vacant(new) = clients.entry(client) {
                let far = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
                far.connect(server).await.unwrap();
                new.insert(far.clone());
                let (near, silent) = (near.clone(), silent.clone());
                let mut withheld = withheld.clone();
                answers.spawn(async move {
                    let mut down = vec![0; 65_536];
                    // The socket buffers what arrives in the meantime.
                    while withheld.wait_for(|withheld| !withheld).await.is_ok()
                        && let Ok(len) = far.recv(&mut down).await
                    {
                        // Held back while this waited for a datagram.
                        let _ = withheld.wait_for(|withheld| !withheld).await;
                        if !silent.load(Ordering::Relaxed) {
                            let _ = near.send_to(&down[..len], client).await;
                        }
                    }
                });
            }
            let _ = clients[&client].send(&up[..len]).await;
        }
    });
    (port, task)
}
