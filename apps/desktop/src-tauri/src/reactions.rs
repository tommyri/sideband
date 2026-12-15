//! Reactions (#79) for the webview: add and remove one's own, who reacted,
//! and the server's reaction limits. Counters travel on `BridgeMessage`
//! (`chat::message_view`), and `ReactionAdded` and `ReactionRemoved` reach the
//! webview as `messagesChanged`, so the conversation reads its snapshot again.
//!
//! Commands: `react`, `list_reactions`, `get_reaction_limits`,
//! `set_reaction_limits`. A refusal is a [`ReactionError`] whose code says
//! why, for the toast; the two limit refusals carry the limit in force.
use crate::{
    commands::parse_server_id,
    server_settings::{SettingsChangeView, SettingsFieldChangeView},
    state::AppState,
};
use base64::Engine;
use serde::{Deserialize, Serialize};
use ss_client_core::{
    Client, ConnectionState, reactions,
    v1::{self, ErrorCode},
};
use ss_core::Id;
use ss_net::pins::ServerId;
use std::{sync::Arc, time::Duration};
use tauri::State;
use ts_rs::TS;

/// Who-reacted names asked for at most, per page.
const MAX_PAGE: u32 = 100;

/// Why a reaction command failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub enum ReactionErrorCode {
    /// The emoji is new to a message that has the most different emoji the
    /// server allows (`MESSAGE_REACTION_LIMIT`).
    MessageLimit,
    /// The member has the most reactions allowed on the message
    /// (`MEMBER_REACTION_LIMIT`).
    MemberLimit,
    /// No `ADD_REACTIONS` in the channel, or `MANAGE_SERVER` for limits.
    Forbidden,
    /// Too many reactions too quickly.
    RateLimited,
    /// The server is not connected.
    Disconnected,
    /// The message was deleted or can no longer be seen.
    MessageGone,
    /// The custom emoji was removed from the server.
    EmojiRemoved,
    /// Not one emoji, or a value out of range.
    Invalid,
    /// A newer revision of the reaction limits has already been saved.
    Conflict,
    /// The server has no reactions.
    Unsupported,
    /// No answer in time; the change may still have happened.
    Timeout,
    /// Anything else.
    Failed,
}

/// A failed reaction command.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ReactionError {
    pub code: ReactionErrorCode,
    /// The server's explanation, or the app's.
    pub message: String,
    /// For `message_limit` and `member_limit`: the limit in force, when it
    /// could be read.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub limit: Option<u32>,
    /// For `rate_limited`: how long to wait.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub retry_after_ms: Option<u64>,
}

impl ReactionError {
    fn new(code: ReactionErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            limit: None,
            retry_after_ms: None,
        }
    }
    fn disconnected() -> Self {
        Self::new(
            ReactionErrorCode::Disconnected,
            "That server is not connected.",
        )
    }
}

/// A refusal of a reaction command. `NOT_FOUND` names a message that is
/// gone unless the server says the custom emoji is unknown: it checks the
/// message first (`handlers/reactions.rs`).
fn command_error(error: ss_client_core::Error, custom: bool) -> ReactionError {
    use ReactionErrorCode as C;
    match error {
        ss_client_core::Error::Server {
            code,
            message,
            retry_after,
            ..
        } => {
            let code = match ErrorCode::try_from(code) {
                Ok(ErrorCode::MessageReactionLimit) => C::MessageLimit,
                Ok(ErrorCode::MemberReactionLimit) => C::MemberLimit,
                Ok(ErrorCode::Forbidden) => C::Forbidden,
                Ok(ErrorCode::RateLimited) => C::RateLimited,
                Ok(ErrorCode::NotFound) if custom && message.contains("custom emoji") => {
                    C::EmojiRemoved
                }
                Ok(ErrorCode::NotFound) => C::MessageGone,
                Ok(ErrorCode::Invalid) => C::Invalid,
                Ok(ErrorCode::Conflict) => C::Conflict,
                _ => C::Failed,
            };
            ReactionError {
                retry_after_ms: retry_after
                    .map(|wait: Duration| u64::try_from(wait.as_millis()).unwrap_or(u64::MAX)),
                ..ReactionError::new(code, message)
            }
        }
        ss_client_core::Error::Disconnected => ReactionError::disconnected(),
        ss_client_core::Error::Timeout => ReactionError::new(
            C::Timeout,
            "The server did not answer in time. The change may still have happened.",
        ),
        _ => ReactionError::new(C::Failed, "The request failed."),
    }
}

