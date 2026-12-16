//! Reaction commands: `AddReaction`, `RemoveReaction`, `ListReactions`,
//! `GetReactionLimits` and `SetReactionLimits`.
//!
//! Adding needs `VIEW_CHANNEL` and `ADD_REACTIONS` in the message's channel
//! (for a bot, in its token's scopes too, as every check applies). Removing
//! takes back only the caller's own reaction and needs only `VIEW_CHANNEL`;
//! nobody removes another member's, `MANAGE_MESSAGES` included. Listing who
//! reacted needs `VIEW_CHANNEL`; reading the limits needs nothing, changing
//! them `MANAGE_SERVER`.
//!
//! Each change is made under the database writer and its event published on
//! the bus before the writer is released, with no origin, so every session
//! (the actor's own included) receives the events in the order the changes
//! were stored and the count each carries is the count at that point. The
//! command reply carries only the ack. A repeated add or a removal of a
//! reaction the member does not have changes nothing and sends no event.
//!
//! Adds and removals are not audited: they are ordinary member activity, as
//! sending a message is, and would flood the log. A limits change is
//! (`reactions.limits`, with the values before and after).

use std::{sync::Arc, time::Duration};

use sqlx::Connection;
use ss_core::{
    Id, Permissions, Timestamp,
    reaction::{ReactionEmoji, ReactionError},
};
use ss_proto::{
    v1::{self, ErrorCode, ack, reaction_emoji::Kind, server_envelope},
    validate::{id_from_bytes, id_to_bytes},
};

use crate::{
    db::{self, NewAuditEntry, audit_log, custom_emoji, messages, reactions, settings, users},
    events::EventBus,
    limits::{KeyedLimiter, quota},
    perms::{AccessError, PermissionService},
    reactions::{self as rules, Limits},
    storage::Store,
};

use super::{CommandReply, Error};

/// Reaction adds and removals one account may make at once.
pub const REACTION_BURST: u32 = 20;
/// Then one more per this period: five a second.
pub const REACTION_PERIOD: Duration = Duration::from_millis(200);

/// Reaction commands for one process.
pub struct Reactions {
    perms: Arc<PermissionService>,
    bus: EventBus,
    files: Store,
    changes: KeyedLimiter<Id>,
}

impl Reactions {
    /// Reads the ceilings from `files`; publishes events on `bus`.
    #[must_use]
    pub fn new(perms: Arc<PermissionService>, bus: EventBus, files: Store) -> Self {
        Self {
            perms,
            bus,
            files,
            changes: KeyedLimiter::new(quota(REACTION_BURST, REACTION_PERIOD)),
        }
    }

    /// Dispatches the reaction commands. Other messages return `None`.
    pub async fn dispatch(
        &self,
        actor: Id,
        msg: &v1::client_envelope::Msg,
    ) -> Option<Result<CommandReply, Error>> {
        use v1::client_envelope::Msg;
        match msg {
            Msg::AddReaction(command) => Some(self.add(actor, command).await),
            Msg::RemoveReaction(command) => Some(self.remove(actor, command).await),
            Msg::ListReactions(command) => Some(self.list(actor, command).await),
            Msg::GetReactionLimits(_) => Some(self.get_limits(actor).await),
            Msg::SetReactionLimits(command) => Some(self.set_limits(actor, command).await),
            _ => None,
        }
    }

