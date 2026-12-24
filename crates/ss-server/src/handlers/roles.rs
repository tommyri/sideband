//! `CreateRole`, `UpdateRole`, `DeleteRole`, `SetUserRoles`, and `SetChannelOverride`.
//!
//! Role commands require `MANAGE_ROLES`. Channel overrides require
//! channel management or a room appointment, plus channel visibility. Named
//! roles must rank below the actor unless the actor is an administrator. Nobody can grant
//! a bit they do not hold: a role create, a role edit, or a role assignment may
//! only add bits the actor holds on the server, and an override may only add
//! `allow` bits the actor holds in that channel. Only an administrator holds
//! `ADMINISTRATOR`, so only an administrator can grant it. The seeded Admin
//! role cannot be deleted and keeps `ADMINISTRATOR`, so `user grant-admin`
//! always has a role to grant. A server holds at most [`limits::MAX_ROLES`]
//! roles, counting `@everyone` and Admin.

use std::{collections::HashSet, sync::Arc};

use sqlx::Connection;
use ss_core::{Id, Permissions};
use ss_proto::{
    v1::{self, ErrorCode, ack, server_envelope},
    validate::{id_from_bytes, id_to_bytes, permissions_from_bits},
};

use crate::{
    db::{
        self, ADMIN_ROLE_ID, EVERYONE_ROLE_ID, NewAuditEntry, NewRole, RoleUpdate, audit_log,
        channels, roles, users,
    },
    limits,
    perms::PermissionService,
};

/// Ack body plus the events to send after it.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandReply {
    /// Payload for [`ss_proto::v1::ServerEnvelope::ack`].
    pub ack: ack::Result,
    /// Event frames. The connection sends each with request id 0.
    pub events: Vec<server_envelope::Msg>,
}

