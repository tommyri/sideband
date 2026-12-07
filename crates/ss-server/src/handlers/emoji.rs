//! Custom emoji commands: `ListEmoji`, `DeleteEmoji` and `SetEmojiLimits`.
//!
//! Adding is the HTTPS upload in [`crate::http::emoji`]. Any signed-in
//! member or bot may list. The member who added an emoji may remove it while
//! they hold `CREATE_EMOJI`; `MANAGE_EMOJI` removes any. For a bot the bit
//! must be in its token's scopes as well as its roles. Removing deletes
//! the image with the row, holds the name for
//! [`crate::emoji::NAME_HOLD`], and changes the revision marker.
//! `SetEmojiLimits` needs `MANAGE_EMOJI`; each value must be from 1 to the
//! operator's ceiling. It stores only the values it names, and changes the
//! marker when the limits in force change; it sends no event.

use std::sync::Arc;

use sqlx::Connection;
use ss_core::{Id, Permissions, Timestamp};
use ss_proto::{
    v1::{self, ack, server_envelope},
    validate::{id_from_bytes, id_to_bytes},
};

use crate::{
    db::{self, NewAuditEntry, attachments, audit_log, custom_emoji},
    emoji::{self, Limits},
    perms::PermissionService,
    storage::Store,
};

use super::{CommandReply, Error};

/// List, remove and the limits.
pub struct EmojiCommands {
    perms: Arc<PermissionService>,
    files: Store,
}

impl EmojiCommands {
    /// Reads the ceilings from `files`.
    #[must_use]
    pub fn new(perms: Arc<PermissionService>, files: Store) -> Self {
        Self { perms, files }
    }

    /// Dispatches the emoji commands. Other messages return `None`.
    pub async fn dispatch(
        &self,
        actor: Id,
        msg: &v1::client_envelope::Msg,
    ) -> Option<Result<CommandReply, Error>> {
        match msg {
            v1::client_envelope::Msg::ListEmoji(command) => Some(self.list(command).await),
            v1::client_envelope::Msg::DeleteEmoji(command) => {
                Some(self.delete(actor, command).await)
            }
            v1::client_envelope::Msg::SetEmojiLimits(command) => {
                Some(self.set_limits(actor, command).await)
            }
            _ => None,
        }
    }

    async fn list(&self, command: &v1::ListEmoji) -> Result<CommandReply, Error> {
        let limit = match usize::try_from(command.limit) {
            Ok(0) | Err(_) => emoji::MAX_PAGE,
            Ok(limit) => limit.min(emoji::MAX_PAGE),
        };
        let after = command
            .cursor
            .as_ref()
            .map(|cursor| id_from_bytes(cursor))
            .transpose()
            .map_err(|_| Error::Invalid("cursor is not valid"))?;
        let ceilings = self.files.emoji_ceilings();
        let mut pooled = self.perms.pool().read().await?;
        // One read transaction: the page, the total and the marker agree.
        let mut tx = pooled.begin().await.map_err(db::Error::from)?;
        let fetch = i64::try_from(limit.saturating_add(1)).unwrap_or(i64::MAX);
        let mut rows = custom_emoji::page(&mut tx, after, fetch).await?;
        let more = rows.len() > limit;
        rows.truncate(limit);
        let total = custom_emoji::count(&mut tx).await?;
        let revision = emoji::revision(&mut tx).await?;
        let limits = emoji::limits(&mut tx, ceilings).await?;
        tx.commit().await.map_err(db::Error::from)?;
        let next = if more {
            rows.last().map(|last| id_to_bytes(last.id))
        } else {
            None
        };
        Ok(CommandReply {
            ack: ack::Result::EmojiPage(v1::EmojiPage {
                emoji: rows.iter().map(emoji::to_proto).collect(),
                next,
                revision: revision.into(),
                limits: Some(limits.to_proto()),
                ceilings: Some(ceilings.to_proto()),
                total: u32::try_from(total).unwrap_or(u32::MAX),
            }),
            events: Vec::new(),
        })
    }

    async fn delete(&self, actor: Id, command: &v1::DeleteEmoji) -> Result<CommandReply, Error> {
        let id = id_from_bytes(&command.emoji_id)
            .map_err(|_| Error::Invalid("emoji id must be 16 bytes"))?;
        let (removed, revision, orphaned) = {
            let mut guard = self.perms.pool().write().await;
            let mut tx = guard.begin().await.map_err(db::Error::from)?;
            let target = custom_emoji::get(&mut tx, id)
                .await?
                .ok_or(Error::NotFound("unknown emoji"))?;
            self.may_remove(actor, target.created_by)?;
            custom_emoji::delete(&mut tx, target.id).await?;
            attachments::delete(&mut tx, target.attachment_id).await?;
            let orphaned = attachments::path_count(&mut tx, &target.storage_path).await? == 0;
            let now = Timestamp::now().as_millis();
            let hold_ms = i64::try_from(emoji::NAME_HOLD.as_millis()).unwrap_or(i64::MAX);
            custom_emoji::hold(
                &mut tx,
                &target.name,
                now,
                actor,
                now.saturating_sub(hold_ms),
            )
            .await?;
            let revision = emoji::bump_revision(&mut tx).await?;
            audit(&mut tx, actor, "emoji.delete", target.id, &target.name).await?;
            tx.commit().await.map_err(db::Error::from)?;
            (target, revision, orphaned)
        };
        // The row is gone, so the image route already refuses it; the blob
        // goes unless another attachment row shares it.
        if orphaned {
            self.files.remove_stored(&removed.storage_path).await;
        }
        Ok(CommandReply {
            ack: ack::Result::Empty(v1::Empty {}),
            events: vec![server_envelope::Msg::EmojiDeleted(v1::EmojiDeleted {
                emoji: Some(emoji::to_proto(&removed)),
                revision: revision.current.into(),
                previous_revision: revision.previous.into(),
            })],
        })
    }

