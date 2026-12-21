//! Gifbox is only contacted by the server. The native client never accepts a
//! provider URL or key, including when the server returns a redirect.
use crate::{Client, Error, http::read_bounded};
use base64::Engine;
use ss_core::gifs::{Gif, max_bytes, valid_id};

impl Client {
    /// Search the authenticated server's GIF catalog. Empty means featured.
    pub async fn search_gifs(&self, query: &str) -> Result<Vec<Gif>, Error> {
        let session = self.http_session()?;
        let response = session
            .http
            .post(session.base.join("api/v1/gifs/search").expect("static URL"))
            .bearer_auth(&session.token)
            .body(query.to_owned())
            .send()
            .await?;
        let results: Vec<Gif> = serde_json::from_slice(&read_bounded(response, 32 * 1024).await?)?;
        if results.len() > 12
            || results
                .iter()
                .any(|item| !valid_id(&item.id) || item.title.chars().count() > 160)
        {
            return Err(Error::Protocol("invalid GIF results"));
        }
        Ok(results)
    }

    /// Request a single silent MP4. A withdrawn post is distinct from a retryable failure.
    pub async fn gif_media(
        &self,
        id: &str,
        small: bool,
    ) -> Result<Option<(String, Vec<u8>)>, Error> {
        if !valid_id(id) {
            return Err(Error::Protocol("invalid GIF identifier"));
        }
        let session = self.http_session()?;
        let mut url = session.base;
        url.path_segments_mut()
            .map_err(|()| Error::Protocol("invalid server origin"))?
            .extend([
                "api",
                "v1",
                "gifs",
                if small { "preview" } else { "media" },
                id,
            ]);
        let response = session
            .http
            .get(url)
            .bearer_auth(&session.token)
            .send()
            .await?;
        if response.status() == reqwest::StatusCode::GONE {
            return Ok(None);
        }
        let response = response.error_for_status()?;
        let title = response
            .headers()
            .get("x-sideband-gif-title")
            .filter(|v| v.len() <= 1024)
            .and_then(|v| {
                base64::engine::general_purpose::STANDARD
                    .decode(v.as_bytes())
                    .ok()
            })
            .and_then(|v| String::from_utf8(v).ok())
            .ok_or(Error::Protocol("invalid GIF title"))?;
        let bytes = read_bounded(response, max_bytes(small)).await?;
        if bytes.get(4..8) != Some(b"ftyp") {
            return Err(Error::Protocol("invalid GIF video"));
        }
        Ok(Some((title, bytes)))
    }
}
