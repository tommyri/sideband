//! Webhook management bridge. Only creation reveals a credential-bearing URL.
use crate::{
    cards::{self, BridgeCardPart},
    commands::{admin_read_error, api_error, parse_server_id},
    state::AppState,
    topics::BridgeGroup,
    types::ApiError,
};
use serde::Serialize;
use ss_client_core::{Error as ClientError, PostCheck, TestPost, WebhookMetadata, v1};
use ss_core::Id;
use tauri::State;
use ts_rs::TS;
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct WebhookView {
    id: String,
    channel_id: String,
    name: String,
    created_by: String,
    #[ts(type = "number")]
    created_at: i64,
    #[ts(type = "number | null")]
    revoked_at: Option<i64>,
    waiting: Vec<WaitingGroupView>,
}
/// Posts that wait to go out as one message.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct WaitingGroupView {
    id: String,
    name: String,
    posts: u32,
    /// Moves when another post arrives.
    #[ts(type = "number")]
    posts_at: i64,
}
#[derive(Serialize, TS)]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct CreatedWebhook {
    id: String,
    url: String,
}
/// A place in a post and what the server says about it.
#[derive(Serialize, TS)]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct PostNote {
    /// Such as `card[2].link`, counting from 0.
    at: String,
    note: String,
}
#[derive(Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub enum PostPreview {
    Shown {
        name: String,
        /// Shown when `card` is empty.
        content: String,
        card: Vec<BridgeCardPart>,
        /// Name of the topic members could follow.
        topic: Option<String>,
        /// The post alone in its group.
        group: Option<BridgeGroup>,
        changes: Vec<PostNote>,
    },
    Problems {
        problems: Vec<PostNote>,
    },
}
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub enum TestOutcome {
    Sent,
    /// The answer was lost, so the test may be in the channel.
    Unsure,
}
fn notes(notes: Vec<ss_client_core::PostNote>) -> Vec<PostNote> {
    let note = |note: ss_client_core::PostNote| PostNote {
        at: note.at,
        note: note.note,
    };
    notes.into_iter().map(note).collect()
}
fn post_error(error: ClientError) -> ApiError {
    use reqwest::StatusCode as Status;
    let ClientError::Http(http) = &error else {
        return api_error(error);
    };
    match http.status() {
        Some(Status::NOT_FOUND) => ApiError::new(
            "webhook_gone",
            "This webhook no longer works. It was revoked.",
        ),
        Some(Status::UNAUTHORIZED | Status::FORBIDDEN) => {
            ApiError::new("forbidden", "You need Manage server permission.")
        }
        Some(Status::TOO_MANY_REQUESTS) => {
            ApiError::new("busy", "Too many posts right now. Try again in a minute.")
        }
        _ => ApiError::new("unreachable", "The server didn’t answer. Try again."),
    }
}
fn waiting_error(error: ClientError) -> ApiError {
    use reqwest::StatusCode as Status;
    match &error {
        ClientError::Http(http) if http.status() == Some(Status::NOT_FOUND) => {
            ApiError::new("group_gone", "That group isn’t waiting any more.")
        }
        // The server may have posted it before the answer was lost.
        ClientError::Http(http) if crate::server_settings::unanswered(http) => {
            ApiError::new("unanswered", "The server didn’t answer.")
        }
        _ => post_error(error),
    }
}
impl From<WebhookMetadata> for WebhookView {
    fn from(row: WebhookMetadata) -> Self {
        Self {
            id: row.id.to_string(),
            channel_id: row.channel_id.to_string(),
            name: row.name,
            created_by: row.created_by.to_string(),
            created_at: row.created_at,
            revoked_at: row.revoked_at,
            waiting: row
                .waiting
                .into_iter()
                .map(|group| WaitingGroupView {
                    id: group.id.to_string(),
                    name: group.name,
                    posts: group.posts,
                    posts_at: group.posts_at,
                })
                .collect(),
        }
    }
}
fn parse_id(value: &str) -> Result<Id, ApiError> {
    value
        .parse()
        .map_err(|_| ApiError::new("invalid_webhook", "Identifier must be a ULID"))
}
fn disconnected() -> ApiError {
    ApiError::new("disconnected", "Server is disconnected")
}
#[tauri::command]
pub async fn webhook_page(
    state: State<'_, AppState>,
    server_id: String,
    before: Option<String>,
) -> Result<Vec<WebhookView>, ApiError> {
    let server = parse_server_id(&server_id)?;
    let before = before.as_deref().map(parse_id).transpose()?;
    let client = state.client(&server).ok_or_else(disconnected)?;
    Ok(client
        .list_webhooks(before)
        .await
        .map_err(admin_read_error)?
        .into_iter()
        .map(WebhookView::from)
        .collect())
}
#[tauri::command]
pub async fn create_server_webhook(
    state: State<'_, AppState>,
    server_id: String,
    channel_id: String,
    name: String,
) -> Result<CreatedWebhook, ApiError> {
    let server = parse_server_id(&server_id)?;
    let channel = parse_id(&channel_id)?;
    let client = state.client(&server).ok_or_else(disconnected)?;
    let created = client
        .create_webhook_url(v1::CreateWebhook {
            channel_id: channel.as_bytes().to_vec().into(),
            name,
        })
        .await
        .map_err(api_error)?;
    Ok(CreatedWebhook {
        id: created.id.to_string(),
        url: created.url,
    })
}
#[tauri::command]
pub async fn revoke_server_webhook(
    state: State<'_, AppState>,
    server_id: String,
    webhook_id: String,
) -> Result<(), ApiError> {
    let server = parse_server_id(&server_id)?;
    let webhook = parse_id(&webhook_id)?;
    let client = state.client(&server).ok_or_else(disconnected)?;
    client
        .delete_webhook(v1::DeleteWebhook {
            webhook_id: webhook.as_bytes().to_vec().into(),
        })
        .await
        .map_err(api_error)
}
/// Posts a waiting group early.
#[tauri::command]
pub async fn post_waiting_group(
    state: State<'_, AppState>,
    server_id: String,
    webhook_id: String,
    group_id: String,
) -> Result<(), ApiError> {
    let server = parse_server_id(&server_id)?;
    let (webhook, group) = (parse_id(&webhook_id)?, parse_id(&group_id)?);
    let client = state.client(&server).ok_or_else(disconnected)?;
    client
        .post_waiting_group(webhook, group)
        .await
        .map_err(waiting_error)
}
/// Checks a post and sends nothing to the channel.
#[tauri::command]
pub async fn preview_webhook_post(
    state: State<'_, AppState>,
    server_id: String,
    webhook_id: String,
    post: String,
) -> Result<PostPreview, ApiError> {
    let server = parse_server_id(&server_id)?;
    let webhook = parse_id(&webhook_id)?;
    let client = state.client(&server).ok_or_else(disconnected)?;
    let checked = client
        .preview_webhook_post(webhook, post)
        .await
        .map_err(post_error)?;
    Ok(match checked {
        PostCheck::Shown(shown) => PostPreview::Shown {
            name: shown.name,
            content: shown.content,
            card: cards::view(&shown.card),
            topic: shown.topic,
            group: shown.group.map(Into::into),
            changes: notes(shown.changes),
        },
        PostCheck::Problems(problems) => PostPreview::Problems {
            problems: notes(problems),
        },
    })
}
/// Posts once. An error means nothing was posted.
#[tauri::command]
pub async fn test_webhook_post(
    state: State<'_, AppState>,
    server_id: String,
    webhook_id: String,
    post: String,
) -> Result<TestOutcome, ApiError> {
    let server = parse_server_id(&server_id)?;
    let webhook = parse_id(&webhook_id)?;
    let client = state.client(&server).ok_or_else(disconnected)?;
    let outcome = client
        .test_webhook_post(webhook, post)
        .await
        .map_err(post_error)?;
    Ok(match outcome {
        TestPost::Sent => TestOutcome::Sent,
        TestPost::Unsure => TestOutcome::Unsure,
    })
}
