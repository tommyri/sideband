//! Cancellable attachment transfers. No bearer tokens or server URLs reach the webview.
mod downloads;
use crate::{
    commands::{api_error, parse_server_id},
    state::AppState,
    types::ApiError,
};
use base64::Engine;
pub use downloads::Downloads;
use serde::{Deserialize, Serialize};
use ss_client_core::{
    attachments::{MAX_FILE_BYTES, ThumbnailSize},
    v1,
};
use ss_core::Id;
use std::time::{Duration, Instant};
use tauri::{Manager, State};
use tokio::sync::watch;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileRequest {
    transfer: String,
    server: String,
    channel: Option<String>,
    /// Whose upload it is.
    account: Option<String>,
    attachment: Option<String>,
    filename: String,
    data: Option<String>,
    save: bool,
    preview: Option<Preview>,
    auto_preview: Option<AutoPreview>,
    progress: Option<tauri::ipc::JavaScriptChannelId>,
}
/// A picture from a message, chosen among those the server says it has.
#[derive(Deserialize)]
#[serde(untagged)]
enum Preview {
    Card {
        message: Id,
        picture: u32,
    },
    Link {
        message: Id,
        url: String,
        #[serde(default)]
        slot: u8,
        #[serde(default)]
        alone: bool,
        #[serde(default)]
        size: ThumbnailSize,
    },
    /// A picture in a post its author is still writing.
    Post {
        webhook: Id,
        post: String,
        picture: u32,
    },
}
fn error(e: impl std::fmt::Display) -> ApiError {
    ApiError::new("attachment", e.to_string())
}
fn id(value: Option<&str>) -> Result<Id, ApiError> {
    value.unwrap_or_default().parse().map_err(error)
}

fn disconnected() -> ApiError {
    ApiError::new("disconnected", "Server is disconnected")
}

/// Whether the account `own` that is signed in is the one that attached the file.
fn uploads_as(own: Option<&v1::User>, account: Option<&str>) -> bool {
    let own = own.and_then(|user| Id::try_from(user.id.as_ref()).ok());
    own.is_some() && own == account.and_then(|account| account.parse().ok())
}

fn transfer_error(err: ss_client_core::Error) -> ApiError {
    use reqwest::StatusCode as Status;
    use ss_client_core::Error as E;
    let too_large = || ApiError::new("attachment_too_large", "This file exceeds the size limit.");
    match err {
        E::ResponseTooLarge => too_large(),
        E::Http(http) => match http.status() {
            Some(Status::NOT_FOUND | Status::GONE) => ApiError::new(
                "attachment_unavailable",
                "This file has expired or was removed.",
            ),
            Some(Status::UNAUTHORIZED | Status::FORBIDDEN) => ApiError::new(
                "attachment_forbidden",
                "You do not have permission to transfer this file.",
            ),
            Some(Status::PAYLOAD_TOO_LARGE) => too_large(),
            Some(Status::TOO_MANY_REQUESTS) => busy(),
            None if http.is_timeout() => error("The transfer timed out. Try again."),
            _ => error("The file transfer failed. Try again."),
        },
        other => api_error(other),
    }
}

