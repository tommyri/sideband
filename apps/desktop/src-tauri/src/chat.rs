//! Presentation-only projection of the client's authoritative message cache.
use crate::{
    commands::{api_error, parse_server_id},
    state::AppState,
    types::{
        ApiError, AttachmentRemoval, BridgeAttachment, BridgeEmojiRef, BridgeMessage,
        BridgePreview, BridgeReaction,
    },
};
use serde::{Deserialize, Serialize};
use ss_client_core::{authority::ChatRights, state::views::View, v1};
use ss_core::Id;
use tauri::State;
use ts_rs::TS;

fn id(value: &str) -> Result<Id, ApiError> {
    value
        .parse()
        .map_err(|_| ApiError::new("invalid_id", "Invalid message or channel identifier."))
}
fn display(bytes: &[u8]) -> Result<String, ApiError> {
    Id::try_from(bytes)
        .map(|id| id.to_string())
        .map_err(|_| ApiError::new("invalid_id", "Invalid server identifier."))
}
/// A failed history page (older, newer or around a message) as the chat's
/// alert shows it, beside Retry. The `code` stays what [`api_error`] gives;
/// only the client's own words (“history rate limited”, “state changed while
/// loading history; retry the page”, reqwest's text with the URL) are
/// replaced.
pub(crate) fn history_error(error: ss_client_core::Error) -> ApiError {
    use ss_client_core::Error as E;
    const FAILED: &str = "Couldn’t load messages. Try again.";
    const TIMED_OUT: &str = "Couldn’t load messages. The server didn’t answer in time.";
    let message = match &error {
        E::Disconnected => "That server is not connected.",
        E::Timeout => TIMED_OUT,
        E::Server { code, .. } if *code == i32::from(v1::ErrorCode::RateLimited) => {
            "Couldn’t load messages. Wait a moment and try again."
        }
        // The server answers 404 for a channel the member cannot see.
        E::Http(http) => match http.status() {
            Some(reqwest::StatusCode::NOT_FOUND | reqwest::StatusCode::FORBIDDEN) => {
                "This channel is no longer visible."
            }
            Some(_) => FAILED,
            None if http.is_timeout() => TIMED_OUT,
            None => "Couldn’t load messages. Check the connection and try again.",
        },
        _ => FAILED,
    };
    ApiError {
        message: message.into(),
        ..api_error(error)
    }
}
/// Discard draft candidates in Markdown code and convert offsets after
/// applying exactly the same trimming as the server. The server validates
/// the remaining references again under the database write lock.
pub(crate) fn bindings(
    content: &str,
    selected: Option<Vec<BridgeEmojiRef>>,
    base: i64,
) -> Result<Option<v1::EmojiBindings>, ApiError> {
    let Some(selected) = selected else {
        return Ok(None);
    };
    let body = content.trim();
    let leading = content[..content.len() - content.trim_start().len()]
        .encode_utf16()
        .count();
    let mut refs = Vec::new();
    let mut selected = selected.into_iter().peekable();
    for token in ss_core::emoji_refs::tokens(body) {
        let at = leading + body[..token.start].encode_utf16().count();
        while selected.peek().is_some_and(|r| (r.start as usize) < at) {
            selected.next();
        }
        if let Some(r) = selected
            .next_if(|r| r.start as usize == at && r.length as usize == token.end() - token.start)
        {
            refs.push(v1::EmojiRef {
                start_byte: token
                    .start
                    .try_into()
                    .map_err(|_| ApiError::new("invalid", "Invalid emoji position."))?,
                byte_len: r.length,
                emoji_id: r
                    .emoji_id
                    .map(|s| id(&s).map(|key| key.as_bytes().to_vec().into()))
                    .transpose()?,
            });
        }
    }
    Ok(Some(v1::EmojiBindings {
        refs,
        base_edited_at: base,
    }))
}

