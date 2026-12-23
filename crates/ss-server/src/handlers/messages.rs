//! `SendMessage`, `EditMessage`, `DeleteMessage`, `Typing`, and `MarkRead`.
//!
//! The server stores raw text. Mentions are `<@ULID>` plus an authorized
//! `@everyone`. History pages live on the HTTP routes.

use std::{collections::HashMap, sync::Arc, time::Duration};

use ss_core::{ChannelKind, Id, Permissions, Timestamp};
use ss_proto::{
    v1::{self, ack, server_envelope},
    validate::{id_from_bytes, id_to_bytes},
};

use crate::{
    db::{
        self, NewMessage, attachments, channels, custom_emoji, messages, read_states, retention,
        users,
    },
    events::EventBus,
    limits::{KeyedLimiter, quota},
    perms::{AccessError, PermissionService},
    previews::{PreviewJob, PreviewQueue},
};

use super::{CommandReply, Error, moderation};

const MAX_CHARS: usize = 4000;
const MAX_NONCE: usize = 128;
const MAX_MENTIONS: usize = 50;
const MAX_ATTACHMENTS: usize = 10;
const EDIT_WINDOW_MS: i64 = 7 * 24 * 60 * 60 * 1000;
const NONCE_WINDOW_MS: i64 = 5 * 60 * 1000;
const SEND_BURST: u32 = 5;
const EVERYONE: &str = "@everyone";

/// How often and when a member may post. One for each process, so writing
/// through an app is no way around a timeout, slow mode or the send limit.
pub(crate) struct Posting {
    perms: Arc<PermissionService>,
    sends: KeyedLimiter<Id>,
    /// When each member last wrote through an app, by channel. Those messages
    /// carry the app's name, so slow mode can't find them by author.
    through_apps: std::sync::Mutex<HashMap<(Id, Id), i64>>,
}

impl Posting {
    /// Checks a post through an app, and counts it. The app's own timed posts
    /// don't come here.
    pub(crate) async fn through_app(
        &self,
        conn: &mut sqlx::SqliteConnection,
        actor: Id,
        channel_id: Id,
        posts: usize,
    ) -> Result<(), Error> {
        for need in [Permissions::VIEW_CHANNEL, Permissions::SEND_MESSAGES] {
            self.perms
                .check(actor, Some(channel_id), need)
                .map_err(|_| Error::Forbidden("missing send messages"))?;
        }
        let channel = channels::get(conn, channel_id)
            .await?
            .filter(|channel| channel.deleted_at.is_none() && channel.kind == ChannelKind::Text)
            .ok_or(Error::Invalid("not a text channel"))?;
        self.check(conn, actor, &channel).await?;
        let slow = channel.slow_mode_seconds > 0
            && !self.perms.holds(actor, Some(channel_id), Permissions::MANAGE_MESSAGES);
        if slow && posts > 1 {
            return Err(Error::Invalid("slow mode allows one message at a time"));
        }
        for _ in 0..posts {
            self.sends
                .check(&actor)
                .map_err(|wait| Error::RateLimited("sending messages too quickly", wait))?;
        }
        let now = Timestamp::now().as_millis();
        let mut last = self.through_apps.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        // Slow mode never lasts longer than a day.
        last.retain(|_, at| now - *at < 24 * 60 * 60 * 1000);
        last.insert((actor, channel_id), now);
        Ok(())
    }

    async fn check(
        &self,
        conn: &mut sqlx::SqliteConnection,
        actor: Id,
        channel: &db::Channel,
    ) -> Result<(), Error> {
        if channel.kind.is_direct() {
            return Ok(());
        }
        moderation::require_no_timeout(conn, actor).await?;
        let now = Timestamp::now().as_millis();
        if let Some(until) =
            moderation::slow_mode_until(conn, &self.perms, actor, channel, now)
                .await?
                .max(self.slow_after_app(actor, channel, now))
        {
            return Err(Error::RateLimited(
                "slow mode is enabled in this channel",
                Duration::from_millis(until.abs_diff(now)),
            ));
        }
        Ok(())
    }

    /// Until when slow mode holds back someone who last wrote through an app.
    fn slow_after_app(&self, actor: Id, channel: &db::Channel, now: i64) -> Option<i64> {
        if self.perms.holds(actor, Some(channel.id), Permissions::MANAGE_MESSAGES) {
            return None;
        }
        let last = self.through_apps.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let until = last.get(&(actor, channel.id))? + i64::from(channel.slow_mode_seconds) * 1000;
        (until > now).then_some(until)
    }
}

