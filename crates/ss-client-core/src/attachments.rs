//! Bounded, authenticated file transfers to the approved server only.
use crate::{Client, Error, http::read_bounded};
use base64::Engine;
use serde::Deserialize;
use ss_core::Id;

/// Desktop transfer ceiling; server policy may impose a lower limit.
pub const MAX_FILE_BYTES: usize = 25 * 1024 * 1024;
/// Verified session used for attachment transfers.
pub type AttachmentSession = crate::http::HttpSession;
/// How much room there is for a link thumbnail, in the pixels of the screen.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ThumbnailSize {
    /// A portrait or a compact card.
    Small,
    /// A full card on an ordinary screen.
    #[default]
    Medium,
    /// A full card on a high-density screen.
    Large,
}
impl std::fmt::Display for ThumbnailSize {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Small => "small",
            Self::Medium => "medium",
            Self::Large => "large",
        })
    }
}
/// A still picture the server normalized.
pub struct Still {
    /// `image/jpeg`, or `image/webp` when it is see-through in places.
    pub mime: &'static str,
    /// The encoded picture, at most 512 KiB.
    pub bytes: Vec<u8>,
}
impl Client {
    /// Capture an authenticated session for file transfers.
    pub fn attachment_session(
        &self,
    ) -> impl std::future::Future<Output = Result<AttachmentSession, Error>> {
        std::future::ready(self.http_session())
    }
}
impl AttachmentSession {
    /// Upload exactly one file. The server validates channel access, type and quota.
    pub async fn upload(&self, channel: Id, filename: String, bytes: Vec<u8>) -> Result<Id, Error> {
        if bytes.is_empty() || bytes.len() > MAX_FILE_BYTES {
            return Err(Error::Protocol("file must be between 1 byte and 25 MiB"));
        }
        let form = reqwest::multipart::Form::new()
            .text("channel_id", channel.to_string())
            .part(
                "file",
                reqwest::multipart::Part::bytes(bytes).file_name(filename),
            );
        let response = self
            .http
            .post(self.base.join("api/v1/attachments").expect("static URL"))
            .bearer_auth(&self.token)
            .multipart(form)
            .send()
            .await?;
        Self::upload_id(response).await
    }
    /// Last published picture revision for the authenticated account, including removals.
    pub async fn photo_revision(&self) -> Result<i64, Error> {
        let response = self
            .http
            .get(self.base.join("api/v1/me/photo").expect("static URL"))
            .bearer_auth(&self.token)
            .send()
            .await?;
        Ok(serde_json::from_slice(&read_bounded(response, 128).await?)?)
    }
    /// Upload a normalized picture without publishing it until UpdateProfile.
    pub async fn upload_photo(&self, jpeg: Vec<u8>) -> Result<Id, Error> {
        let response = self
            .http
            .post(self.base.join("api/v1/me/photo").expect("static URL"))
            .bearer_auth(&self.token)
            .header("Content-Type", "image/jpeg")
            .body(jpeg)
            .send()
            .await?;
        Self::upload_id(response).await
    }
    async fn upload_id(response: reqwest::Response) -> Result<Id, Error> {
        let body = read_bounded(response, 64 * 1024).await?;
        let uploaded: Uploaded = serde_json::from_slice(&body)?;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(uploaded.attachment_id)
            .map_err(|_| Error::Protocol("invalid attachment id"))?;
        Id::try_from(bytes.as_slice()).map_err(|_| Error::Protocol("invalid attachment id"))
    }
    /// Fetch a normalized still for a card linked to this visible message.
    /// The page string is only sent in the body to the verified server.
    /// `alone` when the card shows only its main image, so the server can use
    /// another of its photos if that one fails.
    pub async fn thumbnail(
        &self,
        message: Id,
        page: &str,
        slot: u8,
        alone: bool,
        size: ThumbnailSize,
    ) -> Result<Still, Error> {
        let url = self
            .base
            .join(&format!(
                "api/v1/messages/{message}/thumbnail?slot={slot}&alone={alone}&size={size}"
            ))
            .map_err(|_| Error::Protocol("invalid thumbnail origin"))?;
        let response = self
            .http
            .post(url)
            .bearer_auth(&self.token)
            .timeout(std::time::Duration::from_secs(15))
            .body(page.to_owned())
            .send()
            .await?;
        Self::still(response).await
    }

    /// Fetch a normalized still of the card's picture at `index`, counting
    /// from 0. The server has its address, so none is sent.
    pub async fn card_picture(&self, message: Id, index: u32) -> Result<Still, Error> {
        let url = self
            .base
            .join(&format!("api/v1/messages/{message}/card/pictures/{index}"))
            .map_err(|_| Error::Protocol("invalid picture origin"))?;
        let response = self
            .http
            .get(url)
            .bearer_auth(&self.token)
            .timeout(std::time::Duration::from_secs(15))
            .send()
            .await?;
        Self::still(response).await
    }

    pub(crate) async fn still(response: reqwest::Response) -> Result<Still, Error> {
        let response = response.error_for_status()?;
        let mime = match response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
        {
            Some("image/jpeg") => "image/jpeg",
            // For a picture that is see-through in places.
            Some("image/webp") => "image/webp",
            _ => return Err(Error::Protocol("invalid thumbnail format")),
        };
        let bytes = read_bounded(response, 512 * 1024).await?;
        let genuine = match mime {
            "image/jpeg" => bytes.starts_with(&[0xff, 0xd8, 0xff]),
            _ => bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"),
        };
        if !genuine {
            return Err(Error::Protocol("invalid thumbnail data"));
        }
        Ok(Still { mime, bytes })
    }

    /// Download a server attachment; arbitrary URLs and redirects are never followed.
    pub async fn download(&self, id: Id, filename: &str) -> Result<Vec<u8>, Error> {
        self.download_with_progress(id, filename, MAX_FILE_BYTES, |_| {})
            .await
    }

    /// Report cumulative received bytes. Previews can lower the ceiling even
    /// when the server omitted or misreported the attachment's size.
    pub async fn download_with_progress(
        &self,
        id: Id,
        filename: &str,
        limit: usize,
        progress: impl FnMut(usize),
    ) -> Result<Vec<u8>, Error> {
        let mut url = self.base.clone();
        url.path_segments_mut()
            .map_err(|()| Error::Protocol("invalid attachment origin"))?
            .extend(["api", "v1", "attachments", &id.to_string(), filename]);
        let response = self.http.get(url).bearer_auth(&self.token).send().await?;
        crate::http::read_with_progress(response, limit.min(MAX_FILE_BYTES), progress).await
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Uploaded {
    attachment_id: String,
}
