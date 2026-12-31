//! Leaving, switching and quitting while a connected server has a request but
//! has not answered it. [`World::withhold_answers`] holds the answer until the
//! test delivers it, so no test guesses how long anything takes.
use super::*;
use crate::{commands::disconnect, onboarding::remove_server, test_support::World};
use ss_client_core::AudioSource;
use tauri::{Listener, test::MockRuntime};

type App = tauri::App<MockRuntime>;

fn desktop() -> (tempfile::TempDir, App) {
    let dir = tempfile::tempdir().unwrap();
    let app = tauri::test::mock_app();
    app.manage(AppState::open(dir.path()).unwrap());
    (dir, app)
}

/// Fails when `work` waits for an answer. The client itself gives up on a
/// request after 10 seconds.
async fn at_once<T>(what: &str, work: impl Future<Output = T>) -> T {
    tokio::time::timeout(Duration::from_secs(4), work)
        .await
        .unwrap_or_else(|_| panic!("{what} waited for the server"))
}

async fn join(app: &App, world: &World, room: Id) -> Result<(), ApiError> {
    let config = AudioConfig {
        source: AudioSource::Test,
        ..AudioConfig::default()
    };
    let (server, room) = (world.key.as_str().into(), room.to_string());
    join_with_config(&app.state::<AppState>(), server, room, config, None).await
}

/// Run `work` until it waits.
async fn begun<T>(mut work: std::pin::Pin<&mut impl Future<Output = T>>) {
    tokio::select! {
        biased;
        _ = &mut work => panic!("this did not wait"),
        () = std::future::ready(()) => {}
    }
}

async fn leave(app: &App) {
    at_once(
        "leaving voice",
        leave_voice(app.handle().clone(), app.state()),
    )
    .await
    .unwrap();
    assert!(app.state::<AppState>().voice.lock().await.is_none());
}

async fn second_room(app: &App, world: &World) -> Id {
    let client = app.state::<AppState>().client(&world.key).unwrap();
    let mut events = client.subscribe();
    let room = client
        .create_channel(v1::CreateChannel {
            name: "Second".into(),
            kind: v1::ChannelKind::Voice as i32,
            ..Default::default()
        })
        .await
        .unwrap();
    // The room itself comes in an event of its own.
    at_once("the new room", async {
        while !world.store.read().channels.contains_key(&room) {
            let _ = events.recv().await;
        }
    })
    .await;
    room
}

/// Everything the client asked for before this has been answered. An idle
/// client can send the first request before a leave, but not the second.
async fn caught_up(app: &App, world: &World) {
    let client = app.state::<AppState>().client(&world.key).unwrap();
    for _ in 0..2 {
        at_once("the client", client.list_sessions()).await.unwrap();
    }
}

/// The desktop is in `room` and the server agrees, or neither is in voice.
async fn ends_in(app: &App, world: &World, room: Option<Id>) {
    caught_up(app, world).await;
    let state = app.state::<AppState>();
    let voice = state.voice.lock().await;
    let active = voice.as_ref().filter(|v| v.server == world.key);
    assert_eq!(active.map(|v| v.session.channel()), room);
    assert_eq!(world.server.voice_members(), usize::from(room.is_some()));
    let store = world.store.read();
    let seat = store
        .own_conn
        .and_then(|conn| store.voice_states.get(&conn))
        .and_then(|seat| seat.channel_id.as_ref())
        .map(|seat| Id::try_from(seat.as_ref()).unwrap());
    assert_eq!(seat, room, "the server's answer");
    assert_eq!(store.connection, ConnectionState::Connected);
}

fn own_user(app: &App, world: &World) -> Id {
    let client = app.state::<AppState>().client(&world.key).unwrap();
    let store = client.state();
    let store = store.read();
    Id::try_from(store.own_user.as_ref().unwrap().id.as_ref()).unwrap()
}

fn cancelled(joined: Result<(), ApiError>) {
    assert_eq!(joined.unwrap_err().code, "voice_cancelled");
}

fn member(world: &World, user: Id, action: &str) -> MemberAction {
    MemberAction {
        server_id: world.key.as_str().into(),
        user_id: user.to_string(),
        action: action.into(),
        channel_id: Some(world.voice.to_string()),
        enabled: Some(true),
        volume: None,
        reason: None,
        playback_session: None,
    }
}

