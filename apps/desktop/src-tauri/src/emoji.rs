//! Custom emoji (#78) for the webview: the set of each server, kept in step
//! by `ss-client-core` and saved on disk, its images through the
//! `sideband-emoji:` scheme ([`scheme`]), and add, remove and limit
//! commands. No token or server URL reaches the webview: images are local
//! addresses, and uploads and downloads run here.
//!
//! Commands: `get_emoji`, `add_emoji`, `remove_emoji`, `set_emoji_limits`.
//! Event: `ss://emoji` ([`EmojiEvent`]) after the set or limits change.
pub mod scheme;
pub mod store;
#[cfg(test)]
mod tests;

use crate::{
    commands::parse_server_id,
    state::{AppState, lock},
};
use base64::Engine;
use serde::{Deserialize, Serialize};
use ss_client_core::{
    Client, ClientEvent, ConnectionState,
    emoji::{
        AddEmojiError, CustomEmoji, EmojiChange, EmojiHttp, EmojiLimits, EmojiSet, ImageError,
    },
};
use ss_core::Id;
use ss_net::pins::ServerId;
use std::{
    collections::HashMap,
    future::Future,
    pin::Pin,
    sync::{Arc, Weak},
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::{
    sync::{OwnedMutexGuard, broadcast},
    time::Instant,
};
use ts_rs::TS;

/// Event name for [`EmojiEvent`].
pub const EVENT: &str = "ss://emoji";
/// Largest image the app sends; the server's own limit is usually far lower.
const MAX_UPLOAD: usize = ss_client_core::attachments::MAX_FILE_BYTES;
/// Longest wait between failed fetches of a stale set.
const MAX_RETRY: Duration = Duration::from_mins(1);
/// Retry a failed catalog write even when the server sends no more events.
const SAVE_RETRY: Duration = Duration::from_secs(5);

/// An HTTPS handle with the client and snapshot generation it was made for.
type Session = (Weak<Client>, u64, Arc<EmojiHttp>);

/// Emoji state shared by commands, the sync tasks and the scheme handler.
pub struct Emoji {
    pub store: Arc<store::Store>,
    pub queues: scheme::Queues,
    /// One HTTPS handle per server for image bursts, with the client and
    /// snapshot it was made for.
    http: std::sync::Mutex<HashMap<String, Session>>,
}

impl Emoji {
    pub fn open(root: std::path::PathBuf) -> Self {
        Self {
            store: Arc::new(store::Store::new(root, store::CAP)),
            queues: scheme::Queues::default(),
            http: std::sync::Mutex::default(),
        }
    }

    /// Forget a removed server: its set, cached images and queue.
    pub async fn forget(&self, server: &ServerId) {
        let publication = self.store.publication(server).await;
        drop(self.clear(server, publication).await);
    }

    /// Remove the cache and return the lock if a set was removed, so its
    /// replacement notification is ordered with the next session.
    async fn clear(
        &self,
        server: &ServerId,
        publication: OwnedMutexGuard<()>,
    ) -> Option<OwnedMutexGuard<()>> {
        self.queues.forget(server);
        lock(&self.http).remove(server.as_str());
        let store = self.store.clone();
        let server = server.clone();
        tokio::task::spawn_blocking(move || {
            let had_set = store.set(&server).is_some();
            let _ = store.forget(&server);
            had_set.then_some(publication)
        })
        .await
        .ok()
        .flatten()
    }

    fn http_for(&self, client: &Arc<Client>) -> Option<Arc<EmojiHttp>> {
        let key = client.address().id().ok()?;
        let generation = client.state().read().generation;
        let mut cache = lock(&self.http);
        if let Some((owner, made, http)) = cache.get(key.as_str())
            && *made == generation
            && owner
                .upgrade()
                .is_some_and(|owner| Arc::ptr_eq(&owner, client))
        {
            return Some(http.clone());
        }
        let http = Arc::new(client.emoji_http().ok()?);
        cache.insert(
            key.as_str().to_owned(),
            (Arc::downgrade(client), generation, http.clone()),
        );
        Some(http)
    }

    fn forget_http(&self, server: &ServerId) {
        lock(&self.http).remove(server.as_str());
    }
}

/// Downloads through the connected client of each server.
struct Live<'a> {
    state: &'a AppState,
}

