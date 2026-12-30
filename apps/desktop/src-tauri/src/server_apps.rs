//! The apps on a server (#87, #243): which there are, what they keep, and
//! installing and managing them. [`crate::apps`] runs their code.
//!
//! The webview follows the apps with `watch_apps` and `watch_app`, and hears
//! about them in `ss://apps`. After [`AppsEvent::Again`] it asks for
//! everything once more: the connection is new, or events were missed.
use std::sync::{Arc, Weak};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ss_client_core::{Client, ClientEvent, ConnectionState, apps::FileError, v1};
use ss_core::Id;
use ss_net::pins::ServerId;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::broadcast;
use ts_rs::TS;

use crate::{
    commands::{api_error, parse_server_id},
    state::AppState,
    types::ApiError,
};

/// Event name for [`AppsPayload`].
pub const EVENT: &str = "ss://apps";
/// The server lists this in its features when it can have apps.
pub(crate) const FEATURE: &str = "apps";

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct AppsPayload {
    pub server_id: String,
    pub event: AppsEvent,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub enum AppsEvent {
    /// Nothing is followed any more. Ask again for all of it.
    Again,
    /// All apps this member may know about.
    List { apps: Vec<ServerApp> },
    /// What an app keeps, or what changed in it.
    Update { update: AppUpdateView },
    /// The app is gone, or this member can't use it any more.
    #[serde(rename_all = "camelCase")]
    Ended { watch_id: u32 },
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ServerApp {
    pub id: String,
    pub name: String,
    pub version: String,
    /// What the author calls themselves. Nobody has checked it.
    pub author: String,
    /// SHA-256 of its file, in hex.
    pub hash: String,
    pub places: Vec<AppPlaceName>,
    pub can_use: bool,
    pub installed_by: String,
    /// Only for someone who manages apps.
    pub settings: Option<AppSettingsView>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub enum AppPlaceName {
    Line,
    Card,
    Beside,
    Room,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct AppSettingsView {
    pub revision: u32,
    pub everyone: bool,
    /// Without `everyone`, those with one of these roles can use it.
    pub role_ids: Vec<String>,
    /// The channel that gets its posts.
    pub post_channel: Option<String>,
    #[ts(type = "number")]
    pub installed_at: i64,
    /// Set together: it was removed, and is deleted for good later.
    #[ts(type = "number | null")]
    pub removed_at: Option<i64>,
    #[ts(type = "number | null")]
    pub deletes_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct AppUpdateView {
    pub watch_id: u32,
    /// Forget everything from before.
    pub reset: bool,
    /// Another part follows. Show nothing new until the last one.
    pub more: bool,
    pub round: Option<AppRoundView>,
    pub manager: Option<bool>,
    pub lists: Vec<AppListView>,
    /// The channel of the chat beside it, when this member may read it.
    pub chat: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct AppRoundView {
    pub day: String,
    #[ts(type = "number")]
    pub opens: i64,
    #[ts(type = "number")]
    pub closes: i64,
    pub open: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct AppListView {
    pub name: String,
    pub entries: Vec<AppEntryView>,
    pub removed: Vec<String>,
    /// Replaces the earlier one. `None` when it hasn't changed.
    pub facts: Option<AppFactsView>,
}

/// A part is `None` while this member may not know it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct AppFactsView {
    pub count: Option<u32>,
    pub who: Option<Vec<String>>,
    pub waiting: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct AppEntryView {
    pub id: String,
    pub by: String,
    #[ts(type = "number")]
    pub at: i64,
    #[ts(type = "number | null")]
    pub changed: Option<i64>,
    /// Every field.
    #[ts(type = "Record<string, unknown>")]
    pub item: Map<String, Value>,
}

/// One change to what an app keeps.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub enum AppChangeInput {
    Add {
        list: String,
        /// Chosen by whoever may have to send it again: the same id is never
        /// saved twice. It must be random. Without it, one is made here.
        #[ts(optional)]
        id: Option<String>,
        #[ts(type = "Record<string, unknown>")]
        item: Map<String, Value>,
    },
    Edit {
        list: String,
        id: String,
        #[ts(type = "Record<string, unknown>")]
        to: Map<String, Value>,
    },
    Remove {
        list: String,
        id: String,
    },
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct AppFoundView {
    pub name: String,
    pub version: String,
    pub author: String,
}

fn shown(id: &[u8]) -> Option<String> {
    Id::try_from(id).ok().map(|id| id.to_string())
}

fn all_shown(ids: &[bytes::Bytes]) -> Vec<String> {
    ids.iter().filter_map(|id| shown(id)).collect()
}

fn hex(bytes: &[u8]) -> String {
    data_encoding::HEXLOWER.encode(bytes)
}

fn server_app(app: v1::InstalledApp) -> Option<ServerApp> {
    let places = app
        .places
        .iter()
        .filter_map(|place| match v1::AppPlace::try_from(*place).ok()? {
            v1::AppPlace::Line => Some(AppPlaceName::Line),
            v1::AppPlace::Card => Some(AppPlaceName::Card),
            v1::AppPlace::Beside => Some(AppPlaceName::Beside),
            v1::AppPlace::Room => Some(AppPlaceName::Room),
            v1::AppPlace::Unspecified => None,
        })
        .collect();
    Some(ServerApp {
        id: shown(&app.id)?,
        name: app.name,
        version: app.version,
        author: app.author,
        hash: hex(&app.file_hash),
        places,
        can_use: app.can_use,
        installed_by: shown(&app.installed_by).unwrap_or_default(),
        settings: app.settings.map(|settings| AppSettingsView {
            revision: settings.revision,
            everyone: settings.everyone,
            role_ids: all_shown(&settings.role_ids),
            post_channel: settings.post_channel_id.as_deref().and_then(shown),
            installed_at: settings.installed_at,
            removed_at: settings.removed_at,
            deletes_at: settings.deletes_at,
        }),
    })
}

fn update_view(update: v1::AppUpdate) -> AppUpdateView {
    let members = |members: v1::AppMembers| all_shown(&members.user_ids);
    let entry = |entry: v1::AppEntry| {
        Some(AppEntryView {
            id: shown(&entry.id)?,
            by: shown(&entry.by)?,
            at: entry.at,
            changed: entry.changed,
            item: serde_json::from_str(&entry.item).ok()?,
        })
    };
    AppUpdateView {
        watch_id: update.watch_id,
        reset: update.reset,
        more: update.more,
        round: update.round.map(|round| AppRoundView {
            day: round.day,
            opens: round.opens,
            closes: round.closes,
            open: round.open,
        }),
        manager: update.manager,
        chat: update.chat.and_then(|chat| shown(&chat.channel?.id)),
        lists: update
            .lists
            .into_iter()
            .map(|list| AppListView {
                name: list.name,
                entries: list.entries.into_iter().filter_map(entry).collect(),
                removed: all_shown(&list.removed),
                facts: list.facts.map(|facts| AppFactsView {
                    count: facts.count,
                    who: facts.who.map(members),
                    waiting: facts.waiting.map(members),
                }),
            })
            .collect(),
    }
}

/// What the webview should hear about `event`.
fn event_view(event: ClientEvent) -> Option<AppsEvent> {
    match event {
        ClientEvent::AppsUpdated(apps) => Some(AppsEvent::List {
            apps: apps.into_iter().filter_map(server_app).collect(),
        }),
        ClientEvent::AppUpdate(update) => Some(AppsEvent::Update {
            update: update_view(*update),
        }),
        ClientEvent::AppWatchEnded(watch_id) => Some(AppsEvent::Ended { watch_id }),
        ClientEvent::Connection(ConnectionState::Connected) => Some(AppsEvent::Again),
        _ => None,
    }
}

/// Tells the webview about the apps for as long as `client` is the server's.
pub(crate) fn watch(
    app: AppHandle,
    server: ServerId,
    client: Weak<Client>,
    mut events: broadcast::Receiver<ClientEvent>,
) {
    tauri::async_runtime::spawn(async move {
        let mut event = Some(AppsEvent::Again);
        loop {
            let current = app.state::<AppState>().client(&server);
            if !current.is_some_and(|current| client.ptr_eq(&Arc::downgrade(&current))) {
                return;
            }
            if let Some(event) = event {
                let payload = AppsPayload {
                    server_id: server.as_str().to_owned(),
                    event,
                };
                let _ = app.emit(EVENT, payload);
            }
            event = match events.recv().await {
                Ok(event) => event_view(event),
                Err(broadcast::error::RecvError::Lagged(_)) => Some(AppsEvent::Again),
                Err(broadcast::error::RecvError::Closed) => return,
            };
        }
    });
}

fn client(state: &AppState, server: &str) -> Result<Arc<Client>, ApiError> {
    state
        .client(&parse_server_id(server)?)
        .ok_or_else(|| ApiError::new("disconnected", "That server is not connected."))
}

fn parsed(id: &str) -> Result<Id, ApiError> {
    id.parse()
        .map_err(|_| ApiError::new("invalid_id", "Identifier must be a ULID"))
}

fn wire(id: Id) -> bytes::Bytes {
    id.as_bytes().to_vec().into()
}

fn wire_id(id: &str) -> Result<bytes::Bytes, ApiError> {
    parsed(id).map(wire)
}

/// `CONFLICT` has a code of its own, as in other settings.
fn command_error(error: ss_client_core::Error) -> ApiError {
    match error {
        ss_client_core::Error::Server { code, message, .. }
            if code == v1::ErrorCode::Conflict as i32 =>
        {
            ApiError::new("conflict", message)
        }
        error => api_error(error),
    }
}

/// `code` is one of those in `docs/plan/notes/app-file.md`, with `app_` before
/// it. `detail` is the app here that it is about.
fn file_error(error: FileError) -> ApiError {
    match error {
        FileError::Unusable { code, text, app } => {
            let mut error = ApiError::new(format!("app_{code}"), text);
            error.detail = app;
            error
        }
        FileError::Conflict => ApiError::new("conflict", error.to_string()),
        FileError::Denied => ApiError::new("forbidden", error.to_string()),
        FileError::Client(error) => api_error(error),
    }
}

/// A role that can be chosen for an app. The one everybody has isn't.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct AppRole {
    pub id: String,
    pub name: String,
}

fn roles(state: &ss_client_core::State) -> Vec<AppRole> {
    let mut roles: Vec<_> = state
        .roles
        .iter()
        .filter(|(_, role)| !role.is_default)
        .collect();
    // The highest first, as in the list of roles.
    roles.sort_by_key(|(id, role)| (std::cmp::Reverse(role.position), **id));
    let role = |(id, role): (&Id, &v1::Role)| AppRole {
        id: id.to_string(),
        name: role.name.clone(),
    };
    roles.into_iter().map(role).collect()
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value, reason = "Tauri injects owned values")]
pub fn app_roles(state: State<'_, AppState>, server_id: String) -> Result<Vec<AppRole>, ApiError> {
    let client = client(&state, &server_id)?;
    let state = client.state();
    let state = state.read();
    Ok(roles(&state))
}

/// Follow which apps the server has. They come in `ss://apps`.
#[tauri::command]
pub async fn watch_apps(state: State<'_, AppState>, server_id: String) -> Result<(), ApiError> {
    let client = client(&state, &server_id)?;
    client.watch_apps(v1::WatchApps {}).await.map_err(api_error)
}

/// Follow what an app keeps: in the open round, or in the one of `round`.
#[tauri::command]
pub async fn watch_app(
    state: State<'_, AppState>,
    server_id: String,
    app_id: String,
    watch_id: u32,
    round: Option<String>,
) -> Result<(), ApiError> {
    let command = v1::WatchApp {
        app_id: wire_id(&app_id)?,
        watch_id,
        round,
    };
    let client = client(&state, &server_id)?;
    client.watch_app(command).await.map_err(api_error)
}

#[tauri::command]
pub async fn unwatch_app(
    state: State<'_, AppState>,
    server_id: String,
    watch_id: u32,
) -> Result<(), ApiError> {
    let client = client(&state, &server_id)?;
    let command = v1::UnwatchApp { watch_id };
    client.unwatch_app(command).await.map_err(api_error)
}

/// Save changes to what an app keeps: all of them, or none.
#[tauri::command]
pub async fn change_app(
    state: State<'_, AppState>,
    server_id: String,
    app_id: String,
    round: Option<String>,
    changes: Vec<AppChangeInput>,
) -> Result<(), ApiError> {
    let command = v1::ChangeApp {
        app_id: wire_id(&app_id)?,
        round,
        changes: changes
            .into_iter()
            .map(app_change)
            .collect::<Result<_, _>>()?,
    };
    let client = client(&state, &server_id)?;
    client.change_app(command).await.map_err(command_error)
}

fn app_change(change: AppChangeInput) -> Result<v1::AppChange, ApiError> {
    use v1::app_change::Change;
    let change = match change {
        AppChangeInput::Add { list, id, item } => {
            let id = if let Some(id) = id {
                wire_id(&id)?
            } else {
                // Not a ULID made in the usual way, which would tell the time.
                let mut id = [0; 16];
                getrandom::fill(&mut id)
                    .map_err(|_| ApiError::new("random", "This computer has no random numbers."))?;
                id.to_vec().into()
            };
            Change::Add(v1::AppAdd {
                list,
                id,
                item: Value::Object(item).to_string(),
            })
        }
        AppChangeInput::Edit { list, id, to } => Change::Edit(v1::AppEdit {
            list,
            id: wire_id(&id)?,
            to: Value::Object(to).to_string(),
        }),
        AppChangeInput::Remove { list, id } => Change::Remove(v1::AppRemove {
            list,
            id: wire_id(&id)?,
        }),
    };
    Ok(v1::AppChange {
        change: Some(change),
    })
}

/// Choose who can use an app, everyone or those with one of `roles`, and where
/// it posts.
#[tauri::command]
pub async fn set_app_access(
    state: State<'_, AppState>,
    server_id: String,
    app_id: String,
    revision: u32,
    roles: Option<Vec<String>>,
    channel: Option<String>,
) -> Result<(), ApiError> {
    let command = v1::SetAppAccess {
        post_channel_id: channel.as_deref().map(wire_id).transpose()?,
        app_id: wire_id(&app_id)?,
        revision,
        everyone: roles.is_none(),
        role_ids: roles
            .unwrap_or_default()
            .iter()
            .map(|role| wire_id(role))
            .collect::<Result<_, _>>()?,
    };
    let client = client(&state, &server_id)?;
    client.set_app_access(command).await.map_err(command_error)
}

/// Take an app away from everyone. It can be brought back for 7 days.
#[tauri::command]
pub async fn remove_app(
    state: State<'_, AppState>,
    server_id: String,
    app_id: String,
) -> Result<(), ApiError> {
    let app_id = wire_id(&app_id)?;
    let client = client(&state, &server_id)?;
    let command = v1::RemoveApp { app_id };
    client.remove_app(command).await.map_err(command_error)
}

#[tauri::command]
pub async fn restore_app(
    state: State<'_, AppState>,
    server_id: String,
    app_id: String,
) -> Result<(), ApiError> {
    let app_id = wire_id(&app_id)?;
    let client = client(&state, &server_id)?;
    let command = v1::RestoreApp { app_id };
    client.restore_app(command).await.map_err(command_error)
}

/// Delete a removed app and everything in it, for good.
#[tauri::command]
pub async fn delete_app(
    state: State<'_, AppState>,
    server_id: String,
    app_id: String,
) -> Result<(), ApiError> {
    let app_id = wire_id(&app_id)?;
    let client = client(&state, &server_id)?;
    let command = v1::DeleteApp { app_id };
    client.delete_app(command).await.map_err(command_error)
}

/// Whether the server would install this file, or update `app_id` with it.
#[tauri::command]
pub async fn check_app_file(
    state: State<'_, AppState>,
    server_id: String,
    app_id: Option<String>,
    file: String,
) -> Result<AppFoundView, ApiError> {
    let app = app_id.as_deref().map(parsed).transpose()?;
    let client = client(&state, &server_id)?;
    let found = client.check_app_file(app, file.into_bytes()).await;
    let found = found.map_err(file_error)?;
    Ok(AppFoundView {
        name: found.name,
        version: found.version,
        author: found.author,
    })
}

/// Install an app for everyone, or for those with one of `roles`. Its posts go
/// to `channel`. Returns its id.
#[tauri::command]
pub async fn install_app(
    state: State<'_, AppState>,
    server_id: String,
    file: String,
    roles: Option<Vec<String>>,
    channel: Option<String>,
) -> Result<String, ApiError> {
    let channel = channel.as_deref().map(parsed).transpose()?;
    let roles = roles
        .map(|roles| roles.iter().map(|role| parsed(role)).collect())
        .transpose()?
        .map(|roles: Vec<Id>| roles);
    let client = client(&state, &server_id)?;
    let installed = client.install_app(file.into_bytes(), roles.as_deref(), channel);
    let id = installed.await.map_err(file_error)?;
    Ok(id.to_string())
}

#[tauri::command]
pub async fn update_app(
    state: State<'_, AppState>,
    server_id: String,
    app_id: String,
    revision: u32,
    file: String,
) -> Result<(), ApiError> {
    let app = parsed(&app_id)?;
    let client = client(&state, &server_id)?;
    let updated = client.update_app(app, revision, file.into_bytes());
    updated.await.map_err(file_error)
}

/// The file of an app here, which must have this hash.
#[tauri::command]
pub async fn app_file(
    state: State<'_, AppState>,
    server_id: String,
    app_id: String,
    hash: String,
) -> Result<String, ApiError> {
    let app = parsed(&app_id)?;
    let hash = data_encoding::HEXLOWER
        .decode(hash.as_bytes())
        .map_err(|_| ApiError::new("invalid_id", "Not a hash"))?;
    let client = client(&state, &server_id)?;
    let file = client.app_file(app, &hash).await.map_err(file_error)?;
    String::from_utf8(file).map_err(|_| ApiError::new("app_not_an_app", "The file isn't text."))
}

#[cfg(test)]
mod tests;