    async fn add(&self, actor: Id, command: &v1::AddReaction) -> Result<CommandReply, Error> {
        let message_id = message_id(&command.message_id)?;
        let stored = stored_key(command.emoji.as_ref(), true)?;
        self.changes
            .check(&actor)
            .map_err(|wait| Error::RateLimited("reacting too quickly", wait))?;
        let mut guard = self.perms.pool().write().await;
        let mut tx = guard.begin().await.map_err(db::Error::from)?;
        let channel = self.visible_message(&mut tx, actor, message_id).await?;
        self.allow(actor, channel, Permissions::ADD_REACTIONS)?;
        super::moderation::require_no_timeout(&mut tx, actor).await?;
        let name = if let Some(key) = ss_core::reaction::CustomKey::parse(&stored) {
            let row = custom_emoji::get(&mut tx, key.id)
                .await?
                .ok_or(Error::NotFound("unknown custom emoji"))?;
            Some(row.name)
        } else {
            None
        };
        if reactions::has(&mut tx, message_id, actor, &stored).await? {
            return Ok(empty());
        }
        let limits = rules::limits(&mut tx, self.files.reaction_ceilings()).await?;
        if reactions::by_member(&mut tx, message_id, actor).await? >= i64::from(limits.per_member) {
            return Err(Error::Limit(
                ErrorCode::MemberReactionLimit,
                "you have added the most reactions allowed on this message",
            ));
        }
        let count = reactions::count(&mut tx, message_id, &stored).await?;
        if count == 0
            && reactions::distinct_emoji(&mut tx, message_id).await?
                >= i64::from(limits.emoji_per_message)
        {
            return Err(Error::Limit(
                ErrorCode::MessageReactionLimit,
                "this message has the most different emoji allowed",
            ));
        }
        let now = Timestamp::now().as_millis();
        reactions::insert_named(&mut tx, message_id, actor, &stored, name.as_deref(), now).await?;
        tx.commit().await.map_err(db::Error::from)?;
        // Published before the writer is released: events leave in the
        // order the changes were stored.
        self.bus.publish(
            None,
            server_envelope::Msg::ReactionAdded(v1::ReactionAdded {
                message_id: id_to_bytes(message_id),
                channel_id: id_to_bytes(channel),
                user_id: id_to_bytes(actor),
                emoji: Some(rules::wire_stored(&stored, name.as_deref())),
                count: u32::try_from(count.saturating_add(1)).unwrap_or(u32::MAX),
            }),
        );
        drop(guard);
        Ok(empty())
    }

    async fn remove(&self, actor: Id, command: &v1::RemoveReaction) -> Result<CommandReply, Error> {
        let message_id = message_id(&command.message_id)?;
        let stored = stored_key(command.emoji.as_ref(), false)?;
        self.changes
            .check(&actor)
            .map_err(|wait| Error::RateLimited("reacting too quickly", wait))?;
        let mut guard = self.perms.pool().write().await;
        let mut tx = guard.begin().await.map_err(db::Error::from)?;
        // Only the caller's own row is ever named: `user_id = actor`.
        let channel = self.visible_message(&mut tx, actor, message_id).await?;
        let name = fallback(&mut tx, message_id, &stored).await?;
        if !reactions::delete(&mut tx, message_id, actor, &stored).await? {
            return Ok(empty());
        }
        let count = reactions::count(&mut tx, message_id, &stored).await?;
        tx.commit().await.map_err(db::Error::from)?;
        self.bus.publish(
            None,
            server_envelope::Msg::ReactionRemoved(v1::ReactionRemoved {
                message_id: id_to_bytes(message_id),
                channel_id: id_to_bytes(channel),
                user_id: id_to_bytes(actor),
                emoji: Some(rules::wire_stored(&stored, name.as_deref())),
                count: u32::try_from(count).unwrap_or(u32::MAX),
            }),
        );
        drop(guard);
        Ok(empty())
    }

    async fn list(&self, actor: Id, command: &v1::ListReactions) -> Result<CommandReply, Error> {
        let message_id = message_id(&command.message_id)?;
        let stored = stored_key(command.emoji.as_ref(), false)?;
        let after = command.cursor.as_deref().map(decode_cursor).transpose()?;
        let limit = match usize::try_from(command.limit) {
            Ok(0) | Err(_) => rules::MAX_PAGE,
            Ok(limit) => limit.min(rules::MAX_PAGE),
        };
        let mut pooled = self.perms.pool().read().await?;
        let mut tx = pooled.begin().await.map_err(db::Error::from)?;
        let _channel = self.visible_message(&mut tx, actor, message_id).await?;
        let name = fallback(&mut tx, message_id, &stored).await?;
        let fetch = i64::try_from(limit.saturating_add(1)).unwrap_or(i64::MAX);
        let mut rows = reactions::reactors(&mut tx, message_id, &stored, after, fetch).await?;
        let more = rows.len() > limit;
        rows.truncate(limit);
        let count = reactions::count(&mut tx, message_id, &stored).await?;
        let mut reactors = Vec::with_capacity(rows.len());
        for row in &rows {
            // Members who left, and deleted accounts, keep their rows.
            let user = users::get(&mut tx, row.user_id)
                .await?
                .map(|user| v1::User {
                    deleted: user.deleted_at.is_some(),
                    id: id_to_bytes(user.id),
                    username: user.username,
                    display_name: user.display_name,
                    avatar_attachment_id: user.avatar_attachment_id.map(id_to_bytes),
                    kind: i32::from(match user.kind {
                        ss_core::UserKind::Bot => v1::UserKind::Bot,
                        _ => v1::UserKind::User,
                    }),
                });
            reactors.push(v1::Reactor {
                user,
                created_at: row.created_at,
            });
        }
        tx.commit().await.map_err(db::Error::from)?;
        let next = if more {
            rows.last().map(|last| encode_cursor(*last))
        } else {
            None
        };
        Ok(CommandReply {
            ack: ack::Result::ReactionPage(v1::ReactionPage {
                message_id: id_to_bytes(message_id),
                emoji: Some(rules::wire_stored(&stored, name.as_deref())),
                reactors,
                next,
                count: u32::try_from(count).unwrap_or(u32::MAX),
            }),
            events: Vec::new(),
        })
    }

