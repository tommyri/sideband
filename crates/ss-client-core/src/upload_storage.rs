//! Upload administration on the authenticated, pinned HTTPS session.
use crate::{Error, attachments::AttachmentSession, http::read_bounded, v1};
use reqwest::{Method, RequestBuilder, StatusCode};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use ss_core::uploads::{Bucket, Change, File, Group, Period, Policy, Sort, Usage};
use std::time::Duration;

/// Manager-only usage, policy revision and latest editor.
#[derive(Debug, Deserialize)]
pub struct Overview {
    pub policy: Policy,
    pub usage: Usage,
    pub change: Option<v1::SettingsChange>,
}

/// Member-facing upload notice. No usage, revision or editor information.
#[derive(Debug, Deserialize, Serialize)]
pub struct EffectivePeriod {
    pub period: Option<Period>,
}

/// A preview or confirmation receipt for the reviewed change.
#[derive(Debug, Deserialize, Serialize)]
pub struct Review {
    pub token: String,
    pub usage: Usage,
}

impl AttachmentSession {
    fn storage_request(&self, method: Method, suffix: &'static str) -> RequestBuilder {
        let path = format!("api/v1/server/storage{suffix}");
        let url = self.base.join(&path).expect("static storage path");
        self.http
            .request(method, url)
            .bearer_auth(&self.token)
            .timeout(Duration::from_secs(30))
    }

    /// Load the storage dashboard and the policy revision to review against.
    pub async fn upload_storage(&self) -> Result<Overview, Error> {
        read(self.storage_request(Method::GET, "")).await
    }

    /// Read only the upload lifetime visible to signed-in members.
    pub async fn upload_period(&self) -> Result<EffectivePeriod, Error> {
        read(self.storage_request(Method::GET, "/period")).await
    }

    /// List eligible files in visible channels.
    pub async fn upload_files(
        &self,
        sort: Sort,
        offset: u32,
        limit: u32,
    ) -> Result<Vec<File>, Error> {
        let request = self
            .storage_request(Method::GET, "/files")
            .query(&[("sort", sort)]);
        page(request, offset, limit).await
    }

    /// Group visible files by channel or uploader.
    pub async fn upload_breakdown(
        &self,
        group: Group,
        offset: u32,
        limit: u32,
    ) -> Result<Vec<Bucket>, Error> {
        let request = self
            .storage_request(Method::GET, "/breakdown")
            .query(&[("group", group)]);
        page(request, offset, limit).await
    }

    /// Preview the effect of this change without removing anything.
    pub async fn review_uploads(&self, change: &Change) -> Result<Review, Error> {
        self.post_storage("/review", change).await
    }

    /// Submit the reviewed proposal and its token exactly once.
    pub async fn apply_uploads(&self, change: &Change, token: &str) -> Result<Review, Error> {
        #[derive(Serialize)]
        struct Confirmation<'a> {
            change: &'a Change,
            token: &'a str,
        }
        self.post_storage("/apply", &Confirmation { change, token })
            .await
    }

    async fn post_storage(
        &self,
        suffix: &'static str,
        body: &impl Serialize,
    ) -> Result<Review, Error> {
        let request = self
            .storage_request(Method::POST, suffix)
            .header("content-type", "application/json")
            .body(serde_json::to_vec(body)?);
        read(request).await
    }
}

async fn page<T: DeserializeOwned>(
    request: RequestBuilder,
    offset: u32,
    limit: u32,
) -> Result<Vec<T>, Error> {
    if !(1..=100).contains(&limit) {
        return Err(Error::Protocol("Invalid storage page size"));
    }
    let rows: Vec<T> = read(request.query(&[("offset", offset), ("limit", limit)])).await?;
    if rows.len() > limit as usize {
        return Err(Error::Protocol("Oversized storage page"));
    }
    Ok(rows)
}

async fn read<T: DeserializeOwned>(request: RequestBuilder) -> Result<T, Error> {
    let reply = request.send().await?;
    let (code, message) = match reply.status() {
        StatusCode::CONFLICT => (
            v1::ErrorCode::Conflict,
            "The files or policy changed. Review again.",
        ),
        StatusCode::FORBIDDEN => (
            v1::ErrorCode::Forbidden,
            "Manage server permission is required.",
        ),
        StatusCode::BAD_REQUEST | StatusCode::PAYLOAD_TOO_LARGE => (
            v1::ErrorCode::Invalid,
            "Check the selected files, rule or retention period.",
        ),
        _ => {
            return Ok(serde_json::from_slice(
                &read_bounded(reply, 256 * 1024).await?,
            )?);
        }
    };
    Err(v1::Error {
        code: code.into(),
        message: message.into(),
        ..Default::default()
    }
    .into())
}