/// Text commands for one process.
pub struct Messages {
    perms: Arc<PermissionService>,
    bus: EventBus,
    posting: Arc<Posting>,
    typing: KeyedLimiter<(Id, Id)>,
    previews: PreviewQueue,
    pub(crate) gifbox: Option<Arc<crate::http::gifs::Provider>>,
}

impl Messages {
    /// Five sends per five seconds, and one typing event per five seconds.
    #[must_use]
    pub fn new(perms: Arc<PermissionService>, pool: Arc<db::Pool>, bus: EventBus) -> Self {
        Self {
            posting: Arc::new(Posting {
                perms: Arc::clone(&perms),
                sends: KeyedLimiter::new(quota(SEND_BURST, Duration::from_secs(5))),
                through_apps: std::sync::Mutex::default(),
            }),
            perms,
            bus: bus.clone(),
            typing: KeyedLimiter::new(quota(1, Duration::from_secs(5))),
            previews: PreviewQueue::new(pool, bus),
            gifbox: None,
        }
    }

    /// The posting limits, shared with what members write through apps.
    pub(crate) fn posting(&self) -> Arc<Posting> {
        Arc::clone(&self.posting)
    }

    /// Preview workers shared with webhook posts.
    pub(crate) fn previews(&self) -> PreviewQueue {
        self.previews.clone()
    }

    /// Dispatches a text command from connection `origin`. Other messages
    /// return `None`.
    ///
    /// `SendMessage` publishes its `MessageCreated` itself, under the bus
    /// hold (see [`crate::events`]); the reply still carries it for `origin`.
    pub async fn dispatch(
        &self,
        actor: Id,
        origin: Id,
        msg: &v1::client_envelope::Msg,
    ) -> Option<Result<CommandReply, Error>> {
        match msg {
            v1::client_envelope::Msg::SendMessage(command) => {
                Some(self.send(actor, origin, command).await)
            }
            v1::client_envelope::Msg::EditMessage(command) => Some(self.edit(actor, command).await),
            v1::client_envelope::Msg::DeleteMessage(command) => {
                Some(self.delete(actor, command).await)
            }
            v1::client_envelope::Msg::Typing(command) => Some(self.typing(actor, command).await),
            v1::client_envelope::Msg::MarkRead(command) => {
                Some(self.mark_read(actor, command).await)
            }
            _ => None,
        }
    }

    async fn send(
        &self,
        actor: Id,
        origin: Id,
        command: &v1::SendMessage,
    ) -> Result<CommandReply, Error> {
        let channel_id = required_id(&command.channel_id, "channel id must be 16 bytes")?;
        let has_media = command.gif_id.is_some() || !command.attachment_ids.is_empty();
        let content = body(&command.content, has_media)?;
        let nonce = nonce(command.nonce.as_deref())?;
        let (mentioned, everyone) = parse_mentions(&content)?;
        self.allow(
            actor,
            channel_id,
            Permissions::VIEW_CHANNEL,
            "unknown channel",
        )?;
        self.allow(
            actor,
            channel_id,
            Permissions::SEND_MESSAGES,
            "missing send messages",
        )?;
        if has_media {
            self.check_media(actor, channel_id, command)?;
        }
        if everyone {
            self.allow(
                actor,
                channel_id,
                Permissions::MENTION_EVERYONE,
                "missing mention everyone",
            )?;
        }
        let mut conn = self.perms.pool().write().await;
        let channel = self.require_chat(&mut conn, actor, channel_id).await?;
        if let Some(value) = nonce.as_deref() {
            let cutoff = Timestamp::from_millis(Timestamp::now().as_millis() - NONCE_WINDOW_MS);
            if let Some(id) = messages::get_by_nonce(&mut conn, actor, value, cutoff).await? {
                return Ok(CommandReply {
                    ack: ack::Result::MessageId(id_to_bytes(id)),
                    events: Vec::new(),
                });
            }
        }
        // Check after nonce recovery, under the same writer as insertion.
        // A retry of an accepted post must return its original message ID.
        self.posting.check(&mut conn, actor, &channel).await?;
        let reply_to = reply_target(&mut conn, channel_id, command.reply_to.as_deref()).await?;
        let mentions = known_users(&mut conn, &mentioned).await?;
        let files = claimable_files(&mut conn, actor, &command.attachment_ids).await?;
        self.posting
            .sends
            .check(&actor)
            .map_err(|wait| Error::RateLimited("sending messages too quickly", wait))?;
        // From the commit to the publish, so a session signing in either
        // counts this message in its snapshot or receives it, not both.
        let hold = self.bus.hold().await;
        let id = Id::generate();
        let message = NewMessage {
            id,
            channel_id,
            author_id: Some(actor),
            webhook_id: None,
            webhook_name: None,
            content: content.clone(),
            reply_to,
            mentions,
            mentions_everyone: everyone,
        };
        let selected = selections(command.emoji_bindings.as_ref())?;
        let stored = messages::insert_inner(
            &mut conn,
            message,
            nonce
                .as_deref()
                .map(|value| (actor, value, Timestamp::now())),
            selected.as_deref(),
            command.gif_id.as_deref(),
        )
        .await
        .map_err(binding_error)?;
        for file in &files {
            attachments::set_message(&mut conn, file.id, Some(id)).await?;
        }
        let wire = to_proto(&mut conn, &stored).await?;
        let event = server_envelope::Msg::MessageCreated(v1::MessageCreated {
            message: Some(wire),
            nonce,
        });
        self.bus.publish(Some(origin), event.clone());
        drop(hold);
        drop(conn);
        self.previews.enqueue(PreviewJob {
            message_id: id,
            content,
        });
        Ok(CommandReply {
            ack: ack::Result::MessageId(id_to_bytes(id)),
            events: vec![event],
        })
    }

