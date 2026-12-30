//! The files that apps come in, over HTTPS with the session's pinned trust.
//!
//! Which apps a server has, and what they keep, are commands and events on the
//! control stream. The rules are in `docs/plan/notes/app-file.md`.
use crate::{
    Client, Error,
    http::{HttpSession, read_body},
};
use serde::Deserialize;
use ss_core::Id;

/// Largest file an app comes in.
pub const MAX_FILE: usize = 4 * 1024 * 1024;
/// Largest JSON answer about a file.
const MAX_ANSWER: usize = 64 * 1024;

/// What a file says about its app.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct AppFound {
    /// What it is called.
    pub name: String,
    /// The author's number for this version.
    pub version: String,
    /// What the author calls themselves.
    pub author: String,
}

/// Why a file couldn't be checked, saved or fetched.
#[derive(Debug, thiserror::Error)]
pub enum FileError {
    /// The server won't use this file.
    #[error("{text}")]
    Unusable {
        /// Which of the reasons in `app-file.md`, such as `changed`.
        code: String,
        /// More about it. For `mistake`, this is for the app's author.
        text: String,
        /// The app on this server that it is about.
        app: Option<String>,
    },
    /// Someone changed or updated the app since.
    #[error("someone changed this app at the same time")]
    Conflict,
    /// The app is gone, or this member may not do this.
    #[error("the app is gone, or you can't do this")]
    Denied,
    /// Not connected, no answer, or one that makes no sense.
    #[error(transparent)]
    Client(#[from] Error),
}

impl From<reqwest::Error> for FileError {
    fn from(error: reqwest::Error) -> Self {
        // After a file was sent, nobody knows whether the server used it.
        Self::Client(if error.is_timeout() {
            Error::Timeout
        } else if error.is_connect() || error.is_request() {
            Error::Disconnected
        } else {
            Error::Http(error)
        })
    }
}

#[derive(Deserialize)]
struct Installed {
    id: Id,
}

#[derive(Deserialize)]
struct Problem {
    error: String,
    code: Option<String>,
    app: Option<String>,
}

impl Client {
    /// Ask whether `file` can be installed, or used to update `app`. Saves nothing.
    pub async fn check_app_file(
        &self,
        app: Option<Id>,
        file: Vec<u8>,
    ) -> Result<AppFound, FileError> {
        let session = self.http_session()?;
        let app = app.map(|app| app.to_string());
        let path = app.as_deref().into_iter().chain(["check"]);
        let request = session.http.post(session.apps_url(path)?);
        answer(sent(&session, request, file).await?).await
    }

    /// Install an app for everyone, or only for those with one of `roles`. Its
    /// posts go to `channel`.
    pub async fn install_app(
        &self,
        file: Vec<u8>,
        roles: Option<&[Id]>,
        channel: Option<Id>,
    ) -> Result<Id, FileError> {
        let session = self.http_session()?;
        let mut url = session.apps_url([])?;
        if let Some(roles) = roles {
            let roles: Vec<_> = roles.iter().map(ToString::to_string).collect();
            url.query_pairs_mut().append_pair("roles", &roles.join(","));
        }
        if let Some(channel) = channel {
            url.query_pairs_mut()
                .append_pair("channel", &channel.to_string());
        }
        let request = session.http.post(url);
        let installed: Installed = answer(sent(&session, request, file).await?).await?;
        Ok(installed.id)
    }

    /// Replace the version of `app` that had `revision`.
    pub async fn update_app(&self, app: Id, revision: u32, file: Vec<u8>) -> Result<(), FileError> {
        let session = self.http_session()?;
        let mut url = session.apps_url([app.to_string().as_str(), "file"])?;
        url.query_pairs_mut()
            .append_pair("revision", &revision.to_string());
        let request = session.http.put(url);
        sent(&session, request, file).await.map(drop)
    }

    /// Get the file of an app here, which must have this SHA-256.
    pub async fn app_file(&self, app: Id, hash: &[u8]) -> Result<Vec<u8>, FileError> {
        let session = self.http_session()?;
        let request = session
            .http
            .get(session.apps_url([app.to_string().as_str(), "file"])?)
            .bearer_auth(&session.token);
        let response = accepted(request.send().await?).await?;
        let file = read_body(response, MAX_FILE).await?;
        if ring::digest::digest(&ring::digest::SHA256, &file).as_ref() == hash {
            Ok(file)
        } else {
            // It was updated just now. `AppsUpdated` brings the new hash.
            Err(FileError::Conflict)
        }
    }
}

impl HttpSession {
    fn apps_url<'a>(&self, path: impl IntoIterator<Item = &'a str>) -> Result<reqwest::Url, Error> {
        let mut url = self.base.clone();
        url.path_segments_mut()
            .map_err(|()| Error::Protocol("invalid server address"))?
            .extend(["api", "v1", "apps"].into_iter().chain(path));
        Ok(url)
    }
}

async fn sent(
    session: &HttpSession,
    request: reqwest::RequestBuilder,
    file: Vec<u8>,
) -> Result<reqwest::Response, FileError> {
    if file.len() > MAX_FILE {
        return Err(too_large());
    }
    let request = request
        .bearer_auth(&session.token)
        .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
        .body(file);
    accepted(request.send().await?).await
}

fn too_large() -> FileError {
    FileError::Unusable {
        code: "too_large".into(),
        text: "the file is larger than 4 MB".into(),
        app: None,
    }
}

/// The answer, unless it says why not.
async fn accepted(response: reqwest::Response) -> Result<reqwest::Response, FileError> {
    match response.status().as_u16() {
        200..=299 => Ok(response),
        400 => {
            let body = read_body(response, MAX_ANSWER).await?;
            let problem: Problem = serde_json::from_slice(&body)
                .map_err(|_| Error::Protocol("invalid answer about an app"))?;
            Err(FileError::Unusable {
                code: problem.code.unwrap_or_default(),
                text: problem.error,
                app: problem.app,
            })
        }
        401 | 403 | 404 => Err(FileError::Denied),
        409 => Err(FileError::Conflict),
        413 => Err(too_large()),
        _ => match response.error_for_status() {
            Err(error) => Err(Error::Http(error).into()),
            Ok(_) => Err(Error::Protocol("unexpected answer about an app").into()),
        },
    }
}

async fn answer<T: serde::de::DeserializeOwned>(
    response: reqwest::Response,
) -> Result<T, FileError> {
    let body = read_body(response, MAX_ANSWER).await?;
    serde_json::from_slice(&body).map_err(|_| Error::Protocol("invalid answer about an app").into())
}