fn reference_views(message: &v1::Message) -> Result<Vec<BridgeEmojiRef>, ApiError> {
    let mut refs = Vec::new();
    let mut end = 0;
    let mut position = 0;
    for r in &message.emoji_refs {
        let start = r.start_byte as usize;
        let invalid = || ApiError::new("invalid", "Invalid emoji position.");
        let gap = message.content.get(end..start).ok_or_else(invalid)?;
        position += u32::try_from(gap.encode_utf16().count()).map_err(|_| invalid())?;
        end = start.checked_add(r.byte_len as usize).ok_or_else(invalid)?;
        let raw = message.content.get(start..end).ok_or_else(invalid)?;
        if !raw.is_ascii() || !raw.starts_with(':') || !raw.ends_with(':') {
            return Err(invalid());
        }
        refs.push(BridgeEmojiRef {
            start: position,
            length: r.byte_len,
            emoji_id: r.emoji_id.as_deref().map(display).transpose()?,
        });
        position += r.byte_len;
    }
    Ok(refs)
}

fn attachment_view(a: &v1::Attachment) -> Result<BridgeAttachment, ApiError> {
    Ok(BridgeAttachment {
        id: display(&a.id)?,
        filename: a.filename.clone(),
        mime: a.mime.clone(),
        size: a.size,
        width: a.width,
        height: a.height,
        removal: match v1::AttachmentState::try_from(a.state) {
            Ok(v1::AttachmentState::Available) => None,
            Ok(v1::AttachmentState::Expired) => Some(AttachmentRemoval::Expired),
            Ok(v1::AttachmentState::Removed) => Some(AttachmentRemoval::Removed),
            Err(_) => return Err(ApiError::new("invalid", "Invalid attachment state.")),
        },
    })
}

