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
use ss_client_core::attachments::MAX_FILE_BYTES;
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
    attachment: Option<String>,
    filename: String,
    data: Option<String>,
    save: bool,
    preview: Option<String>,
    auto_preview: Option<AutoPreview>,
    progress: Option<tauri::ipc::JavaScriptChannelId>,
}
fn error(e: impl std::fmt::Display) -> ApiError {
    ApiError::new("attachment", e.to_string())
}
fn id(value: Option<&str>) -> Result<Id, ApiError> {
    value.unwrap_or_default().parse().map_err(error)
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
    if let Some(url) = &request.preview {
        return preview_image(url).await.map(Transferred::Reply);
    }
    let session = {
        let server = parse_server_id(&request.server)?;
        state
            .client(&server)
            .ok_or_else(|| error("Server is disconnected"))?
            .attachment_session()
            .await
            .map_err(api_error)?
    };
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
// External preview images are opt-in, credential-free and restricted to public
// HTTPS addresses. Resolve once, validate every answer, and pin DNS for the socket.
async fn preview_image(value: &str) -> Result<String, ApiError> {
    const MAX: usize = 4 * 1024 * 1024;
    let url = reqwest::Url::parse(value).map_err(error)?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port_or_known_default() != Some(443)
    {
        return Err(error(
            "Preview images require a public HTTPS URL on port 443",
        ));
    }
    let host = url
        .host_str()
        .ok_or_else(|| error("Missing image host"))?
        .trim_matches(['[', ']']);
    let addresses: Vec<_> = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        tokio::net::lookup_host((host, 443)),
    )
    .await
    .map_err(error)?
    .map_err(error)?
    .collect();
    if addresses.is_empty()
        || addresses
            .iter()
            .any(|a| !ss_net::public_address::is_public(a.ip()))
    {
        return Err(error("Preview images cannot access private networks"));
    }
    let http = reqwest::Client::builder()
        .https_only(true)
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .resolve_to_addrs(host, &addresses)
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(error)?;
    let mut response = http
        .get(url.clone())
        .header("Accept", "image/png,image/jpeg,image/gif,image/webp")
        .send()
        .await
        .map_err(error)?
        .error_for_status()
        .map_err(error)?;
    if !response.status().is_success() {
        return Err(error("Image redirects are not followed"));
    }
    let mime = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_owned();
    if !matches!(
        mime.as_str(),
        "image/png" | "image/jpeg" | "image/gif" | "image/webp"
    ) {
        return Err(error("Unsupported preview image type"));
    }
    if response
        .content_length()
        .is_some_and(|len| len > MAX as u64)
    {
        return Err(error("Preview image is too large"));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(error)? {
        if bytes.len().saturating_add(chunk.len()) > MAX {
            return Err(error("Preview image is too large"));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(serde_json::json!({ "mime": mime, "data": base64::engine::general_purpose::STANDARD.encode(bytes) }).to_string())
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

    #[tokio::test]
    async fn preview_images_reject_credentials_schemes_and_private_hosts() {
        for url in [
            "http://example.com/image",
            "file:///etc/passwd",
            "https://user:pass@example.com/image",
            "https://example.com:444/image",
            "https://127.0.0.1/image",
            "https://[::1]/image",
        ] {
            assert!(preview_image(url).await.is_err(), "{url}");
        }
    }
}
