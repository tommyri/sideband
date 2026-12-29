//! Webhook metadata and one-time creation URLs over the approved server identity.
use crate::{
    Client, Error,
    attachments::{Still, ThumbnailSize},
    http::{HttpSession, read_body, read_bounded},
    v1,
};
use base64::Engine;
use serde::Deserialize;
use ss_core::Id;

/// Metadata never contains the posting credential.
pub struct WebhookMetadata {
    /// Webhook identifier and cursor.
    pub id: Id,
    /// Destination text channel.
    pub channel_id: Id,
    /// Default bot display name.
    pub name: String,
    /// Creator.
    pub created_by: Id,
    /// Unix milliseconds.
    pub created_at: i64,
    /// Revocation time in Unix milliseconds.
    pub revoked_at: Option<i64>,
    /// Groups of posts that wait to go out as one message.
    pub waiting: Vec<WaitingGroup>,
}
/// Posts that wait to go out as one message.
pub struct WaitingGroup {
    /// Names it for [`Client::post_waiting_group`].
    pub id: Id,
    /// The sender's name for the group.
    pub name: String,
    /// How many posts have arrived.
    pub posts: u32,
    /// When it goes out unless more arrive, in Unix milliseconds.
    pub posts_at: i64,
}
/// One-time secret returned only from creation. Deliberately not Debug or persisted.
pub struct CreatedWebhookUrl {
    /// Created webhook.
    pub id: Id,
    /// HTTPS posting URL, including its secret token.
    pub url: String,
}
/// Largest body a webhook accepts.
const MAX_POST: usize = 64 * 1024;

/// Something the server says about a place in a post, such as `card[2].link`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct PostNote {
    /// The place, counting from 0.
    pub at: String,
    /// What to fix, or what the server changed.
    #[serde(alias = "problem", alias = "change")]
    pub note: String,
}

/// A post as members would see it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ShownPost {
    /// Name shown for the post.
    pub name: String,
    /// Plain text, shown when there is no card.
    pub content: String,
    /// Checked card. Empty without one.
    pub card: Vec<v1::CardPart>,
    /// Name of the topic members could follow.
    pub topic: Option<String>,
    /// The post alone in its group.
    pub group: Option<v1::PostGroup>,
    /// What the server changed in the card.
    pub changes: Vec<PostNote>,
}

/// The server's answer to a post that is only being previewed.
#[derive(Debug, Clone, PartialEq)]
pub enum PostCheck {
    /// It can be posted.
    Shown(ShownPost),
    /// Posting it would be refused.
    Problems(Vec<PostNote>),
}

/// What is known about a test post.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestPost {
    /// The server posted it.
    Sent,
    /// The server may have posted it before the answer was lost.
    Unsure,
}

#[derive(Deserialize)]
struct Refused {
    problems: Vec<PostNote>,
}