impl scheme::Source for Live<'_> {
    fn fetch<'a>(
        &'a self,
        server: &'a ServerId,
        attachment: Id,
        limit: usize,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<u8>, ImageError>> + Send + 'a>> {
        Box::pin(async move {
            let client = self.state.client(server).ok_or(ImageError::Unavailable)?;
            let http = self
                .state
                .emoji
                .http_for(&client)
                .ok_or(ImageError::Unavailable)?;
            let result = http.image(attachment, limit).await;
            if matches!(result, Err(ImageError::Unauthorized)) {
                self.state.emoji.forget_http(server);
            }
            result
        })
    }
}

/// Registers the `sideband-emoji:` scheme on the app.
pub fn register<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder.register_asynchronous_uri_scheme_protocol(
        scheme::SCHEME,
        |context, request, responder| {
            let app = context.app_handle().clone();
            tauri::async_runtime::spawn(async move {
                let response = if let Some(state) = app.try_state::<AppState>() {
                    let source = Live { state: &state };
                    scheme::Images {
                        store: &state.emoji.store,
                        queues: &state.emoji.queues,
                        source: &source,
                    }
                    .respond(&request)
                    .await
                } else {
                    let mut unavailable = tauri::http::Response::new(Vec::new());
                    *unavailable.status_mut() = tauri::http::StatusCode::SERVICE_UNAVAILABLE;
                    unavailable
                };
                responder.respond(response);
            });
        },
    )
}

/// One custom emoji for the webview, with the local addresses of its image.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct EmojiView {
    pub id: String,
    /// Lowercase; typed as `:name:`.
    pub name: String,
    pub attachment_id: String,
    /// User id of the member or bot who added it.
    pub created_by: String,
    /// Unix milliseconds.
    #[ts(type = "number")]
    pub created_at: i64,
    /// `image/png`, `image/jpeg` or `image/gif`.
    pub mime: String,
    #[ts(type = "number")]
    pub size: u64,
    pub width: u32,
    pub height: u32,
    pub animated: bool,
    /// `sideband-emoji:` address of the image.
    pub src: String,
    /// Address of a still image for reduced motion: the first frame of an
    /// animated emoji, otherwise the image itself.
    pub still_src: String,
}

impl EmojiView {
    fn new(server: &ServerId, emoji: &CustomEmoji) -> Self {
        Self {
            id: emoji.id.to_string(),
            name: emoji.name.clone(),
            attachment_id: emoji.attachment_id.to_string(),
            created_by: emoji.created_by.to_string(),
            created_at: emoji.created_at,
            mime: emoji.mime.clone(),
            size: emoji.size,
            width: emoji.width,
            height: emoji.height,
            animated: emoji.animated,
            src: scheme::url(server, emoji.attachment_id, false),
            still_src: scheme::url(server, emoji.attachment_id, emoji.animated),
        }
    }
}

/// Adjustable emoji limits, or the operator's ceilings for them.
#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct EmojiLimitsView {
    #[ts(type = "number")]
    pub image_bytes: u64,
    pub frames: u32,
    pub emoji: u32,
    pub adds_per_10_minutes: u32,
}

impl From<EmojiLimits> for EmojiLimitsView {
    fn from(limits: EmojiLimits) -> Self {
        Self {
            image_bytes: limits.image_bytes,
            frames: limits.frames,
            emoji: limits.emoji,
            adds_per_10_minutes: limits.adds_per_10_minutes,
        }
    }
}

