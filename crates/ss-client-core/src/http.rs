//! Shared authenticated HTTPS transport using the session's verified trust.
use crate::{Client, ConnectionState, Error};
use std::time::Duration;
/// A short-lived HTTPS session. Credentials never cross the native boundary.
pub struct HttpSession {
    pub(crate) http: reqwest::Client,
    pub(crate) base: reqwest::Url,
    pub(crate) token: String,
}
impl Client {
    /// Capture the authenticated server and approved certificate for an authenticated request.
    pub(crate) fn http_session(&self) -> Result<HttpSession, Error> {
        if self.store.read().connection != ConnectionState::Connected {
            return Err(Error::Disconnected);
        }
        let session = self.auth.read().clone().ok_or(Error::Disconnected)?;
        HttpSession::verified(&self.address, session.trust, session.http_token)
    }
}
impl HttpSession {
    pub(crate) fn verified(
        address: &crate::ServerAddr,
        trust: ss_net::pins::TrustPolicy,
        token: String,
    ) -> Result<Self, Error> {
        let http = reqwest::Client::builder()
            .use_preconfigured_tls(ss_net::client::tls_config(trust)?)
            .https_only(true)
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(120))
            .build()?;
        let host = if address.host.contains(':') {
            format!("[{}]", address.host)
        } else {
            address.host.clone()
        };
        let base = reqwest::Url::parse(&format!("https://{host}:{}/", address.https_port))
            .map_err(|_| Error::Protocol("invalid attachment origin"))?;
        Ok(HttpSession { http, base, token })
    }
}
pub(crate) async fn read_bounded(
    response: reqwest::Response,
    limit: usize,
) -> Result<Vec<u8>, Error> {
    read_with_progress(response, limit, |_| {}).await
}

pub(crate) async fn read_with_progress(
    response: reqwest::Response,
    limit: usize,
    progress: impl FnMut(usize),
) -> Result<Vec<u8>, Error> {
    let response = response.error_for_status()?;
    if !response.status().is_success() {
        return Err(Error::Protocol("attachment redirect rejected"));
    }
    read_any(response, limit, progress).await
}

/// Reads the body whatever the status, for errors that explain themselves.
pub(crate) async fn read_body(response: reqwest::Response, limit: usize) -> Result<Vec<u8>, Error> {
    read_any(response, limit, |_| {}).await
}

async fn read_any(
    mut response: reqwest::Response,
    limit: usize,
    mut progress: impl FnMut(usize),
) -> Result<Vec<u8>, Error> {
    if response.content_length().is_some_and(|n| n > limit as u64) {
        return Err(Error::ResponseTooLarge);
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if body.len().saturating_add(chunk.len()) > limit {
            return Err(Error::ResponseTooLarge);
        }
        body.extend_from_slice(&chunk);
        progress(body.len());
    }
    Ok(body)
}
