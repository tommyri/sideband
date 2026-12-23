//! Leaving voice and closing server connections before the process ends.
use crate::{state::AppState, stream::Sharing};
use std::time::Duration;
use tauri::{AppHandle, Manager};

/// The longest a quit waits for servers, even if the cleanup itself is stuck.
const LIMIT: Duration = Duration::from_millis(1500);
/// How much of [`LIMIT`] the share and the voice room may use. The rest is
/// for closing connections, which frees a voice seat by itself.
const LEAVE_LIMIT: Duration = Duration::from_millis(1200);
/// Time for the QUIC endpoints to send their close packets. The process exit
/// would otherwise drop them, and the server would hold the seat for a resume.
const FLUSH: Duration = Duration::from_millis(100);
/// Extra time for the diagnostics history, which a slow disk must not extend.
const SAVE_LIMIT: Duration = Duration::from_millis(250);

/// Runs on `RunEvent::Exit`, the one event every way of quitting reaches.
/// Cmd+Q, the Dock and a logout on macOS, the Exit menu item on Windows and
/// the end of a Windows session all skip `ExitRequested`, and a restart
/// ignores a prevented exit. Blocking here also means that a second quit
/// request cannot start another cleanup.
pub fn before_exit(app: &AppHandle) {
    let task = app.clone();
    run_within(LIMIT, async move {
        // Missing when setup failed.
        if let Some(state) = task.try_state::<AppState>() {
            leave_servers(&state, end_share(&task)).await;
        }
    });
    // Last, so that it includes leaving voice, and even if that ran out of time.
    let app = app.clone();
    run_within(SAVE_LIMIT, async move {
        if let Some(state) = app.try_state::<AppState>() {
            // Its absence before the next start means a crash or a power loss.
            state.diagnostics.record("App closed");
            state.diagnostics.save();
        }
    });
}

/// Block until `task` ends or `limit` passes. The task runs on the runtime, so
/// a step that blocks its thread cannot hold the caller past the limit.
fn run_within(limit: Duration, task: impl Future<Output = ()> + Send + 'static) {
    let task = tauri::async_runtime::spawn(task);
    let _ = tauri::async_runtime::block_on(async { tokio::time::timeout(limit, task).await });
}

