use super::*;
use crate::{
    commands::{connect_session, disconnect, get_snapshot},
    onboarding::remove_server,
    state::AppState,
    test_support::World,
    types::{ConnectInput, StartupAttempt},
    voice::leave_voice,
};
use ss_client_core::{ConnectionState, storage::Storage};
use std::{pin::Pin, sync::atomic::Ordering, time::Duration};
use tauri::{Manager, test::MockRuntime};

fn server(name: &str) -> ServerId {
    ServerId::new(name, 443).unwrap()
}

#[tokio::test]
async fn cancelling_ends_only_the_attempts_it_names() {
    let attempts = Attempts::default();
    let (home, away) = (server("home.example"), server("away.example"));
    let first = attempts.begin(&home, None);
    let queued = attempts.begin(&home, Some("startup".into()));
    let other = attempts.begin(&away, None);
    attempts.cancel(&home);
    first.cancelled().await;
    assert!(first.check().is_err() && queued.check().is_err());
    assert!(other.check().is_ok());
    assert_eq!(
        first
            .run(std::future::pending::<Result<(), _>>())
            .await
            .unwrap_err()
            .code,
        "disconnected"
    );
    // A later attempt is a new choice.
    assert!(attempts.begin(&home, None).check().is_ok());
}

#[test]
fn a_startup_cancellation_can_arrive_before_its_attempt() {
    let attempts = Attempts::default();
    let home = server("home.example");
    let manual = attempts.begin(&home, None);
    attempts.cancel_startup("one");
    assert!(attempts.begin(&home, Some("one".into())).check().is_err());
    assert!(attempts.begin(&home, Some("two".into())).check().is_ok());
    assert!(manual.check().is_ok());
}

#[test]
fn quitting_ends_every_attempt_and_refuses_new_ones() {
    let attempts = Attempts::default();
    assert!(!attempts.quit());
    assert!(
        attempts
            .begin(&server("home.example"), None)
            .check()
            .is_err()
    );
    let attempts = Attempts::default();
    let running = attempts.begin(&server("home.example"), None);
    assert!(attempts.quit());
    assert!(running.check().is_err());
}

#[tokio::test]
async fn attempts_take_turns_per_server() {
    let attempts = Attempts::default();
    let (home, away) = (server("home.example"), server("away.example"));
    let running = attempts.turn(&home).await;
    drop(attempts.turn(&away).await);
    let queued = attempts.begin(&home, None);
    attempts.cancel(&home);
    assert!(queued.wait(attempts.turn(&home)).await.is_err());
    drop(running);
    drop(attempts.turn(&home).await);
}

fn desktop() -> (tempfile::TempDir, tauri::App<MockRuntime>) {
    let dir = tempfile::tempdir().unwrap();
    let app = tauri::test::mock_app();
    app.manage(AppState::open(dir.path()).unwrap());
    (dir, app)
}

/// Fails when `work` waits for anything slower than a healthy local server.
async fn at_once<T>(what: &str, work: impl Future<Output = T>) -> T {
    tokio::time::timeout(Duration::from_secs(2), work)
        .await
        .unwrap_or_else(|_| panic!("{what} waited for the connection attempt"))
}

type During<'a, T> = dyn Future<Output = (Result<(), ApiError>, T)> + 'a;

/// Start a connection attempt that has to wait, and then run `meanwhile`,
/// which ends it.
fn during<'a, T: 'a>(
    state: &'a AppState,
    input: ConnectInput,
    meanwhile: impl Future<Output = T> + 'a,
) -> Pin<Box<During<'a, T>>> {
    Box::pin(async move {
        let mut attempt = Box::pin(connect_session(state, input, false, None));
        // Let the attempt get as far as it can.
        let wait = Duration::from_millis(300);
        assert!(
            tokio::time::timeout(wait, &mut attempt).await.is_err(),
            "the attempt did not wait"
        );
        let (result, done) = tokio::join!(attempt, meanwhile);
        (result.map(drop), done)
    })
}

#[tokio::test]
async fn leaving_voice_never_waits_for_an_attempt_without_an_answer() {
    let (_dir, app) = desktop();
    let state = app.state::<AppState>();
    let (talking, silent) = (World::join(&state).await, World::join(&state).await);
    talking.join_voice(&state).await;
    disconnect(app.state(), silent.key.as_str().into(), None)
        .await
        .unwrap();
    silent.silent.store(true, Ordering::Relaxed);

    let (result, ()) = during(&state, silent.saved_session(), async {
        // The speaking indicators skip every tick that finds this lock taken.
        assert!(state.operations.try_lock().is_ok());
        let list = at_once("the server list", get_snapshot(app.state()))
            .await
            .unwrap();
        assert_eq!(list.servers.len(), 2);
        at_once(
            "leaving voice",
            leave_voice(app.handle().clone(), app.state()),
        )
        .await
        .unwrap();
        assert!(state.voice.lock().await.is_none());
        talking.seat_is_freed().await;
        // Another server, then the one that is still connecting.
        for world in [&talking, &silent] {
            let id = world.key.as_str().into();
            at_once("disconnecting", disconnect(app.state(), id, None))
                .await
                .unwrap();
        }
    })
    .await;
    assert_eq!(result.unwrap_err().code, "disconnected");
    assert_eq!(state.clients().iter().count(), 0);
}

