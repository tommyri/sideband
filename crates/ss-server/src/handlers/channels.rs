//! `CreateChannel`, `UpdateChannel`, `DeleteChannel`, and `MoveChannel`.
//!
//! Server-wide managers administer the tree. Creators and appointed admins can
//! change settings or delete their own room. Commands require visibility of each channel they
//! touch: the target, a new parent category, and, for a delete, every
//! descendant. A channel the actor cannot see is not found, so a manager can
//! neither edit nor probe it. Sibling positions are dense and start at 0 for
//! each parent. Deleting a category soft-deletes its descendants. Messages stay
//! in the database. The connection evacuates voice seats in deleted channels.
//!
//! Every `Welcome` carries every guild channel, so a server holds at most
//! [`limits::MAX_CHANNELS`] live guild channels, categories included, and
//! [`limits::CHANNEL_TOPIC_BYTES`] bytes of topic across them. Both are
//! checked under the writer. A server already past either keeps what it has:
//! only a create past the count, or a create or update that adds topic bytes
//! past the budget, is refused.

use std::{collections::HashMap, sync::Arc};

use sqlx::Connection;
use ss_core::{ChannelKind, Id, Permissions, Timestamp, VoiceProfile};
use ss_proto::{
    v1::{self, ack, server_envelope},
    validate::{id_from_bytes, id_to_bytes},
};

use crate::{
    db::{self, ChannelUpdate, NewAuditEntry, NewChannel, audit_log, channels},
    limits,
    perms::PermissionService,
    snapshot,
};

use super::{CommandReply, Error};

/// Channel commands. Mutations reload [`PermissionService`].
pub struct Channels {
    perms: Arc<PermissionService>,
}

impl Channels {
    /// Shares `perms` with role commands and the snapshot.
    #[must_use]
    pub fn new(perms: Arc<PermissionService>) -> Self {
        Self { perms }
    }

    /// Dispatches a channel command. Other messages return `None`.
    pub async fn dispatch(
        &self,
        actor: Id,
        msg: &v1::client_envelope::Msg,
    ) -> Option<Result<CommandReply, Error>> {
        match msg {
            v1::client_envelope::Msg::CreateChannel(command) => {
                Some(self.create(actor, command).await)
            }
            v1::client_envelope::Msg::CreatePrivateChannel(command) => Some(match &command.room {
                Some(room) => self.create_room(actor, room, true).await,
                None => Err(Error::Invalid("missing room")),
            }),
            v1::client_envelope::Msg::SetRoomInvitation(command) => {
                Some(self.set_invitation(actor, command).await)
            }
            v1::client_envelope::Msg::UpdateChannel(command) => {
                Some(self.update(actor, command).await)
            }
            v1::client_envelope::Msg::DeleteChannel(command) => {
                Some(self.delete(actor, command).await)
            }
            v1::client_envelope::Msg::MoveChannel(command) => {
                Some(self.relocate(actor, command).await)
            }
            v1::client_envelope::Msg::SetChannelAdmin(command) => {
                Some(self.set_admin(actor, command).await)
            }
            _ => None,
        }
    }

    /// Creates a category, text channel, or voice channel.
    pub async fn create(
        &self,
        actor: Id,
        command: &v1::CreateChannel,
    ) -> Result<CommandReply, Error> {
        self.create_room(actor, command, false).await
    }