fn busy() -> ApiError {
    ApiError::new(
        "attachment_busy",
        "Too many transfers. Try again in a moment.",
    )
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
enum AutoPreview {
    Image,
    Video,
}

impl AutoPreview {
    fn limit(self) -> usize {
        match self {
            Self::Image => 5 * 1024 * 1024,
            Self::Video => 10 * 1024 * 1024,
        }
    }
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum FileReply {
    Data(String),
    Saved(downloads::Receipt),
}

#[tauri::command]
pub async fn attachment_transfer(
    webview: tauri::Webview,
    state: State<'_, AppState>,
    downloads: State<'_, Downloads>,
    request: FileRequest,
) -> Result<FileReply, ApiError> {
    // Dropping the channel releases its callback in the webview. Bind it even
    // for requests that fail before a network read (offline or no free slot).
    let progress = request
        .progress
        .as_ref()
        .map(|id| id.channel_on(webview.clone()));
    if request.auto_preview.is_some()
        && (request.save || request.preview.is_some() || request.data.is_some())
    {
        return Err(error("Invalid automatic preview request"));
    }
    match cancellable(
        &state,
        &request.transfer,
        transfer(&state, &request, webview, progress),
    )
    .await?
    {
        Transferred::Reply(reply) => Ok(FileReply::Data(reply)),
        Transferred::Save(pending) => {
            let file = tauri::async_runtime::spawn_blocking(move || pending.publish())
                .await
                .map_err(error)??;
            Ok(FileReply::Saved(downloads.remember(file)))
        }
    }
}

async fn cancellable(
    state: &AppState,
    key: &str,
    operation: impl Future<Output = Result<Transferred, ApiError>>,
) -> Result<Transferred, ApiError> {
    if key.is_empty() || key.len() > 100 {
        return Err(error("Invalid transfer identifier"));
    }
    let (cancel, mut cancelled) = watch::channel(false);
    {
        let mut transfers = state.transfers.lock().await;
        if transfers.len() >= 10 || transfers.contains_key(key) {
            return Err(busy());
        }
        transfers.insert(key.to_owned(), cancel);
    }
    let result = tokio::select! {
        biased;
        _ = cancelled.changed() => None,
        result = operation => Some(result),
    };
    // The registry lock orders the final commit with cancel_attachment. A
    // cancellation before this point drops any staged file, even if the
    // blocking writer was still running when its future was dropped.
    state.transfers.lock().await.remove(key);
    match result {
        Some(outcome) if !*cancelled.borrow() => outcome,
        _ => Err(ApiError::new("attachment_cancelled", "Transfer cancelled.")),
    }
}

enum Transferred {
    Reply(String),
    Save(downloads::Pending),
}

async fn transfer(
    state: &AppState,
    request: &FileRequest,
    webview: tauri::Webview,
    progress: Option<tauri::ipc::Channel<usize>>,
) -> Result<Transferred, ApiError> {
    let session = {
        let server = parse_server_id(&request.server)?;
        let client = state.client(&server).ok_or_else(disconnected)?;
        // The webview can learn late that another account has signed in.
        if request.data.is_some()
            && !uploads_as(
                client.state().read().own_user.as_ref(),
                request.account.as_deref(),
            )
        {
            return Err(disconnected());
        }
        client.attachment_session().await.map_err(api_error)?
    };
    if let Some(preview) = &request.preview {
        let still = match preview {
            Preview::Card { message, picture } => session.card_picture(*message, *picture).await,
            Preview::Link {
                message,
                url,
                slot,
                alone,
                size,
            } => session.thumbnail(*message, url, *slot, *alone, *size).await,
            Preview::Post {
                webhook,
                post,
                picture,
            } => {
                session
                    .preview_picture(*webhook, post.clone(), *picture)
                    .await
            }
        }
        .map_err(transfer_error)?;
        let data = base64::engine::general_purpose::STANDARD.encode(still.bytes);
        return Ok(Transferred::Reply(
            serde_json::json!({ "mime": still.mime, "data": data }).to_string(),
        ));
    }
    if let Some(data) = &request.data {
        if data.len() > MAX_FILE_BYTES.div_ceil(3) * 4 {
            return Err(error("Files must be at most 25 MiB"));
        }
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(data)
            .map_err(error)?;
        return session
            .upload(
                id(request.channel.as_deref())?,
                request.filename.clone(),
                bytes,
            )
            .await
            .map(|id| Transferred::Reply(id.to_string()))
            .map_err(transfer_error);
    }

    let mut last: Option<(Instant, usize)> = None;
    let bytes = session
        .download_with_progress(
            id(request.attachment.as_deref())?,
            &request.filename,
            request
                .auto_preview
                .map_or(MAX_FILE_BYTES, AutoPreview::limit),
            |received| {
                if let Some(channel) = &progress
                    && last.is_none_or(|(at, _)| at.elapsed() >= Duration::from_millis(100))
                {
                    let _ = channel.send(received);
                    last = Some((Instant::now(), received));
                }
            },
        )
        .await
        .map_err(transfer_error)?;
    if let Some(channel) = progress
        && last.is_none_or(|(_, count)| count != bytes.len())
    {
        let _ = channel.send(bytes.len());
    }
    Ok(if request.save {
        let folder = webview
            .path()
            .download_dir()
            .map_err(error)?
            .join("Sideband downloads");
        let filename = request.filename.clone();
        let pending = tauri::async_runtime::spawn_blocking(move || {
            downloads::Pending::write(&folder, &filename, &bytes)
        })
        .await
        .map_err(error)??;
        Transferred::Save(pending)
    } else {
        Transferred::Reply(base64::engine::general_purpose::STANDARD.encode(bytes))
    })
}

#[tauri::command]
pub async fn saved_attachment(
    downloads: State<'_, Downloads>,
    id: Id,
    action: downloads::Action,
) -> Result<(), ApiError> {
    let file = downloads.lookup(id)?;
    tauri::async_runtime::spawn_blocking(move || file.perform(action))
        .await
        .map_err(error)?
}

#[tauri::command]
pub async fn cancel_attachment(
    state: State<'_, AppState>,
    transfer: String,
) -> Result<(), ApiError> {
    if let Some(cancel) = state.transfers.lock().await.get(&transfer) {
        let _ = cancel.send(true);
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_limits_and_transfer_failures_are_distinct() {
        assert_eq!(AutoPreview::Image.limit(), 5 * 1024 * 1024);
        assert_eq!(AutoPreview::Video.limit(), 10 * 1024 * 1024);
        for (status, expected) in [
            (404, "attachment_unavailable"),
            (410, "attachment_unavailable"),
            (403, "attachment_forbidden"),
            (413, "attachment_too_large"),
            (429, "attachment_busy"),
            (500, "attachment"),
        ] {
            let response = tauri::http::Response::builder()
                .status(status)
                .body(Vec::<u8>::new())
                .unwrap();
            let err = reqwest::Response::from(response)
                .error_for_status()
                .unwrap_err();
            assert_eq!(transfer_error(err.into()).code, expected);
        }
        assert_eq!(
            transfer_error(ss_client_core::Error::ResponseTooLarge).code,
            "attachment_too_large"
        );
    }

    #[tokio::test]
    async fn cancellation_at_completion_discards_the_staged_file_and_releases_the_slot() {
        let folder = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let state = AppState::open(data.path()).unwrap();
        let result = cancellable(&state, "notes", async {
            let file = downloads::Pending::write(folder.path(), "notes.txt", b"abc")?;
            state.transfers.lock().await["notes"].send(true).unwrap();
            Ok(Transferred::Save(file))
        })
        .await;
        assert!(matches!(result, Err(e) if e.code == "attachment_cancelled"));
        assert!(state.transfers.lock().await.is_empty());
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
    }

    #[test]
    fn an_upload_belongs_to_the_account_that_attached_the_file() {
        let user = |id: Id| v1::User {
            id: id.as_bytes().to_vec().into(),
            ..Default::default()
        };
        let (mine, other) = (Id::generate(), Id::generate());
        let account = mine.to_string();
        assert!(uploads_as(Some(&user(mine)), Some(&account)));
        assert!(!uploads_as(Some(&user(other)), Some(&account)));
        assert!(!uploads_as(None, Some(&account)));
        assert!(!uploads_as(Some(&user(mine)), None));
    }

    #[test]
    fn preview_requires_a_message_instead_of_a_standalone_image_url() {
        let url = "https://example.com/image";
        assert!(serde_json::from_value::<Preview>(serde_json::json!(url)).is_err());
        let id = Id::generate();
        let preview: Preview =
            serde_json::from_value(serde_json::json!({"message": id.to_string(), "url": url}))
                .unwrap();
        assert!(
            matches!(preview, Preview::Link { message, slot: 0, alone: false, .. } if message == id)
        );
        let preview: Preview = serde_json::from_value(
            serde_json::json!({"message": id.to_string(), "url": url, "alone": true, "size": "large"}),
        )
        .unwrap();
        assert!(matches!(
            preview,
            Preview::Link {
                alone: true,
                size: ThumbnailSize::Large,
                ..
            }
        ));
        for (name, expected) in [
            ("small", ThumbnailSize::Small),
            ("medium", ThumbnailSize::Medium),
            ("viewer", ThumbnailSize::Viewer),
        ] {
            let value = serde_json::json!({"message": id.to_string(), "url": url, "size": name});
            let preview: Preview = serde_json::from_value(value).unwrap();
            assert!(matches!(preview, Preview::Link { size, .. } if size == expected));
        }
        let preview: Preview =
            serde_json::from_value(serde_json::json!({"message": id.to_string(), "picture": 2}))
                .unwrap();
        assert!(matches!(preview, Preview::Card { message, picture: 2 } if message == id));
    }
}