/// A server's emoji set as `get_emoji` returns it.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct EmojiSetView {
    /// Whether the server has custom emoji (`custom-emoji`). Hide adding
    /// and management when false. While disconnected, whether a saved set
    /// exists.
    pub supported: bool,
    /// Whether the set is known to match the server's. False while a fetch
    /// is due or running, or while disconnected.
    pub current: bool,
    /// Oldest first. Empty until a set was fetched or loaded.
    pub emoji: Vec<EmojiView>,
    /// Limits in force, absent until a set was fetched.
    pub limits: Option<EmojiLimitsView>,
    /// The operator's ceilings, absent until a set was fetched.
    pub ceilings: Option<EmojiLimitsView>,
}

fn set_view(
    server: &ServerId,
    set: Option<&EmojiSet>,
    supported: bool,
    current: bool,
) -> EmojiSetView {
    EmojiSetView {
        supported,
        current,
        emoji: set
            .map(|set| {
                set.emoji
                    .iter()
                    .map(|e| EmojiView::new(server, e))
                    .collect()
            })
            .unwrap_or_default(),
        limits: set.map(|set| set.limits.into()),
        ceilings: set.map(|set| set.ceilings.into()),
    }
}

/// What changed, in `ss://emoji`.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub enum EmojiChangeView {
    /// An emoji was added.
    Created { emoji: EmojiView },
    /// An emoji was removed: show its `:name:` as text.
    Deleted { emoji: EmojiView },
    /// The limits in force changed.
    Limits {
        limits: EmojiLimitsView,
        ceilings: EmojiLimitsView,
    },
    /// The whole set may have changed; call `get_emoji` again.
    Replaced,
}

/// `ss://emoji` payload.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct EmojiEvent {
    pub server_id: String,
    pub change: EmojiChangeView,
}

/// Field an add refusal is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub enum EmojiField {
    Name,
    File,
}

/// Why an emoji command failed. The add route's codes (`02-protocol.md`,
/// "Custom emoji") keep their names; the rest come from the control
/// protocol or the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub enum EmojiErrorCode {
    UploadInvalid,
    NameMissing,
    FieldOrder,
    FileMissing,
    FieldUnexpected,
    NameLength,
    NameInvalid,
    NameReserved,
    NameBuiltIn,
    NameTaken,
    NameHeld,
    EmojiLimitReached,
    Unauthorized,
    Forbidden,
    ImageTooLarge,
    ImageType,
    ImageAnimatedPng,
    ImageDimensions,
    ImageFrames,
    ImageUnreadable,
    EmojiRateLimited,
    UploadRateLimited,
    TooManyTransfers,
    UploadQuota,
    /// A request rate limit without a more specific code.
    RateLimited,
    Internal,
    /// No such emoji (remove).
    NotFound,
    /// A value out of range (limits) or another invalid request.
    Invalid,
    Conflict,
    /// The request took too long; its outcome may be unknown.
    Timeout,
    /// The server has no custom emoji.
    Unsupported,
    /// The server is not connected.
    Disconnected,
    /// Not a known server id.
    InvalidServer,
    /// Anything else, a transport failure included.
    Failed,
}

/// A failed emoji command, for showing next to the field at fault.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct EmojiError {
    pub code: EmojiErrorCode,
    /// The server's explanation, or the app's.
    pub message: String,
    /// The field at fault, if one is.
    pub field: Option<EmojiField>,
    /// How long to wait before trying again, for rate limits.
    #[ts(type = "number | null")]
    pub retry_after_ms: Option<u64>,
}

impl EmojiError {
    fn new(code: EmojiErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            field: None,
            retry_after_ms: None,
        }
    }

    fn on(mut self, field: EmojiField) -> Self {
        self.field = Some(field);
        self
    }

    fn disconnected() -> Self {
        Self::new(
            EmojiErrorCode::Disconnected,
            "That server is not connected.",
        )
    }
}

