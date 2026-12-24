//! Incoming webhooks.
//!
//! `CreateWebhook` returns the token once. Posts use the HTTP route, not a
//! control command. The stored message has no author; clients show
//! `webhook_name` with a bot tag.

use std::{sync::Arc, time::Duration};

use serde_json::{Map, Value};
use sqlx::Connection;
use ss_core::{ChannelKind, Id, Permissions};
use ss_proto::{
    v1::{self, ack, server_envelope},
    validate::{id_from_bytes, id_to_bytes},
};

use crate::{
    auth,
    cards::{self, Change, Problem},
    db::{self, NewAuditEntry, NewMessage, NewWebhook, audit_log, channels, messages, webhooks},
    events::EventBus,
    limits::{KeyedLimiter, quota},
    perms::PermissionService,
    previews::{PreviewJob, PreviewQueue},
};

use super::{CommandReply, Error, messages::to_proto};

const MAX_NAME: usize = 80;
const MAX_CONTENT: usize = cards::MAX_CONTENT;
const POSTS_PER_MINUTE: u32 = 30;
const PREVIEW_PICTURES_PER_MINUTE: u32 = 30;

/// A post that is now in the channel.
pub(crate) struct Posted {
    pub id: Id,
    /// What the server changed in its card.
    pub changes: Vec<Change>,
}

/// A post as members would see it. Nothing was stored or sent.
pub(crate) struct Previewed {
    pub name: String,
    pub content: String,
    /// Empty when `content` shows instead.
    pub card: Vec<v1::CardPart>,
    pub changes: Vec<Change>,
}

/// Why nothing was posted.
pub(crate) enum PostError {
    /// What to fix in the body. Never empty.
    Problems(Vec<Problem>),
    Other(Error),
}

impl From<Error> for PostError {
    fn from(error: Error) -> Self {
        Self::Other(error)
    }
}

impl From<db::Error> for PostError {
    fn from(error: db::Error) -> Self {
        Self::Other(error.into())
    }
}

impl PostError {
    fn problem(at: &str, problem: impl Into<String>) -> Self {
        Self::Problems(vec![Problem::new(at, problem)])
    }
}

/// Create, revoke, and execute incoming webhooks.
pub struct Webhooks {
    perms: Arc<PermissionService>,
    posts: KeyedLimiter<Id>,
    /// Pictures fetched for one manager's previews.
    pictures: KeyedLimiter<Id>,
    bus: EventBus,
    previews: PreviewQueue,
}

impl Webhooks {
    /// Thirty posts per minute for each webhook.
    #[must_use]
    pub fn new(perms: Arc<PermissionService>, previews: PreviewQueue, bus: EventBus) -> Self {
        Self {
            perms,
            posts: KeyedLimiter::new(quota(POSTS_PER_MINUTE, Duration::from_secs(2))),
            pictures: KeyedLimiter::new(quota(PREVIEW_PICTURES_PER_MINUTE, Duration::from_secs(2))),
            bus,
            previews,
        }
    }

    /// Dispatches create and delete. Other messages return `None`.
    pub async fn dispatch(
        &self,
        actor: Id,
        msg: &v1::client_envelope::Msg,
    ) -> Option<Result<CommandReply, Error>> {
        match msg {
            v1::client_envelope::Msg::CreateWebhook(command) => {
                Some(self.create(actor, command).await)
            }
            v1::client_envelope::Msg::DeleteWebhook(command) => {
                Some(self.delete(actor, command).await)
            }
            _ => None,
        }
    }

    /// Posts `body` when `token` matches the webhook. A bad or revoked token
    /// is not found, whatever the body is.
    pub(crate) async fn execute(
        &self,
        id: Id,
        token: &str,
        body: &[u8],
    ) -> Result<Posted, PostError> {
        let webhook = self.open_webhook(id, token).await?;
        self.post(&webhook, body, None).await
    }

    /// Checks `body` as [`Self::execute`] would, and posts nothing.
    pub(crate) async fn preview(
        &self,
        actor: Id,
        id: Id,
        body: &[u8],
    ) -> Result<Previewed, PostError> {
        let webhook = self.managed_webhook(actor, id).await?;
        let post = read_post(body)?;
        Ok(Previewed {
            name: post.name.unwrap_or(webhook.name),
            content: post.content,
            card: post.card,
            changes: post.changes,
        })
    }

