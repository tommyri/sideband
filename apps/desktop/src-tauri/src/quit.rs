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
/// Extra time for the stats, and again for the diagnostics history. A slow
/// disk must not extend it.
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
    // Also when leaving ran out of time. A slow disk must not hold up the exit.
    let stats = app.try_state::<AppState>().map(|s| s.stats.clone());
    run_within(SAVE_LIMIT, async move {
        if let Some(stats) = stats {
            let _ = tauri::async_runtime::spawn_blocking(move || stats.close()).await;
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
/// Never takes `operations`: an update holds it across the restart.
async fn leave_servers(state: &AppState, share_ended: impl Future<Output = ()>) {
    // First, so that no attempt can add a client after they are closed below.
    let connecting = state.attempts.quit();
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
    if clients.is_empty() && !connecting {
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
    use crate::test_support::World;
    use ss_client_core::{ConnectionState, v1};
    use std::{sync::atomic::Ordering, time::Instant};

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

        // An update still owns the operations lock.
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
    async fn quitting_ends_a_join_that_the_server_has_not_answered() {
        let (_dir, state) = desktop();
        let world = World::join(&state).await;
        world.withhold_answers();
        let joining = crate::voice::join_with_config(
            &state,
            world.key.as_str().into(),
            world.voice.to_string(),
            ss_client_core::AudioConfig {
                source: ss_client_core::AudioSource::Test,
                ..Default::default()
            },
            None,
        );
        let quit = async {
            world.voice_members(1).await;
            let started = Instant::now();
            leave_servers(&state, async {}).await;
            assert!(started.elapsed() < LIMIT, "{:?}", started.elapsed());
        };
        let (joined, ()) = tokio::join!(joining, quit);
        assert_eq!(joined.unwrap_err().code, "voice_cancelled");
        assert!(state.voice.lock().await.is_none());
        world.seat_is_freed().await;
    }

    /// The server has accepted an attempt that waits to be published.
    #[tokio::test]
    async fn quitting_ends_an_attempt_that_would_connect_too_late() {
        let (_dir, state) = desktop();
        let world = World::join(&state).await;
        let client = state.clients().remove(&world.key).unwrap();
        crate::state::close(client).await;
        world.connections(0).await;
        let operation = state.operations.lock().await;
        let input = world.saved_session();
        let attempt = crate::commands::connect_session(&state, input, false, None);
        let quit = async {
            world.connections(1).await;
            leave_servers(&state, async {}).await;
            drop(operation);
        };
        let (late, ()) = tokio::join!(attempt, quit);
        assert_eq!(late.err().unwrap().code, "disconnected");
        assert_eq!(state.clients().iter().count(), 0);
        world.connections(0).await;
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
