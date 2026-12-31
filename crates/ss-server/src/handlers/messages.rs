//! `SendMessage`, `EditMessage`, `DeleteMessage`, `Typing`, and `MarkRead`.
//!
//! The server stores raw text. Mentions are `<@ULID>` plus an authorized
//! `@everyone`. History pages live on the HTTP routes.

use std::{sync::Arc, time::Duration};

use sqlx::Connection;
use ss_core::{ChannelKind, Id, Permissions, Timestamp};
use ss_proto::{
    v1::{self, ack, server_envelope},
    validate::{id_from_bytes, id_to_bytes},
};

use crate::{
    cards,
    db::{
        self, NewMessage, attachments, channels, custom_emoji, messages, read_states, retention,
        users,
    },
    events::EventBus,
    limits::{KeyedLimiter, quota},
    perms::{AccessError, PermissionService},
    posts,
    previews::{PreviewJob, PreviewQueue},
};

use super::{CommandReply, Error, moderation, topics};

const MAX_CHARS: usize = 4000;
const MAX_NONCE: usize = 128;
const MAX_MENTIONS: usize = 50;
const MAX_ATTACHMENTS: usize = 10;
const EDIT_WINDOW_MS: i64 = 7 * 24 * 60 * 60 * 1000;
const NONCE_WINDOW_MS: i64 = 5 * 60 * 1000;
const SEND_BURST: u32 = 5;
const EVERYONE: &str = "@everyone";

/// Text commands for one process.
pub struct Messages {
    perms: Arc<PermissionService>,
    bus: EventBus,
    sends: KeyedLimiter<Id>,
    typing: KeyedLimiter<(Id, Id)>,
    previews: PreviewQueue,
    pub(crate) gifbox: Option<Arc<crate::http::gifs::Provider>>,
}