#[tokio::test]
async fn leaving_ends_a_join_that_is_never_answered() {
    let (_dir, app) = desktop();
    let world = World::join(&app.state::<AppState>()).await;
    world.withhold_answers();
    let (joined, ()) = tokio::join!(
        async { at_once("the join", join(&app, &world, world.voice)).await },
        async {
            world.voice_members(1).await;
            leave(&app).await;
        }
    );
    cancelled(joined);
    let state = app.state::<AppState>();
    assert!(state.voice.lock().await.is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_late_answer_to_a_join_does_not_bring_voice_back() {
    let (_dir, app) = desktop();
    let world = World::join(&app.state::<AppState>()).await;
    world.withhold_answers();
    let (joined, ()) = tokio::join!(join(&app, &world, world.voice), async {
        world.voice_members(1).await;
        leave(&app).await;
        world.answer();
    });
    cancelled(joined);
    ends_in(&app, &world, None).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn leaving_during_a_switch_ends_outside_both_rooms() {
    let (_dir, app) = desktop();
    let world = World::join(&app.state::<AppState>()).await;
    let second = second_room(&app, &world).await;
    join(&app, &world, world.voice).await.unwrap();
    world.withhold_answers();
    let (joined, ()) = tokio::join!(join(&app, &world, second), async {
        // Switching closes the first room before it asks for the next one.
        let state = app.state::<AppState>();
        while state.voice.lock().await.is_some() {
            tokio::task::yield_now().await;
        }
        leave(&app).await;
        world.answer();
    });
    cancelled(joined);
    ends_in(&app, &world, None).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_quick_joins_end_in_the_last_room() {
    let (_dir, app) = desktop();
    let world = World::join(&app.state::<AppState>()).await;
    let second = second_room(&app, &world).await;
    world.withhold_answers();
    let (first, last) = Box::pin(at_once("the last join", async {
        tokio::join!(
            async {
                let first = join(&app, &world, world.voice).await;
                // The first answer comes after the second choice.
                world.answer();
                first
            },
            async {
                world.voice_members(1).await;
                join(&app, &world, second).await
            }
        )
    }))
    .await;
    cancelled(first);
    last.unwrap();
    ends_in(&app, &world, Some(second)).await;
    leave(&app).await;
    ends_in(&app, &world, None).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn joining_leaving_and_joining_ends_in_the_second_room() {
    let (_dir, app) = desktop();
    let world = World::join(&app.state::<AppState>()).await;
    let second = second_room(&app, &world).await;
    world.withhold_answers();
    let (first, last) = Box::pin(at_once("the last join", async {
        tokio::join!(join(&app, &world, world.voice), async {
            world.voice_members(1).await;
            leave(&app).await;
            let last = join(&app, &world, second);
            let mut last = std::pin::pin!(last);
            begun(last.as_mut()).await;
            world.answer();
            last.await
        })
    }))
    .await;
    cancelled(first);
    last.unwrap();
    ends_in(&app, &world, Some(second)).await;
}

/// The second request waits for the first. It must not make a new attempt.
#[tokio::test]
async fn joining_the_same_room_twice_joins_it_once() {
    let (_dir, app) = desktop();
    let world = World::join(&app.state::<AppState>()).await;
    world.withhold_answers();
    let (first, again, ()) = tokio::join!(
        join(&app, &world, world.voice),
        join(&app, &world, world.voice),
        async {
            world.voice_members(1).await;
            world.answer();
        }
    );
    first.unwrap();
    again.unwrap();
    ends_in(&app, &world, Some(world.voice)).await;
}

#[tokio::test]
async fn a_room_that_cannot_be_joined_leaves_the_current_join_alone() {
    let (_dir, app) = desktop();
    let world = World::join(&app.state::<AppState>()).await;
    world.withhold_answers();
    let (joined, ()) = tokio::join!(join(&app, &world, world.voice), async {
        world.voice_members(1).await;
        let unknown = at_once("the refusal", join(&app, &world, Id::generate())).await;
        assert_eq!(unknown.unwrap_err().code, "invalid");
        world.answer();
    });
    joined.unwrap();
    ends_in(&app, &world, Some(world.voice)).await;
}

#[tokio::test]
async fn switching_servers_does_not_wait_for_the_one_that_hangs() {
    let (_dir, app) = desktop();
    let state = app.state::<AppState>();
    let (hanging, healthy) = (World::join(&state).await, World::join(&state).await);
    hanging.withhold_answers();
    let (first, last) = tokio::join!(join(&app, &hanging, hanging.voice), async {
        hanging.voice_members(1).await;
        at_once("the other server", join(&app, &healthy, healthy.voice)).await
    });
    cancelled(first);
    last.unwrap();
    ends_in(&app, &healthy, Some(healthy.voice)).await;
    hanging.answer();
    ends_in(&app, &hanging, None).await;
    ends_in(&app, &healthy, Some(healthy.voice)).await;
}

#[tokio::test]
async fn leaving_does_not_wait_for_its_own_answer() {
    let (_dir, app) = desktop();
    let world = World::join(&app.state::<AppState>()).await;
    join(&app, &world, world.voice).await.unwrap();
    let session = {
        let state = app.state::<AppState>();
        let voice = state.voice.lock().await;
        Arc::downgrade(&voice.as_ref().unwrap().session)
    };
    world.withhold_answers();
    leave(&app).await;
    // The audio worker and its devices are gone too.
    assert!(session.upgrade().is_none());
    world.answer();
    ends_in(&app, &world, None).await;
}

#[tokio::test]
async fn leaving_does_not_wait_for_a_moderator_action() {
    let (_dir, app) = desktop();
    let state = app.state::<AppState>();
    let world = World::join(&state).await;
    let (_other_dir, other) = desktop();
    let owner = state.client(&world.key).unwrap();
    world.join_as_guest(&owner, &other.state()).await;
    let guest = own_user(&other, &world);
    for (action, refused) in [("move", true), ("kick", false)] {
        join(&app, &world, world.voice).await.unwrap();
        world.withhold_answers();
        let done = std::cell::Cell::new(false);
        let (result, ()) = tokio::join!(
            async {
                let result = member_action(app.state(), member(&world, guest, action)).await;
                done.set(true);
                result
            },
            async {
                leave(&app).await;
                assert!(!done.get(), "nothing was answered");
                world.answer();
            }
        );
        // The guest is not in voice, so the server refuses to move them.
        assert_eq!(result.is_err(), refused, "{action}: {:?}", result.err());
        ends_in(&app, &world, None).await;
    }
    world.connections(1).await;
}

#[tokio::test]
async fn another_server_can_be_disconnected_or_removed_during_a_join() {
    let (_dir, app) = desktop();
    let state = app.state::<AppState>();
    let hanging = World::join(&state).await;
    let (first, second) = (World::join(&state).await, World::join(&state).await);
    hanging.withhold_answers();
    let (joined, ()) = tokio::join!(join(&app, &hanging, hanging.voice), async {
        hanging.voice_members(1).await;
        let id = || first.key.as_str().to_owned();
        at_once("disconnecting", disconnect(app.state(), id(), None))
            .await
            .unwrap();
        let id = second.key.as_str().to_owned();
        at_once("removing", remove_server(app.state(), id, None))
            .await
            .unwrap();
        hanging.answer();
    });
    joined.unwrap();
    ends_in(&app, &hanging, Some(hanging.voice)).await;
}

#[tokio::test]
async fn disconnecting_or_removing_a_server_ends_a_join_there() {
    for remove in [false, true] {
        let (_dir, app) = desktop();
        let state = app.state::<AppState>();
        let world = World::join(&state).await;
        world.withhold_answers();
        let (joined, ()) = tokio::join!(join(&app, &world, world.voice), async {
            world.voice_members(1).await;
            let id = world.key.as_str().to_owned();
            if remove {
                // Signing out waits for the server, for a limited time.
                let removal = remove_server(app.state(), id, None);
                tokio::time::timeout(Duration::from_secs(9), removal)
                    .await
                    .unwrap()
                    .unwrap();
            } else {
                at_once("disconnecting", disconnect(app.state(), id, None))
                    .await
                    .unwrap();
            }
        });
        cancelled(joined);
        assert!(state.voice.lock().await.is_none());
        assert!(state.client(&world.key).is_none());
        world.seat_is_freed().await;
    }
}

/// The session is ready, but its join ended before anyone could see it.
#[tokio::test]
async fn a_session_that_is_ready_too_late_is_stopped() {
    let (_dir, app) = desktop();
    let state = app.state::<AppState>();
    let world = World::join(&state).await;
    let client = state.client(&world.key).unwrap();
    let join = state.joins.begin(&world.key, world.voice);
    let config = AudioConfig {
        source: AudioSource::Test,
        ..AudioConfig::default()
    };
    let session = VoiceSession::start(&client, world.voice, config)
        .await
        .unwrap();
    let active = ActiveVoice::new(world.key.clone(), session, &client);
    let session = Arc::downgrade(&active.session);
    leave(&app).await;
    cancelled(
        publish(
            &state,
            &join,
            &client,
            active,
            ss_client_core::voice::Cue::Join,
        )
        .await,
    );
    assert!(session.upgrade().is_none());
    ends_in(&app, &world, None).await;
}

/// A member whom a moderator just moved to `second`. Voice has yet to follow.
struct Moved {
    app: App,
    world: World,
    second: Id,
    _owner: App,
    _dirs: [tempfile::TempDir; 2],
}

async fn moved() -> Moved {
    let ((dir, app), (owner_dir, owner_app)) = (desktop(), desktop());
    let owner_state = owner_app.state::<AppState>();
    let world = World::join(&owner_state).await;
    let owner = owner_state.client(&world.key).unwrap();
    let second = second_room(&owner_app, &world).await;
    let state = app.state::<AppState>();
    world.join_as_guest(&owner, &state).await;
    join(&app, &world, world.voice).await.unwrap();
    owner
        .move_user(v1::MoveUser {
            user_id: own_user(&app, &world).as_bytes().to_vec().into(),
            channel_id: second.as_bytes().to_vec().into(),
        })
        .await
        .unwrap();
    let session = Arc::clone(&state.voice.lock().await.as_ref().unwrap().session);
    at_once("the move", async {
        while session.reconcile() != (Membership::Follow { channel: second }) {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    })
    .await;
    drop((session, state, owner_state));
    Moved {
        app,
        world,
        second,
        _owner: owner_app,
        _dirs: [dir, owner_dir],
    }
}

impl Moved {
    /// Like [`ends_in`], for the member instead of the owner.
    async fn ends_in(&self, room: Option<Id>) {
        caught_up(&self.app, &self.world).await;
        let state = self.app.state::<AppState>();
        let voice = state.voice.lock().await;
        assert_eq!(voice.as_ref().map(|v| v.session.channel()), room);
        let members = self.world.server.voice_members();
        assert_eq!(members, usize::from(room.is_some()), "voice members");
        if let Some(active) = voice.as_ref() {
            assert_eq!(active.session.reconcile(), Membership::Seated);
        }
    }
}

/// A moderator moves the member, and the server does not answer while voice
/// follows. Leaving, or choosing a room, counts for more than the move.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_choice_made_while_following_a_move_stays() {
    for rejoin in [false, true] {
        let moved = moved().await;
        let (app, world) = (&moved.app, &moved.world);
        let state = app.state::<AppState>();
        world.withhold_answers();
        let operation = state.operations.try_lock().unwrap();
        tokio::join!(observe(app.handle(), &state, operation), async {
            assert!(state.voice.lock().await.is_none());
            assert!(state.joins.try_turn().is_none(), "voice did not follow");
            assert!(state.operations.try_lock().is_ok());
            if rejoin {
                let mut last = std::pin::pin!(join(app, world, world.voice));
                begun(last.as_mut()).await;
                world.answer();
                last.await.unwrap();
            } else {
                leave(app).await;
                world.answer();
            }
        });
        moved.ends_in(rejoin.then_some(world.voice)).await;
    }
}

/// The window shows a move while voice follows it, so it hears of every one
/// when it starts and when it is over, with the reason if it failed.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_window_hears_when_a_move_starts_and_how_it_ends() {
    for fails in [false, true] {
        let moved = moved().await;
        let state = moved.app.state::<AppState>();
        let (heard, events) = std::sync::mpsc::channel();
        moved.app.listen_any("ss://voice-move", move |event| {
            let event: serde_json::Value = serde_json::from_str(event.payload()).unwrap();
            heard.send(event).unwrap();
        });
        // The move is known, and then the connection is gone. The client stays
        // alive, or voice would end instead of following.
        let _lost = fails.then(|| state.clients().remove(&moved.world.key));
        let operation = state.operations.try_lock().unwrap();
        observe(moved.app.handle(), &state, operation).await;
        let next = || events.recv_timeout(Duration::from_secs(5)).unwrap();
        let (started, ended) = (next(), next());
        assert_eq!(started["serverId"], moved.world.key.as_str());
        assert_eq!(started["channelId"], moved.second.to_string());
        assert_eq!(started["ended"], false);
        assert_eq!(ended["channelId"], started["channelId"]);
        assert_eq!(ended["ended"], true);
        assert_eq!(ended["error"].is_null(), !fails);
        if fails {
            assert_eq!(ended["error"]["code"], "disconnected");
        }
    }
}

/// Voice starts to follow a move just as the person leaves.
#[tokio::test]
async fn a_leave_ends_a_follow_that_begins_beside_it() {
    let moved = moved().await;
    let state = moved.app.state::<AppState>();
    let voice = state.voice.lock().await;
    // Both wait for the voice lock, which goes to them in this order.
    let operation = state.operations.try_lock().unwrap();
    let mut following = std::pin::pin!(observe(moved.app.handle(), &state, operation));
    begun(following.as_mut()).await;
    let mut leaving = std::pin::pin!(stop(&state, None));
    begun(leaving.as_mut()).await;
    drop(voice);
    tokio::join!(following, leaving);
    moved.ends_in(None).await;
}

/// The leave comes before the follow has taken its first step.
#[tokio::test]
async fn a_follow_that_never_starts_gives_the_seat_back() {
    let moved = moved().await;
    let state = moved.app.state::<AppState>();
    let join = state.joins.begin_if_idle(&moved.world.key, moved.second);
    let previous = state.voice.lock().await.take().unwrap();
    stop(&state, None).await;
    follow(&state, &join.unwrap(), previous, moved.second)
        .await
        .unwrap();
    moved.ends_in(None).await;
}

/// The unmute waits behind another request, so the server gets it after the
/// leave and refuses it. Nobody is in voice any more to be told.
#[tokio::test]
async fn an_unmute_that_a_leave_overtakes_is_not_an_error() {
    let (_dir, app) = desktop();
    let state = app.state::<AppState>();
    let world = World::join(&state).await;
    join(&app, &world, world.voice).await.unwrap();
    set_self_state(&state, false, Some(true)).await.unwrap();
    let client = state.client(&world.key).unwrap();
    world.withhold_answers();
    let mut other = std::pin::pin!(client.list_sessions());
    begun(other.as_mut()).await;
    let mut unmuting = std::pin::pin!(set_self_state(&state, false, Some(false)));
    begun(unmuting.as_mut()).await;
    leave(&app).await;
    world.answer();
    other.await.unwrap();
    unmuting.await.unwrap();
    ends_in(&app, &world, None).await;
}

/// A join that finds voice empty must come after the leave that emptied it.
/// Otherwise the client takes that leave for a later one and drops the join.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn voice_is_not_empty_before_the_leave_is_counted() {
    let (_dir, app) = desktop();
    let state = app.state::<AppState>();
    let world = World::join(&state).await;
    join(&app, &world, world.voice).await.unwrap();
    // The leave needs the client, so it cannot be counted meanwhile.
    let clients = state.clients();
    let handle = app.handle().clone();
    let leaving = tokio::spawn(async move { stop(&handle.state(), None).await });
    let start = std::time::Instant::now();
    let mut emptied = false;
    while start.elapsed() < Duration::from_millis(100) {
        emptied |= state.voice.try_lock().is_ok_and(|voice| voice.is_none());
        std::thread::yield_now();
    }
    drop(clients);
    leaving.await.unwrap();
    assert!(!emptied, "a join could have come before the leave");
    ends_in(&app, &world, None).await;
}

/// Joins and leaves from several threads, in whatever order they come. The
/// desktop and the server agree on the outcome, and a last choice still counts.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn racing_joins_and_leaves_never_part_the_desktop_from_the_server() {
    let (_dir, app) = desktop();
    let state = app.state::<AppState>();
    let world = World::join(&state).await;
    // A cue would only make every leave take longer.
    let mut quiet = state.storage.notifications();
    quiet.dnd = true;
    state.storage.save_notifications(quiet).unwrap();
    let second = second_room(&app, &world).await;
    // The server allows a burst of 100 commands.
    for round in 0..5 {
        let mut racing = tokio::task::JoinSet::new();
        for step in 0..6 {
            let app = app.handle().clone();
            let server = world.key.as_str().to_owned();
            let room = if step % 2 == 0 { world.voice } else { second };
            racing.spawn(async move {
                let state = app.state::<AppState>();
                if (step + round) % 3 == 0 {
                    return leave_voice(app.clone(), state).await;
                }
                let config = AudioConfig {
                    source: AudioSource::Test,
                    ..AudioConfig::default()
                };
                let room = room.to_string();
                join_with_config(&state, server, room, config, None).await
            });
        }
        while let Some(result) = racing.join_next().await {
            if let Err(error) = result.unwrap() {
                assert_eq!(error.code, "voice_cancelled", "{}", error.message);
            }
        }
        caught_up(&app, &world).await;
        let room = {
            let voice = state.voice.lock().await;
            voice.as_ref().map(|v| v.session.channel())
        };
        ends_in(&app, &world, room).await;
        if round % 2 == 0 {
            join(&app, &world, second).await.unwrap();
            ends_in(&app, &world, Some(second)).await;
        } else {
            leave(&app).await;
            ends_in(&app, &world, None).await;
        }
    }
}
