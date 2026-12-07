//! The two HTTPS emoji routes: `POST /api/v1/emoji` and
//! `GET /api/v1/emoji/images/{attachment_id}`, over the session's pinned
//! trust with its bearer. Errors never carry the server URL or token.
use super::CustomEmoji;
use crate::{Client, Error, http::HttpSession};
use base64::Engine;
use serde::Deserialize;
use ss_core::Id;
use std::time::Duration;

/// One image request, at most.
const IMAGE_TIMEOUT: Duration = Duration::from_secs(20);
/// One upload, at most.
const ADD_TIMEOUT: Duration = Duration::from_secs(60);
/// Wait assumed for a `429` without `Retry-After`.
const DEFAULT_WAIT: Duration = Duration::from_secs(1);
/// Largest JSON answer read from the add route.
const MAX_ANSWER: usize = 64 * 1024;

/// An authenticated handle for emoji uploads and image downloads. Reuse it
/// for a burst of images: it keeps one HTTPS connection pool. Holds the
/// session token, so it is neither `Debug` nor sent anywhere else.
pub struct EmojiHttp(HttpSession);

impl Client {
    /// A handle for the emoji HTTPS routes while connected.
    pub fn emoji_http(&self) -> Result<EmojiHttp, Error> {
        Ok(EmojiHttp(self.http_session()?))
    }
}

/// Why an image download failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ImageError {
    /// Not an image of the server's current set (`404`), or an invalid id.
    #[error("emoji image not found")]
    NotFound,
    /// The server asked to wait (`429`), for this long.
    #[error("emoji image rate limited")]
    RetryAfter(Duration),
    /// The session was refused (`401` or `403`).
    #[error("emoji image refused")]
    Unauthorized,
    /// Larger than allowed, or the transport or server failed.
    #[error("emoji image unavailable")]
    Unavailable,
}

/// Why an add failed.
#[derive(Debug, thiserror::Error)]
pub enum AddEmojiError {
    /// The server refused the add. `code` is the route's stable code (for
    /// example `name_taken`), absent from the listener's own refusals
    /// (`429` and `408` before the route); `field` is `name` or `file` when
    /// one field is at fault.
    #[error("emoji upload refused (HTTP {status}): {message}")]
    Refused {
        /// HTTP status.
        status: u16,
        /// Stable refusal code.
        code: Option<String>,
        /// Field at fault.
        field: Option<String>,
        /// The server's explanation.
        message: String,
        /// `Retry-After` of a `429`.
        retry_after: Option<Duration>,
    },
    /// No answer, or an answer that could not be read.
    #[error("emoji upload failed")]
    Failed,
}

impl EmojiHttp {
    /// Download one emoji image of at most `limit` bytes.
    pub async fn image(&self, attachment: Id, limit: usize) -> Result<Vec<u8>, ImageError> {
        let session = &self.0;
        let mut url = session.base.clone();
        url.path_segments_mut()
            .map_err(|()| ImageError::Unavailable)?
            .extend(["api", "v1", "emoji", "images", &attachment.to_string()]);
        let mut response = session
            .http
            .get(url)
            .bearer_auth(&session.token)
            .timeout(IMAGE_TIMEOUT)
            .send()
            .await
            .map_err(|_| ImageError::Unavailable)?;
        match response.status().as_u16() {
            200 => {}
            400 | 404 => return Err(ImageError::NotFound),
            401 | 403 => return Err(ImageError::Unauthorized),
            429 => return Err(ImageError::RetryAfter(retry_after(response.headers()))),
            _ => return Err(ImageError::Unavailable),
        }
        if response
            .content_length()
            .is_some_and(|length| length > limit as u64)
        {
            return Err(ImageError::Unavailable);
        }
        let mut body = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| ImageError::Unavailable)?
        {
            if body.len().saturating_add(chunk.len()) > limit {
                return Err(ImageError::Unavailable);
            }
            body.extend_from_slice(&chunk);
        }
        Ok(body)
    }

    /// Add an emoji: one multipart request, `name` then `file`, streamed by
    /// the HTTP client. Returns the emoji from the server's answer; the held
    /// set changes only when its `EmojiCreated` event arrives.
    pub async fn add(
        &self,
        name: &str,
        filename: &str,
        mime: &str,
        bytes: Vec<u8>,
    ) -> Result<CustomEmoji, AddEmojiError> {
        let session = &self.0;
        let file = reqwest::multipart::Part::bytes(bytes)
            .file_name(filename.to_owned())
            .mime_str(mime)
            .map_err(|_| AddEmojiError::Failed)?;
        let form = reqwest::multipart::Form::new()
            .text("name", name.to_owned())
            .part("file", file);
        let url = session
            .base
            .join("api/v1/emoji")
            .map_err(|_| AddEmojiError::Failed)?;
        let mut response = session
            .http
            .post(url)
            .bearer_auth(&session.token)
            .multipart(form)
            .timeout(ADD_TIMEOUT)
            .send()
            .await
            .map_err(|_| AddEmojiError::Failed)?;
        let status = response.status().as_u16();
        let wait = (status == 429).then(|| retry_after(response.headers()));
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| AddEmojiError::Failed)? {
            if body.len().saturating_add(chunk.len()) > MAX_ANSWER {
                return Err(AddEmojiError::Failed);
            }
            body.extend_from_slice(&chunk);
        }
        if status == 200 {
            let created: Created =
                serde_json::from_slice(&body).map_err(|_| AddEmojiError::Failed)?;
            return created.emoji.into_emoji().ok_or(AddEmojiError::Failed);
        }
        let refusal: Refusal = serde_json::from_slice(&body).unwrap_or_default();
        Err(AddEmojiError::Refused {
            status,
            code: refusal.code,
            field: refusal.field,
            message: refusal.error.unwrap_or_default(),
            retry_after: wait,
        })
    }
}

