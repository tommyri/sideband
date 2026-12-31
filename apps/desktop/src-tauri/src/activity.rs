//! Sends what the user is doing to the servers where they show it. What each
//! server gets is decided by [`ss_client_core::activity`].
use crate::{
    commands::{api_error, parse_server_id},
    games,
    state::{AppState, lock},
    types::ApiError,
};
use serde::Serialize;
use ss_client_core::{
    Client, ConnectionState,
    activity::{Clears, Custom, Playing, Recent, tidy},
    v1,
};
use ss_core::Id;
use ss_net::pins::ServerId;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex, Weak},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, State};

/// How often to look for games and for activities that expired.
const CHECK: Duration = Duration::from_secs(10);

/// The last presence a server took, and from which client.
type Sent = Arc<tokio::sync::Mutex<Option<(Weak<Client>, v1::SetPresence)>>>;

#[derive(Default)]
pub(crate) struct Activity {
    /// The game being played, and since when. Never saved.
    game: Mutex<Option<(String, Instant)>>,
    /// One lock for each server. The presence is read under it, so the last
    /// one sent is the current one, and a slow server delays no other.
    sent: Mutex<BTreeMap<ServerId, Sent>>,
}

impl Activity {
    fn playing(&self) -> Option<Playing> {
        lock(&self.game).as_ref().map(|(name, since)| Playing {
            name: name.clone(),
            seconds: u32::try_from(since.elapsed().as_secs()).unwrap_or(u32::MAX),
        })
    }

    /// The same game keeps its start.
    fn play(&self, game: Option<String>) {
        let mut playing = lock(&self.game);
        if playing.as_ref().map(|(name, _)| name) != game.as_ref() {
            *playing = game.map(|name| (name, Instant::now()));
        }
    }
}

/// Whether members see the same, as only the time played goes on.
pub(crate) fn same(a: &v1::SetPresence, b: &v1::SetPresence) -> bool {
    (a.status, &a.activity, a.game_seconds.is_some())
        == (b.status, &b.activity, b.game_seconds.is_some())
}

fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn account(client: &Client) -> Option<Id> {
    let store = client.state();
    let state = store.read();
    Id::try_from(state.own_user.as_ref()?.id.as_ref()).ok()
}

/// What members of `server` should see now.
pub(crate) fn presence(state: &AppState, server: &ServerId, client: &Client) -> v1::SetPresence {
    let game = state.activity.playing();
    state.storage.activity().presence(
        server.as_str(),
        account(client),
        state.storage.notifications().dnd,
        game.as_ref(),
        now(),
    )
}

/// Bring one server up to date. `again` sends even what it took before.
pub(crate) async fn send(
    state: &AppState,
    client: &Arc<Client>,
    again: bool,
) -> Result<(), ApiError> {
    let server = client.address().id().map_err(api_error)?;
    let sent = Arc::clone(
        lock(&state.activity.sent)
            .entry(server.clone())
            .or_default(),
    );
    let mut sent = sent.lock().await;
    let next = presence(state, &server, client);
    let took = sent
        .as_ref()
        .is_some_and(|(to, last)| to.ptr_eq(&Arc::downgrade(client)) && same(last, &next));
    if took && !again {
        return Ok(());
    }
    // Until the server answers, nobody knows what it has.
    *sent = None;
    client.set_presence(next.clone()).await.map_err(api_error)?;
    *sent = Some((Arc::downgrade(client), next));
    Ok(())
}

/// Bring every connected server up to date. A server that doesn't answer gets
/// another try at the next check, or when it is back.
async fn send_all(app: &AppHandle) {
    let clients: Vec<_> = app
        .state::<AppState>()
        .clients()
        .iter()
        .map(|(_, client)| Arc::clone(client))
        .filter(|client| client.state().read().connection == ConnectionState::Connected)
        .collect();
    let sends: Vec<_> = clients
        .into_iter()
        .map(|client| {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                let _ = send(&app.state::<AppState>(), &client, false).await;
            })
        })
        .collect();
    for send in sends {
        let _ = send.await;
    }
}