fn millis(wait: Duration) -> u64 {
    u64::try_from(wait.as_millis()).unwrap_or(u64::MAX)
}

/// A control-protocol failure of `DeleteEmoji` or `SetEmojiLimits`.
fn command_error(error: ss_client_core::Error) -> EmojiError {
    use ss_client_core::{Error, v1::ErrorCode};
    match error {
        Error::Server {
            code,
            message,
            retry_after,
            ..
        } => {
            let code = match ErrorCode::try_from(code) {
                Ok(ErrorCode::Unauthenticated) => EmojiErrorCode::Unauthorized,
                Ok(ErrorCode::Forbidden) => EmojiErrorCode::Forbidden,
                Ok(ErrorCode::NotFound) => EmojiErrorCode::NotFound,
                Ok(ErrorCode::Invalid) => EmojiErrorCode::Invalid,
                Ok(ErrorCode::RateLimited) => EmojiErrorCode::RateLimited,
                Ok(ErrorCode::Conflict) => EmojiErrorCode::Conflict,
                Ok(ErrorCode::Internal) => EmojiErrorCode::Internal,
                _ => EmojiErrorCode::Failed,
            };
            EmojiError {
                retry_after_ms: retry_after.map(millis),
                ..EmojiError::new(code, message)
            }
        }
        Error::Disconnected => EmojiError::disconnected(),
        Error::Timeout => EmojiError::new(
            EmojiErrorCode::Timeout,
            "The server did not answer in time. The change may still have happened.",
        ),
        _ => EmojiError::new(EmojiErrorCode::Failed, "The request failed."),
    }
}

/// A refusal of `POST /api/v1/emoji`, or a failure to reach it.
fn add_error(error: AddEmojiError) -> EmojiError {
    match error {
        AddEmojiError::Refused {
            status,
            code,
            field,
            message,
            retry_after,
        } => {
            let typed = code
                .as_deref()
                .and_then(|code| {
                    serde_json::from_value::<EmojiErrorCode>(serde_json::Value::from(code)).ok()
                })
                .unwrap_or(match status {
                    401 => EmojiErrorCode::Unauthorized,
                    403 => EmojiErrorCode::Forbidden,
                    408 => EmojiErrorCode::Timeout,
                    413 => EmojiErrorCode::ImageTooLarge,
                    429 => EmojiErrorCode::RateLimited,
                    _ => EmojiErrorCode::Failed,
                });
            let field = match field.as_deref() {
                Some("name") => Some(EmojiField::Name),
                Some("file") => Some(EmojiField::File),
                _ => None,
            };
            let message = if message.is_empty() {
                "The server refused the emoji.".to_owned()
            } else {
                message
            };
            EmojiError {
                code: typed,
                message,
                field,
                retry_after_ms: retry_after.map(millis),
            }
        }
        AddEmojiError::Failed => EmojiError::new(
            EmojiErrorCode::Failed,
            "The emoji could not be uploaded. Check the connection and try again.",
        ),
    }
}

fn server(value: &str) -> Result<ServerId, EmojiError> {
    parse_server_id(value)
        .map_err(|_| EmojiError::new(EmojiErrorCode::InvalidServer, "Invalid server identity."))
}

/// The connected client of `server`, when it has custom emoji.
fn emoji_client(state: &AppState, server: &ServerId) -> Result<Arc<Client>, EmojiError> {
    let client = state.client(server).ok_or_else(EmojiError::disconnected)?;
    let view = client.state();
    let view = view.read();
    if view.connection != ConnectionState::Connected {
        return Err(EmojiError::disconnected());
    }
    if !view.emoji.supported() {
        return Err(EmojiError::new(
            EmojiErrorCode::Unsupported,
            "This server has no custom emoji.",
        ));
    }
    drop(view);
    Ok(client)
}