    fn check_media(
        &self,
        actor: Id,
        channel_id: Id,
        command: &v1::SendMessage,
    ) -> Result<(), Error> {
        if let Some(id) = &command.gif_id {
            if self.perms.is_bot(actor) {
                return Err(Error::Forbidden("only members can share GIFs"));
            }
            if self.gifbox.is_none() {
                return Err(Error::Forbidden("GIF sharing is disabled"));
            }
            if !ss_core::gifs::valid_id(id) {
                return Err(Error::Invalid("invalid GIF identifier"));
            }
        }
        if command.attachment_ids.len() > MAX_ATTACHMENTS {
            return Err(Error::Invalid("a message can carry at most 10 attachments"));
        }
        self.allow(
            actor,
            channel_id,
            Permissions::ATTACH_FILES,
            "missing attach files",
        )
    }

    async fn edit(&self, actor: Id, command: &v1::EditMessage) -> Result<CommandReply, Error> {
        let message_id = required_id(&command.message_id, "message id must be 16 bytes")?;
        let content = body(&command.content, false)?;
        let (mentioned, everyone) = parse_mentions(&content)?;
        let mut conn = self.perms.pool().write().await;
        let current = live_message(&mut conn, message_id).await?;
        self.allow(
            actor,
            current.channel_id,
            Permissions::VIEW_CHANNEL,
            "unknown message",
        )?;
        if current.author_id != Some(actor) {
            return Err(Error::Forbidden("only the author can edit this message"));
        }
        if self.perms.direct_members(current.channel_id).is_none() {
            moderation::require_no_timeout(&mut conn, actor).await?;
        }
        if Timestamp::now()
            .as_millis()
            .saturating_sub(current.created_at.as_millis())
            > EDIT_WINDOW_MS
        {
            return Err(Error::Forbidden("edit window has closed"));
        }
        if everyone {
            self.allow(
                actor,
                current.channel_id,
                Permissions::MENTION_EVERYONE,
                "missing mention everyone",
            )?;
        }
        let mentions = known_users(&mut conn, &mentioned).await?;
        let revision = current.edited_at.map_or(0, Timestamp::as_millis);
        if command
            .emoji_bindings
            .as_ref()
            .is_some_and(|b| b.base_edited_at != revision)
        {
            return Err(Error::Invalid("message changed, reopen the edit"));
        }
        let selected = selections(command.emoji_bindings.as_ref())?;
        let stored = messages::edit_bound(
            &mut conn,
            message_id,
            &content,
            &mentions,
            everyone,
            Timestamp::from_millis(Timestamp::now().as_millis().max(revision.saturating_add(1))),
            selected.as_deref(),
        )
        .await
        .map_err(binding_error)?;
        let wire = to_proto(&mut conn, &stored).await?;
        Ok(CommandReply {
            ack: ack::Result::Empty(v1::Empty::default()),
            events: vec![server_envelope::Msg::MessageUpdated(v1::MessageUpdated {
                message: Some(wire),
                nonce: None,
            })],
        })
    }