impl Messages {
    /// Five sends per five seconds, and one typing event per five seconds.
    #[must_use]
    pub fn new(perms: Arc<PermissionService>, pool: Arc<db::Pool>, bus: EventBus) -> Self {
        Self {
            perms,
            bus: bus.clone(),
            sends: KeyedLimiter::new(quota(SEND_BURST, Duration::from_secs(5))),
            typing: KeyedLimiter::new(quota(1, Duration::from_secs(5))),
            previews: PreviewQueue::new(pool, bus),
            gifbox: None,
        }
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
        let card = self.card(actor, &content, &command.card)?;
        let topic = self.topic(actor, command.topic.as_ref())?;
        let about = command.about.as_ref().map(about).transpose()?;
        let nonce = nonce(command.nonce.as_deref())?;
        let (mentioned, everyone) = parse_mentions(&content)?;
        self.may_send(actor, channel_id, everyone, command)?;
        let mut conn = self.perms.pool().write().await;
        let channel = self.require_chat(&mut conn, actor, channel_id).await?;
        if let Some(reply) = already_sent(&mut conn, actor, nonce.as_deref()).await? {
            return Ok(reply);
        }
        // Check after nonce recovery, under the same writer as insertion.
        // A retry of an accepted post must return its original message ID.
        self.check_posting(&mut conn, actor, &channel).await?;
        let reply_to = reply_target(&mut conn, channel_id, command.reply_to.as_deref()).await?;
        if let Some(about) = &about {
            Box::pin(entry_is_here(&mut conn, channel_id, about)).await?;
        }
        let mentions = known_users(&mut conn, &mentioned).await?;
        let files = claimable_files(&mut conn, actor, &command.attachment_ids).await?;
        self.sends
            .check(&actor)
            .map_err(|wait| Error::RateLimited("sending messages too quickly", wait))?;
        // From the commit to the publish, so a session signing in either
        // counts this message in its snapshot or receives it, not both.
        let hold = self.bus.hold().await;
        let message = NewMessage {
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
        // Dropped without a commit, it rolls back, so a send that fails part
        // way saves nothing and its nonce stays free for the retry.
        let mut tx = conn.begin().await.map_err(db::Error::from)?;
        let mut stored = messages::insert_rows(
            &mut tx,
            message,
            self.perms.pool().now(),
            messages::Extras {
                nonce: nonce.as_deref().map(|value| (actor, value)),
                selected: selected.as_deref(),
                gif_id: command.gif_id.as_deref(),
                card: &card,
            },
        )
        .await
        .map_err(binding_error)?;
        let id = stored.id;
        if let Some((_, about)) = about {
            messages::set_about(&mut tx, &mut stored, about).await?;
        }
        link_files(&mut tx, &files, id).await?;
        // Every message in a DM alerts already.
        let followers = match topic {
            Some(topic) if !channel.kind.is_direct() => {
                topics::attach(&mut tx, &self.perms, &mut stored, actor, &topic).await?
            }
            _ => Vec::new(),
        };
        // Read back before the commit: after it, nothing may fail and leave a
        // saved message that nobody was told about.
        let wire = to_proto(&mut tx, &stored).await?;
        tx.commit().await.map_err(db::Error::from)?;
        crate::observe::record_message();
        let event = server_envelope::Msg::MessageCreated(v1::MessageCreated {
            message: Some(wire),
            nonce,
            followed: false,
        });
        self.bus
            .publish_followed(Some(origin), event.clone(), followers);
        drop(hold);
        drop(conn);
        if card.is_empty() {
            self.previews.enqueue(PreviewJob {
                message_id: id,
                content,
            });
        }
        Ok(CommandReply {
            ack: ack::Result::MessageId(id_to_bytes(id)),
            events: vec![event],
        })
    }

    /// The permissions that `command` needs.
    fn may_send(
        &self,
        actor: Id,
        channel_id: Id,
        everyone: bool,
        command: &v1::SendMessage,
    ) -> Result<(), Error> {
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
        if command.gif_id.is_some() || !command.attachment_ids.is_empty() {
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
        Ok(())
    }

    /// The checked card to store. Empty without one, or when every part was.
    fn card(
        &self,
        actor: Id,
        content: &str,
        card: &[v1::CardPart],
    ) -> Result<Vec<v1::CardPart>, Error> {
        if card.is_empty() {
            return Ok(Vec::new());
        }
        if !self.perms.is_bot(actor) {
            return Err(Error::Forbidden("only bots and webhooks can send cards"));
        }
        cards::check_parts(content, card)
            .map(|checked| checked.parts)
            .map_err(|problems| {
                Error::Refused(
                    problems
                        .first()
                        .map_or_else(|| "card is not valid".to_owned(), ToString::to_string),
                )
            })
    }

    /// What members can follow, from a bot's post.
    fn topic(
        &self,
        actor: Id,
        topic: Option<&v1::PostTopic>,
    ) -> Result<Option<posts::Topic>, Error> {
        let Some(topic) = topic else {
            return Ok(None);
        };
        if !self.perms.is_bot(actor) {
            return Err(Error::Forbidden("only bots and webhooks can set a topic"));
        }
        let mut problems = Vec::new();
        let written = serde_json::json!({ "name": topic.name, "id": topic.id });
        let topic = posts::topic(Some(&written), &mut problems);
        match problems.first() {
            Some(problem) => Err(Error::Refused(problem.to_string())),
            None => Ok(topic),
        }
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

    async fn check_posting(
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
            moderation::slow_mode_until(conn, &self.perms, actor, channel, now).await?
        {
            return Err(Error::RateLimited(
                "slow mode is enabled in this channel",
                Duration::from_millis(until.abs_diff(now)),
            ));
        }
        Ok(())
    }

    async fn edit(&self, actor: Id, command: &v1::EditMessage) -> Result<CommandReply, Error> {
        let message_id = required_id(&command.message_id, "message id must be 16 bytes")?;
        let content = body(&command.content, false)?;
        let card = self.card(actor, &content, &command.card)?;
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
            messages::Body {
                content: &content,
                card: &card,
                mentions: &mentions,
                mentions_everyone: everyone,
            },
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
        // The stored position, which another session may have moved further.
        let read = read_states::upsert(&mut conn, actor, channel_id, message_id)
            .await?
            .last_read_message_id;
        let (unread_count, mention_count) =
            messages::unread(&mut conn, channel_id, actor, read).await?;
        // Unread message counts are for DMs, group DMs (`dm-unread-counts`)
        // and the chats beside apps.
        let direct = channels::get(&mut conn, channel_id)
            .await?
            .is_some_and(|channel| channel.kind.is_direct() || channel.kind == ChannelKind::App);
        Ok(CommandReply {
            ack: ack::Result::Empty(v1::Empty::default()),
            events: vec![server_envelope::Msg::ReadStateUpdated(
                v1::ReadStateUpdated {
                    channel_id: id_to_bytes(channel_id),
                    last_read_message_id: id_to_bytes(read),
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
    let topic = match message.topic_id {
        Some(id) => db::topics::get(conn, id).await?.map(|(name, _)| v1::Topic {
            id: id_to_bytes(id),
            name,
        }),
        None => None,
    };
    Ok(v1::Message {
        id: id_to_bytes(message.id),
        channel_id: id_to_bytes(message.channel_id),
        author,
        content: message.content.clone(),
        emoji_refs: wire_refs(refs),
        gif_id: message.gif_id.clone(),
        card: message.card.clone(),
        reply_to: message.reply_to.map(id_to_bytes),
        attachments: files.into_iter().map(wire_attachment).collect(),
        mentions: mentions.into_iter().map(id_to_bytes).collect(),
        link_previews: previews.into_iter().map(wire_preview).collect(),
        created_at: message.created_at.as_millis(),
        edited_at: message.edited_at.map(Timestamp::as_millis),
        webhook_id: message.webhook_id.map(id_to_bytes),
        webhook_name: message.webhook_name.clone(),
        test: message.test,
        pinned: false,
        topic,
        group: message.group.clone(),
        about: message.about.as_ref().and_then(|about| {
            Some(v1::AppEntryRef {
                list: about.list.clone(),
                entry_id: id_to_bytes(about.id.parse().ok()?),
                row: about.row,
            })
        }),
        app_post: message.app_post.as_ref().and_then(|post| {
            Some(v1::AppPost {
                app_id: id_to_bytes(post.app.parse().ok()?),
                round: post.round.clone(),
            })
        }),
        // Per viewer: filled on history and search reads only.
        reactions: Vec::new(),
    })
}

fn about(sent: &v1::AppEntryRef) -> Result<(Id, db::About), Error> {
    let id = required_id(&sent.entry_id, "entry id must be 16 bytes")?;
    let about = db::About {
        list: sent.list.clone(),
        id: id.to_string(),
        row: sent.row,
    };
    Ok((id, about))
}

/// Whether `about` is in the app and the round that this chat stands beside.
/// Whoever reads the chat may see that round, so this tells nothing new.
async fn entry_is_here(
    conn: &mut sqlx::SqliteConnection,
    channel: Id,
    (id, about): &(Id, db::About),
) -> Result<(), Error> {
    const GONE: Error = Error::NotFound("what this is about isn't there");
    let (app, round) = channels::app_of_chat(conn, channel).await?.ok_or(GONE)?;
    let follows = db::apps::get(conn, app)
        .await?
        .and_then(|row| crate::apps::rules::parse(&row.rules).ok())
        .and_then(|rules| rules.chat)
        .is_some_and(|chat| chat.follows == about.list);
    let here = db::apps::entry(conn, app, *id)
        .await?
        .is_some_and(|entry| entry.list == about.list && entry.round == round);
    if follows && here { Ok(()) } else { Err(GONE) }
}

fn wire_preview(preview: db::LinkPreview) -> v1::LinkPreview {
    v1::LinkPreview {
        url: preview.url,
        title: preview.title,
        description: preview.description,
        image_url: preview.image_url.map(crate::previews::without_key),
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

/// The answer to a retry whose first try was stored, with that message's ID.
async fn already_sent(
    conn: &mut sqlx::SqliteConnection,
    actor: Id,
    nonce: Option<&str>,
) -> Result<Option<CommandReply>, Error> {
    let Some(nonce) = nonce else {
        return Ok(None);
    };
    let cutoff = Timestamp::from_millis(Timestamp::now().as_millis() - NONCE_WINDOW_MS);
    let sent = messages::get_by_nonce(conn, actor, nonce, cutoff).await?;
    Ok(sent.map(|id| CommandReply {
        ack: ack::Result::MessageId(id_to_bytes(id)),
        events: Vec::new(),
    }))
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

async fn link_files(
    tx: &mut sqlx::SqliteConnection,
    files: &[db::Attachment],
    message_id: Id,
) -> Result<(), Error> {
    for file in files {
        if !attachments::claim(tx, file.id, message_id).await? {
            return Err(Error::Invalid("attachment is already used"));
        }
    }
    Ok(())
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