/// Look for games and expired activities for as long as the app runs.
pub(crate) async fn watch(app: AppHandle) {
    let mut library = games::Library::default();
    let mut check = tokio::time::interval(CHECK);
    check.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        check.tick().await;
        let state = app.state::<AppState>();
        let prefs = state.storage.activity();
        let mut changed = false;
        if prefs.custom.is_some() && prefs.custom(now()).is_none() {
            // The user can set a new one meanwhile. Only the old one goes.
            changed = state
                .storage
                .write(move |storage| {
                    storage.change_activity(|prefs| {
                        if prefs.custom(now()).is_none() {
                            prefs.custom = None;
                        }
                    })
                })
                .await
                .is_ok();
        }
        let current = state.activity.playing().map(|game| game.name);
        let found = if prefs.share_games {
            let last = current.clone();
            let looked = tauri::async_runtime::spawn_blocking(move || {
                let found = library.playing(&prefs.hidden_games, last.as_deref());
                (library, found)
            })
            .await;
            // Without an answer, start over with an empty list.
            let (kept, found) = looked.unwrap_or_default();
            library = kept;
            found
        } else {
            None
        };
        if found != current {
            state.activity.play(found);
            changed = true;
        }
        if changed {
            let _ = app.emit("ss://activity", ());
        }
        send_all(&app).await;
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityView {
    custom: Option<Custom>,
    /// Connected servers where the signed-in account shows its activity.
    servers: Vec<String>,
    /// Whether this computer can look for games.
    finds_games: bool,
    share_games: bool,
    /// The game being shown, or that would be on a server that is turned on.
    game: Option<Game>,
    hidden_games: BTreeSet<String>,
    recent: Vec<Recent>,
}

#[derive(Serialize)]
struct Game {
    name: String,
    /// Unix milliseconds.
    since: i64,
}

fn view(state: &AppState) -> ActivityView {
    let prefs = state.storage.activity();
    let found = state.activity.playing();
    ActivityView {
        custom: prefs.custom(now()).cloned(),
        servers: state
            .clients()
            .iter()
            .filter(|(id, client)| {
                account(client).is_some_and(|account| prefs.shows_on(id.as_str(), account))
            })
            .map(|(id, _)| id.as_str().to_owned())
            .collect(),
        finds_games: games::SUPPORTED,
        share_games: prefs.share_games,
        game: prefs.game(found.as_ref()).map(|game| Game {
            name: game.name.clone(),
            since: now() - i64::from(game.seconds) * 1000,
        }),
        recent: prefs.recent,
        hidden_games: prefs.hidden_games,
    }
}

/// Save a choice, tell the servers and show the result.
async fn change(
    app: &AppHandle,
    change: impl FnOnce(&mut ss_client_core::activity::Preferences) + Send + 'static,
) -> Result<ActivityView, ApiError> {
    let state = app.state::<AppState>();
    state
        .storage
        .write(move |storage| storage.change_activity(change))
        .await
        .map_err(api_error)?;
    let _ = app.emit("ss://activity", ());
    send_all(app).await;
    Ok(view(&state))
}

/// The account behind each of `servers`, which must all be connected.
fn accounts(state: &AppState, servers: &[String]) -> Result<Vec<(String, Id)>, ApiError> {
    servers
        .iter()
        .map(|server| {
            let id = parse_server_id(server)?;
            let account = state
                .client(&id)
                .and_then(|client| account(&client))
                .ok_or_else(|| ApiError::new("disconnected", "Connect to this server first."))?;
            Ok((id.as_str().to_owned(), account))
        })
        .collect()
}

#[tauri::command]
#[allow(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command arguments by value"
)]
pub fn activity_snapshot(state: State<'_, AppState>) -> ActivityView {
    view(&state)
}

/// Show the user's own words on `servers`, and on no other connected one.
#[tauri::command]
pub async fn set_activity(
    app: AppHandle,
    text: String,
    clears: Clears,
    until: Option<i64>,
    servers: Vec<String>,
) -> Result<ActivityView, ApiError> {
    let text = tidy(&text);
    if text.is_empty() {
        return Err(ApiError::new("invalid", "Write what you’re doing."));
    }
    let state = app.state::<AppState>();
    let on = accounts(&state, &servers)?;
    let connected: Vec<_> = state
        .clients()
        .iter()
        .filter_map(|(id, client)| Some((id.as_str().to_owned(), account(client)?)))
        .collect();
    change(&app, move |prefs| {
        prefs.set_custom(Custom {
            text,
            clears,
            until,
        });
        for (server, account) in &connected {
            prefs.show_on(server, *account, false);
        }
        for (server, account) in &on {
            prefs.show_on(server, *account, true);
        }
    })
    .await
}