    async fn delete(&self, actor: Id, command: &v1::DeleteMessage) -> Result<CommandReply, Error> {
        let message_id = required_id(&command.message_id, "message id must be 16 bytes")?;
        let mut conn = self.perms.pool().write().await;
        let current = live_message(&mut conn, message_id).await?;
        self.allow(
            actor,
            current.channel_id,
            Permissions::VIEW_CHANNEL,
            "unknown message",
        )?;
        if current.author_id != Some(actor) {
            self.allow(
                actor,
                current.channel_id,
                Permissions::MANAGE_MESSAGES,
                "missing manage messages",
            )?;
        }
        let wire = to_proto(&mut conn, &current).await?;
        messages::soft_delete(&mut conn, message_id, Timestamp::now()).await?;
        Ok(CommandReply {
            ack: ack::Result::Empty(v1::Empty::default()),
            events: vec![server_envelope::Msg::MessageDeleted(v1::MessageDeleted {
                message: Some(wire),
                nonce: None,
            })],
        })
    }

    async fn typing(&self, actor: Id, command: &v1::Typing) -> Result<CommandReply, Error> {
        let channel_id = required_id(&command.channel_id, "channel id must be 16 bytes")?;
        self.allow(
            actor,
            channel_id,
            Permissions::VIEW_CHANNEL,
            "unknown channel",
        )?;
        self.allow(
            actor,
            channel_id,
            Permissions::SEND_MESSAGES,
            "missing send messages",
        )?;
        let mut conn = self.perms.pool().read().await?;
        let channel = self.require_chat(&mut conn, actor, channel_id).await?;
        if !channel.kind.is_direct() {
            moderation::require_no_timeout(&mut conn, actor).await?;
        }
        drop(conn);
        self.typing
            .check(&(actor, channel_id))
            .map_err(|wait| Error::RateLimited("typing is rate limited", wait))?;
        Ok(CommandReply {
            ack: ack::Result::Empty(v1::Empty::default()),
            events: vec![server_envelope::Msg::TypingStarted(v1::TypingStarted {
                channel_id: id_to_bytes(channel_id),
                user_id: id_to_bytes(actor),
            })],
        })
    }

    async fn require_chat(
        &self,
        conn: &mut sqlx::SqliteConnection,
        actor: Id,
        id: Id,
    ) -> Result<db::Channel, Error> {
        let channel = channels::get(conn, id)
            .await?
            .filter(|channel| channel.deleted_at.is_none())
            .ok_or(Error::NotFound("unknown channel"))?;
        if self.perms.supports_chat(actor, channel.kind) {
            Ok(channel)
        } else {
            Err(Error::Invalid("not a text channel"))
        }
    }

    async fn mark_read(&self, actor: Id, command: &v1::MarkRead) -> Result<CommandReply, Error> {
        let channel_id = required_id(&command.channel_id, "channel id must be 16 bytes")?;
        let message_id = required_id(&command.message_id, "message id must be 16 bytes")?;
        self.allow(
            actor,
            channel_id,
            Permissions::VIEW_CHANNEL,
            "unknown channel",
        )?;
        let mut conn = self.perms.pool().write().await;
        let message = messages::get(&mut conn, message_id)
            .await?
            .ok_or(Error::NotFound("unknown message"))?;
        if message.channel_id != channel_id {
            return Err(Error::Invalid("message is in another channel"));
        }
        read_states::upsert(&mut conn, actor, channel_id, message_id).await?;
        let (unread_count, mention_count) =
            messages::unread(&mut conn, channel_id, actor, message_id).await?;
        // Unread message counts are for DMs and group DMs (`dm-unread-counts`).
        let direct = channels::get(&mut conn, channel_id)
            .await?
            .is_some_and(|channel| matches!(channel.kind, ChannelKind::Dm | ChannelKind::GroupDm));
        Ok(CommandReply {
            ack: ack::Result::Empty(v1::Empty::default()),
            events: vec![server_envelope::Msg::ReadStateUpdated(
                v1::ReadStateUpdated {
                    channel_id: id_to_bytes(channel_id),
                    last_read_message_id: id_to_bytes(message_id),
                    mention_count,
                    unread_count: if direct { unread_count } else { 0 },
                },
            )],
        })
    }