/// The set of a server: the connected client's, or the one saved on disk.
pub(crate) async fn emoji_set(state: &AppState, server: &ServerId) -> EmojiSetView {
    // A live client knows whether the server has custom emoji even before
    // it holds a set; its set wins over the saved copy once it holds one.
    let mut live_supported = None;
    if let Some(client) = state.client(server) {
        let view = client.state();
        let view = view.read();
        if !matches!(
            view.connection,
            ConnectionState::Disconnected | ConnectionState::Failed(_)
        ) {
            let supported = view.emoji.supported();
            if view.emoji.set().is_some() || !supported {
                let current = view.connection == ConnectionState::Connected
                    && !view.emoji.stale()
                    && !view.emoji.fetching();
                return set_view(
                    server,
                    view.emoji.set().map(|set| &**set),
                    supported,
                    current,
                );
            }
            live_supported = Some(supported);
        }
    }
    let store = state.emoji.store.clone();
    let key = server.clone();
    let saved = tokio::task::spawn_blocking(move || store.set(&key))
        .await
        .ok()
        .flatten();
    let supported = live_supported.unwrap_or(saved.is_some());
    set_view(server, saved.as_deref(), supported, false)
}

#[tauri::command]
pub async fn get_emoji(
    state: State<'_, AppState>,
    server_id: String,
) -> Result<EmojiSetView, EmojiError> {
    let server = server(&server_id)?;
    Ok(emoji_set(&state, &server).await)
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct AddEmojiInput {
    pub server_id: String,
    /// The name without colons; the server lowercases it.
    pub name: String,
    /// The image file, base64. PNG, JPEG or GIF.
    pub data: String,
}

#[tauri::command]
pub async fn add_emoji(
    state: State<'_, AppState>,
    input: AddEmojiInput,
) -> Result<EmojiView, EmojiError> {
    add(&state, input).await
}

pub(crate) async fn add(state: &AppState, input: AddEmojiInput) -> Result<EmojiView, EmojiError> {
    let server = server(&input.server_id)?;
    let file = |code, message: &str| Err(EmojiError::new(code, message).on(EmojiField::File));
    if input.data.len() > MAX_UPLOAD.div_ceil(3) * 4 {
        return file(EmojiErrorCode::ImageTooLarge, "The image is too large.");
    }
    let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(input.data.as_bytes()) else {
        return file(
            EmojiErrorCode::UploadInvalid,
            "The image could not be read.",
        );
    };
    if bytes.is_empty() {
        return file(EmojiErrorCode::ImageUnreadable, "The image is empty.");
    }
    let Some(mime) = scheme::sniff(&bytes) else {
        return file(EmojiErrorCode::ImageType, "Use a PNG, JPEG or GIF image.");
    };
    let client = emoji_client(state, &server)?;
    let http = client
        .emoji_http()
        .map_err(|_| EmojiError::disconnected())?;
    drop(client);
    let extension = mime.trim_start_matches("image/");
    let emoji = http
        .add(
            input.name.trim(),
            &format!("emoji.{extension}"),
            mime,
            bytes,
        )
        .await
        .map_err(add_error)?;
    Ok(EmojiView::new(&server, &emoji))
}

#[tauri::command]
pub async fn remove_emoji(
    state: State<'_, AppState>,
    server_id: String,
    emoji_id: String,
) -> Result<(), EmojiError> {
    let server = server(&server_id)?;
    let id: Id = emoji_id
        .parse()
        .map_err(|_| EmojiError::new(EmojiErrorCode::Invalid, "Invalid emoji id."))?;
    emoji_client(&state, &server)?
        .delete_emoji(id)
        .await
        .map_err(command_error)
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct SetEmojiLimitsInput {
    pub server_id: String,
    /// Each value present is from 1 to its ceiling; absent keeps it.
    #[ts(optional, type = "number")]
    pub image_bytes: Option<u64>,
    #[ts(optional)]
    pub frames: Option<u32>,
    #[ts(optional)]
    pub emoji: Option<u32>,
    #[ts(optional)]
    pub adds_per_10_minutes: Option<u32>,
}

#[tauri::command]
pub async fn set_emoji_limits(
    state: State<'_, AppState>,
    input: SetEmojiLimitsInput,
) -> Result<EmojiLimitsView, EmojiError> {
    let server = server(&input.server_id)?;
    emoji_client(&state, &server)?
        .set_emoji_limits(ss_client_core::v1::SetEmojiLimits {
            image_bytes: input.image_bytes,
            frames: input.frames,
            emoji: input.emoji,
            adds_per_10_minutes: input.adds_per_10_minutes,
        })
        .await
        .map(EmojiLimitsView::from)
        .map_err(command_error)
}

/// Keeps one client's emoji set in step and on disk for as long as it is
/// the server's client: gives back the saved copy, fetches whenever the set
/// is stale (with growing waits after failures), saves every change, drops
/// cached images of removed emoji and tells the webview.
pub(crate) fn watch(
    app: AppHandle,
    server: ServerId,
    client: Weak<Client>,
    events: broadcast::Receiver<ClientEvent>,
) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let notify = |change: EmojiChangeView| {
            let _ = app.emit(
                EVENT,
                EmojiEvent {
                    server_id: server.as_str().to_owned(),
                    change,
                },
            );
        };
        follow(&state, &server, &client, events, notify).await;
    });
}