#[tauri::command]
pub async fn clear_activity(app: AppHandle) -> Result<ActivityView, ApiError> {
    change(&app, |prefs| prefs.custom = None).await
}

#[tauri::command]
pub async fn show_activity_on(
    app: AppHandle,
    server: String,
    show: bool,
) -> Result<ActivityView, ApiError> {
    let on = accounts(&app.state::<AppState>(), &[server])?;
    change(&app, move |prefs| {
        for (server, account) in &on {
            prefs.show_on(server, *account, show);
        }
    })
    .await
}

/// `game` is the one the user just saw, so it shows without waiting for the
/// next check.
#[tauri::command]
pub async fn share_games(
    app: AppHandle,
    share: bool,
    game: Option<String>,
) -> Result<ActivityView, ApiError> {
    app.state::<AppState>()
        .activity
        .play(game.filter(|_| share));
    change(&app, move |prefs| prefs.share_games = share).await
}

#[tauri::command]
pub async fn hide_game(app: AppHandle, name: String, hide: bool) -> Result<ActivityView, ApiError> {
    change(&app, move |prefs| {
        if hide {
            prefs.hidden_games.insert(name);
        } else {
            prefs.hidden_games.remove(&name);
        }
    })
    .await
}

/// The game being played, for the user to see before they share any.
#[tauri::command]
pub async fn find_game(state: State<'_, AppState>) -> Result<Option<String>, ApiError> {
    let hidden = state.storage.activity().hidden_games;
    tauri::async_runtime::spawn_blocking(move || games::Library::default().playing(&hidden, None))
        .await
        .map_err(|error| ApiError::new("games", error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::World;

    #[tokio::test]
    async fn each_change_reaches_only_the_servers_that_are_turned_on() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::open(dir.path()).unwrap();
        let world = World::join(&state).await;
        let client = state.client(&world.key).unwrap();
        let own = account(&client).unwrap();
        let shown = || {
            let presence = world.server.registry().presence(own);
            (presence.activity, presence.game_since_ms.is_some())
        };
        let change = |change: fn(&mut ss_client_core::activity::Preferences)| {
            state.storage.change_activity(change).unwrap();
        };

        state.activity.play(Some("Hades II".into()));
        change(|prefs| prefs.share_games = true);
        send(&state, &client, false).await.unwrap();
        assert_eq!(shown(), (String::new(), false), "no server is turned on");
        state
            .storage
            .change_activity(|prefs| prefs.show_on(world.key.as_str(), own, true))
            .unwrap();
        assert_eq!(view(&state).servers, [world.key.as_str()]);
        send(&state, &client, false).await.unwrap();
        assert_eq!(shown(), ("Hades II".into(), true));

        change(|prefs| {
            prefs.custom = Some(Custom {
                text: "Dinner".into(),
                clears: Clears::Never,
                until: None,
            });
        });
        send(&state, &client, false).await.unwrap();
        assert_eq!(shown(), ("Dinner".into(), false));

        // Removing the server turns it off there.
        state
            .storage
            .forget_server(world.key.as_str(), true)
            .unwrap();
        send(&state, &client, false).await.unwrap();
        assert_eq!(shown(), (String::new(), false));
        assert_eq!(view(&state).servers, Vec::<String>::new());
    }

    #[tokio::test]
    async fn a_server_gets_the_same_presence_again_only_when_asked() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::open(dir.path()).unwrap();
        let world = World::join(&state).await;
        let client = state.client(&world.key).unwrap();
        let own = account(&client).unwrap();
        send(&state, &client, false).await.unwrap();
        // Behind the desktop's back, as a reconnect does.
        client
            .set_presence(v1::SetPresence {
                activity: "Old".into(),
                ..ss_client_core::activity::online()
            })
            .await
            .unwrap();
        let shown = || world.server.registry().presence(own).activity;
        send(&state, &client, false).await.unwrap();
        assert_eq!(shown(), "Old");
        send(&state, &client, true).await.unwrap();
        assert_eq!(shown(), "");
    }
}