    /// Address of a picture in the post being previewed, for the caller to
    /// fetch under the rules for link previews.
    pub(crate) async fn preview_picture(
        &self,
        actor: Id,
        id: Id,
        body: &[u8],
        index: usize,
    ) -> Result<String, PostError> {
        let previewed = self.preview(actor, id, body).await?;
        let picture =
            cards::picture(&previewed.card, index).ok_or(Error::NotFound("unknown picture"))?;
        self.pictures
            .check(&actor)
            .map_err(|wait| Error::RateLimited("too many preview pictures", wait))?;
        Ok(picture.to_owned())
    }

    /// Posts `body` once, marked as a test for every reader. The audit log
    /// says who sent it, since the message only names the webhook.
    pub(crate) async fn test(&self, actor: Id, id: Id, body: &[u8]) -> Result<Posted, PostError> {
        let webhook = self.managed_webhook(actor, id).await?;
        self.post(&webhook, body, Some(actor)).await
    }

    async fn post(
        &self,
        webhook: &db::Webhook,
        body: &[u8],
        tester: Option<Id>,
    ) -> Result<Posted, PostError> {
        let Post {
            content,
            name,
            card,
            changes,
        } = read_post(body)?;
        let name = name.unwrap_or_else(|| webhook.name.clone());
        self.posts
            .check(&webhook.id)
            .map_err(|wait| Error::RateLimited("webhook is posting too quickly", wait))?;
        let mut conn = self.perms.pool().write().await;
        require_text(&mut conn, webhook.channel_id).await?;
        // Commit and publish under the hold, as `SendMessage` does.
        let hold = self.bus.hold().await;
        // Dropped without a commit, it rolls back.
        let mut tx = conn.begin().await.map_err(db::Error::from)?;
        let mut stored = messages::insert_rows(
            &mut tx,
            NewMessage {
                id: Id::generate(),
                channel_id: webhook.channel_id,
                author_id: None,
                webhook_id: Some(webhook.id),
                webhook_name: Some(name),
                content: content.clone(),
                reply_to: None,
                mentions: Vec::new(),
                mentions_everyone: false,
            },
            None,
            None,
            None,
            &card,
        )
        .await?;
        if let Some(actor) = tester {
            messages::mark_test(&mut tx, &mut stored).await?;
            audit(
                &mut tx,
                actor,
                "webhook.test",
                webhook.id,
                &webhook.channel_id,
            )
            .await?;
        }
        let wire = to_proto(&mut tx, &stored).await?;
        tx.commit().await.map_err(db::Error::from)?;
        crate::observe::record_message();
        self.bus.publish(
            None,
            server_envelope::Msg::MessageCreated(v1::MessageCreated {
                message: Some(wire),
                nonce: None,
            }),
        );
        drop(hold);
        drop(conn);
        if card.is_empty() {
            self.previews.enqueue(PreviewJob {
                message_id: stored.id,
                content,
            });
        }
        Ok(Posted {
            id: stored.id,
            changes,
        })
    }

    async fn create(&self, actor: Id, command: &v1::CreateWebhook) -> Result<CommandReply, Error> {
        self.require(actor)?;
        let channel_id = required_id(&command.channel_id, "channel id must be 16 bytes")?;
        let name = hook_name(&command.name)?;
        let token = auth::invite_code().map_err(|_| db::Error::Corrupt("random"))?;
        let webhook = {
            let mut guard = self.perms.pool().write().await;
            let mut tx = guard.begin().await.map_err(db::Error::from)?;
            require_text(&mut tx, channel_id).await?;
            let webhook = webhooks::insert(
                &mut tx,
                NewWebhook {
                    id: Id::generate(),
                    channel_id,
                    name: name.clone(),
                    token_hash: auth::hash_token(&token),
                    created_by: actor,
                },
            )
            .await?;
            audit(&mut tx, actor, "webhook.create", webhook.id, &channel_id).await?;
            tx.commit().await.map_err(db::Error::from)?;
            webhook
        };
        Ok(CommandReply {
            ack: ack::Result::Webhook(wire_webhook(&webhook, Some(token))),
            events: Vec::new(),
        })
    }