/// The body of [`watch`], without the app handle.
pub(crate) async fn follow(
    state: &AppState,
    server: &ServerId,
    client: &Weak<Client>,
    mut events: broadcast::Receiver<ClientEvent>,
    notify: impl Fn(EmojiChangeView),
) {
    let store = state.emoji.store.clone();
    let seeded = seed_saved(state, server, client, &notify).await;
    let mut save_after = (!seeded).then(|| Instant::now() + SAVE_RETRY);
    let mut retry = Duration::ZERO;
    let mut fetch_after: Option<Instant> = None;
    // Fetches in a row that ended stale again (an event held meanwhile did
    // not chain). A few are normal under churn; more wait like failures.
    let mut unsettled = 0_u32;
    let mut cleared = false;
    loop {
        let Some(live) = current_client(state, server, client) else {
            return;
        };
        let (connected, supported, behind) = {
            let view = live.state();
            let view = view.read();
            (
                view.connection == ConnectionState::Connected,
                view.emoji.supported(),
                view.emoji.stale(),
            )
        };
        let now = Instant::now();
        if save_after.is_some_and(|at| at <= now) {
            let store = store.clone();
            let key = server.clone();
            let saved = tokio::task::spawn_blocking(move || store.flush(&key)).await;
            save_after = (!matches!(saved, Ok(Ok(())))).then(|| Instant::now() + SAVE_RETRY);
        }
        if fetch_after.is_some_and(|at| at <= now) {
            fetch_after = None;
        }
        if supported {
            cleared = false;
        }
        if connected && !supported && !cleared {
            let publication = store.publication(server).await;
            if current_client(state, server, client).is_none() {
                return;
            }
            if let Some(_publication) = state.emoji.clear(server, publication).await
                && current_client(state, server, client).is_some()
            {
                notify(EmojiChangeView::Replaced);
            }
            cleared = true;
        } else if connected && behind && fetch_after.is_none() {
            let settled = match live.sync_emoji().await {
                Ok(_) if !live.state().read().emoji.stale() => {
                    unsettled = 0;
                    true
                }
                Ok(_) => {
                    unsettled += 1;
                    unsettled < 3
                }
                Err(_) => false,
            };
            if settled {
                retry = Duration::ZERO;
            } else {
                retry = (retry * 2).clamp(Duration::from_secs(1), MAX_RETRY);
                fetch_after = Some(Instant::now() + retry);
            }
        }
        drop(live);
        let deadline = fetch_after.into_iter().chain(save_after).min();
        let Some(event) = next_event(&mut events, deadline).await else {
            continue;
        };
        let change = match event {
            Ok(ClientEvent::EmojiChanged(change)) => change,
            Ok(ClientEvent::Resynced | ClientEvent::Connection(ConnectionState::Connected)) => {
                fetch_after = None;
                continue;
            }
            Ok(_) => continue,
            // Missed events: save whatever the client now holds.
            Err(broadcast::error::RecvError::Lagged(_)) => EmojiChange::Replaced,
            Err(broadcast::error::RecvError::Closed) => return,
        };
        if !publish(state, server, client, change, &notify).await {
            save_after.get_or_insert_with(|| Instant::now() + SAVE_RETRY);
        }
    }
}

