//! macOS withholds keys while a password field is active in another app. The
//! listener pauses, so the microphone, the settings and the voice status must
//! follow it, on their own, when the pause begins and when it ends.
use super::*;
use crate::test_support::World;
use ss_input::{Caps, Code, InputEvent, Listener as _, MockListener};
use std::time::Instant;
use tauri::{Listener as _, test::MockRuntime};
use tokio::sync::mpsc::{Receiver, UnboundedReceiver, channel, unbounded_channel};

struct Desktop {
    app: tauri::App<MockRuntime>,
    keys: MockListener,
    /// One entry for each time the window is told to read the state again.
    changes: UnboundedReceiver<()>,
    _dir: tempfile::TempDir,
}

impl Desktop {
    /// Sideband with V as its push-to-talk key and its real input loop.
    fn listening() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let app = tauri::test::mock_app();
        app.manage(AppState::open(dir.path()).unwrap());
        let (tx, rx): (_, Receiver<(u64, PttEvent)>) = channel(64);
        let keys = MockListener::with_release_delay(Caps::mock(), Duration::ZERO);
        let events = tx.clone();
        let handle = keys
            .start(Box::new(move |event| events.try_send((0, event)).unwrap()))
            .unwrap();
        let preferences = Preferences {
            ptt: Some(Binding::key(Code::KeyV)),
            ..Preferences::default()
        };
        handle.update_bindings(&preferences.bindings()).unwrap();
        app.manage(InputManager {
            runtime: Mutex::new(Runtime {
                preferences,
                handle: Some(handle),
                ..Runtime::default()
            }),
            tx,
            overflow: AtomicBool::new(false),
            inhibited: AtomicBool::new(false),
            capture_epoch: AtomicU64::new(0),
        });
        let (tell, changes) = unbounded_channel();
        app.listen("ss://shortcuts", move |_| tell.send(()).unwrap());
        tauri::async_runtime::spawn(drive(app.handle().clone(), rx));
        Self {
            app,
            keys,
            changes,
            _dir: dir,
        }
    }

    fn key(&self, pressed: bool) {
        self.keys
            .inject(InputEvent::key(Code::KeyV, pressed), Instant::now())
            .unwrap();
        // Let a release through the debounce.
        self.keys
            .poll(Instant::now() + Duration::from_secs(1))
            .unwrap();
    }

    /// Another app's password field gets or loses focus. The window hears of
    /// it within a second and then reads whether shortcuts are suspended.
    async fn secure_input(&mut self, active: bool) {
        self.keys.set_secure_input(active).unwrap();
        tokio::time::timeout(Duration::from_secs(1), self.changes.recv())
            .await
            .unwrap_or_else(|_| panic!("the window was not told: secure input {active}"));
        self.suspended(active);
    }

    fn suspended(&self, expected: bool) {
        let manager = self.app.state::<InputManager>();
        let snapshot = snapshot(self.app.handle(), &mut manager.lock());
        assert_eq!(snapshot.suspended, expected);
        assert!(snapshot.running, "the listener resumes by itself");
        assert_eq!(snapshot.error, "");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pause_shows_when_it_begins_and_when_it_ends() {
    let mut desktop = Desktop::listening();
    desktop.suspended(false);
    for active in [true, false, true, false] {
        desktop.secure_input(active).await;
    }
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(
        desktop.changes.try_recv().is_err(),
        "only a change is worth telling"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pause_while_the_key_is_held_closes_the_microphone_and_shows() {
    let mut desktop = Desktop::listening();
    let app = desktop.app.handle().clone();
    let state = app.state::<AppState>();
    let world = World::join(&state).await;
    let own = {
        let store = world.store.read();
        ss_core::Id::try_from(store.own_user.as_ref().unwrap().id.as_ref()).unwrap()
    };
    world.join_voice(&state).await;
    let session = Arc::clone(&state.voice.lock().await.as_ref().unwrap().session);
    let talking = async |expected: bool| {
        tokio::time::timeout(Duration::from_secs(2), async {
            while session.speaking_users().contains(&own) != expected {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("talking never became {expected}"));
    };
    // The loop arms a new voice session on its next pass.
    tokio::time::sleep(Duration::from_millis(200)).await;
    desktop.key(true);
    talking(true).await;

    desktop.secure_input(true).await;
    talking(false).await;

    // The key is still down, and only a fresh press may open the microphone.
    desktop.secure_input(false).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    talking(false).await;
    desktop.key(false);
    desktop.key(true);
    talking(true).await;
}