fn retry_after(headers: &reqwest::header::HeaderMap) -> Duration {
    headers
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u64>().ok())
        .map_or(DEFAULT_WAIT, Duration::from_secs)
}

/// `{"error", "code", "field"}`.
#[derive(Deserialize, Default)]
struct Refusal {
    error: Option<String>,
    code: Option<String>,
    field: Option<String>,
}

/// `EmojiCreated` in canonical protobuf JSON: bytes as base64, 64-bit
/// integers as strings, defaults left out.
#[derive(Deserialize)]
struct Created {
    emoji: JsonEmoji,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsonEmoji {
    id: String,
    name: String,
    attachment_id: String,
    created_by: String,
    #[serde(default)]
    created_at: JsonInt,
    mime: String,
    #[serde(default)]
    size: JsonInt,
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
    #[serde(default)]
    animated: bool,
}

#[derive(Deserialize, Default)]
#[serde(untagged)]
enum JsonInt {
    #[default]
    Absent,
    Number(i64),
    Text(String),
}

impl JsonInt {
    fn value(&self) -> Option<i64> {
        match self {
            Self::Absent => Some(0),
            Self::Number(value) => Some(*value),
            Self::Text(text) => text.parse().ok(),
        }
    }
}

impl JsonEmoji {
    fn into_emoji(self) -> Option<CustomEmoji> {
        let id = |text: &str| {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(text)
                .ok()?;
            Id::try_from(bytes.as_slice()).ok()
        };
        let emoji = ss_proto::v1::CustomEmoji {
            id: id(&self.id)?.as_bytes().to_vec().into(),
            name: self.name,
            attachment_id: id(&self.attachment_id)?.as_bytes().to_vec().into(),
            created_by: id(&self.created_by)?.as_bytes().to_vec().into(),
            created_at: self.created_at.value()?,
            mime: self.mime,
            size: u64::try_from(self.size.value()?).ok()?,
            width: self.width,
            height: self.height,
            animated: self.animated,
        };
        CustomEmoji::try_from(&emoji).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_daily_upload_quota_reports_the_full_wait() {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(reqwest::header::RETRY_AFTER, "86400".parse().unwrap());
        assert_eq!(retry_after(&headers), Duration::from_hours(24));
    }

    #[test]
    fn reads_the_add_answer_in_protobuf_json() {
        let id = Id::generate();
        let b64 = base64::engine::general_purpose::STANDARD.encode(id.as_bytes());
        let body = format!(
            r#"{{"emoji":{{"id":"{b64}","name":"partyparrot","attachmentId":"{b64}",
            "createdBy":"{b64}","createdAt":"1700000000000","mime":"image/gif",
            "size":"2048","width":64,"height":64,"animated":true}},
            "revision":"AAAA","previousRevision":"AAAA"}}"#
        );
        let created: Created = serde_json::from_str(&body).unwrap();
        let emoji = created.emoji.into_emoji().unwrap();
        assert_eq!(emoji.id, id);
        assert_eq!(emoji.name, "partyparrot");
        assert_eq!(emoji.created_at, 1_700_000_000_000);
        assert_eq!(emoji.size, 2048);
        assert!(emoji.animated);
        // Defaults are left out of canonical JSON.
        let body = format!(
            r#"{{"emoji":{{"id":"{b64}","name":"ok","attachmentId":"{b64}",
            "createdBy":"{b64}","mime":"image/png","width":32,"height":32}}}}"#
        );
        let emoji = serde_json::from_str::<Created>(&body)
            .unwrap()
            .emoji
            .into_emoji()
            .unwrap();
        assert!(!emoji.animated);
        assert_eq!(emoji.size, 0);
    }
}