/// A prompt from the credential store can stay open for as long as the person
/// likes. Whatever shows one holds at most the lock for saved profiles.
#[tokio::test]
async fn leaving_voice_never_waits_for_a_credential_prompt() {
    let (_dir, app) = desktop();
    let state = app.state::<AppState>();
    let (talking, other) = (World::join(&state).await, World::join(&state).await);
    talking.join_voice(&state).await;
    let prompt = state.profile_writes.lock().await;
    let (result, ()) = during(&state, other.saved_session(), async {
        assert!(state.operations.try_lock().is_ok());
        at_once(
            "leaving voice",
            leave_voice(app.handle().clone(), app.state()),
        )
        .await
        .unwrap();
        at_once("the server list", get_snapshot(app.state()))
            .await
            .unwrap();
        at_once(
            "disconnecting",
            disconnect(app.state(), other.key.as_str().into(), None),
        )
        .await
        .unwrap();
    })
    .await;
    // The server accepted the attempt, but the person had disconnected.
    assert_eq!(result.unwrap_err().code, "disconnected");
    drop(prompt);
    assert!(state.client(&other.key).is_none());
    other.connections(0).await;
}

/// The attempt is signed in and saved, and waits to be published.
#[tokio::test]
async fn removing_a_server_ends_its_attempt_and_leaves_nothing_behind() {
    let (_dir, app) = desktop();
    let state = app.state::<AppState>();
    let world = World::join(&state).await;
    let id = world.key.as_str().to_owned();
    disconnect(app.state(), id.clone(), None).await.unwrap();
    world.connections(0).await;
    let joining = state.operations.lock().await;
    let (result, ()) = during(&state, world.saved_session(), async {
        world.connections(1).await;
        let removal = remove_server(app.state(), id, None);
        let release = async {
            tokio::time::sleep(Duration::from_millis(50)).await;
            drop(joining);
        };
        // The removal ends the attempt first. Its own steps need the lock.
        let (removed, ()) = tokio::join!(
            async { tokio::time::timeout(Duration::from_secs(8), removal).await },
            release
        );
        removed.unwrap().unwrap();
    })
    .await;
    assert_eq!(result.unwrap_err().code, "disconnected");
    assert!(state.client(&world.key).is_none());
    assert!(state.storage.servers().is_empty());
    assert_eq!(state.storage.session(&world.key).unwrap(), None);
    world.connections(0).await;
}

#[tokio::test]
async fn a_cancelled_sign_in_saves_nothing() {
    let (_dir, app) = desktop();
    let state = app.state::<AppState>();
    let world = World::join(&state).await;
    let id = world.key.as_str().to_owned();
    disconnect(app.state(), id.clone(), None).await.unwrap();
    let writing = state.profile_writes.lock().await;
    let (result, ()) = during(&state, world.saved_session(), async {
        world.connections(1).await;
        // As a removal does once it has the lock.
        state.storage.remove(&id).unwrap();
        state.attempts.cancel(&world.key);
    })
    .await;
    drop(writing);
    assert!(result.is_err());
    assert!(state.storage.servers().is_empty());
    assert_eq!(state.storage.session(&world.key).unwrap(), None);
    world.connections(0).await;
}

#[tokio::test]
async fn two_attempts_for_one_server_leave_the_last_one_connected() {
    let (_dir, app) = desktop();
    let state = app.state::<AppState>();
    let world = World::join(&state).await;
    let connect = || connect_session(&state, world.saved_session(), false, None);
    let (first, last) = tokio::join!(connect(), connect());
    let (first, last) = (first.unwrap().1.unwrap(), last.unwrap().1.unwrap());
    // Each replaced the client before it, which was closed.
    assert!(world.disconnected());
    assert!(!first.is_active(&state) && last.is_active(&state));
    assert_eq!(state.clients().iter().count(), 1);
    assert_eq!(
        state.client(&world.key).unwrap().state().read().connection,
        ConnectionState::Connected
    );
    world.connections(1).await;
}

#[tokio::test]
async fn cancelling_a_startup_attempt_keeps_the_session_in_use() {
    let (_dir, app) = desktop();
    let state = app.state::<AppState>();
    let world = World::join(&state).await;
    let id = world.key.as_str().to_owned();
    at_once(
        "cancelling",
        disconnect(app.state(), id, Some("launch".into())),
    )
    .await
    .unwrap();
    assert!(state.client(&world.key).is_some());
    // The request for the cancelled attempt arrives late.
    let input = ConnectInput {
        mode: "linkedProfile".into(),
        profile_id: Some("primary".into()),
        startup: Some(StartupAttempt {
            attempt: "launch".into(),
            user_id: ss_core::Id::generate().to_string(),
        }),
        ..world.saved_session()
    };
    let late = connect_session(&state, input, false, None).await;
    assert_eq!(late.err().unwrap().code, "disconnected");
    assert!(!world.disconnected());
}