    async fn create_room(
        &self,
        actor: Id,
        command: &v1::CreateChannel,
        invite_only: bool,
    ) -> Result<CommandReply, Error> {
        let kind = guild_kind(command.kind)?;
        if invite_only && (kind == ChannelKind::Category || self.perms.is_bot(actor)) {
            return Err(Error::Invalid(
                "members can create private text or voice rooms",
            ));
        }
        let name = channel_name(&command.name)?;
        let parent = optional_id(command.parent_id.as_deref())?;
        if kind == ChannelKind::Category && parent.is_some() {
            return Err(Error::Invalid("categories cannot be nested"));
        }
        let topic = stored_topic(command.topic.as_deref())?;
        let voice = voice_columns(kind, command.voice.as_ref())?;

        let id = Id::generate();
        let channel = {
            let mut guard = self.perms.pool().write().await;
            let mut tx = guard.begin().await.map_err(db::Error::from)?;
            let manager = self.require(actor).is_ok();
            if !manager
                && (kind == ChannelKind::Category
                    || !self.perms.holds(actor, None, Permissions::CREATE_CHANNELS)
                    || self.perms.is_bot(actor))
            {
                return Err(Error::Forbidden("missing permission"));
            }
            if invite_only && !self.perms.holds(actor, None, Permissions::VIEW_CHANNEL) {
                return Err(Error::Forbidden(
                    "you need permission to view the room you create",
                ));
            }
            if let Some(parent) = parent {
                self.ensure_visible(actor, parent)?;
            }
            require_category(&mut tx, parent).await?;
            let guild = guild_channels(&mut tx).await?;
            if guild.len() >= limits::MAX_CHANNELS {
                return Err(Error::Forbidden(
                    "the server already has the maximum number of channels",
                ));
            }
            ensure_topic_room(&guild, None, topic.as_deref())?;
            channels::insert(
                &mut tx,
                NewChannel {
                    id,
                    kind,
                    name,
                    topic,
                    parent_id: parent,
                    position: 0,
                    voice_profile: voice.profile,
                    voice_bitrate: voice.bitrate,
                    user_limit: voice.limit,
                    created_by: actor,
                },
            )
            .await?;
            if invite_only {
                channels::mark_private(&mut tx, id).await?;
            }
            if kind != ChannelKind::Category && !self.perms.is_bot(actor) {
                channels::set_admin(&mut tx, id, actor, true).await?;
            }
            // Delegated creators append; reordering siblings is a manager action.
            let position = if manager { command.position } else { i32::MAX };
            insert_at(&mut tx, parent, id, position).await?;
            let channel = reload_channel(&mut tx, id).await?;
            audit(
                &mut tx,
                actor,
                "channel.create",
                channel.id,
                &format!(r#"{{"position":{}}}"#, channel.position),
            )
            .await?;
            tx.commit().await.map_err(db::Error::from)?;
            self.perms.reload().await?;
            channel
        };
        tracing::info!(%actor, channel_id = %channel.id, "channel created");
        reply_channel(
            ack::Result::ChannelId(id_to_bytes(channel.id)),
            &channel,
            true,
        )
    }

    /// Patches a guild channel. Moving to the root is [`Self::relocate`].
    pub async fn update(
        &self,
        actor: Id,
        command: &v1::UpdateChannel,
    ) -> Result<CommandReply, Error> {
        let id = required_id(&command.channel_id)?;
        if let Some(name) = &command.name {
            channel_name(name)?;
        }
        stored_topic(command.topic.as_deref())?;
        let channel = {
            let mut guard = self.perms.pool().write().await;
            let mut tx = guard.begin().await.map_err(db::Error::from)?;
            let current = live_channel(&mut tx, id).await?;
            self.ensure_visible(actor, id)?;
            if self.require(actor).is_err()
                && (!self.perms.can_manage_room(actor, id)
                    || command.kind.is_some()
                    || command.position.is_some()
                    || command.parent_id.is_some())
            {
                return Err(Error::Forbidden("missing permission"));
            }
            let kind = match command.kind {
                Some(value) => guild_kind(value)?,
                None => current.kind,
            };
            if kind == ChannelKind::Category && self.perms.invite_only(id) {
                return Err(Error::Invalid("private rooms cannot become categories"));
            }
            let slow_mode_seconds = match (kind, command.slow_mode_seconds) {
                (ChannelKind::Category, None) => 0,
                (ChannelKind::Category, Some(_)) => {
                    return Err(Error::Invalid("categories do not support slow mode"));
                }
                (_, None) => current.slow_mode_seconds,
                (_, Some(seconds @ (0 | 5 | 10 | 30 | 60 | 300))) => seconds,
                _ => return Err(Error::Invalid("invalid slow mode interval")),
            };
            let name = match &command.name {
                Some(name) => channel_name(name)?,
                None => current.name.clone(),
            };
            let topic = match command.topic.as_deref() {
                None => current.topic.clone(),
                Some(topic) => stored_topic(Some(topic))?,
            };
            if topic_len(topic.as_deref()) > topic_len(current.topic.as_deref()) {
                let guild = guild_channels(&mut tx).await?;
                ensure_topic_room(&guild, Some(id), topic.as_deref())?;
            }
            let parent = match command.parent_id.as_deref() {
                None => current.parent_id,
                Some(bytes) => Some(required_id(bytes)?),
            };
            self.ensure_new_parent_visible(actor, current.parent_id, parent)?;
            let voice = if command.voice.is_some() || kind != current.kind {
                voice_columns(kind, command.voice.as_ref())?
            } else {
                VoiceColumns {
                    profile: current.voice_profile,
                    bitrate: current.voice_bitrate,
                    limit: current.user_limit,
                }
            };
            prepare_parent(&mut tx, id, kind, parent).await?;
            if parent != current.parent_id {
                detach(&mut tx, current.parent_id, id).await?;
            }
            channels::update(
                &mut tx,
                id,
                ChannelUpdate {
                    kind,
                    name,
                    topic,
                    parent_id: parent,
                    position: current.position,
                    voice_profile: voice.profile,
                    voice_bitrate: voice.bitrate,
                    user_limit: voice.limit,
                    slow_mode_seconds,
                },
            )
            .await?;
            let position = command
                .position
                .unwrap_or(i32::try_from(current.position).unwrap_or(0));
            if parent != current.parent_id || command.position.is_some() {
                insert_at(&mut tx, parent, id, position).await?;
            }
            let channel = reload_channel(&mut tx, id).await?;
            audit_update(&mut tx, actor, &current, &channel).await?;
            tx.commit().await.map_err(db::Error::from)?;
            self.perms.reload().await?;
            channel
        };
        tracing::info!(%actor, channel_id = %channel.id, "channel updated");
        reply_channel(ack::Result::Empty(v1::Empty::default()), &channel, false)
    }

    /// Soft-deletes a channel and its descendants. Messages remain stored.
    pub async fn delete(
        &self,
        actor: Id,
        command: &v1::DeleteChannel,
    ) -> Result<CommandReply, Error> {
        let id = required_id(&command.channel_id)?;
        let events = {
            let mut guard = self.perms.pool().write().await;
            let mut tx = guard.begin().await.map_err(db::Error::from)?;
            let current = live_channel(&mut tx, id).await?;
            self.ensure_visible(actor, id)?;
            let manager = self.require(actor).is_ok();
            if !manager && !self.perms.can_manage_room(actor, id) {
                return Err(Error::Forbidden("missing permission"));
            }
            let all = channels::list(&mut tx).await?;
            let doomed = subtree(&all, id);
            if !manager && doomed.len() != 1 {
                return Err(Error::Forbidden("cannot delete other rooms"));
            }
            if doomed.iter().any(|doomed_id| !self.sees(actor, *doomed_id)) {
                return Err(Error::Forbidden("cannot delete a channel you cannot see"));
            }
            let mut wires = Vec::with_capacity(doomed.len());
            for doomed_id in &doomed {
                let channel = all
                    .iter()
                    .find(|channel| channel.id == *doomed_id)
                    .ok_or(Error::NotFound("channel not found"))?;
                wires.push(snapshot::wire_channel(channel, &[], None)?);
            }
            let now = Timestamp::now();
            for doomed_id in &doomed {
                channels::soft_delete(&mut tx, *doomed_id, now).await?;
                db::waiting::drop_for_channel(&mut tx, *doomed_id).await?;
            }
            compact(&mut tx, current.parent_id).await?;
            audit(&mut tx, actor, "channel.delete", id, "{}").await?;
            tx.commit().await.map_err(db::Error::from)?;
            self.perms.reload().await?;
            wires
        };
        tracing::info!(%actor, channel_id = %id, "channel deleted");
        Ok(CommandReply {
            ack: ack::Result::Empty(v1::Empty::default()),
            events: events
                .into_iter()
                .map(|channel| {
                    server_envelope::Msg::ChannelDeleted(v1::ChannelDeleted {
                        channel: Some(channel),
                    })
                })
                .collect(),
        })
    }

    /// Moves a channel to a parent, or to the root when the parent is absent.
    pub async fn relocate(
        &self,
        actor: Id,
        command: &v1::MoveChannel,
    ) -> Result<CommandReply, Error> {
        let id = required_id(&command.channel_id)?;
        let parent = optional_id(command.parent_id.as_deref())?;
        let channel = {
            let mut guard = self.perms.pool().write().await;
            let mut tx = guard.begin().await.map_err(db::Error::from)?;
            self.require(actor)?;
            let current = live_channel(&mut tx, id).await?;
            self.ensure_visible(actor, id)?;
            self.ensure_new_parent_visible(actor, current.parent_id, parent)?;
            prepare_parent(&mut tx, id, current.kind, parent).await?;
            if parent != current.parent_id {
                detach(&mut tx, current.parent_id, id).await?;
            }
            insert_at(&mut tx, parent, id, command.position).await?;
            let channel = reload_channel(&mut tx, id).await?;
            audit(
                &mut tx,
                actor,
                "channel.move",
                id,
                &format!(r#"{{"position":{}}}"#, channel.position),
            )
            .await?;
            tx.commit().await.map_err(db::Error::from)?;
            self.perms.reload().await?;
            channel
        };
        tracing::info!(%actor, channel_id = %channel.id, "channel moved");
        reply_channel(ack::Result::Empty(v1::Empty::default()), &channel, false)
    }

    async fn set_invitation(
        &self,
        actor: Id,
        command: &v1::SetRoomInvitation,
    ) -> Result<CommandReply, Error> {
        let id = required_id(&command.channel_id)?;
        let user = required_id(&command.user_id)?;
        let mut guard = self.perms.pool().write().await;
        self.ensure_visible(actor, id)?;
        if !self.perms.can_manage_room(actor, id) {
            return Err(Error::Forbidden("missing permission"));
        }
        if !self.perms.invite_only(id) {
            return Err(Error::Invalid("choose an invite-only room"));
        }
        let mut tx = guard.begin().await.map_err(db::Error::from)?;
        let room = live_channel(&mut tx, id).await?;
        if command.invited {
            crate::auth::load_person(&mut tx, user)
                .await
                .map_err(|err| match err {
                    crate::auth::Error::Database(source) => Error::Database(source),
                    _ => Error::Invalid("choose an active server member"),
                })?;
            if self.perms.is_administrator(user) || self.perms.room_admins(id).contains(&user) {
                return Err(Error::Invalid(
                    "this member already has administrative access",
                ));
            }
        }
        channels::set_invited(&mut tx, id, user, command.invited).await?;
        let action = if command.invited {
            "channel.member.invite"
        } else {
            "channel.member.remove"
        };
        audit(
            &mut tx,
            actor,
            action,
            id,
            &format!(r#"{{"user":"{user}"}}"#),
        )
        .await?;
        tx.commit().await.map_err(db::Error::from)?;
        self.perms.reload().await?;
        reply_channel(ack::Result::Empty(v1::Empty::default()), &room, false)
    }

    /// Only a server-wide manager can appoint or remove a room administrator.
    pub async fn set_admin(
        &self,
        actor: Id,
        command: &v1::SetChannelAdmin,
    ) -> Result<CommandReply, Error> {
        let id = required_id(&command.channel_id)?;
        let user = required_id(&command.user_id)?;
        let mut guard = self.perms.pool().write().await;
        self.require(actor)?;
        self.ensure_visible(actor, id)?;
        let mut tx = guard.begin().await.map_err(db::Error::from)?;
        let room = live_channel(&mut tx, id).await?;
        if !matches!(room.kind, ChannelKind::Text | ChannelKind::Voice) {
            return Err(Error::Invalid("choose a text or voice room"));
        }
        if command.appointed
            && !db::users::get(&mut tx, user)
                .await?
                .is_some_and(|u| u.kind == ss_core::UserKind::User && u.disabled_at.is_none())
        {
            return Err(Error::Invalid("choose an active member"));
        }
        channels::set_admin(&mut tx, id, user, command.appointed).await?;
        let action = if command.appointed {
            "channel.admin.appoint"
        } else {
            "channel.admin.remove"
        };
        audit(
            &mut tx,
            actor,
            action,
            id,
            &format!(r#"{{"user":"{user}"}}"#),
        )
        .await?;
        tx.commit().await.map_err(db::Error::from)?;
        self.perms.reload().await?;
        reply_channel(ack::Result::Empty(v1::Empty::default()), &room, false)
    }

    fn require(&self, actor: Id) -> Result<(), Error> {
        self.perms
            .check(actor, None, Permissions::MANAGE_CHANNELS)
            .map_err(|_| Error::Forbidden("missing permission"))
    }

    fn sees(&self, actor: Id, channel: Id) -> bool {
        self.perms
            .check(actor, Some(channel), Permissions::VIEW_CHANNEL)
            .is_ok()
    }

    /// A channel the actor cannot see answers like a missing one.
    fn ensure_visible(&self, actor: Id, channel: Id) -> Result<(), Error> {
        if self.sees(actor, channel) {
            Ok(())
        } else {
            Err(Error::NotFound("channel not found"))
        }
    }

    /// A move under a different category needs that category to be visible.
    /// Keeping the current parent does not.
    fn ensure_new_parent_visible(
        &self,
        actor: Id,
        current: Option<Id>,
        parent: Option<Id>,
    ) -> Result<(), Error> {
        match parent {
            Some(parent) if Some(parent) != current => self.ensure_visible(actor, parent),
            _ => Ok(()),
        }
    }
}

async fn prepare_parent(
    conn: &mut sqlx::SqliteConnection,
    channel: Id,
    kind: ChannelKind,
    parent: Option<Id>,
) -> Result<(), Error> {
    if kind == ChannelKind::Category && parent.is_some() {
        return Err(Error::Invalid("categories cannot be nested"));
    }
    require_category(conn, parent).await?;
    let all = channels::list(conn).await?;
    if cycles(&all, channel, parent) {
        return Err(Error::Invalid("a channel cannot be moved under itself"));
    }
    if kind != ChannelKind::Category && has_children(&all, channel) {
        return Err(Error::Invalid("only a category can contain channels"));
    }
    Ok(())
}

fn reply_channel(
    ack_body: ack::Result,
    channel: &db::Channel,
    created: bool,
) -> Result<CommandReply, Error> {
    let wire = snapshot::wire_channel(channel, &[], None)?;
    let event = if created {
        server_envelope::Msg::ChannelCreated(v1::ChannelCreated {
            channel: Some(wire),
        })
    } else {
        server_envelope::Msg::ChannelUpdated(v1::ChannelUpdated {
            channel: Some(wire),
        })
    };
    Ok(CommandReply {
        ack: ack_body,
        events: vec![event],
    })
}

async fn live_channel(conn: &mut sqlx::SqliteConnection, id: Id) -> Result<db::Channel, Error> {
    let channel = channels::get(conn, id)
        .await?
        .ok_or(Error::NotFound("channel not found"))?;
    if channel.deleted_at.is_some() || channel.kind.is_direct() {
        return Err(Error::NotFound("channel not found"));
    }
    Ok(channel)
}

async fn reload_channel(conn: &mut sqlx::SqliteConnection, id: Id) -> Result<db::Channel, Error> {
    channels::get(conn, id)
        .await?
        .ok_or(Error::NotFound("channel not found"))
}

async fn require_category(
    conn: &mut sqlx::SqliteConnection,
    parent: Option<Id>,
) -> Result<(), Error> {
    let Some(parent) = parent else {
        return Ok(());
    };
    let channel = live_channel(conn, parent).await?;
    if channel.kind == ChannelKind::Category {
        Ok(())
    } else {
        Err(Error::Invalid("parent must be a category"))
    }
}

async fn sibling_ids(
    conn: &mut sqlx::SqliteConnection,
    parent: Option<Id>,
) -> Result<Vec<Id>, Error> {
    let mut kids: Vec<_> = channels::list(conn)
        .await?
        .into_iter()
        .filter(|channel| channel.parent_id == parent && !channel.kind.is_direct())
        .collect();
    kids.sort_by_key(|channel| (channel.position, channel.id));
    Ok(kids.into_iter().map(|channel| channel.id).collect())
}

async fn write_order(
    conn: &mut sqlx::SqliteConnection,
    parent: Option<Id>,
    ids: &[Id],
) -> Result<(), Error> {
    for (index, id) in ids.iter().enumerate() {
        let position = i64::try_from(index).map_err(|_| db::Error::Corrupt("channel position"))?;
        channels::place(conn, *id, parent, position).await?;
    }
    Ok(())
}

async fn insert_at(
    conn: &mut sqlx::SqliteConnection,
    parent: Option<Id>,
    id: Id,
    position: i32,
) -> Result<(), Error> {
    let mut ids = sibling_ids(conn, parent).await?;
    ids.retain(|existing| *existing != id);
    let index = clamp_index(position, ids.len());
    ids.insert(index, id);
    write_order(conn, parent, &ids).await
}

async fn detach(
    conn: &mut sqlx::SqliteConnection,
    parent: Option<Id>,
    id: Id,
) -> Result<(), Error> {
    let mut ids = sibling_ids(conn, parent).await?;
    ids.retain(|existing| *existing != id);
    write_order(conn, parent, &ids).await
}

async fn compact(conn: &mut sqlx::SqliteConnection, parent: Option<Id>) -> Result<(), Error> {
    let ids = sibling_ids(conn, parent).await?;
    write_order(conn, parent, &ids).await
}

fn subtree(all: &[db::Channel], root: Id) -> Vec<Id> {
    let mut doomed = vec![root];
    let mut grew = true;
    while grew {
        grew = false;
        for channel in all {
            if channel
                .parent_id
                .is_some_and(|parent| doomed.contains(&parent))
                && !doomed.contains(&channel.id)
            {
                doomed.push(channel.id);
                grew = true;
            }
        }
    }
    doomed
}

fn has_children(all: &[db::Channel], id: Id) -> bool {
    all.iter().any(|channel| channel.parent_id == Some(id))
}

fn cycles(all: &[db::Channel], channel: Id, parent: Option<Id>) -> bool {
    let mut current = parent;
    let parents: HashMap<Id, Option<Id>> = all.iter().map(|row| (row.id, row.parent_id)).collect();
    let mut steps = 0_usize;
    while let Some(id) = current {
        if id == channel {
            return true;
        }
        current = parents.get(&id).copied().flatten();
        steps = steps.saturating_add(1);
        if steps > parents.len() {
            return true;
        }
    }
    false
}

fn clamp_index(position: i32, len: usize) -> usize {
    let position = i64::from(position).max(0);
    usize::try_from(position).unwrap_or(len).min(len)
}

fn channel_name(name: &str) -> Result<String, Error> {
    crate::text::name(name, 64).map_err(|error| match error {
        crate::text::NameError::Length => Error::Invalid("channel name must be 1 to 64 characters"),
        crate::text::NameError::Hidden => {
            Error::Invalid("channel name contains a hidden character")
        }
    })
}

fn stored_topic(topic: Option<&str>) -> Result<Option<String>, Error> {
    match topic {
        None | Some("") => Ok(None),
        Some(topic) if topic.chars().count() > crate::text::MAX_TOPIC => {
            Err(Error::Invalid("topic must be at most 1024 characters"))
        }
        Some(topic) => Ok(Some(topic.to_owned())),
    }
}

/// Live guild channels, categories included. Read under the writer, so
/// concurrent commands cannot both pass a cap.
async fn guild_channels(conn: &mut sqlx::SqliteConnection) -> Result<Vec<db::Channel>, Error> {
    let mut all = channels::list(conn).await?;
    all.retain(|channel| !channel.kind.is_direct());
    Ok(all)
}

/// UTF-8 bytes a topic costs in every `Welcome`.
fn topic_len(topic: Option<&str>) -> usize {
    topic.map_or(0, str::len)
}

/// Refuses `topic` on channel `replacing` (or a new channel) when the guild's
/// topics would then pass [`limits::CHANNEL_TOPIC_BYTES`]. The replaced
/// channel's current topic does not count.
fn ensure_topic_room(
    guild: &[db::Channel],
    replacing: Option<Id>,
    topic: Option<&str>,
) -> Result<(), Error> {
    if topic_len(topic) == 0 {
        return Ok(());
    }
    let others: usize = guild
        .iter()
        .filter(|channel| Some(channel.id) != replacing)
        .map(|channel| topic_len(channel.topic.as_deref()))
        .sum();
    if others.saturating_add(topic_len(topic)) > limits::CHANNEL_TOPIC_BYTES {
        return Err(Error::Forbidden(
            "the server's channel topics would pass their total length limit",
        ));
    }
    Ok(())
}

fn guild_kind(value: i32) -> Result<ChannelKind, Error> {
    match v1::ChannelKind::try_from(value) {
        Ok(v1::ChannelKind::Category) => Ok(ChannelKind::Category),
        Ok(v1::ChannelKind::Text) => Ok(ChannelKind::Text),
        Ok(v1::ChannelKind::Voice) => Ok(ChannelKind::Voice),
        _ => Err(Error::Invalid(
            "channel kind must be category, text, or voice",
        )),
    }
}

fn optional_id(bytes: Option<&[u8]>) -> Result<Option<Id>, Error> {
    bytes.map(required_id).transpose()
}

fn required_id(bytes: impl AsRef<[u8]>) -> Result<Id, Error> {
    id_from_bytes(bytes.as_ref()).map_err(|_| Error::Invalid("id must be 16 bytes"))
}

struct VoiceColumns {
    profile: Option<VoiceProfile>,
    bitrate: Option<i64>,
    limit: Option<i64>,
}

fn voice_columns(
    kind: ChannelKind,
    voice: Option<&v1::VoiceSettings>,
) -> Result<VoiceColumns, Error> {
    if kind != ChannelKind::Voice {
        return if voice.is_some() {
            Err(Error::Invalid("voice settings belong on a voice channel"))
        } else {
            Ok(VoiceColumns {
                profile: None,
                bitrate: None,
                limit: None,
            })
        };
    }
    let profile = match voice.map(|settings| settings.profile) {
        None | Some(0) => VoiceProfile::Voice,
        Some(value) => profile_from_i32(value)?,
    };
    let bitrate = voice.and_then(|settings| settings.bitrate);
    let limit = voice.and_then(|settings| settings.user_limit);
    if let Some(bitrate) = bitrate {
        let params = profile.encoder_params();
        if bitrate < params.min_bitrate_bps || bitrate > params.max_bitrate_bps {
            return Err(Error::Invalid("bitrate is outside the profile range"));
        }
    }
    if limit.is_some_and(|limit| limit > 99) {
        return Err(Error::Invalid("user limit must be 0 to 99"));
    }
    Ok(VoiceColumns {
        profile: Some(profile),
        bitrate: bitrate.map(i64::from),
        limit: limit.map(i64::from),
    })
}

fn profile_from_i32(value: i32) -> Result<VoiceProfile, Error> {
    match v1::VoiceProfile::try_from(value) {
        Ok(v1::VoiceProfile::Voice | v1::VoiceProfile::Unspecified) => Ok(VoiceProfile::Voice),
        Ok(v1::VoiceProfile::Music) => Ok(VoiceProfile::Music),
        Ok(v1::VoiceProfile::LowLatency) => Ok(VoiceProfile::LowLatency),
        _ => Err(Error::Invalid("unknown voice profile")),
    }
}

async fn audit_update(
    conn: &mut sqlx::SqliteConnection,
    actor: Id,
    before: &db::Channel,
    after: &db::Channel,
) -> Result<(), Error> {
    if before.slow_mode_seconds == after.slow_mode_seconds {
        return audit(conn, actor, "channel.update", after.id, "{}").await;
    }
    let details = serde_json::json!({
        "previousSeconds": before.slow_mode_seconds,
        "seconds": after.slow_mode_seconds,
    });
    audit(
        conn,
        actor,
        "channel.slow_mode",
        after.id,
        &details.to_string(),
    )
    .await
}

async fn audit(
    conn: &mut sqlx::SqliteConnection,
    actor: Id,
    action: &'static str,
    channel_id: Id,
    details: &str,
) -> Result<(), Error> {
    audit_log::insert(
        conn,
        NewAuditEntry {
            id: Id::generate(),
            actor_id: Some(actor),
            action: action.to_owned(),
            target_kind: "channel".to_owned(),
            target_id: Some(channel_id),
            details: details.to_owned(),
        },
    )
    .await?;
    Ok(())
}