pub(crate) fn message_view(message: &v1::Message) -> Result<BridgeMessage, ApiError> {
    Ok(BridgeMessage {
        emoji_refs: reference_views(message)?,
        gif_id: message.gif_id.clone(),
        card: crate::cards::view(&message.card),
        app: message.author.as_ref().map_or_else(
            || message.webhook_id.is_some() || message.webhook_name.is_some(),
            |author| author.kind == i32::from(v1::UserKind::Bot),
        ),
        test: message.test,
        pinned: message.pinned,
        topic: message
            .topic
            .as_ref()
            .map(crate::topics::topic)
            .transpose()?,
        group: message.group.clone().map(Into::into),
        about: message
            .about
            .as_ref()
            .map(|about| {
                Ok::<_, ApiError>(crate::types::BridgeAbout {
                    list: about.list.clone(),
                    id: display(&about.entry_id)?,
                    row: about.row,
                })
            })
            .transpose()?,
        app_post: message
            .app_post
            .as_ref()
            .map(|post| {
                Ok::<_, ApiError>(crate::types::BridgeAppPost {
                    app: display(&post.app_id)?,
                    round: post.round.clone(),
                })
            })
            .transpose()?,
        deleted: false,
        id: display(&message.id)?,
        channel_id: display(&message.channel_id)?,
        author_name: message
            .author
            .as_ref()
            .map(|a| a.display_name.clone())
            .or_else(|| message.webhook_name.clone()),
        author_id: message
            .author
            .as_ref()
            .map(|a| display(&a.id))
            .transpose()?,
        username: message.author.as_ref().map(|a| a.username.clone()),
        reply_to: message.reply_to.as_deref().map(display).transpose()?,
        content: message.content.clone(),
        created_at: message.created_at,
        edited_at: message.edited_at,
        attachment_count: message.attachments.len().try_into().unwrap_or(u32::MAX),
        attachments: message
            .attachments
            .iter()
            .map(attachment_view)
            .collect::<Result<_, ApiError>>()?,
        previews: message
            .link_previews
            .iter()
            .map(|p| BridgePreview {
                url: p.url.clone(),
                title: p.title.clone(),
                description: p.description.clone(),
                image_url: p.image_url.clone(),
                site_name: p.site_name.clone(),
                details: p.details.as_ref().map(|d| crate::types::BridgeLinkDetails {
                    author: d.author.clone(),
                    handle: d.handle.clone(),
                    published: d.published.clone(),
                    duration: d.duration,
                    count: d.count,
                    images: u8::try_from(d.images.len().min(2)).unwrap_or(0),
                    avatar: d.avatar.is_some(),
                    kind: d.kind.clone(),
                    quote: d.quote.clone(),
                    quote_author: d.quote_author.clone(),
                    facts: d.facts.clone(),
                    starts: d.starts.clone(),
                    icon: d.icon.is_some(),
                    landed: d.landed.clone(),
                    format: d.format.clone(),
                    size: d.size,
                }),
            })
            .collect(),
        reactions: reactions_view(&message.reactions),
        reactions_revision: 0,
    })
}
/// The counters for the webview, in the server's order: one per key (two
/// summaries the server compares as one emoji are added together, the
/// first one's text kept) and none with a count of 0.
fn reactions_view(summaries: &[v1::ReactionSummary]) -> Vec<BridgeReaction> {
    let mut counters: Vec<BridgeReaction> = Vec::new();
    for counter in summaries.iter().filter_map(reaction_view) {
        if counter.count == 0 {
            continue;
        }
        match counters.iter_mut().find(|held| held.key == counter.key) {
            Some(held) => {
                held.count = held.count.saturating_add(counter.count);
                held.me |= counter.me;
            }
            None => counters.push(counter),
        }
    }
    counters
}
/// A counter for the webview; a summary without an emoji is left out.
fn reaction_view(summary: &v1::ReactionSummary) -> Option<BridgeReaction> {
    use ss_client_core::reactions;
    let emoji = summary.emoji.as_ref()?;
    Some(BridgeReaction {
        emoji: reactions::text(emoji)?,
        key: reactions::key(emoji)?,
        custom: matches!(
            emoji.kind,
            Some(v1::reaction_emoji::Kind::CustomId(_) | v1::reaction_emoji::Kind::Custom(_))
        ),
        count: summary.count,
        me: summary.me,
    })
}
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "a flat bridge struct the webview reads field by field"
)]
pub struct ChatSnapshot {
    /// One gapless run of messages: the newest, or the one around the
    /// requested message.
    pub(crate) messages: Vec<BridgeMessage>,
    /// Nothing older than the first message exists.
    pub(crate) start: bool,
    /// The run reaches the newest message; otherwise newer ones must be
    /// loaded before new messages show at its end.
    pub(crate) latest: bool,
    pub(crate) own_user_id: Option<String>,
    pub(crate) last_read: Option<String>,
    pub(crate) can_send: bool,
    pub(crate) can_attach: bool,
    pub(crate) can_manage: bool,
    /// The server offers reactions (`reactions` in its features): counters
    /// show, and one's own can be removed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub(crate) reactions: bool,
    /// `ADD_REACTIONS` here, on a server with reactions: Add reaction, and
    /// other members' counters can be clicked.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub(crate) can_react: bool,
    #[ts(as = "Option<crate::views::ViewStamp>", optional)]
    pub stamp: crate::views::ViewStamp,
}
#[tauri::command]
#[allow(
    clippy::unused_async,
    reason = "async commands run on the runtime, not the main thread"
)]
pub async fn chat_snapshot(
    state: State<'_, AppState>,
    server_id: String,
    channel_id: String,
    around: Option<String>,
) -> Result<ChatSnapshot, ApiError> {
    snapshot_for(&state, &server_id, &channel_id, around.as_deref())
}
/// Project the run of loaded messages around `around`, or the newest run.
/// Runs apart from it (a jump to an old message, or live messages the cache
/// let go) are left out: showing them side by side would hide the messages
/// missing between them.
pub(crate) fn snapshot_for(
    state: &AppState,
    server_id: &str,
    channel_id: &str,
    around: Option<&str>,
) -> Result<ChatSnapshot, ApiError> {
    let server = parse_server_id(server_id)?;
    let channel = id(channel_id)?;
    let around = around.map(id).transpose()?;
    let client = state
        .client(&server)
        .ok_or_else(|| ApiError::new("disconnected", "That server is not connected."))?;
    let store = client.state();
    store.retain_loaded_messages(channel);
    let view = store.read();
    let rights = ChatRights::of(&view, channel)
        .ok_or_else(|| ApiError::new("forbidden", "This channel is no longer visible."))?;
    let reactions = crate::voice_view::has_feature(&view, ss_client_core::reactions::FEATURE);
    let segment = view
        .messages
        .get(&channel)
        .map(|cache| cache.segment(around))
        .unwrap_or_default();
    let cache = view.messages.get(&channel);
    let mut messages = segment
        .messages
        .iter()
        .map(|message| {
            let mut row = message_view(message)?;
            if let (Some(cache), Ok(key)) = (cache, ss_core::Id::try_from(&message.id[..])) {
                row.reactions_revision = cache.reaction_revision(key);
            }
            Ok(row)
        })
        .collect::<Result<Vec<_>, ApiError>>()?;
    for message in &segment.deleted {
        let mut row = message_view(message)?;
        row.deleted = true;
        messages.push(row);
    }
    messages.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(ChatSnapshot {
        stamp: crate::views::ViewStamp::snapshot(
            &server,
            &view.views,
            &[View::Conversation(channel), View::Permissions],
        ),
        messages,
        start: segment.start,
        latest: segment.latest,
        own_user_id: view.own_user.as_ref().map(|u| display(&u.id)).transpose()?,
        last_read: view
            .read_states
            .get(&channel)
            .filter(|r| !r.last_read_message_id.is_empty())
            .map(|r| display(&r.last_read_message_id))
            .transpose()?,
        can_send: rights.send,
        can_attach: rights.attach,
        can_manage: rights.manage,
        reactions,
        can_react: reactions && rights.react,
    })
}
#[derive(Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub enum ChatAction {
    Typing {
        channel: String,
    },
    Edit {
        message: String,
        content: String,
        #[ts(optional)]
        selections: Option<Vec<BridgeEmojiRef>>,
        #[ts(optional, type = "number")]
        revision: Option<i64>,
    },
    Delete {
        message: String,
    },
    Read {
        channel: String,
        message: String,
    },
    Pin {
        message: String,
    },
    Unpin {
        message: String,
    },
}
#[tauri::command]
pub async fn chat_action(
    state: State<'_, AppState>,
    server_id: String,
    action: ChatAction,
) -> Result<(), ApiError> {
    action_for(&state, &server_id, action).await
}
async fn action_for(state: &AppState, server_id: &str, action: ChatAction) -> Result<(), ApiError> {
    let server = parse_server_id(server_id)?;
    let client = state
        .client(&server)
        .ok_or_else(|| ApiError::new("disconnected", "That server is not connected."))?;
    match action {
        ChatAction::Typing { channel } => {
            client
                .typing(v1::Typing {
                    channel_id: id(&channel)?.as_bytes().to_vec().into(),
                })
                .await
        }
        ChatAction::Edit {
            message,
            content,
            selections,
            revision,
        } => {
            client
                .edit_message(v1::EditMessage {
                    emoji_bindings: bindings(&content, selections, revision.unwrap_or_default())?,
                    message_id: id(&message)?.as_bytes().to_vec().into(),
                    content,
                    ..Default::default()
                })
                .await
        }
        ChatAction::Delete { message } => {
            client
                .delete_message(v1::DeleteMessage {
                    message_id: id(&message)?.as_bytes().to_vec().into(),
                })
                .await
        }
        ChatAction::Pin { message } => {
            client
                .pin_message(v1::PinMessage {
                    message_id: id(&message)?.as_bytes().to_vec().into(),
                })
                .await
        }
        ChatAction::Unpin { message } => {
            client
                .unpin_message(v1::UnpinMessage {
                    message_id: id(&message)?.as_bytes().to_vec().into(),
                })
                .await
        }
        ChatAction::Read { channel, message } => {
            client
                .mark_read(v1::MarkRead {
                    channel_id: id(&channel)?.as_bytes().to_vec().into(),
                    message_id: id(&message)?.as_bytes().to_vec().into(),
                })
                .await
        }
    }
    .map_err(api_error)
}