async fn end_share(app: &AppHandle) {
    crate::stream::stop_screen_share(app.state());
    while app.state::<Sharing>().broadcasting() {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// Leave voice while `share_ended` completes, then close every client.
///
/// Never takes `operations`: a slow connection attempt can hold it for
/// seconds, and an update holds it across the restart.
async fn leave_servers(state: &AppState, share_ended: impl Future<Output = ()>) {
    let _ = tokio::time::timeout(LEAVE_LIMIT, async {
        tokio::join!(share_ended, crate::voice::stop(state, None))
    })
    .await;
    let clients: Vec<_> = {
        let mut clients = state.clients();
        let servers: Vec<_> = clients.iter().map(|(server, _)| server.clone()).collect();
        servers
            .iter()
            .filter_map(|server| clients.remove(server))
            .collect()
    };
    if clients.is_empty() {
        return;
    }
    // Start every close before waiting for any of them.
    for client in &clients {
        client.abort();
    }
    for client in clients {
        crate::state::close(client).await;
    }
    tokio::time::sleep(FLUSH).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_client_core::{
        AudioConfig, AudioSource, Client, ConnectionState, ServerAddr, StateStore, v1,
    };
    use ss_net::{
        pins::{PinStore, ServerId},
        server::Endpoint,
        tls,
    };
    use std::{
        net::SocketAddr,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        time::Instant,
    };
    use tokio::net::UdpSocket;

    /// A server the desktop reaches through a UDP proxy that can go silent.
    struct World {
        _dir: tempfile::TempDir,
        endpoint: Endpoint,
        server: Arc<ss_server::connection::Server>,
        tasks: Vec<tokio::task::JoinHandle<()>>,
        silent: Arc<AtomicBool>,
        key: ServerId,
        store: StateStore,
        voice: ss_core::Id,
    }

    impl World {
        /// Start a server and add its signed-in client to `state`.
        async fn join(state: &AppState) -> Self {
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
            let (port, proxy) = proxy(endpoint.local_addr().unwrap(), silent.clone()).await;
            let tasks = vec![tokio::spawn(server.clone().run(endpoint.clone())), proxy];
            let address = ServerAddr::new("127.0.0.1", port).unwrap();
            let key = address.id().unwrap();
            state.pins.set(&key, fingerprint).unwrap();
            let client = Client::connect_with_storage(
                address.clone(),
                crate::test_support::member(&address, "owner", &invite),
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
                key,
                store,
                voice,
            }
        }

        async fn join_voice(&self, state: &AppState) {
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

        fn disconnected(&self) -> bool {
            self.store.read().connection == ConnectionState::Disconnected
        }

        /// Well under the 30 s idle timeout and the 60 s resume period.
        async fn seat_is_freed(&self) {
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

    /// Forward datagrams between one client and `server` until `silent`.
    async fn proxy(
        server: SocketAddr,
        silent: Arc<AtomicBool>,
    ) -> (u16, tokio::task::JoinHandle<()>) {
        let near = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let far = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        far.connect(server).await.unwrap();
        let port = near.local_addr().unwrap().port();
        let task = tokio::spawn(async move {
            let (mut up, mut down) = (vec![0; 65_536], vec![0; 65_536]);
            let mut client = None;
            loop {
                tokio::select! {
                    Ok((len, from)) = near.recv_from(&mut up) => {
                        client = Some(from);
                        if !silent.load(Ordering::Relaxed) {
                            let _ = far.send(&up[..len]).await;
                        }
                    }
                    Ok(len) = far.recv(&mut down) => {
                        if let Some(client) = client && !silent.load(Ordering::Relaxed) {
                            let _ = near.send_to(&down[..len], client).await;
                        }
                    }
                }
            }
        });
        (port, task)
    }

    fn desktop() -> (tempfile::TempDir, AppState) {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::open(dir.path()).unwrap();
        (dir, state)
    }

    #[tokio::test]
    async fn quitting_leaves_voice_and_closes_every_client_during_a_connect() {
        let (_dir, state) = desktop();
        let (first, second) = (World::join(&state).await, World::join(&state).await);
        first.join_voice(&state).await;

        // A connection attempt, or an update, still owns the operations lock.
        let _operation = state.operations.lock().await;
        let started = Instant::now();
        leave_servers(&state, async {}).await;
        assert!(started.elapsed() < LIMIT, "{:?}", started.elapsed());

        assert!(state.voice.lock().await.is_none());
        assert_eq!(state.clients().iter().count(), 0);
        assert!(first.disconnected() && second.disconnected());
        first.seat_is_freed().await;

        // Nothing is left for a second pass to wait for.
        let again = Instant::now();
        leave_servers(&state, async {}).await;
        assert!(again.elapsed() < FLUSH);
    }

    #[tokio::test]
    async fn a_silent_server_and_a_stuck_share_do_not_exceed_the_limit() {
        let (_dir, state) = desktop();
        let (silent, healthy) = (World::join(&state).await, World::join(&state).await);
        silent.join_voice(&state).await;
        silent.silent.store(true, Ordering::Relaxed);
        assert_eq!(silent.store.read().connection, ConnectionState::Connected);

        let started = Instant::now();
        leave_servers(&state, std::future::pending()).await;
        assert!(started.elapsed() < LIMIT, "{:?}", started.elapsed());

        assert!(state.voice.lock().await.is_none());
        assert_eq!(state.clients().iter().count(), 0);
        assert!(silent.disconnected() && healthy.disconnected());
        // The server heard nothing, so a lost network keeps its resume period.
        assert_eq!(silent.server.voice_members(), 1);
    }

    /// A quit can catch a join before the desktop owns its session. Closing
    /// the connection must free that seat without a leave command.
    #[tokio::test]
    async fn a_clean_close_alone_frees_the_voice_seat() {
        let (_dir, state) = desktop();
        let world = World::join(&state).await;
        let client = state.client(&world.key).unwrap();
        client
            .join_voice(v1::JoinVoice {
                channel_id: world.voice.as_bytes().to_vec().into(),
                ..Default::default()
            })
            .await
            .unwrap();
        assert_eq!(world.server.voice_members(), 1);
        // A command still holds this handle while the app quits.
        leave_servers(&state, async {}).await;
        world.seat_is_freed().await;
        drop(client);
    }

    #[test]
    fn a_cleanup_that_blocks_its_thread_cannot_hold_the_exit() {
        let (release, blocked) = std::sync::mpsc::channel::<()>();
        let started = Instant::now();
        run_within(Duration::from_millis(50), async move {
            let _ = blocked.recv();
        });
        assert!(started.elapsed() < Duration::from_secs(1));
        drop(release);
    }
}