/// The connected client of `server_id`, when the server has reactions.
fn reaction_client(state: &AppState, server_id: &str) -> Result<Arc<Client>, ReactionError> {
    let server: ServerId = parse_server_id(server_id)
        .map_err(|_| ReactionError::new(ReactionErrorCode::Failed, "Invalid server identity."))?;
    let client = state
        .client(&server)
        .ok_or_else(ReactionError::disconnected)?;
    {
        let view = client.state();
        let view = view.read();
        if view.connection != ConnectionState::Connected {
            return Err(ReactionError::disconnected());
        }
        if !crate::voice_view::has_feature(&view, reactions::FEATURE) {
            return Err(ReactionError::new(
                ReactionErrorCode::Unsupported,
                "This server has no reactions.",
            ));
        }
    }
    Ok(client)
}

fn message_bytes(message_id: &str) -> Result<bytes::Bytes, ReactionError> {
    let id: Id = message_id
        .parse()
        .map_err(|_| ReactionError::new(ReactionErrorCode::Invalid, "Invalid message id."))?;
    Ok(id.as_bytes().to_vec().into())
}

/// Add (`add`) or remove this member's reaction.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ReactInput {
    pub server_id: String,
    pub message_id: String,
    // Unicode, c:<upload ID>, or l:<legacy group ID>.
    pub emoji: String,
    pub add: bool,
}

#[tauri::command]
pub async fn react(state: State<'_, AppState>, input: ReactInput) -> Result<(), ReactionError> {
    react_for(&state, input).await
}

pub(crate) async fn react_for(state: &AppState, input: ReactInput) -> Result<(), ReactionError> {
    let client = reaction_client(state, &input.server_id)?;
    let message_id = message_bytes(&input.message_id)?;
    let emoji = reactions::emoji(&input.emoji);
    let custom = matches!(
        emoji.kind,
        Some(v1::reaction_emoji::Kind::CustomId(_) | v1::reaction_emoji::Kind::Custom(_))
    );
    let result = if input.add {
        client
            .add_reaction(v1::AddReaction {
                message_id,
                emoji: Some(emoji),
            })
            .await
    } else {
        client
            .remove_reaction(v1::RemoveReaction {
                message_id,
                emoji: Some(emoji),
            })
            .await
    };
    let Err(error) = result else { return Ok(()) };
    let mut error = command_error(error, custom);
    // Leave the number out of the toast if the effective limit is unavailable.
    if matches!(
        error.code,
        ReactionErrorCode::MessageLimit | ReactionErrorCode::MemberLimit
    ) && let Ok(settings) = client.get_reaction_limits(v1::GetReactionLimits {}).await
        && let Some(limits) = settings.limits
    {
        error.limit = Some(if error.code == ReactionErrorCode::MessageLimit {
            limits.emoji_per_message
        } else {
            limits.per_member
        });
    }
    Err(error)
}

/// One page of who reacted with `emoji`, oldest first.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ListReactionsInput {
    pub server_id: String,
    pub message_id: String,
    pub emoji: String,
    /// `ReactionPageView.next` of the page before; absent for the first.
    #[ts(optional)]
    pub cursor: Option<String>,
    /// Names wanted, 1 to 100; absent for 100.
    #[ts(optional)]
    pub limit: Option<u32>,
}

/// One member who reacted.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ReactorView {
    pub user_id: String,
    /// Display name, else username.
    pub name: String,
    /// This member.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub you: bool,
    /// No longer a member of the server (left, removed or deleted).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub left: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ReactionPageView {
    /// The emoji as the server spells it: Unicode, or `:name:`.
    pub emoji: String,
    pub key: String,
    /// How many members reacted with it, on every page.
    pub count: u32,
    pub reactors: Vec<ReactorView>,
    /// Pass as `cursor` for the next page; absent on the last.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub next: Option<String>,
}

#[tauri::command]
pub async fn list_reactions(
    state: State<'_, AppState>,
    input: ListReactionsInput,
) -> Result<ReactionPageView, ReactionError> {
    list_for(&state, input).await
}

pub(crate) async fn list_for(
    state: &AppState,
    input: ListReactionsInput,
) -> Result<ReactionPageView, ReactionError> {
    let base64 = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let client = reaction_client(state, &input.server_id)?;
    let emoji = reactions::emoji(&input.emoji);
    let custom = matches!(
        emoji.kind,
        Some(v1::reaction_emoji::Kind::CustomId(_) | v1::reaction_emoji::Kind::Custom(_))
    );
    let cursor = input
        .cursor
        .as_deref()
        .map(|cursor| base64.decode(cursor))
        .transpose()
        .map_err(|_| ReactionError::new(ReactionErrorCode::Invalid, "Invalid page cursor."))?
        .map(bytes::Bytes::from);
    let page = client
        .list_reactions(v1::ListReactions {
            message_id: message_bytes(&input.message_id)?,
            emoji: Some(emoji.clone()),
            cursor,
            limit: input.limit.unwrap_or(MAX_PAGE).clamp(1, MAX_PAGE),
        })
        .await
        .map_err(|error| command_error(error, custom))?;
    let reactors = reactor_views(&client.state().read(), &page.reactors);
    let spelled = page.emoji.unwrap_or(emoji);
    Ok(ReactionPageView {
        emoji: reactions::text(&spelled).unwrap_or(input.emoji),
        key: reactions::key(&spelled).unwrap_or_default(),
        count: page.count,
        reactors,
        next: page.next.map(|next| base64.encode(next)),
    })
}