/// A pinned message, as it is now.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct PinnedMessage {
    message: BridgeMessage,
    /// Name of who pinned it.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pinned_by: Option<String>,
}

/// What is pinned in a channel, the newest pin first.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct PinnedMessages {
    pins: Vec<PinnedMessage>,
    /// `MANAGE_MESSAGES` here, which unpins.
    can_manage: bool,
}

#[tauri::command]
pub async fn pinned_messages(
    state: State<'_, AppState>,
    server_id: String,
    channel_id: String,
) -> Result<PinnedMessages, ApiError> {
    let server = parse_server_id(&server_id)?;
    let channel = id(&channel_id)?;
    let client = state
        .client(&server)
        .ok_or_else(|| ApiError::new("disconnected", "That server is not connected."))?;
    let pins = client
        .pinned_messages(channel)
        .await
        .map_err(history_error)?
        .into_iter()
        .map(|pin| {
            Ok(PinnedMessage {
                message: message_view(&pin.message)?,
                pinned_by: pin.pinned_by,
            })
        })
        .collect::<Result<_, ApiError>>()?;
    let rights = ChatRights::of(&client.state().read(), channel)
        .ok_or_else(|| ApiError::new("forbidden", "This channel is no longer visible."))?;
    Ok(PinnedMessages {
        pins,
        can_manage: rights.manage,
    })
}