/// A role command the client can be told about.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The actor lacks the bit, the hierarchy, or the administrator grant.
    #[error("{0}")]
    Forbidden(&'static str),
    /// The user, role, or channel does not exist.
    #[error("{0}")]
    NotFound(&'static str),
    /// The name, id, or permission bits are not valid.
    #[error("{0}")]
    Invalid(&'static str),
    /// The command is not valid, with a message that says what to fix.
    #[error("{0}")]
    Refused(String),
    /// The editor's revision no longer matches the resource.
    #[error("{0}")]
    Conflict(&'static str),
    /// The command arrived faster than its quota. The duration is how long
    /// until the next one would be accepted.
    #[error("{0}")]
    RateLimited(&'static str, std::time::Duration),
    /// A limit with a code of its own, such as
    /// `ERROR_CODE_MESSAGE_REACTION_LIMIT`, so clients can say which.
    #[error("{1}")]
    Limit(ErrorCode, &'static str),
    /// SQLite failed. The wire message stays generic.
    #[error(transparent)]
    Database(#[from] db::Error),
}

impl Error {
    /// Protocol code for this failure.
    pub(crate) fn code(&self) -> ErrorCode {
        match self {
            Self::Forbidden(_) => ErrorCode::Forbidden,
            Self::NotFound(_) => ErrorCode::NotFound,
            Self::Invalid(_) | Self::Refused(_) => ErrorCode::Invalid,
            Self::Conflict(_) => ErrorCode::Conflict,
            Self::RateLimited(..) => ErrorCode::RateLimited,
            Self::Limit(code, _) => *code,
            Self::Database(_) => ErrorCode::Internal,
        }
    }

    /// How long a rate-limited caller should wait. `None` for other failures.
    pub(crate) fn retry_after(&self) -> Option<std::time::Duration> {
        match self {
            Self::RateLimited(_, wait) => Some(*wait),
            _ => None,
        }
    }

    /// Message safe to send to the peer.
    pub(crate) fn wire_message(&self) -> String {
        match self {
            Self::Database(_) => "internal error".to_owned(),
            other => other.to_string(),
        }
    }
}

/// Role and override commands. Mutations reload [`PermissionService`].
pub struct Roles {
    perms: Arc<PermissionService>,
}

impl Roles {
    /// Shares `perms` with the caller so a reload is visible there too.
    #[must_use]
    pub fn new(perms: Arc<PermissionService>) -> Self {
        Self { perms }
    }

    /// Loads a permission snapshot, then serves role commands against it.
    pub async fn open(pool: Arc<db::Pool>) -> Result<Self, db::Error> {
        Ok(Self::new(Arc::new(PermissionService::open(pool).await?)))
    }

    /// Dispatches a role command. Other messages return `None`.
    pub async fn dispatch(
        &self,
        actor: Id,
        msg: &v1::client_envelope::Msg,
    ) -> Option<Result<CommandReply, Error>> {
        match msg {
            v1::client_envelope::Msg::MoveRole(command) => {
                Some(self.move_role(actor, command).await)
            }
            v1::client_envelope::Msg::CreateRole(command) => {
                Some(self.create(actor, command).await)
            }
            v1::client_envelope::Msg::UpdateRole(command) => {
                Some(self.update(actor, command).await)
            }
            v1::client_envelope::Msg::DeleteRole(command) => {
                Some(self.delete(actor, command).await)
            }
            v1::client_envelope::Msg::SetUserRoles(command) => {
                Some(self.set_user_roles(actor, command).await)
            }
            v1::client_envelope::Msg::SetChannelOverride(command) => {
                Some(self.set_channel_override(actor, command).await)
            }
            _ => None,
        }
    }

    /// Creates a role at the requested position. Positions are not compacted.
    pub async fn create(&self, actor: Id, command: &v1::CreateRole) -> Result<CommandReply, Error> {
        self.require(actor, Permissions::MANAGE_ROLES)?;
        let name = role_name(&command.name)?;
        let permissions = bits(command.permissions)?;
        let position = i64::from(command.position);
        let role = {
            let mut guard = self.perms.pool().write().await;
            self.require(actor, Permissions::MANAGE_ROLES)?;
            self.ensure_position(actor, position)?;
            self.ensure_admin_bits(actor, permissions)?;
            self.ensure_grantable(actor, Permissions::empty(), permissions)?;
            let mut tx = guard.begin().await.map_err(db::Error::from)?;
            // Counted under the writer, so concurrent creates cannot pass it.
            let existing = roles::list(&mut tx).await?;
            if existing.len() >= limits::MAX_ROLES {
                return Err(Error::Forbidden(
                    "the server already has the maximum number of roles",
                ));
            }
            // Two admins can preview Create Mod at once. A role with this name
            // may also be a customized role with entirely different grants.
            if name.eq_ignore_ascii_case("Mod")
                && existing
                    .iter()
                    .any(|r| r.name.trim().eq_ignore_ascii_case("Mod"))
            {
                return Err(Error::Conflict("a role named Mod already exists"));
            }
            let role = roles::insert(
                &mut tx,
                NewRole {
                    id: Id::generate(),
                    name,
                    color: command.color.map(i64::from),
                    permissions,
                    position,
                },
            )
            .await?;
            audit(
                &mut tx,
                actor,
                "role.create",
                "role",
                Some(role.id),
                &format!(r#"{{"position":{position}}}"#),
            )
            .await?;
            tx.commit().await.map_err(db::Error::from)?;
            self.perms.reload().await?;
            role
        };
        tracing::info!(%actor, role_id = %role.id, "role created");
        let wire = wire_role(&role)?;
        Ok(CommandReply {
            ack: ack::Result::Role(wire.clone()),
            events: vec![server_envelope::Msg::RoleCreated(v1::RoleCreated {
                role: Some(wire),
            })],
        })
    }

    /// Patches a role. Absent fields stay as stored.
    pub async fn update(&self, actor: Id, command: &v1::UpdateRole) -> Result<CommandReply, Error> {
        self.require(actor, Permissions::MANAGE_ROLES)?;
        let id = required_id(&command.role_id)?;
        if let Some(name) = &command.name {
            role_name(name)?;
        }
        if let Some(value) = command.permissions {
            bits(value)?;
        }
        let role = {
            let mut guard = self.perms.pool().write().await;
            self.require(actor, Permissions::MANAGE_ROLES)?;
            let mut tx = guard.begin().await.map_err(db::Error::from)?;
            let current = roles::get(&mut tx, id)
                .await?
                .ok_or(Error::NotFound("role not found"))?;
            let name = match &command.name {
                Some(name) => role_name(name)?,
                None => current.name.clone(),
            };
            let permissions = match command.permissions {
                Some(value) => bits(value)?,
                None => current.permissions,
            };
            let position = command.position.map_or(current.position, i64::from);
            self.ensure_can_edit(actor, &current)?;
            self.ensure_position(actor, position)?;
            self.ensure_admin_bits(actor, permissions)?;
            self.ensure_grantable(actor, current.permissions, permissions)?;
            if id == ADMIN_ROLE_ID && !permissions.contains(Permissions::ADMINISTRATOR) {
                return Err(Error::Forbidden("the Admin role keeps administrator"));
            }
            if command.expected.as_ref().is_some_and(|expected| {
                expected.name != current.name
                    || expected.color.map(i64::from) != current.color
                    || expected.permissions != current.permissions.bits()
            }) {
                return Err(Error::Conflict(
                    "This role changed. Reload it before saving.",
                ));
            }
            let role = roles::update(
                &mut tx,
                id,
                RoleUpdate {
                    name,
                    color: if command.clear_color {
                        None
                    } else {
                        command
                            .color
                            .map_or(current.color, |color| Some(i64::from(color)))
                    },
                    permissions,
                    position,
                },
            )
            .await?;
            audit(
                &mut tx,
                actor,
                "role.update",
                "role",
                Some(role.id),
                &format!(r#"{{"position":{position}}}"#),
            )
            .await?;
            tx.commit().await.map_err(db::Error::from)?;
            self.perms.reload().await?;
            role
        };
        tracing::info!(%actor, role_id = %role.id, "role updated");
        let wire = wire_role(&role)?;
        Ok(CommandReply {
            ack: ack::Result::Role(wire.clone()),
            events: vec![server_envelope::Msg::RoleUpdated(v1::RoleUpdated {
                role: Some(wire),
            })],
        })
    }

    /// Atomically moves a role in highest-first order, preserving all other ordering.
    pub async fn move_role(
        &self,
        actor: Id,
        command: &v1::MoveRole,
    ) -> Result<CommandReply, Error> {
        self.require(actor, Permissions::MANAGE_ROLES)?;
        let id = required_id(&command.role_id)?;
        let before = command
            .before_role_id
            .as_ref()
            .map(required_id)
            .transpose()?;
        let mut guard = self.perms.pool().write().await;
        self.require(actor, Permissions::MANAGE_ROLES)?;
        let mut tx = guard.begin().await.map_err(db::Error::from)?;
        let mut listed = roles::list(&mut tx).await?;
        // Normalization must not split equal ranks outside this actor's authority.
        if !self.perms.is_administrator(actor)
            && listed.windows(2).any(|pair| {
                pair[0].position == pair[1].position
                    && pair[0].position >= self.perms.highest_role_position(actor)
            })
        {
            return Err(Error::Forbidden(
                "an administrator must resolve equal protected ranks first",
            ));
        }
        let index = listed
            .iter()
            .position(|r| r.id == id)
            .ok_or(Error::NotFound("role not found"))?;
        self.ensure_can_edit(actor, &listed[index])?;
        if before == Some(id) {
            return Err(Error::Invalid("cannot move before itself"));
        }
        if let Some(target) = before {
            let target = listed
                .iter()
                .find(|r| r.id == target)
                .ok_or(Error::NotFound("role not found"))?;
            self.ensure_can_edit(actor, target)?;
        }
        let role = listed.remove(index);
        let destination = before.map_or(Ok(0), |target| {
            listed
                .iter()
                .position(|r| r.id == target)
                .map(|i| i + 1)
                .ok_or(Error::NotFound("role not found"))
        })?;
        listed.insert(destination, role);
        let events = reorder(&mut tx, &listed).await?;
        audit(&mut tx, actor, "role.move", "role", Some(id), "{}").await?;
        tx.commit().await.map_err(db::Error::from)?;
        self.perms.reload().await?;
        Ok(CommandReply {
            ack: ack::Result::Empty(v1::Empty::default()),
            events,
        })
    }

    /// Deletes a role, clears its grants and overrides, then compacts positions.
    pub async fn delete(&self, actor: Id, command: &v1::DeleteRole) -> Result<CommandReply, Error> {
        self.require(actor, Permissions::MANAGE_ROLES)?;
        let id = required_id(&command.role_id)?;
        let (role, mut events) = {
            let mut guard = self.perms.pool().write().await;
            self.require(actor, Permissions::MANAGE_ROLES)?;
            let mut tx = guard.begin().await.map_err(db::Error::from)?;
            let role = roles::get(&mut tx, id)
                .await?
                .ok_or(Error::NotFound("role not found"))?;
            if role.is_default || role.id == EVERYONE_ROLE_ID {
                return Err(Error::Forbidden("cannot delete @everyone"));
            }
            if role.id == ADMIN_ROLE_ID {
                return Err(Error::Forbidden("cannot delete the Admin role"));
            }
            self.ensure_can_edit(actor, &role)?;
            roles::clear_assignments(&mut tx, id).await?;
            channels::clear_role_overrides(&mut tx, id).await?;
            roles::delete(&mut tx, id).await?;
            let events = compact(&mut tx).await?;
            audit(&mut tx, actor, "role.delete", "role", Some(id), "{}").await?;
            tx.commit().await.map_err(db::Error::from)?;
            self.perms.reload().await?;
            (role, events)
        };
        tracing::info!(%actor, role_id = %role.id, "role deleted");
        events.insert(
            0,
            server_envelope::Msg::RoleDeleted(v1::RoleDeleted {
                role: Some(wire_role(&role)?),
            }),
        );
        Ok(CommandReply {
            ack: ack::Result::Empty(v1::Empty::default()),
            events,
        })
    }

    /// Replaces `command.user_id`'s stored grants. `@everyone` still applies when omitted.
    pub async fn set_user_roles(
        &self,
        actor: Id,
        command: &v1::SetUserRoles,
    ) -> Result<CommandReply, Error> {
        self.require(actor, Permissions::MANAGE_ROLES)?;
        let target = required_id(&command.user_id)?;
        let desired = unique_ids(&command.role_ids)?;
        let stored = {
            let mut guard = self.perms.pool().write().await;
            self.require(actor, Permissions::MANAGE_ROLES)?;
            if !self.perms.can_act_on(actor, target) {
                return Err(Error::Forbidden("cannot act on that member"));
            }
            let mut tx = guard.begin().await.map_err(db::Error::from)?;
            if users::get(&mut tx, target)
                .await?
                .is_none_or(|user| user.deleted_at.is_some())
            {
                return Err(Error::NotFound("user not found"));
            }
            let current = roles::roles_for_user(&mut tx, target).await?;
            let current_ids: HashSet<Id> = current.iter().map(|role| role.id).collect();
            if let Some(expected) = &command.expected {
                // The default applies whether or not it has an explicit grant.
                let baseline: HashSet<_> = unique_ids(&expected.role_ids)?.into_iter().collect();
                if baseline
                    .symmetric_difference(&current_ids)
                    .any(|id| *id != EVERYONE_ROLE_ID)
                {
                    return Err(Error::Conflict(
                        "This member’s roles changed. Reload them before saving.",
                    ));
                }
            }
            let desired_set: HashSet<Id> = desired.iter().copied().collect();
            let changed: Vec<Id> = current_ids
                .symmetric_difference(&desired_set)
                .copied()
                .collect();
            let mut loaded = Vec::with_capacity(changed.len());
            for id in changed {
                let role = roles::get(&mut tx, id)
                    .await?
                    .ok_or(Error::NotFound("role not found"))?;
                loaded.push(role);
            }
            for role in &loaded {
                self.ensure_can_edit(actor, role)?;
                if desired_set.contains(&role.id) {
                    self.ensure_grantable(actor, Permissions::empty(), role.permissions)?;
                }
            }
            for id in current_ids.difference(&desired_set) {
                roles::unassign(&mut tx, target, *id).await?;
            }
            for id in desired.iter().filter(|id| !current_ids.contains(id)) {
                roles::assign(&mut tx, target, *id).await?;
            }
            let count = desired.len();
            audit(
                &mut tx,
                actor,
                "member.roles.set",
                "user",
                Some(target),
                &format!(r#"{{"count":{count}}}"#),
            )
            .await?;
            tx.commit().await.map_err(db::Error::from)?;
            self.perms.reload().await?;
            desired
        };
        tracing::info!(%actor, %target, "member roles updated");
        Ok(CommandReply {
            ack: ack::Result::Empty(v1::Empty::default()),
            events: vec![server_envelope::Msg::MemberRolesUpdated(
                v1::MemberRolesUpdated {
                    user_id: id_to_bytes(target),
                    role_ids: stored.iter().copied().map(id_to_bytes).collect(),
                },
            )],
        })
    }

    /// Sets one role's allow and deny masks in one channel.
    ///
    /// Server managers can edit eligible roles. Delegates can change room access
    /// for the default role and roles within their hierarchy. A
    /// channel the actor cannot see, or a direct conversation, is not found.
    /// `allow` bits that were not already allowed must be held by the actor
    /// in this channel.
    pub async fn set_channel_override(
        &self,
        actor: Id,
        command: &v1::SetChannelOverride,
    ) -> Result<CommandReply, Error> {
        let channel_id = required_id(&command.channel_id)?;
        let role_id = required_id(&command.role_id)?;
        let allow = bits(command.allow)?;
        let deny = bits(command.deny)?;
        {
            let mut guard = self.perms.pool().write().await;
            let mut tx = guard.begin().await.map_err(db::Error::from)?;
            let channel = channels::get(&mut tx, channel_id)
                .await?
                .ok_or(Error::NotFound("channel not found"))?;
            if channel.deleted_at.is_some() || channel.kind.is_direct() {
                return Err(Error::NotFound("channel not found"));
            }
            if !self
                .perms
                .holds(actor, Some(channel_id), Permissions::VIEW_CHANNEL)
            {
                return Err(Error::NotFound("channel not found"));
            }
            let scoped = !self.perms.holds(actor, None, Permissions::MANAGE_CHANNELS);
            if scoped && !self.perms.can_manage_room(actor, channel_id) {
                return Err(Error::Forbidden("missing permission"));
            }
            let role = roles::get(&mut tx, role_id)
                .await?
                .ok_or(Error::NotFound("role not found"))?;
            if !scoped || role_id != EVERYONE_ROLE_ID {
                self.ensure_can_edit(actor, &role)?;
            }
            let (old_allow, old_deny) = channels::overrides(&mut tx, channel_id)
                .await?
                .into_iter()
                .find(|row| row.role_id == role_id)
                .map_or((Permissions::empty(), Permissions::empty()), |row| {
                    (row.allow, row.deny)
                });
            if command.expected.is_some_and(|expected| {
                expected.allow != old_allow.bits() || expected.deny != old_deny.bits()
            }) {
                return Err(Error::Conflict(
                    "This access rule changed. Reload it before saving.",
                ));
            }
            let mut granting = allow.difference(old_allow);
            if scoped {
                let editable = if channel.kind == ss_core::ChannelKind::Voice {
                    Permissions::VIEW_CHANNEL
                        | Permissions::CONNECT
                        | Permissions::SPEAK
                        | Permissions::STREAM
                } else {
                    Permissions::VIEW_CHANNEL
                        | Permissions::SEND_MESSAGES
                        | Permissions::ATTACH_FILES
                };
                if !editable.contains((allow ^ old_allow) | (deny ^ old_deny)) {
                    return Err(Error::Forbidden("only room access can be changed"));
                }
                granting |= old_deny.difference(deny);
            }
            if !self.perms.holds(actor, Some(channel_id), granting) {
                return Err(Error::Forbidden(
                    "cannot allow a permission you do not hold in this channel",
                ));
            }
            channels::set_override(&mut tx, channel_id, role_id, allow, deny).await?;
            let deny_bits = deny.bits();
            audit(
                &mut tx,
                actor,
                "channel.override.set",
                "channel",
                Some(channel_id),
                &format!(r#"{{"deny":{deny_bits}}}"#),
            )
            .await?;
            tx.commit().await.map_err(db::Error::from)?;
            self.perms.reload().await?;
        }
        tracing::info!(%actor, %channel_id, %role_id, "channel override set");
        let mut conn = self.perms.pool().read().await?;
        let channel = channels::get(&mut conn, channel_id)
            .await?
            .ok_or(Error::NotFound("channel not found"))?;
        let wire = crate::snapshot::wire_channel(&channel, &[], None)?;
        Ok(CommandReply {
            ack: ack::Result::Empty(v1::Empty::default()),
            events: vec![ss_proto::v1::server_envelope::Msg::ChannelUpdated(
                v1::ChannelUpdated {
                    channel: Some(wire),
                },
            )],
        })
    }

    fn require(&self, actor: Id, permission: Permissions) -> Result<(), Error> {
        self.perms
            .check(actor, None, permission)
            .map_err(|_| Error::Forbidden("missing permission"))
    }

    fn ensure_position(&self, actor: Id, position: i64) -> Result<(), Error> {
        if self.perms.is_administrator(actor) {
            return Ok(());
        }
        if Permissions::hierarchy_allows(self.perms.highest_role_position(actor), position) {
            Ok(())
        } else {
            Err(Error::Forbidden("role is not below your highest role"))
        }
    }

    fn ensure_admin_bits(&self, actor: Id, permissions: Permissions) -> Result<(), Error> {
        if permissions.contains(Permissions::ADMINISTRATOR) && !self.perms.is_administrator(actor) {
            Err(Error::Forbidden("cannot grant administrator"))
        } else {
            Ok(())
        }
    }

    /// Bits in `next` that are not in `current` must be held server-wide.
    fn ensure_grantable(
        &self,
        actor: Id,
        current: Permissions,
        next: Permissions,
    ) -> Result<(), Error> {
        if self.perms.holds(actor, None, next.difference(current)) {
            Ok(())
        } else {
            Err(Error::Forbidden(
                "cannot grant a permission you do not hold",
            ))
        }
    }

    fn ensure_can_edit(&self, actor: Id, role: &db::Role) -> Result<(), Error> {
        self.ensure_position(actor, role.position)?;
        self.ensure_admin_bits(actor, role.permissions)
    }
}

async fn compact(conn: &mut sqlx::SqliteConnection) -> Result<Vec<server_envelope::Msg>, Error> {
    let listed = roles::list(conn).await?;
    reorder(conn, &listed).await
}
async fn reorder(
    conn: &mut sqlx::SqliteConnection,
    listed: &[db::Role],
) -> Result<Vec<server_envelope::Msg>, Error> {
    let mut events = Vec::new();
    for (index, role) in listed.iter().enumerate() {
        let position = i32::try_from(index).map_err(|_| Error::Invalid("too many roles"))?;
        if role.position == i64::from(position) {
            continue;
        }
        let updated = roles::update(
            conn,
            role.id,
            RoleUpdate {
                name: role.name.clone(),
                color: role.color,
                permissions: role.permissions,
                position: i64::from(position),
            },
        )
        .await?;
        events.push(server_envelope::Msg::RoleUpdated(v1::RoleUpdated {
            role: Some(wire_role(&updated)?),
        }));
    }
    Ok(events)
}

async fn audit(
    conn: &mut sqlx::SqliteConnection,
    actor: Id,
    action: &'static str,
    target_kind: &'static str,
    target_id: Option<Id>,
    details: &str,
) -> Result<(), Error> {
    audit_log::insert(
        conn,
        NewAuditEntry {
            id: Id::generate(),
            actor_id: Some(actor),
            action: action.to_owned(),
            target_kind: target_kind.to_owned(),
            target_id,
            details: details.to_owned(),
        },
    )
    .await?;
    Ok(())
}

fn role_name(name: &str) -> Result<String, Error> {
    crate::text::name(name, 100).map_err(|error| match error {
        crate::text::NameError::Length => Error::Invalid("role name must be 1 to 100 characters"),
        crate::text::NameError::Hidden => Error::Invalid("role name contains a hidden character"),
    })
}

fn bits(value: u64) -> Result<Permissions, Error> {
    permissions_from_bits(value).map_err(|_| Error::Invalid("unknown permission bits"))
}

fn required_id(bytes: impl AsRef<[u8]>) -> Result<Id, Error> {
    id_from_bytes(bytes.as_ref()).map_err(|_| Error::Invalid("id must be 16 bytes"))
}

fn unique_ids(raw: &[bytes::Bytes]) -> Result<Vec<Id>, Error> {
    let mut seen = HashSet::with_capacity(raw.len());
    let mut ids = Vec::with_capacity(raw.len());
    for value in raw {
        let id = required_id(value)?;
        if seen.insert(id) {
            ids.push(id);
        }
    }
    Ok(ids)
}

fn wire_role(role: &db::Role) -> Result<v1::Role, Error> {
    Ok(v1::Role {
        id: id_to_bytes(role.id),
        name: role.name.clone(),
        color: role
            .color
            .map(|value| u32::try_from(value).map_err(|_| db::Error::Corrupt("role color")))
            .transpose()?,
        permissions: role.permissions.bits(),
        position: i32::try_from(role.position).map_err(|_| db::Error::Corrupt("role position"))?,
        is_default: role.is_default,
    })
}