/// Names for one page of who reacted, as this member's client knows them: a
/// reactor no longer among the server's members (left, removed or deleted)
/// is marked `left`.
pub(crate) fn reactor_views(
    view: &ss_client_core::State,
    reactors: &[v1::Reactor],
) -> Vec<ReactorView> {
    let own = view.own_user.as_ref().map(|user| user.id.clone());
    reactors
        .iter()
        .filter_map(|reactor| reactor.user.as_ref())
        .filter_map(|user| {
            let id = Id::try_from(user.id.as_ref()).ok()?;
            let name = [&user.display_name, &user.username]
                .into_iter()
                .find(|name| !name.trim().is_empty())
                .cloned()
                .unwrap_or_else(|| "Unknown member".into());
            Some(ReactorView {
                user_id: id.to_string(),
                name,
                you: own.as_ref() == Some(&user.id),
                left: user.deleted || !view.members.contains_key(&id),
            })
        })
        .collect()
}

/// The two reaction limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ReactionLimitsValues {
    /// Most different emoji on one message.
    pub emoji_per_message: u32,
    /// Most emoji one member may add to one message.
    pub per_member: u32,
}

/// The limits in force and the operator's ceilings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ReactionLimitsView {
    pub limits: ReactionLimitsValues,
    pub ceilings: ReactionLimitsValues,
    pub revision: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub change: Option<SettingsChangeView>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<SettingsFieldChangeView>>", optional)]
    pub field_changes: Vec<SettingsFieldChangeView>,
}

impl ReactionLimitsView {
    fn from_wire(settings: v1::ReactionSettings) -> Result<Self, ReactionError> {
        let values = |limits: Option<v1::ReactionLimits>| {
            limits
                .map(|l| ReactionLimitsValues {
                    emoji_per_message: l.emoji_per_message,
                    per_member: l.per_member,
                })
                .ok_or_else(|| {
                    ReactionError::new(ReactionErrorCode::Failed, "The server sent no limits.")
                })
        };
        Ok(Self {
            limits: values(settings.limits)?,
            ceilings: values(settings.ceilings)?,
            revision: settings.revision,
            change: settings.change.map(Into::into),
            field_changes: settings.field_changes.into_iter().map(Into::into).collect(),
        })
    }
}

#[tauri::command]
pub async fn get_reaction_limits(
    state: State<'_, AppState>,
    server_id: String,
) -> Result<ReactionLimitsView, ReactionError> {
    limits_for(&state, &server_id).await
}

pub(crate) async fn limits_for(
    state: &AppState,
    server_id: &str,
) -> Result<ReactionLimitsView, ReactionError> {
    let settings = reaction_client(state, server_id)?
        .get_reaction_limits(v1::GetReactionLimits {})
        .await
        .map_err(|error| command_error(error, false))?;
    ReactionLimitsView::from_wire(settings)
}

/// Change the limits; an absent value keeps its limit.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct SetReactionLimitsInput {
    pub server_id: String,
    pub expected_revision: String,
    #[ts(optional)]
    pub emoji_per_message: Option<u32>,
    #[ts(optional)]
    pub per_member: Option<u32>,
}

#[tauri::command]
pub async fn set_reaction_limits(
    state: State<'_, AppState>,
    input: SetReactionLimitsInput,
) -> Result<ReactionLimitsView, ReactionError> {
    set_limits_for(&state, input).await
}

pub(crate) async fn set_limits_for(
    state: &AppState,
    input: SetReactionLimitsInput,
) -> Result<ReactionLimitsView, ReactionError> {
    let settings = reaction_client(state, &input.server_id)?
        .set_reaction_limits(v1::SetReactionLimits {
            expected_revision: input.expected_revision,
            emoji_per_message: input.emoji_per_message,
            per_member: input.per_member,
        })
        .await
        .map_err(|error| command_error(error, false))?;
    ReactionLimitsView::from_wire(settings)
}

#[cfg(test)]
mod tests;