#[tauri::command]
pub async fn message_context(
    state: State<'_, AppState>,
    server_id: String,
    channel_id: String,
    message_id: String,
) -> Result<(), ApiError> {
    message_context_for(&state, &server_id, &channel_id, &message_id).await
}
/// Load the history around `message_id` into the cache.
pub(crate) async fn message_context_for(
    state: &AppState,
    server_id: &str,
    channel_id: &str,
    message_id: &str,
) -> Result<(), ApiError> {
    let server = parse_server_id(server_id)?;
    let client = state
        .client(&server)
        .ok_or_else(|| ApiError::new("disconnected", "That server is not connected."))?;
    let message_id = id(message_id)?.to_string();
    let messages = client
        .load_around(id(channel_id)?, id(&message_id)?)
        .await
        .map_err(history_error)?;
    if !messages
        .iter()
        .any(|m| display(&m.id).is_ok_and(|key| key == message_id))
    {
        return Err(ApiError::new(
            "not_found",
            "This message was deleted or is not available in this channel.",
        ));
    }
    Ok(())
}
/// Load the messages after `message_id`: closes the gap below a jumped-to
/// message, page by page, until its run reaches the newest.
#[tauri::command]
pub async fn load_newer(
    state: State<'_, AppState>,
    server_id: String,
    channel_id: String,
    message_id: String,
) -> Result<Vec<BridgeMessage>, ApiError> {
    let server = parse_server_id(&server_id)?;
    let client = state
        .client(&server)
        .ok_or_else(|| ApiError::new("disconnected", "That server is not connected."))?;
    client
        .load_newer(id(&channel_id)?, id(&message_id)?)
        .await
        .map_err(history_error)?
        .iter()
        .map(message_view)
        .collect()
}
fn external_url(value: &str) -> Result<reqwest::Url, ApiError> {
    let url =
        reqwest::Url::parse(value).map_err(|_| ApiError::new("invalid_url", "Invalid link."))?;
    if ss_net::public_nostr_filter(value).is_some() {
        return Ok(url);
    }
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(ApiError::new(
            "invalid_url",
            "Open a web address without credentials or a public Nostr link.",
        ));
    }
    Ok(url)
}
#[tauri::command]
#[allow(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command arguments by value"
)]
pub fn open_chat_link(app: tauri::AppHandle, url: String) -> Result<(), ApiError> {
    use tauri_plugin_opener::OpenerExt;
    let url = external_url(&url)?;
    app.opener()
        .open_url(url.as_str(), None::<&str>)
        .map_err(|e| ApiError::new("open_link", e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bridge_distinguishes_expiry_from_admin_removal() {
        use v1::AttachmentState::{Available, Expired, Removed};

        let key = || bytes::Bytes::copy_from_slice(&Id::generate().as_bytes());
        let mut message = v1::Message {
            id: key(),
            channel_id: key(),
            attachments: [Available, Expired, Removed]
                .map(|state| v1::Attachment {
                    id: key(),
                    state: state.into(),
                    ..Default::default()
                })
                .to_vec(),
            ..Default::default()
        };
        let files = serde_json::to_value(message_view(&message).unwrap().attachments).unwrap();
        assert!(files[0].get("removal").is_none());
        assert_eq!(files[1]["removal"], "expired");
        assert_eq!(files[2]["removal"], "removed");
        message.attachments[0].state = 99;
        assert!(message_view(&message).is_err());
    }

    #[test]
    fn message_view_preserves_attachment_dimensions_when_known() {
        let picture = v1::Attachment {
            id: bytes::Bytes::copy_from_slice(&Id::generate().as_bytes()),
            width: Some(1200),
            height: Some(900),
            ..Default::default()
        };
        let document = v1::Attachment {
            id: bytes::Bytes::copy_from_slice(&Id::generate().as_bytes()),
            ..Default::default()
        };
        let view = message_view(&v1::Message {
            id: bytes::Bytes::copy_from_slice(&Id::generate().as_bytes()),
            channel_id: bytes::Bytes::copy_from_slice(&Id::generate().as_bytes()),
            attachments: vec![picture, document],
            ..Default::default()
        })
        .unwrap();
        let files = serde_json::to_value(view.attachments).unwrap();
        assert_eq!(files[0]["width"], 1200);
        assert_eq!(files[0]["height"], 900);
        assert!(files[1].get("width").is_none());
        assert!(files[1].get("height").is_none());
    }
    #[test]
    fn bindings_round_trip_trimmed_utf8_and_skip_code() {
        let key = Id::generate().to_string();
        let content = "  🎉 :party: `:party:` :party:  ";
        let selected = [5, 14, 23]
            .into_iter()
            .map(|start| BridgeEmojiRef {
                start,
                length: 7,
                emoji_id: (start != 23).then(|| key.clone()),
            })
            .collect();
        let result = bindings(content, Some(selected), 42).unwrap().unwrap();
        assert_eq!(result.base_edited_at, 42);
        assert_eq!(result.refs.len(), 2);
        assert_eq!(result.refs[0].start_byte, 5);
        assert_eq!(result.refs[1].start_byte, 23);
        let mut message = v1::Message {
            content: content.trim().to_owned(),
            emoji_refs: result.refs,
            ..Default::default()
        };
        let views = reference_views(&message).unwrap();
        assert_eq!(views[0].start, 3);
        assert_eq!(views[0].emoji_id.as_ref(), Some(&key));
        assert_eq!(views[1].start, 21);
        assert_eq!(views[1].emoji_id, None);
        message.emoji_refs[0].start_byte = 1;
        assert!(reference_views(&message).is_err());
    }

    #[test]
    fn history_failures_read_as_sentences_and_keep_their_codes() {
        use ss_client_core::Error as E;
        let status = |code: u16| {
            let response = tauri::http::Response::builder()
                .status(code)
                .body(Vec::<u8>::new())
                .unwrap();
            E::Http(
                reqwest::Response::from(response)
                    .error_for_status()
                    .unwrap_err(),
            )
        };
        ss_net::tls::install_default_crypto_provider();
        let transport = E::Http(
            reqwest::Client::new()
                .get("https://exa mple.invalid/")
                .build()
                .unwrap_err(),
        );
        let rate_limited = E::Server {
            code: v1::ErrorCode::RateLimited.into(),
            message: "history rate limited".into(),
            retry_after: Some(std::time::Duration::from_secs(3)),
            min_version: None,
            max_version: None,
        };
        let json = E::Json(serde_json::from_str::<u8>("x").unwrap_err());
        let cases = [
            (
                E::Disconnected,
                "disconnected",
                "That server is not connected.",
            ),
            (
                E::Timeout,
                "timeout",
                "Couldn’t load messages. The server didn’t answer in time.",
            ),
            (
                rate_limited,
                "server_5",
                "Couldn’t load messages. Wait a moment and try again.",
            ),
            (
                E::StateChanged,
                "client",
                "Couldn’t load messages. Try again.",
            ),
            (
                E::Protocol("duplicate history id"),
                "client",
                "Couldn’t load messages. Try again.",
            ),
            (json, "client", "Couldn’t load messages. Try again."),
            (status(404), "client", "This channel is no longer visible."),
            (status(500), "client", "Couldn’t load messages. Try again."),
            (status(401), "client", "Couldn’t load messages. Try again."),
            (
                transport,
                "client",
                "Couldn’t load messages. Check the connection and try again.",
            ),
        ];
        for (error, code, message) in cases {
            let shown = history_error(error);
            assert_eq!(
                (shown.code.as_str(), shown.message.as_str()),
                (code, message)
            );
        }
    }
    #[test]
    fn external_links_only_allow_safe_web_and_public_nostr_urls() {
        for url in [
            "javascript:alert(1)",
            "data:text/html,hi",
            "file:///tmp/file",
            "https://user:pass@example.com",
            "sideband://message/x",
            "nostr:nsec1example",
            "nostr://example.org/",
            "nostr:npub180cvv07tjdrrgpa0j7j7tmnyl2yr6yr7l8j4s3evf6u64th6gkwsyjh6w7",
        ] {
            assert!(external_url(url).is_err());
        }
        assert!(external_url("https://example.com/path?q=hello").is_ok());
        assert!(
            external_url("nostr:npub180cvv07tjdrrgpa0j7j7tmnyl2yr6yr7l8j4s3evf6u64th6gkwsyjh6w6")
                .is_ok()
        );
    }
    #[test]
    fn counters_merge_one_emoji_and_leave_out_empty_ones() {
        let summary = |text: &str, count, me| v1::ReactionSummary {
            emoji: Some(ss_client_core::reactions::emoji(text)),
            count,
            me,
        };
        let counters = reactions_view(&[
            summary("❤", 2, false),
            summary("🔥", 0, false),
            summary(":Logo:", 1, true),
            summary("❤️", 1, true),
            summary(":logo:", 1, false),
        ]);
        let shown: Vec<_> = counters
            .iter()
            .map(|c| (c.emoji.as_str(), c.count, c.me))
            .collect();
        assert_eq!(shown, [("❤", 3, true), (":logo:", 2, true)]);
    }
    async fn wait_for(
        state: &AppState,
        server: &str,
        channel: &str,
        predicate: impl Fn(&ChatSnapshot) -> bool,
    ) {
        tokio::time::timeout(std::time::Duration::from_secs(3), async {
            loop {
                if predicate(&snapshot_for(state, server, channel, None).unwrap()) {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
    }
    #[tokio::test]
    async fn live_bridge_tracks_send_edit_read_and_delete() {
        exercise_conversation(v1::ChannelKind::Text).await;
    }

    #[tokio::test]
    async fn voice_room_bridge_tracks_messages_without_joining_audio() {
        exercise_conversation(v1::ChannelKind::Voice).await;
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one end-to-end scenario against a real server"
    )]
    async fn exercise_conversation(kind: v1::ChannelKind) {
        use ss_client_core::{Client, ServerAddr};
        use ss_net::{pins::PinStore, server::Endpoint, tls};
        use std::sync::Arc;
        let dir = tempfile::tempdir().unwrap();
        let pool = Arc::new(
            ss_server::db::Pool::open(dir.path().join("server.db"))
                .await
                .unwrap(),
        );
        let invite = ss_server::auth::ensure_owner_invite(&pool)
            .await
            .unwrap()
            .unwrap();
        let identity = tls::generate_self_signed(dir.path()).await.unwrap();
        let fingerprint = tls::fingerprint(identity.certificates[0].as_ref());
        let endpoint = Endpoint::bind("127.0.0.1:0".parse().unwrap(), identity).unwrap();
        let server = Arc::new(ss_server::connection::Server::open(pool).await.unwrap());
        let task = tokio::spawn(server.run(endpoint.clone()));
        let state = AppState::open(&dir.path().join("desktop")).unwrap();
        let address = ServerAddr::new("127.0.0.1", endpoint.local_addr().unwrap().port()).unwrap();
        let key = address.id().unwrap();
        state.pins.set(&key, fingerprint).unwrap();
        let client = Client::connect_with_storage(
            address.clone(),
            crate::test_support::member(&address, "owner", &invite),
            state.pins.clone(),
            state.storage.clone(),
        )
        .await
        .unwrap();
        let channel = *client
            .state()
            .read()
            .channels
            .iter()
            .find(|(_, c)| c.kind == i32::from(kind))
            .unwrap()
            .0;
        let message = client
            .send_message(v1::SendMessage {
                channel_id: channel.as_bytes().to_vec().into(),
                content: "hello".into(),
                ..Default::default()
            })
            .await
            .unwrap();
        state.clients().insert(client).unwrap();
        let channel = channel.to_string();
        wait_for(&state, key.as_str(), &channel, |v| {
            v.messages.len() == 1
                && v.latest
                && v.can_send
                && v.messages[0].username.as_deref() == Some("owner")
        })
        .await;
        action_for(
            &state,
            key.as_str(),
            ChatAction::Edit {
                selections: None,
                revision: None,
                message: message.to_string(),
                content: "updated".into(),
            },
        )
        .await
        .unwrap();
        wait_for(&state, key.as_str(), &channel, |v| {
            v.messages[0].content == "updated" && v.messages[0].edited_at.is_some()
        })
        .await;
        action_for(
            &state,
            key.as_str(),
            ChatAction::Read {
                channel: channel.clone(),
                message: message.to_string(),
            },
        )
        .await
        .unwrap();
        wait_for(&state, key.as_str(), &channel, |v| {
            v.last_read.as_deref() == Some(&message.to_string())
        })
        .await;
        action_for(
            &state,
            key.as_str(),
            ChatAction::Delete {
                message: message.to_string(),
            },
        )
        .await
        .unwrap();
        wait_for(&state, key.as_str(), &channel, |v| {
            v.messages.len() == 1 && v.messages[0].deleted && v.messages[0].content.is_empty()
        })
        .await;
        assert!(snapshot_for(&state, key.as_str(), &Id::generate().to_string(), None).is_err());
        assert!(
            action_for(
                &state,
                key.as_str(),
                ChatAction::Delete {
                    message: "bad id".into()
                }
            )
            .await
            .is_err()
        );
        assert!(state.voice.lock().await.is_none());
        assert!(
            state
                .client(&key)
                .unwrap()
                .state()
                .read()
                .voice_states
                .is_empty()
        );
        task.abort();
    }
    #[test]
    fn projection_preserves_identity_reply_and_untrusted_text() {
        let message = v1::Message {
            id: Id::generate().as_bytes().to_vec().into(),
            channel_id: Id::generate().as_bytes().to_vec().into(),
            author: Some(v1::User {
                id: Id::generate().as_bytes().to_vec().into(),
                username: "immutable".into(),
                display_name: "Someone else".into(),
                ..Default::default()
            }),
            content: "<script>alert(1)</script>".into(),
            reply_to: Some(Id::generate().as_bytes().to_vec().into()),
            ..Default::default()
        };
        let view = message_view(&message).unwrap();
        assert_eq!(view.username.as_deref(), Some("immutable"));
        assert_eq!(view.content, message.content);
        assert_eq!(
            view.reply_to,
            Some(display(message.reply_to.as_ref().unwrap()).unwrap())
        );
        assert!(view.author_id.is_some());
        assert!(!view.app);
        let mut bot = message.clone();
        bot.author.as_mut().unwrap().kind = v1::UserKind::Bot.into();
        assert!(message_view(&bot).unwrap().app);
        let mut webhook = message;
        webhook.author = None;
        webhook.webhook_name = Some("Integration".into());
        let view = message_view(&webhook).unwrap();
        assert!(view.username.is_none());
        assert_eq!(view.author_name.as_deref(), Some("Integration"));
        assert!(view.app);
    }
}