    /// `MANAGE_EMOJI` removes any emoji; `CREATE_EMOJI` removes the ones
    /// the actor added, only while they hold it. [`PermissionService::check`]
    /// also requires a bot's token scopes to carry the bit.
    fn may_remove(&self, actor: Id, created_by: Id) -> Result<(), Error> {
        if self
            .perms
            .check(actor, None, Permissions::MANAGE_EMOJI)
            .is_ok()
        {
            return Ok(());
        }
        if created_by != actor {
            return Err(Error::Forbidden("missing manage emoji"));
        }
        self.perms
            .check(actor, None, Permissions::CREATE_EMOJI)
            .map_err(|_| Error::Forbidden("missing create emoji"))
    }

    async fn set_limits(
        &self,
        actor: Id,
        command: &v1::SetEmojiLimits,
    ) -> Result<CommandReply, Error> {
        self.perms
            .check(actor, None, Permissions::MANAGE_EMOJI)
            .map_err(|_| Error::Forbidden("missing manage emoji"))?;
        let ceilings = self.files.emoji_ceilings();
        let in_range = |value: u64, ceiling: u64| (1..=ceiling).contains(&value);
        if command
            .image_bytes
            .is_some_and(|value| !in_range(value, ceilings.image_bytes))
            || command
                .frames
                .is_some_and(|value| !in_range(value.into(), ceilings.frames.into()))
            || command
                .emoji
                .is_some_and(|value| !in_range(value.into(), ceilings.emoji.into()))
            || command
                .adds_per_10_minutes
                .is_some_and(|value| !in_range(value.into(), ceilings.adds_per_10_minutes.into()))
        {
            return Err(Error::Invalid(
                "each emoji limit must be from 1 to the server's ceiling",
            ));
        }
        let mut guard = self.perms.pool().write().await;
        let mut tx = guard.begin().await.map_err(db::Error::from)?;
        let before = emoji::limits(&mut tx, ceilings).await?;
        // Only the fields the command names are written.
        emoji::store_limits(&mut tx, command).await?;
        let after = emoji::limits(&mut tx, ceilings).await?;
        // A change of the limits in force moves the marker and is sent to
        // every connection, so none keeps the old limits under a marker it
        // trusts.
        let moved = emoji::advertise(&mut tx, after, ceilings).await?;
        let details = serde_json::json!({
            "before": limits_json(before),
            "after": limits_json(after),
        })
        .to_string();
        audit_log::insert(
            &mut tx,
            NewAuditEntry {
                id: Id::generate(),
                actor_id: Some(actor),
                action: "emoji.limits".to_owned(),
                target_kind: "server".to_owned(),
                target_id: None,
                details,
            },
        )
        .await?;
        tx.commit().await.map_err(db::Error::from)?;
        let events = moved
            .map(|revision| {
                server_envelope::Msg::EmojiLimitsChanged(v1::EmojiLimitsChanged {
                    limits: Some(after.to_proto()),
                    ceilings: Some(ceilings.to_proto()),
                    revision: revision.current.into(),
                    previous_revision: revision.previous.into(),
                })
            })
            .into_iter()
            .collect();
        Ok(CommandReply {
            ack: ack::Result::EmojiLimits(after.to_proto()),
            events,
        })
    }
}

fn limits_json(limits: Limits) -> serde_json::Value {
    serde_json::json!({
        "imageBytes": limits.image_bytes.to_string(),
        "frames": limits.frames,
        "emoji": limits.emoji,
        "addsPer10Minutes": limits.adds_per_10_minutes,
    })
}

/// Writes an `emoji.*` audit entry naming the emoji.
pub(crate) async fn audit(
    conn: &mut sqlx::SqliteConnection,
    actor: Id,
    action: &str,
    emoji: Id,
    name: &str,
) -> Result<(), db::Error> {
    audit_log::insert(
        conn,
        NewAuditEntry {
            id: Id::generate(),
            actor_id: Some(actor),
            action: action.to_owned(),
            target_kind: "emoji".to_owned(),
            target_id: Some(emoji),
            details: serde_json::json!({ "name": name }).to_string(),
        },
    )
    .await?;
    Ok(())
}