    async fn delete(&self, actor: Id, command: &v1::DeleteWebhook) -> Result<CommandReply, Error> {
        self.require(actor)?;
        let id = required_id(&command.webhook_id, "webhook id must be 16 bytes")?;
        let mut guard = self.perms.pool().write().await;
        let mut tx = guard.begin().await.map_err(db::Error::from)?;
        let webhook = webhooks::get(&mut tx, id)
            .await?
            .filter(|webhook| webhook.revoked_at.is_none())
            .ok_or(Error::NotFound("unknown webhook"))?;
        webhooks::revoke(&mut tx, id, ss_core::Timestamp::now()).await?;
        audit(&mut tx, actor, "webhook.delete", id, &webhook.channel_id).await?;
        tx.commit().await.map_err(db::Error::from)?;
        Ok(CommandReply {
            ack: ack::Result::Empty(v1::Empty {}),
            events: Vec::new(),
        })
    }

    /// A webhook that still works, for someone who may manage it.
    async fn managed_webhook(&self, actor: Id, id: Id) -> Result<db::Webhook, Error> {
        self.require(actor)?;
        self.active_webhook(id).await
    }

    async fn active_webhook(&self, id: Id) -> Result<db::Webhook, Error> {
        let mut conn = self.perms.pool().read().await?;
        webhooks::get(&mut conn, id)
            .await?
            .filter(|webhook| webhook.revoked_at.is_none())
            .ok_or(Error::NotFound("unknown webhook"))
    }

    async fn open_webhook(&self, id: Id, token: &str) -> Result<db::Webhook, Error> {
        let webhook = self.active_webhook(id).await?;
        if webhook.token_hash != auth::hash_token(token) {
            return Err(Error::NotFound("unknown webhook"));
        }
        Ok(webhook)
    }

    fn require(&self, actor: Id) -> Result<(), Error> {
        self.perms
            .check(actor, None, Permissions::MANAGE_SERVER)
            .map_err(|_| Error::Forbidden("missing manage server"))
    }
}

/// A post that may be stored.
struct Post {
    content: String,
    /// `None` uses the webhook's own name.
    name: Option<String>,
    card: Vec<v1::CardPart>,
    changes: Vec<Change>,
}

fn read_post(body: &[u8]) -> Result<Post, PostError> {
    let body: Value = serde_json::from_slice(body)
        .map_err(|error| PostError::problem("body", format!("is not valid JSON: {error}")))?;
    let map = body
        .as_object()
        .ok_or_else(|| PostError::problem("body", "must be a JSON object"))?;
    let mut problems = Vec::new();
    let name = display_name(map)
        .map_err(|problem| problems.push(problem))
        .unwrap_or_default();
    let (content, checked) = match map.get("card") {
        Some(card) if !cards::absent(Some(card)) => {
            if !cards::absent(map.get("embeds")) {
                problems.push(Problem::new("embeds", "can't be used together with card"));
            }
            let content = text_of(map.get("content")).unwrap_or_default();
            let checked = cards::check(&content, card)
                .map_err(|found| problems.extend(found))
                .unwrap_or_default();
            (content, checked)
        }
        _ => {
            let content = flatten(map)
                .map_err(|problem| problems.push(problem))
                .unwrap_or_default();
            (content, cards::Checked::default())
        }
    };
    if problems.is_empty() {
        Ok(Post {
            content,
            name,
            card: checked.parts,
            changes: checked.changes,
        })
    } else {
        problems.truncate(cards::MAX_PROBLEMS);
        Err(PostError::Problems(problems))
    }
}

/// The text of a post without a card.
fn flatten(map: &Map<String, Value>) -> Result<String, Problem> {
    let mut parts = Vec::new();
    // Where the text came from, for the error when it is too long.
    let mut source = "content";
    if let Some(content) = text_of(map.get("content")) {
        parts.push(content);
    }
    if let Some(embeds) = map.get("embeds").and_then(Value::as_array) {
        for embed in embeds.iter().take(3) {
            if let Some(text) = embed_text(embed) {
                parts.push(text);
                source = "embeds";
            }
        }
    }
    if parts.is_empty()
        && let Some(text) = github_text(map).or_else(|| grafana_text(map))
    {
        parts.push(text);
        source = "body";
    }
    let text = parts.join("\n");
    match text.chars().count() {
        0 if map
            .get("content")
            .is_some_and(|content| !content.is_null() && !content.is_string()) =>
        {
            Err(Problem::new("content", "must be text"))
        }
        0 => Err(Problem::new("content", "is empty")),
        count if count > MAX_CONTENT => Err(Problem::new(
            source,
            if source == "content" {
                cards::too_long(count)
            } else {
                format!("makes a text of {count} characters. A post can have {MAX_CONTENT}")
            },
        )),
        _ => Ok(text),
    }
}

