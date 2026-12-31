//! `PinMessage` and `UnpinMessage` (#191).
//!
//! Both need `VIEW_CHANNEL` and `MANAGE_MESSAGES` in the message's channel,
//! checked under the database writer, so a permission taken away before the
//! change is stored counts. Only text channels and voice rooms have pins.
//!
//! As for reactions, the event is published before the writer is released and
//! has no origin: every session gets the events in the order the changes were
//! stored. Pinning a pinned message, or unpinning one that isn't, changes
//! nothing and sends no event.

use std::sync::Arc;

use sqlx::Connection;
use ss_core::{ChannelKind, Id, Permissions, Timestamp};
use ss_proto::{
    v1::{self, ErrorCode, ack, server_envelope},
    validate::{id_from_bytes, id_to_bytes},
};

use crate::{
    db::{
        self, channels, messages,
        pins::{self, Pin},
    },
    events::EventBus,
    perms::PermissionService,
};

use super::{CommandReply, Error};

/// Most messages one channel can have pinned.
pub const MAX_PINS: i64 = 50;

/// Pin commands for one process.
pub struct Pins {
    perms: Arc<PermissionService>,
    bus: EventBus,
}

impl Pins {
    /// Publishes events on `bus`.
    #[must_use]
    pub fn new(perms: Arc<PermissionService>, bus: EventBus) -> Self {
        Self { perms, bus }
    }

    /// Dispatches the pin commands. Other messages return `None`.
    pub async fn dispatch(
        &self,
        actor: Id,
        msg: &v1::client_envelope::Msg,
    ) -> Option<Result<CommandReply, Error>> {
        use v1::client_envelope::Msg;
        match msg {
            Msg::PinMessage(command) => Some(self.pin(actor, command).await),
            Msg::UnpinMessage(command) => Some(self.unpin(actor, command).await),
            _ => None,
        }
    }

    async fn pin(&self, actor: Id, command: &v1::PinMessage) -> Result<CommandReply, Error> {
        let message_id = message_id(&command.message_id)?;
        let mut guard = self.perms.pool().write().await;
        let mut tx = guard.begin().await.map_err(db::Error::from)?;
        let channel = self.managed_message(&mut tx, actor, message_id).await?;
        if pins::has(&mut tx, message_id).await? {
            return Ok(empty());
        }
        if pins::count(&mut tx, channel).await? >= MAX_PINS {
            return Err(Error::Limit(
                ErrorCode::PinLimit,
                "50 messages are pinned here, which is the most. Unpin one first.",
            ));
        }
        let pin = Pin {
            message_id,
            pinned_by: actor,
            pinned_at: Timestamp::now().as_millis(),
        };
        pins::insert(&mut tx, channel, pin).await?;
        tx.commit().await.map_err(db::Error::from)?;
        self.bus.publish(
            None,
            server_envelope::Msg::MessagePinned(v1::MessagePinned {
                message_id: id_to_bytes(message_id),
                channel_id: id_to_bytes(channel),
            }),
        );
        drop(guard);
        Ok(empty())
    }

    async fn unpin(&self, actor: Id, command: &v1::UnpinMessage) -> Result<CommandReply, Error> {
        let message_id = message_id(&command.message_id)?;
        let mut guard = self.perms.pool().write().await;
        let mut tx = guard.begin().await.map_err(db::Error::from)?;
        let channel = self.managed_message(&mut tx, actor, message_id).await?;
        if !pins::delete(&mut tx, message_id).await? {
            return Ok(empty());
        }
        tx.commit().await.map_err(db::Error::from)?;
        self.bus.publish(
            None,
            server_envelope::Msg::MessageUnpinned(v1::MessageUnpinned {
                message_id: id_to_bytes(message_id),
                channel_id: id_to_bytes(channel),
            }),
        );
        drop(guard);
        Ok(empty())
    }

    /// The channel of a live message whose pins `actor` manages. A missing,
    /// deleted or hidden message is the same `NOT_FOUND`.
    async fn managed_message(
        &self,
        conn: &mut sqlx::SqliteConnection,
        actor: Id,
        message: Id,
    ) -> Result<Id, Error> {
        let channel = messages::get(conn, message)
            .await?
            .filter(|row| row.deleted_at.is_none())
            .ok_or(Error::NotFound("unknown message"))?
            .channel_id;
        self.perms
            .check(actor, Some(channel), Permissions::VIEW_CHANNEL)
            .map_err(|_| Error::NotFound("unknown message"))?;
        let kind = channels::get(conn, channel)
            .await?
            .ok_or(Error::NotFound("unknown message"))?
            .kind;
        if !matches!(kind, ChannelKind::Text | ChannelKind::Voice) {
            return Err(Error::Invalid(
                "only text channels and voice rooms have pinned messages",
            ));
        }
        self.perms
            .check(actor, Some(channel), Permissions::MANAGE_MESSAGES)
            .map_err(|_| Error::Forbidden("missing manage messages"))?;
        Ok(channel)
    }
}

fn empty() -> CommandReply {
    CommandReply {
        ack: ack::Result::Empty(v1::Empty {}),
        events: Vec::new(),
    }
}

fn message_id(bytes: &[u8]) -> Result<Id, Error> {
    id_from_bytes(bytes).map_err(|_| Error::Invalid("message id must be 16 bytes"))
}