    async fn get_limits(&self, actor: Id) -> Result<CommandReply, Error> {
        let ceilings = self.files.reaction_ceilings();
        let mut conn = self.perms.pool().read().await?;
        let mut tx = conn.begin().await.map_err(db::Error::from)?;
        let limits = rules::limits(&mut tx, ceilings).await?;
        let revision = reaction_revision(&mut tx).await?;
        let (change, field_changes) = if self.perms.can_see_settings_editor(actor) {
            (
                settings::change(&mut tx, &revision).await?,
                settings::field_changes(&mut tx, fields(limits)).await?,
            )
        } else {
            (None, Vec::new())
        };
        tx.commit().await.map_err(db::Error::from)?;
        let mut result = v1::ReactionSettings {
            limits: Some(limits.to_proto()),
            ceilings: Some(ceilings.to_proto()),
            revision,
            ..Default::default()
        };
        if self.perms.can_see_settings_editor(actor) {
            result.change = change;
            result.field_changes = field_changes;
        }
        Ok(settings_reply(result))
    }

    async fn set_limits(
        &self,
        actor: Id,
        command: &v1::SetReactionLimits,
    ) -> Result<CommandReply, Error> {
        self.perms
            .check(actor, None, Permissions::MANAGE_SERVER)
            .map_err(|_| Error::Forbidden("missing manage server"))?;
        let ceilings = self.files.reaction_ceilings();
        if command
            .emoji_per_message
            .is_some_and(|value| !(1..=ceilings.emoji_per_message).contains(&value))
            || command
                .per_member
                .is_some_and(|value| !(1..=ceilings.per_member).contains(&value))
        {
            return Err(Error::Invalid(
                "each reaction limit must be from 1 to the server's ceiling",
            ));
        }
        let mut guard = self.perms.pool().write().await;
        let mut tx = guard.begin().await.map_err(db::Error::from)?;
        self.perms
            .check(actor, None, Permissions::MANAGE_SERVER)
            .map_err(|_| Error::Forbidden("missing manage server"))?;
        if command.expected_revision != reaction_revision(&mut tx).await? {
            return Err(Error::Conflict(
                "Reaction limits changed. Reload before saving.",
            ));
        }
        let before = rules::limits(&mut tx, ceilings).await?;
        rules::store_limits(&mut tx, command).await?;
        let after = rules::limits(&mut tx, ceilings).await?;
        let audit_id = Id::generate();
        audit_log::insert(
            &mut tx,
            NewAuditEntry {
                id: audit_id,
                actor_id: Some(actor),
                action: "reactions.limits".to_owned(),
                target_kind: "server".to_owned(),
                target_id: None,
                details: serde_json::json!({
                    "before": limits_json(before),
                    "after": limits_json(after),
                })
                .to_string(),
            },
        )
        .await?;
        let revision = audit_id.to_string();
        settings::set(&mut tx, settings::REACTION_REVISION, &revision).await?;
        settings::record_edits(&mut tx, &revision, fields(before), fields(after)).await?;
        let change = settings::change(&mut tx, &revision).await?;
        let field_changes = settings::field_changes(&mut tx, fields(after)).await?;
        tx.commit().await.map_err(db::Error::from)?;
        let mut settings = v1::ReactionSettings {
            limits: Some(after.to_proto()),
            ceilings: Some(ceilings.to_proto()),
            revision,
            change,
            field_changes: Vec::new(),
        };
        self.bus.publish(
            None,
            server_envelope::Msg::ReactionLimitsChanged(v1::ReactionLimitsChanged {
                settings: Some(settings.clone()),
            }),
        );
        // Detailed history is for manager replies only, never on the bus.
        if self.perms.can_see_settings_editor(actor) {
            settings.field_changes = field_changes;
        } else {
            settings.change = None;
        }
        Ok(settings_reply(settings))
    }