    fn allow(
        &self,
        user: Id,
        channel: Id,
        permission: Permissions,
        message: &'static str,
    ) -> Result<(), Error> {
        self.perms
            .check(user, Some(channel), permission)
            .map_err(|error| match error {
                AccessError::NotFound => Error::NotFound(message),
                AccessError::Forbidden => Error::Forbidden(message),
            })
    }
}

fn binding_error(error: db::Error) -> Error {
    if matches!(error, db::Error::Conflict) {
        Error::Invalid("emoji selection changed, select it again")
    } else {
        error.into()
    }
}

fn selections(
    input: Option<&v1::EmojiBindings>,
) -> Result<Option<Vec<db::emoji_refs::Binding>>, Error> {
    input
        .map(|b| {
            b.refs
                .iter()
                .map(|r| {
                    Ok(db::emoji_refs::Binding {
                        start: r.start_byte,
                        len: r.byte_len,
                        id: r
                            .emoji_id
                            .as_ref()
                            .map(|id| required_id(id, "invalid emoji ID"))
                            .transpose()?,
                    })
                })
                .collect()
        })
        .transpose()
}

pub(crate) fn wire_refs(refs: Vec<db::emoji_refs::Binding>) -> Vec<v1::EmojiRef> {
    refs.into_iter()
        .map(|r| v1::EmojiRef {
            start_byte: r.start,
            byte_len: r.len,
            emoji_id: r.id.map(id_to_bytes),
        })
        .collect()
}

/// Protobuf form of a stored message, including mentions and attachments.
pub(crate) async fn to_proto(
    conn: &mut sqlx::SqliteConnection,
    message: &db::Message,
) -> Result<v1::Message, db::Error> {
    let refs = db::emoji_refs::load(conn, &[message.id])
        .await?
        .remove(&message.id)
        .unwrap_or_default();
    to_proto_with_refs(conn, message, refs).await
}

pub(crate) async fn to_proto_with_refs(
    conn: &mut sqlx::SqliteConnection,
    message: &db::Message,
    refs: Vec<db::emoji_refs::Binding>,
) -> Result<v1::Message, db::Error> {
    let author = match message.author_id {
        Some(author_id) => users::get(conn, author_id).await?.map(|user| v1::User {
            deleted: user.deleted_at.is_some(),
            id: id_to_bytes(user.id),
            username: user.username,
            display_name: user.display_name,
            avatar_attachment_id: user.avatar_attachment_id.map(id_to_bytes),
            kind: i32::from(match user.kind {
                ss_core::UserKind::Bot => v1::UserKind::Bot,
                _ => v1::UserKind::User,
            }),
        }),
        None => None,
    };
    let mentions = messages::mentions(conn, message.id).await?;
    let files = retention::for_message(conn, message.id).await?;
    let previews = crate::previews::current_cards(conn, message).await?;
    Ok(v1::Message {
        id: id_to_bytes(message.id),
        channel_id: id_to_bytes(message.channel_id),
        author,
        content: message.content.clone(),
        emoji_refs: wire_refs(refs),
        gif_id: message.gif_id.clone(),
        reply_to: message.reply_to.map(id_to_bytes),
        attachments: files.into_iter().map(wire_attachment).collect(),
        mentions: mentions.into_iter().map(id_to_bytes).collect(),
        link_previews: previews.into_iter().map(wire_preview).collect(),
        created_at: message.created_at.as_millis(),
        edited_at: message.edited_at.map(Timestamp::as_millis),
        webhook_id: message.webhook_id.map(id_to_bytes),
        webhook_name: message.webhook_name.clone(),
        // Per viewer: filled on history and search reads only.
        reactions: Vec::new(),
    })
}

fn wire_preview(preview: db::LinkPreview) -> v1::LinkPreview {
    v1::LinkPreview {
        url: preview.url,
        title: preview.title,
        description: preview.description,
        image_url: preview.image_url,
        site_name: preview.site_name,
        details: preview.details,
    }
}

fn wire_attachment(file: retention::MessageFile) -> v1::Attachment {
    v1::Attachment {
        id: id_to_bytes(file.id),
        filename: file.filename,
        mime: file.mime,
        size: u64::try_from(file.size).unwrap_or(0),
        width: file.width.and_then(|value| u32::try_from(value).ok()),
        height: file.height.and_then(|value| u32::try_from(value).ok()),
        state: i32::from(match file.reason {
            None => v1::AttachmentState::Available,
            Some(retention::Reason::Expired) => v1::AttachmentState::Expired,
            Some(retention::Reason::Removed) => v1::AttachmentState::Removed,
        }),
    }
}