fn embed_text(embed: &Value) -> Option<String> {
    let title = text_of(embed.get("title"));
    let description = text_of(embed.get("description"));
    match (title, description) {
        (Some(title), Some(description)) => Some(format!("{title}\n{description}")),
        (Some(title), None) => Some(title),
        (None, Some(description)) => Some(description),
        (None, None) => None,
    }
}

fn github_text(map: &Map<String, Value>) -> Option<String> {
    let repo = map
        .get("repository")?
        .get("full_name")
        .and_then(Value::as_str)?;
    let who = map
        .get("pusher")
        .and_then(|pusher| pusher.get("name"))
        .and_then(Value::as_str)
        .unwrap_or("someone");
    let reference = map.get("ref").and_then(Value::as_str).unwrap_or("");
    let commit = map
        .get("commits")
        .and_then(Value::as_array)
        .and_then(|commits| commits.first())
        .and_then(|commit| text_of(commit.get("message")));
    let head = if reference.is_empty() {
        format!("{who} pushed to {repo}")
    } else {
        format!("{who} pushed to {repo} ({reference})")
    };
    Some(match commit {
        Some(message) => format!("{head}\n{message}"),
        None => head,
    })
}

fn grafana_text(map: &Map<String, Value>) -> Option<String> {
    let title = text_of(map.get("title"))?;
    let message = text_of(map.get("message")).unwrap_or_default();
    let state = text_of(map.get("state")).unwrap_or_default();
    let head = if state.is_empty() {
        title
    } else {
        format!("{state}: {title}")
    };
    if message.is_empty() {
        Some(head)
    } else {
        Some(format!("{head}\n{message}"))
    }
}

fn text_of(value: Option<&Value>) -> Option<String> {
    let text = value?.as_str()?.trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_owned())
    }
}

fn display_name(map: &Map<String, Value>) -> Result<Option<String>, Problem> {
    let Some(name) = text_of(map.get("username")) else {
        return Ok(None);
    };
    crate::text::name(&name, MAX_NAME)
        .map(Some)
        .map_err(|error| {
            Problem::new(
                "username",
                match error {
                    crate::text::NameError::Length => "must be at most 80 characters",
                    crate::text::NameError::Hidden => "contains a hidden character",
                },
            )
        })
}

fn hook_name(name: &str) -> Result<String, Error> {
    crate::text::name(name, MAX_NAME).map_err(|error| match error {
        crate::text::NameError::Length => Error::Invalid("webhook name must be 1 to 80 characters"),
        crate::text::NameError::Hidden => {
            Error::Invalid("webhook name contains a hidden character")
        }
    })
}

async fn require_text(conn: &mut sqlx::SqliteConnection, id: Id) -> Result<(), Error> {
    let channel = channels::get(conn, id)
        .await?
        .filter(|channel| channel.deleted_at.is_none())
        .ok_or(Error::NotFound("unknown channel"))?;
    if channel.kind == ChannelKind::Text {
        Ok(())
    } else {
        Err(Error::Invalid("not a text channel"))
    }
}

fn required_id(bytes: &[u8], message: &'static str) -> Result<Id, Error> {
    id_from_bytes(bytes).map_err(|_| Error::Invalid(message))
}

fn wire_webhook(webhook: &db::Webhook, token: Option<String>) -> v1::Webhook {
    v1::Webhook {
        id: id_to_bytes(webhook.id),
        channel_id: id_to_bytes(webhook.channel_id),
        name: webhook.name.clone(),
        token,
        created_by: id_to_bytes(webhook.created_by),
        created_at: webhook.created_at.as_millis(),
    }
}

async fn audit(
    conn: &mut sqlx::SqliteConnection,
    actor: Id,
    action: &str,
    webhook: Id,
    channel: &Id,
) -> Result<(), Error> {
    let details = serde_json::json!({ "channel": channel.to_string() }).to_string();
    audit_log::insert(
        conn,
        NewAuditEntry {
            id: Id::generate(),
            actor_id: Some(actor),
            action: action.to_owned(),
            target_kind: "webhook".to_owned(),
            target_id: Some(webhook),
            details,
        },
    )
    .await?;
    Ok(())
}