    /// The channel of a live message `actor` can see. A missing, deleted or
    /// hidden message is the same `NOT_FOUND`.
    async fn visible_message(
        &self,
        conn: &mut sqlx::SqliteConnection,
        actor: Id,
        message: Id,
    ) -> Result<Id, Error> {
        let found = messages::get(conn, message)
            .await?
            .filter(|row| row.deleted_at.is_none())
            .ok_or(Error::NotFound("unknown message"))?;
        self.perms
            .check(actor, Some(found.channel_id), Permissions::VIEW_CHANNEL)
            .map_err(|_| Error::NotFound("unknown message"))?;
        Ok(found.channel_id)
    }

    fn allow(&self, actor: Id, channel: Id, permission: Permissions) -> Result<(), Error> {
        self.perms
            .check(actor, Some(channel), permission)
            .map_err(|error| match error {
                AccessError::NotFound => Error::NotFound("unknown message"),
                AccessError::Forbidden => Error::Forbidden("missing add reactions"),
            })
    }
}

fn empty() -> CommandReply {
    CommandReply {
        ack: ack::Result::Empty(v1::Empty {}),
        events: Vec::new(),
    }
}

fn fields(limits: Limits) -> [(&'static str, u32); 2] {
    [
        ("emojiPerMessage", limits.emoji_per_message),
        ("perMember", limits.per_member),
    ]
}

async fn reaction_revision(conn: &mut sqlx::SqliteConnection) -> Result<String, Error> {
    Ok(settings::get(conn, settings::REACTION_REVISION)
        .await?
        .map_or_else(|| "0".into(), |row| row.value))
}

fn settings_reply(settings: v1::ReactionSettings) -> CommandReply {
    CommandReply {
        ack: ack::Result::ReactionLimits(settings),
        events: Vec::new(),
    }
}

fn limits_json(limits: Limits) -> serde_json::Value {
    serde_json::json!({
        "emojiPerMessage": limits.emoji_per_message,
        "perMember": limits.per_member,
    })
}

fn message_id(bytes: &[u8]) -> Result<Id, Error> {
    id_from_bytes(bytes).map_err(|_| Error::Invalid("message id must be 16 bytes"))
}

fn kind(emoji: Option<&v1::ReactionEmoji>) -> Result<&Kind, Error> {
    emoji
        .and_then(|emoji| emoji.kind.as_ref())
        .ok_or(Error::Invalid("a reaction needs an emoji"))
}

async fn fallback(
    conn: &mut sqlx::SqliteConnection,
    message: Id,
    key: &str,
) -> Result<Option<String>, Error> {
    if ss_core::reaction::CustomKey::parse(key).is_some() {
        return Ok(reactions::original_name(conn, message, key).await?);
    }
    Ok(None)
}

fn stored_key(emoji: Option<&v1::ReactionEmoji>, adding: bool) -> Result<String, Error> {
    match kind(emoji)? {
        Kind::Unicode(text) => {
            let checked = if adding {
                ReactionEmoji::unicode(text)
            } else {
                ReactionEmoji::unicode_stored(text)
            };
            Ok(checked.map_err(refused)?.stored())
        }
        Kind::Custom(_) => Err(Error::Invalid(
            "custom reactions require an emoji ID, upgrade the client",
        )),
        Kind::CustomId(custom) => {
            if adding && custom.legacy {
                return Err(Error::NotFound("unknown custom emoji"));
            }
            let id = id_from_bytes(&custom.id).map_err(|_| Error::Invalid("invalid emoji ID"))?;
            Ok(ss_core::reaction::CustomKey {
                id,
                legacy: custom.legacy,
            }
            .to_string())
        }
    }
}

fn refused(error: ReactionError) -> Error {
    match error {
        ReactionError::NotAnEmoji => Error::Invalid("a reaction must be a single emoji"),
    }
}

/// `created_at` (8 bytes, big-endian) then the member's id.
fn encode_cursor(row: reactions::Reactor) -> bytes::Bytes {
    let mut out = Vec::with_capacity(24);
    out.extend_from_slice(&row.created_at.to_be_bytes());
    out.extend_from_slice(&row.user_id.as_bytes());
    out.into()
}

fn decode_cursor(bytes: &[u8]) -> Result<reactions::Reactor, Error> {
    let invalid = || Error::Invalid("cursor is not valid");
    let (time, user) = bytes.split_at_checked(8).ok_or_else(invalid)?;
    Ok(reactions::Reactor {
        created_at: i64::from_be_bytes(time.try_into().map_err(|_| invalid())?),
        user_id: id_from_bytes(user).map_err(|_| invalid())?,
    })
}