impl Client {
    /// Fetch up to 50 records. Requires MANAGE_SERVER.
    pub async fn list_webhooks(&self, before: Option<Id>) -> Result<Vec<WebhookMetadata>, Error> {
        let session = self.http_session()?;
        let mut request = session
            .http
            .get(session.base.join("api/v1/webhooks").expect("static URL"))
            .bearer_auth(&session.token)
            .timeout(std::time::Duration::from_secs(10))
            .query(&[("limit", "50")]);
        if let Some(before) = before {
            request = request.query(&[("before", before.to_string())]);
        }
        let body = read_bounded(request.send().await?, 256 * 1024).await?;
        let rows: Vec<Row> = serde_json::from_slice(&body)?;
        if rows.len() > 50 {
            return Err(Error::Protocol("oversized webhook page"));
        }
        rows.into_iter().map(Row::into_metadata).collect()
    }
    /// Checks a post as the webhook would, and posts nothing. Requires
    /// MANAGE_SERVER.
    pub async fn preview_webhook_post(
        &self,
        webhook: Id,
        post: String,
    ) -> Result<PostCheck, Error> {
        if post.len() > MAX_POST {
            return Ok(PostCheck::Problems(vec![PostNote {
                at: "body".into(),
                note: "is too large. A post can have 64 KiB".into(),
            }]));
        }
        let session = self.http_session()?;
        let response = session.webhook_post(webhook, "preview", post).await?;
        if response.status() == reqwest::StatusCode::BAD_REQUEST {
            let body = read_body(response, 256 * 1024).await?;
            let refused: Refused = serde_json::from_slice(&body)?;
            return Ok(PostCheck::Problems(refused.problems));
        }
        let body = read_bounded(response, 1024 * 1024).await?;
        Ok(PostCheck::Shown(serde_json::from_slice(&body)?))
    }
    /// Posts once, marked as a test for everyone. An error means nothing was
    /// posted. Never repeat an [`TestPost::Unsure`] post unasked.
    pub async fn test_webhook_post(&self, webhook: Id, post: String) -> Result<TestPost, Error> {
        let session = self.http_session()?;
        match session.webhook_post(webhook, "test", post).await {
            Ok(response) => match response.status() {
                status if status.is_success() => Ok(TestPost::Sent),
                status
                    if status.is_server_error()
                        || status == reqwest::StatusCode::REQUEST_TIMEOUT =>
                {
                    Ok(TestPost::Unsure)
                }
                _ => Err(response.error_for_status().map_or_else(Error::from, |_| {
                    Error::Protocol("unexpected answer to a test post")
                })),
            },
            Err(error) if error.is_connect() || error.is_builder() => Err(error.into()),
            Err(_) => Ok(TestPost::Unsure),
        }
    }
    /// Posts a waiting group now. Requires `MANAGE_SERVER`. The server answers
    /// `404` when the group has already gone out.
    pub async fn post_waiting_group(&self, webhook: Id, group: Id) -> Result<(), Error> {
        let session = self.http_session()?;
        let action = format!("groups/{group}/post");
        session
            .webhook_post(webhook, &action, String::new())
            .await?
            .error_for_status()?;
        Ok(())
    }
    /// Create once, returning a URL based on the connected HTTPS origin, never a server-supplied URL.
    pub async fn create_webhook_url(
        &self,
        command: v1::CreateWebhook,
    ) -> Result<CreatedWebhookUrl, Error> {
        // Resolve the origin and pin before the mutation, avoiding a post-create setup failure.
        let session = self.http_session()?;
        let webhook = self.create_webhook(command).await?;
        let id = Id::try_from(webhook.id.as_ref())
            .map_err(|_| Error::Protocol("invalid webhook identifier"))?;
        let token = webhook
            .token
            .filter(|t| !t.is_empty())
            .ok_or(Error::Protocol("missing webhook token"))?;
        let mut url = session.base;
        url.path_segments_mut()
            .map_err(|()| Error::Protocol("invalid webhook origin"))?
            .extend(["api", "v1", "webhooks", &id.to_string(), &token]);
        Ok(CreatedWebhookUrl {
            id,
            url: url.into(),
        })
    }
}
impl HttpSession {
    async fn webhook_post(
        &self,
        webhook: Id,
        action: &str,
        post: String,
    ) -> Result<reqwest::Response, reqwest::Error> {
        let path = format!("api/v1/webhooks/{webhook}/{action}");
        self.http
            .post(self.base.join(&path).expect("an id and fixed names"))
            .bearer_auth(&self.token)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .timeout(std::time::Duration::from_secs(15))
            .body(post)
            .send()
            .await
    }
    /// Fetch a normalized still of a picture in a post being previewed. The
    /// server reads its address from the checked post, as it would for members.
    pub async fn preview_picture(
        &self,
        webhook: Id,
        post: String,
        index: u32,
    ) -> Result<Still, Error> {
        let action = format!("preview/pictures/{index}");
        let response = self.webhook_post(webhook, &action, post).await?;
        Self::still(response, ThumbnailSize::default()).await
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: String,
    channel_id: String,
    name: String,
    created_by: String,
    created_at: String,
    revoked_at: Option<String>,
    waiting: Vec<WaitingRow>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WaitingRow {
    id: String,
    name: String,
    posts: u32,
    posts_at: String,
}
fn id(value: &str) -> Result<Id, Error> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(value)
        .map_err(|_| Error::Protocol("invalid webhook identifier"))?;
    Id::try_from(bytes.as_slice()).map_err(|_| Error::Protocol("invalid webhook identifier"))
}
fn stamp(value: &str) -> Result<i64, Error> {
    let value = value
        .parse::<i64>()
        .map_err(|_| Error::Protocol("invalid webhook timestamp"))?;
    if !(-8_640_000_000_000_000..=8_640_000_000_000_000).contains(&value) {
        return Err(Error::Protocol(
            "webhook timestamp outside supported date range",
        ));
    }
    Ok(value)
}
impl Row {
    fn into_metadata(self) -> Result<WebhookMetadata, Error> {
        Ok(WebhookMetadata {
            id: id(&self.id)?,
            channel_id: id(&self.channel_id)?,
            name: self.name,
            created_by: id(&self.created_by)?,
            created_at: stamp(&self.created_at)?,
            revoked_at: self.revoked_at.as_deref().map(stamp).transpose()?,
            waiting: self
                .waiting
                .into_iter()
                .map(|group| {
                    Ok(WaitingGroup {
                        id: id(&group.id)?,
                        name: group.name,
                        posts: group.posts,
                        posts_at: stamp(&group.posts_at)?,
                    })
                })
                .collect::<Result<_, Error>>()?,
        })
    }
}