/// Restore the saved set, retry pending persistence, and publish any events
/// that arrived between Welcome and seeding. False schedules another write.
async fn seed_saved(
    state: &AppState,
    server: &ServerId,
    client: &Weak<Client>,
    notify: &impl Fn(EmojiChangeView),
) -> bool {
    let (saved, persisted) = {
        let store = state.emoji.store.clone();
        let server = server.clone();
        tokio::task::spawn_blocking(move || (store.set(&server), store.flush(&server).is_ok()))
            .await
            .unwrap_or_default()
    };
    if let (Some(saved), Some(live)) = (saved, client.upgrade()) {
        // Events held since Welcome are chained onto the saved copy as it is
        // taken; save and announce the result when they moved it on.
        let moved = live.seed_emoji((*saved).clone())
            && live
                .state()
                .read()
                .emoji
                .set()
                .is_some_and(|held| **held != *saved);
        drop(live);
        if moved && !publish(state, server, client, EmojiChange::Replaced, notify).await {
            return false;
        }
    }
    persisted
}

async fn next_event(
    events: &mut broadcast::Receiver<ClientEvent>,
    deadline: Option<Instant>,
) -> Option<Result<ClientEvent, broadcast::error::RecvError>> {
    if let Some(at) = deadline {
        tokio::select! {
            biased;
            () = tokio::time::sleep_until(at) => None,
            event = events.recv() => Some(event),
        }
    } else {
        Some(events.recv().await)
    }
}

fn current_client(
    state: &AppState,
    server: &ServerId,
    owner: &Weak<Client>,
) -> Option<Arc<Client>> {
    state
        .client(server)
        .filter(|live| owner.ptr_eq(&Arc::downgrade(live)))
}

/// Saves the client's set after `change` and updates the image cache.
async fn publish(
    state: &AppState,
    server: &ServerId,
    client: &Weak<Client>,
    change: EmojiChange,
    notify: &impl Fn(EmojiChangeView),
) -> bool {
    let publication = state.emoji.store.publication(server).await;
    let Some(set) = current_client(state, server, client)
        .and_then(|live| live.state().read().emoji.set().cloned())
    else {
        return true;
    };
    let view = match &change {
        EmojiChange::Created(emoji) => EmojiChangeView::Created {
            emoji: EmojiView::new(server, emoji),
        },
        EmojiChange::Deleted(emoji) => EmojiChangeView::Deleted {
            emoji: EmojiView::new(server, emoji),
        },
        EmojiChange::LimitsChanged => EmojiChangeView::Limits {
            limits: set.limits.into(),
            ceilings: set.ceilings.into(),
        },
        EmojiChange::Replaced => EmojiChangeView::Replaced,
        EmojiChange::Stale | EmojiChange::Unchanged => return true,
    };
    let store = state.emoji.store.clone();
    let owner = server.clone();
    // The disk job keeps the lock if the awaiting watcher is cancelled.
    let Ok((_publication, saved)) = tokio::task::spawn_blocking(move || {
        let saved = store.save_set(&owner, set);
        (publication, saved)
    })
    .await
    else {
        return false;
    };
    if current_client(state, server, client).is_some() {
        notify(view);
    }
    saved.is_ok()
}
