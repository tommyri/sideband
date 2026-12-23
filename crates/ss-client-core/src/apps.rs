//! PROOF OF CONCEPT, never merged. Installed apps over the authenticated session.
use crate::{Client, Error};

impl Client {
    /// One request under `/api/v1/apps`. `Ok(Err(..))` is the server's own refusal, in plain words.
    pub async fn apps(
        &self,
        method: &str,
        path: &[&str],
        query: &[(&str, String)],
        body: Option<Vec<u8>>,
    ) -> Result<Result<String, String>, Error> {
        let session = self.http_session()?;
        let mut url = session.base.join("api/v1/apps").expect("static URL");
        url.path_segments_mut()
            .map_err(|()| Error::Protocol("invalid apps origin"))?
            .extend(path);
        let method = method.parse().map_err(|_| Error::Protocol("invalid method"))?;
        let mut request = session.http.request(method, url).bearer_auth(&session.token).query(query);
        if let Some(body) = body {
            request = request.header("content-type", "application/json").body(body);
        }
        let mut response = request.send().await?;
        let good = response.status().is_success();
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            if bytes.len() + chunk.len() > 16 * 1024 * 1024 {
                return Err(Error::ResponseTooLarge);
            }
            bytes.extend_from_slice(&chunk);
        }
        let text = String::from_utf8(bytes).map_err(|_| Error::Protocol("invalid apps reply"))?;
        if good {
            return Ok(Ok(text));
        }
        let why = serde_json::from_str::<serde_json::Value>(&text)
            .ok()
            .and_then(|v| v["error"].as_str().map(str::to_owned));
        Ok(Err(why.unwrap_or_else(|| "The server couldn’t do that.".into())))
    }
}