async fn live_message(conn: &mut sqlx::SqliteConnection, id: Id) -> Result<db::Message, Error> {
    messages::get(conn, id)
        .await?
        .filter(|message| message.deleted_at.is_none())
        .ok_or(Error::NotFound("unknown message"))
}

async fn reply_target(
    conn: &mut sqlx::SqliteConnection,
    channel_id: Id,
    reply_to: Option<&[u8]>,
) -> Result<Option<Id>, Error> {
    let Some(bytes) = reply_to else {
        return Ok(None);
    };
    let id = required_id(bytes, "reply id must be 16 bytes")?;
    let message = messages::get(conn, id)
        .await?
        .ok_or(Error::NotFound("unknown message"))?;
    if message.channel_id != channel_id {
        return Err(Error::Invalid("reply is in another channel"));
    }
    if message.deleted_at.is_some() {
        return Err(Error::Invalid("cannot reply to a deleted message"));
    }
    Ok(Some(id))
}

async fn known_users(conn: &mut sqlx::SqliteConnection, ids: &[Id]) -> Result<Vec<Id>, Error> {
    let mut kept = Vec::new();
    for id in ids {
        if users::get(conn, *id).await?.is_some() {
            kept.push(*id);
        }
    }
    Ok(kept)
}

async fn claimable_files(
    conn: &mut sqlx::SqliteConnection,
    actor: Id,
    ids: &[bytes::Bytes],
) -> Result<Vec<db::Attachment>, Error> {
    let mut files = Vec::new();
    for raw in ids {
        let id = required_id(raw, "attachment id must be 16 bytes")?;
        if files.iter().any(|file: &db::Attachment| file.id == id) {
            return Err(Error::Invalid("attachment is listed twice"));
        }
        let file = attachments::get(conn, id)
            .await?
            .ok_or(Error::NotFound("unknown attachment"))?;
        if file.uploader_id != actor {
            return Err(Error::Forbidden("attachment belongs to someone else"));
        }
        if file.message_id.is_some()
            || custom_emoji::is_image(conn, id).await?
            || attachments::is_photo(conn, id).await?
        {
            return Err(Error::Invalid("attachment is already used"));
        }
        files.push(file);
    }
    Ok(files)
}

fn body(content: &str, has_attachments: bool) -> Result<String, Error> {
    let trimmed = content.trim();
    let len = trimmed.chars().count();
    if len == 0 && !has_attachments {
        return Err(Error::Invalid("message is empty"));
    }
    if len > MAX_CHARS {
        return Err(Error::Invalid("message is too long"));
    }
    Ok(trimmed.to_owned())
}

fn nonce(value: Option<&str>) -> Result<Option<String>, Error> {
    match value {
        None | Some("") => Ok(None),
        Some(value) if value.chars().count() > MAX_NONCE => {
            Err(Error::Invalid("nonce is too long"))
        }
        Some(value) => Ok(Some(value.to_owned())),
    }
}

pub(crate) fn parse_mentions(content: &str) -> Result<(Vec<Id>, bool), Error> {
    let mut users = Vec::new();
    let mut rest = content;
    while let Some(start) = rest.find("<@") {
        let after = &rest[start + 2..];
        let Some(end) = after.find('>') else {
            break;
        };
        if let Ok(id) = after[..end].parse::<Id>()
            && !users.contains(&id)
        {
            users.push(id);
        }
        rest = &after[end + 1..];
    }
    if users.len() > MAX_MENTIONS {
        return Err(Error::Invalid("too many mentions"));
    }
    users.sort_unstable();
    Ok((users, mentions_everyone(content)))
}

fn mentions_everyone(content: &str) -> bool {
    content.match_indices(EVERYONE).any(|(index, _)| {
        let before = index == 0
            || content[..index]
                .chars()
                .next_back()
                .is_none_or(|char| !char.is_ascii_alphanumeric());
        let after = index + EVERYONE.len();
        let after_ok = content[after..]
            .chars()
            .next()
            .is_none_or(|char| !char.is_ascii_alphanumeric());
        before && after_ok
    })
}

fn required_id(bytes: impl AsRef<[u8]>, message: &'static str) -> Result<Id, Error> {
    id_from_bytes(bytes.as_ref()).map_err(|_| Error::Invalid(message))
}
