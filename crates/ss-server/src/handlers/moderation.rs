//! Text timeouts, posting status, kick, ban, move and invites.
//!
//! A server mute is remembered until the process restarts; that flag lives
//! in the voice rooms. Moves and server mutes change those rooms, so
//! [`Voice`] records them. This module records the audit row for the other
//! moderator commands and closes the target's connections on kick and ban.
//! A ban also revokes every open invite the banned member created, since
//! `CREATE_INVITES` is in the default role.

use std::sync::Arc;

use sqlx::Connection;
use ss_core::{Id, Permissions, Timestamp};
use ss_proto::{
    v1::{self, ack, server_envelope},
    validate::{id_from_bytes, id_to_bytes},
};

use crate::{
    auth,
    db::{
        self, NewAuditEntry, NewBan, NewInvite, audit_log, bans, channels, invites, posting, users,
    },
    events::Cause,
    perms::PermissionService,
    registry::{self, ConnectionRegistry},
    voice::Voice,
};

use super::{CommandReply, Error};

const MAX_REASON: usize = 500;

/// Moderator commands. Mutations that change membership close connections.
pub struct Moderation {
    perms: Arc<PermissionService>,
    registry: Arc<ConnectionRegistry>,
    voice: Arc<Voice>,
    sessions: Arc<auth::Sessions>,
    /// A kick or ban ends a bot's event streams with its connections.
    bots: Arc<super::Bots>,
}

impl Moderation {
    /// Shares the permission snapshot, connection table, voice rooms, and
    /// bot event streams.
    #[must_use]
    pub(crate) fn new(
        perms: Arc<PermissionService>,
        registry: Arc<ConnectionRegistry>,
        voice: Arc<Voice>,
        sessions: Arc<auth::Sessions>,
        bots: Arc<super::Bots>,
    ) -> Self {
        Self {
            perms,
            registry,
            voice,
            sessions,
            bots,
        }
    }

    /// Closes `target`'s connections and ends its bot event streams, each
    /// with `last` as the final frame.
    fn disconnect(&self, target: Id, last: &v1::ServerEnvelope, code: u32, reason: &'static [u8]) {
        self.registry.disconnect_user(target, last, code, reason);
        self.bots.end_streams_of(target, last);
    }

    /// Dispatches a moderator command. Other messages return `None`.
    pub async fn dispatch(
        &self,
        actor: Id,
        cause: Cause,
        msg: &v1::client_envelope::Msg,
    ) -> Option<Result<CommandReply, Error>> {
        match msg {
            v1::client_envelope::Msg::CreateInvite(command) => {
                Some(self.create_invite(actor, command).await)
            }
            v1::client_envelope::Msg::RevokeInvite(command) => {
                Some(self.revoke_invite(actor, command).await)
            }
            v1::client_envelope::Msg::SetMemberTimeout(command) => {
                Some(self.set_timeout(actor, command).await)
            }
            v1::client_envelope::Msg::GetPostingStatus(command) => {
                Some(self.posting_status(actor, command).await)
            }
            v1::client_envelope::Msg::KickUser(command) => Some(self.kick(actor, command).await),
            v1::client_envelope::Msg::BanUser(command) => Some(self.ban(actor, command).await),
            v1::client_envelope::Msg::UnbanUser(command) => Some(self.unban(actor, command).await),
            v1::client_envelope::Msg::RemoveMemberDevice(command) => {
                Some(self.remove_device(actor, command).await)
            }
            v1::client_envelope::Msg::DeleteMember(command) => {
                Some(self.delete_member(actor, command).await)
            }
            v1::client_envelope::Msg::MoveUser(command) => {
                Some(self.move_user(actor, cause, command).await)
            }
            _ => None,
        }
    }

    async fn create_invite(
        &self,
        actor: Id,
        command: &v1::CreateInvite,
    ) -> Result<CommandReply, Error> {
        self.require(actor, Permissions::CREATE_INVITES, "missing create invites")?;
        let max_uses = use_cap(command.max_uses)?;
        let expires_at = future_expiry(command.expires_at, "invite expiry must be in the future")?;
        let code = auth::invite_code().map_err(|_| db::Error::Corrupt("random"))?;
        let invite = {
            let mut guard = self.perms.pool().write().await;
            let mut tx = guard.begin().await.map_err(db::Error::from)?;
            let invite = invites::insert(
                &mut tx,
                NewInvite {
                    id: Id::generate(),
                    code: code.clone(),
                    created_by: actor,
                    max_uses,
                    expires_at,
                },
            )
            .await?;
            audit(
                &mut tx,
                actor,
                "invite.create",
                "invite",
                Some(invite.id),
                "{}",
            )
            .await?;
            tx.commit().await.map_err(db::Error::from)?;
            invite
        };
        let event = wire_invite(&invite, None);
        Ok(replied(
            ack::Result::Invite(wire_invite(&invite, Some(code))),
            server_envelope::Msg::InviteCreated(v1::InviteCreated {
                invite: Some(event),
            }),
        ))
    }

    async fn revoke_invite(
        &self,
        actor: Id,
        command: &v1::RevokeInvite,
    ) -> Result<CommandReply, Error> {
        let id = required_id(&command.invite_id, "invite id must be 16 bytes")?;
        let invite = {
            let mut guard = self.perms.pool().write().await;
            let mut tx = guard.begin().await.map_err(db::Error::from)?;
            let invite = invites::get(&mut tx, id)
                .await?
                .ok_or(Error::NotFound("unknown invite"))?;
            if invite.revoked_at.is_some() {
                return Err(Error::Invalid("invite is already revoked"));
            }
            if invite.created_by == actor {
                self.require(actor, Permissions::CREATE_INVITES, "missing create invites")?;
            } else {
                self.require(actor, Permissions::MANAGE_SERVER, "missing manage server")?;
            }
            let revoked_at = Timestamp::now();
            invites::revoke(&mut tx, id, revoked_at).await?;
            audit(&mut tx, actor, "invite.revoke", "invite", Some(id), "{}").await?;
            tx.commit().await.map_err(db::Error::from)?;
            db::Invite {
                revoked_at: Some(revoked_at),
                ..invite
            }
        };
        let wire = wire_invite(&invite, None);
        Ok(replied(
            ack::Result::Empty(v1::Empty {}),
            server_envelope::Msg::InviteRevoked(v1::InviteRevoked { invite: Some(wire) }),
        ))
    }

    async fn require_timeout_authority(
        &self,
        conn: &mut sqlx::SqliteConnection,
        actor: Id,
        target: Id,
    ) -> Result<(), Error> {
        if !self.perms.can_time_out(actor, target) {
            return Err(Error::Forbidden("cannot time out that member"));
        }
        if users::get(conn, target)
            .await?
            .is_none_or(|user| user.deleted_at.is_some())
        {
            return Err(Error::NotFound("unknown member"));
        }
        Ok(())
    }

    async fn set_timeout(
        &self,
        actor: Id,
        command: &v1::SetMemberTimeout,
    ) -> Result<CommandReply, Error> {
        let target = required_id(&command.user_id, "user id must be 16 bytes")?;
        let seconds = command.duration_seconds;
        if !matches!(seconds, 0 | 60 | 600 | 3600 | 86_400) {
            return Err(Error::Invalid("invalid timeout duration"));
        }
        let reason = reason_text(&command.reason)?;
        let mut guard = self.perms.pool().write().await;
        let mut tx = guard.begin().await.map_err(db::Error::from)?;
        self.require_timeout_authority(&mut tx, actor, target)
            .await?;
        let now = Timestamp::now().as_millis();
        let previous = posting::active_timeout(&mut tx, target, now).await?;
        let (action, until, explanation) = if seconds == 0 {
            let Some(previous) = previous else {
                return Err(Error::Conflict("this timeout has already ended"));
            };
            posting::lift_timeout(&mut tx, target).await?;
            ("user.timeout_lifted", previous.expires_at, previous.reason)
        } else {
            if previous.is_some() {
                return Err(Error::Conflict("this member already has a timeout"));
            }
            let until = now + i64::from(seconds) * 1000;
            posting::set_timeout(&mut tx, target, until, reason.as_deref()).await?;
            ("user.timeout", until, reason)
        };
        let details = serde_json::json!({
            "durationSeconds": seconds, "expiresAt": until, "reason": explanation,
        });
        audit(
            &mut tx,
            actor,
            action,
            "user",
            Some(target),
            &details.to_string(),
        )
        .await?;
        tx.commit().await.map_err(db::Error::from)?;
        Ok(replied(
            ack::Result::Empty(v1::Empty {}),
            server_envelope::Msg::MemberTimeoutChanged(v1::MemberTimeoutChanged {
                user_id: id_to_bytes(target),
            }),
        ))
    }

    async fn posting_status(
        &self,
        actor: Id,
        command: &v1::GetPostingStatus,
    ) -> Result<CommandReply, Error> {
        let target = command
            .user_id
            .as_deref()
            .map(|bytes| required_id(bytes, "user id must be 16 bytes"))
            .transpose()?
            .unwrap_or(actor);
        let mut conn = self.perms.pool().read().await?;
        let mut tx = conn.begin().await.map_err(db::Error::from)?;
        if target != actor {
            self.require_timeout_authority(&mut tx, actor, target)
                .await?;
        }
        let now = Timestamp::now().as_millis();
        let slow_mode_until = if let Some(bytes) = command.channel_id.as_deref() {
            if target != actor {
                return Err(Error::Forbidden(
                    "cannot inspect another member’s posting interval",
                ));
            }
            let id = required_id(bytes, "channel id must be 16 bytes")?;
            if !self.perms.holds(actor, Some(id), Permissions::VIEW_CHANNEL) {
                return Err(Error::NotFound("unknown channel"));
            }
            let channel = channels::get(&mut tx, id)
                .await?
                .filter(|channel| channel.deleted_at.is_none())
                .ok_or(Error::NotFound("unknown channel"))?;
            slow_mode_until(&mut tx, &self.perms, actor, &channel, now).await?
        } else {
            None
        };
        let timeout = posting::active_timeout(&mut tx, target, now).await?;
        tx.commit().await.map_err(db::Error::from)?;
        Ok(CommandReply {
            ack: ack::Result::PostingStatus(v1::PostingStatus {
                timeout_until: timeout.as_ref().map(|entry| entry.expires_at),
                reason: timeout.and_then(|entry| entry.reason).unwrap_or_default(),
                slow_mode_until,
                server_time: now,
            }),
            events: Vec::new(),
        })
    }

    async fn kick(&self, actor: Id, command: &v1::KickUser) -> Result<CommandReply, Error> {
        self.require(actor, Permissions::KICK_MEMBERS, "missing kick members")?;
        let target = self.member(actor, &command.user_id).await?;
        let reason = reason_text(&command.reason)?;
        self.write_audit(actor, "user.kick", target, &reason_json(reason.as_deref()))
            .await?;
        self.disconnect(
            target,
            &notice(server_envelope::Msg::Kicked(v1::Kicked {
                reason: reason.unwrap_or_default(),
                expires_at: None,
            })),
            registry::CLOSE_KICKED,
            b"kicked",
        );
        Ok(empty())
    }

    async fn ban(&self, actor: Id, command: &v1::BanUser) -> Result<CommandReply, Error> {
        self.require(actor, Permissions::BAN_MEMBERS, "missing ban members")?;
        let target = self.member(actor, &command.user_id).await?;
        let reason = reason_text(&command.reason)?;
        let expires_at = future_expiry(command.expires_at, "ban expiry must be in the future")?;
        if active_ban(self.perms.as_ref(), target).await? {
            return Err(Error::Invalid("already banned"));
        }
        let revoked = self
            .insert_ban(actor, target, reason.clone(), expires_at)
            .await?;
        self.disconnect(
            target,
            &notice(server_envelope::Msg::Banned(v1::Banned {
                reason: reason.unwrap_or_default(),
                expires_at: expires_at.map(Timestamp::as_millis),
            })),
            registry::CLOSE_BANNED,
            b"banned",
        );
        Ok(CommandReply {
            ack: ack::Result::Empty(v1::Empty {}),
            events: revoked
                .iter()
                .map(|invite| {
                    server_envelope::Msg::InviteRevoked(v1::InviteRevoked {
                        invite: Some(wire_invite(invite, None)),
                    })
                })
                .collect(),
        })
    }

    async fn unban(&self, actor: Id, command: &v1::UnbanUser) -> Result<CommandReply, Error> {
        self.require(actor, Permissions::BAN_MEMBERS, "missing ban members")?;
        let target = self.member(actor, &command.user_id).await?;
        let mut guard = self.perms.pool().write().await;
        let mut tx = guard.begin().await.map_err(db::Error::from)?;
        let lifted = bans::lift_user(&mut tx, target, Timestamp::now()).await?;
        if lifted == 0 {
            return Err(Error::NotFound("not banned"));
        }
        audit(&mut tx, actor, "user.unban", "user", Some(target), "{}").await?;
        tx.commit().await.map_err(db::Error::from)?;
        Ok(empty())
    }

    async fn remove_device(
        &self,
        actor: Id,
        command: &v1::RemoveMemberDevice,
    ) -> Result<CommandReply, Error> {
        let device = required_id(&command.device_id, "device id must be 16 bytes")?;
        let ended = {
            // Roles change under this lock too, so the checks still hold at
            // the commit.
            let mut guard = self.perms.pool().write().await;
            self.require(actor, Permissions::ADMINISTRATOR, "missing administrator")?;
            let target = self.member(actor, &command.user_id).await?;
            let mut tx = guard.begin().await.map_err(db::Error::from)?;
            let devices = auth::seen_devices(&mut tx, target).await?;
            if !devices.iter().any(|seen| seen.id == device) {
                return Err(Error::NotFound("unknown device"));
            }
            if devices.len() == 1 {
                return Err(Error::Invalid("this is the member's only device"));
            }
            let ended = auth::revoke_device(&mut tx, target, device)
                .await
                .map_err(|error| match error {
                    auth::Error::Database(error) => Error::Database(error),
                    _ => Error::NotFound("unknown device"),
                })?;
            audit(
                &mut tx,
                actor,
                "user.device.remove",
                "user",
                Some(target),
                "{}",
            )
            .await?;
            tx.commit().await.map_err(db::Error::from)?;
            ended
        };
        for session in ended {
            self.sessions.end_removed_device(session);
        }
        Ok(empty())
    }

    async fn delete_member(
        &self,
        actor: Id,
        command: &v1::DeleteMember,
    ) -> Result<CommandReply, Error> {
        let (target, removed, member) = {
            let mut guard = self.perms.pool().write().await;
            self.require(actor, Permissions::ADMINISTRATOR, "missing administrator")?;
            let target = self.member(actor, &command.user_id).await?;
            if self.perms.is_administrator(target) {
                return Err(Error::Forbidden(
                    "take away the administrator role before deleting this account",
                ));
            }
            let mut tx = guard.begin().await.map_err(db::Error::from)?;
            let user = users::get(&mut tx, target)
                .await?
                .ok_or(Error::NotFound("unknown user"))?;
            let removed = delete_user(&mut tx, Some(actor), user).await?;
            let member =
                super::profile::member(&mut tx, &removed.user, self.registry.presence(target))
                    .await?;
            tx.commit().await.map_err(db::Error::from)?;
            self.perms.reload().await?;
            (target, removed, member)
        };
        tracing::info!(%actor, %target, "account deleted");
        self.disconnect(
            target,
            &auth::account_deleted_notice(),
            auth::CLOSE_SIGNED_OUT,
            auth::SIGNED_OUT,
        );
        let mut events = vec![server_envelope::Msg::MemberUpdated(v1::MemberUpdated {
            member: Some(member),
        })];
        events.extend(removed.invites.iter().map(|invite| {
            server_envelope::Msg::InviteRevoked(v1::InviteRevoked {
                invite: Some(wire_invite(invite, None)),
            })
        }));
        Ok(CommandReply {
            ack: ack::Result::Empty(v1::Empty {}),
            events,
        })
    }

    fn may_move(&self, actor: Id, target: Id) -> Result<(), Error> {
        self.require(actor, Permissions::MOVE_MEMBERS, "missing move members")?;
        // Moving yourself is joining: clients send JoinVoice, which checks
        // CONNECT and the user limit that a move bypasses.
        if actor == target {
            return Err(Error::Forbidden("cannot moderate yourself"));
        }
        if !self.perms.can_move(actor, target) {
            return Err(Error::Forbidden(if self.perms.is_administrator(target) {
                "cannot move an administrator"
            } else {
                "cannot move a higher role"
            }));
        }
        Ok(())
    }

    async fn move_user(
        &self,
        actor: Id,
        cause: Cause,
        command: &v1::MoveUser,
    ) -> Result<CommandReply, Error> {
        let target = required_id(&command.user_id, "user id must be 16 bytes")?;
        self.may_move(actor, target)?;
        self.known_user(target).await?;
        let channel = required_id(&command.channel_id, "channel id must be 16 bytes")?;
        self.voice
            .move_member(actor, target, channel, cause, || {
                self.may_move(actor, target)
            })
            .await?;
        Ok(empty())
    }

    /// Stores the ban and revokes the target's open invites in one
    /// transaction. Returns the revoked invites.
    async fn insert_ban(
        &self,
        actor: Id,
        target: Id,
        reason: Option<String>,
        expires_at: Option<Timestamp>,
    ) -> Result<Vec<db::Invite>, Error> {
        let mut guard = self.perms.pool().write().await;
        let mut tx = guard.begin().await.map_err(db::Error::from)?;
        bans::insert(
            &mut tx,
            NewBan {
                id: Id::generate(),
                user_id: target,
                banned_by: actor,
                reason: reason.clone(),
                expires_at,
            },
        )
        .await?;
        audit(
            &mut tx,
            actor,
            "user.ban",
            "user",
            Some(target),
            &reason_json(reason.as_deref()),
        )
        .await?;
        let revoked = invites::revoke_by_creator(&mut tx, target, Timestamp::now()).await?;
        tx.commit().await.map_err(db::Error::from)?;
        Ok(revoked)
    }

    async fn member(&self, actor: Id, raw: &[u8]) -> Result<Id, Error> {
        let target = required_id(raw, "user id must be 16 bytes")?;
        if actor == target {
            return Err(Error::Forbidden("cannot moderate yourself"));
        }
        if !self.perms.can_act_on(actor, target) {
            return Err(Error::Forbidden("cannot act on that member"));
        }
        self.known_user(target).await?;
        Ok(target)
    }

    async fn known_user(&self, target: Id) -> Result<(), Error> {
        let mut conn = self.perms.pool().read().await?;
        if users::get(&mut conn, target).await?.is_none() {
            return Err(Error::NotFound("unknown user"));
        }
        Ok(())
    }

    fn require(
        &self,
        actor: Id,
        permission: Permissions,
        message: &'static str,
    ) -> Result<(), Error> {
        self.perms
            .check(actor, None, permission)
            .map_err(|_| Error::Forbidden(message))
    }

    async fn write_audit(
        &self,
        actor: Id,
        action: &str,
        target: Id,
        details: &str,
    ) -> Result<(), Error> {
        let mut guard = self.perms.pool().write().await;
        audit(&mut guard, actor, action, "user", Some(target), details).await
    }
}

pub(super) async fn require_no_timeout(
    conn: &mut sqlx::SqliteConnection,
    actor: Id,
) -> Result<(), Error> {
    if posting::active_timeout(conn, actor, Timestamp::now().as_millis())
        .await?
        .is_some()
    {
        return Err(Error::Forbidden("you are timed out on this server"));
    }
    Ok(())
}

pub(super) async fn slow_mode_until(
    conn: &mut sqlx::SqliteConnection,
    perms: &PermissionService,
    actor: Id,
    channel: &db::Channel,
    now: i64,
) -> Result<Option<i64>, Error> {
    if channel.slow_mode_seconds == 0
        || perms.holds(actor, Some(channel.id), Permissions::MANAGE_MESSAGES)
    {
        return Ok(None);
    }
    Ok(posting::slow_mode_until(conn, actor, channel.id, channel.slow_mode_seconds, now).await?)
}

/// Records a permanent ban and revokes the user's open invites. A live
/// connection stays up until the process restarts or a moderator kicks it;
/// the next `Hello` is rejected.
pub async fn ban_account(
    pool: &db::Pool,
    username: &str,
    reason: Option<&str>,
) -> Result<(), Error> {
    let reason = reason.map(reason_text).transpose()?.flatten();
    let mut guard = pool.write().await;
    let mut tx = guard.begin().await.map_err(db::Error::from)?;
    let user = users::get_by_username(&mut tx, username)
        .await?
        .ok_or(Error::NotFound("unknown user"))?;
    bans::insert(
        &mut tx,
        NewBan {
            id: Id::generate(),
            user_id: user.id,
            banned_by: user.id,
            reason: reason.clone(),
            expires_at: None,
        },
    )
    .await?;
    system_audit(
        &mut tx,
        "user.ban",
        Some(user.id),
        &reason_json(reason.as_deref()),
    )
    .await?;
    invites::revoke_by_creator(&mut tx, user.id, Timestamp::now()).await?;
    tx.commit().await.map_err(db::Error::from)?;
    Ok(())
}

/// Lifts every open ban for `username`.
pub async fn unban_account(pool: &db::Pool, username: &str) -> Result<(), Error> {
    let mut guard = pool.write().await;
    let mut tx = guard.begin().await.map_err(db::Error::from)?;
    let user = users::get_by_username(&mut tx, username)
        .await?
        .ok_or(Error::NotFound("unknown user"))?;
    let lifted = bans::lift_user(&mut tx, user.id, Timestamp::now()).await?;
    if lifted == 0 {
        return Err(Error::NotFound("not banned"));
    }
    system_audit(&mut tx, "user.unban", Some(user.id), "{}").await?;
    tx.commit().await.map_err(db::Error::from)?;
    Ok(())
}

/// What [`delete_account`] removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletedAccount {
    /// The account's id. The row stays under a placeholder name.
    pub id: Id,
    /// Sessions that were ended.
    pub sessions: u64,
    /// Open invites the account had created, now revoked.
    pub invites: usize,
    /// Group conversations deleted because no other member was left.
    pub groups: usize,
}

/// Removes the human account `username` so the person can join again with a
/// new profile. One transaction; the username match is case-insensitive.
///
/// The `users` row is kept as a tombstone because messages, channels,
/// webhooks, attachments, bans and audit entries reference it. It gets the
/// name `deleted-<id>`, which no registration can take, the display name
/// "Deleted member", no avatar, and is disabled. The account's messages,
/// attachments and direct-message history are not touched, except that a
/// group conversation with no other member left is deleted.
///
/// Removed: every session, the profile membership with its devices and
/// synced copy, every role, room administration and room invitations, read
/// positions and message nonces. Open invites the account created are
/// revoked. Bans stay recorded.
///
/// The old username and the profile's membership key are free afterwards.
/// A running server closes the account's connections on its next
/// [`auth::Sessions::sweep`] and keeps its permission snapshot until restart.
pub async fn delete_account(pool: &db::Pool, username: &str) -> Result<DeletedAccount, Error> {
    let mut guard = pool.write().await;
    let mut tx = guard.begin().await.map_err(db::Error::from)?;
    let user = users::get_by_username(&mut tx, username)
        .await?
        .ok_or(Error::NotFound("unknown user"))?;
    let removed = delete_user(&mut tx, None, user).await?;
    tx.commit().await.map_err(db::Error::from)?;
    Ok(DeletedAccount {
        id: removed.user.id,
        sessions: removed.sessions,
        invites: removed.invites.len(),
        groups: removed.groups,
    })
}

struct Removed {
    /// The tombstone.
    user: db::User,
    sessions: u64,
    invites: Vec<db::Invite>,
    groups: usize,
}

/// [`delete_account`] inside the caller's transaction. `actor` is the
/// administrator who asked, or `None` for the operator.
async fn delete_user(
    tx: &mut sqlx::SqliteConnection,
    actor: Option<Id>,
    user: db::User,
) -> Result<Removed, Error> {
    if user.deleted_at.is_some() {
        return Err(Error::Invalid("account is already deleted"));
    }
    if user.kind != ss_core::UserKind::User {
        return Err(Error::Invalid(
            "bots are not deleted; revoke the token with `bot revoke`",
        ));
    }
    let now = Timestamp::now();
    // Sessions reference profile devices, so they go before the membership.
    let sessions = db::sessions::delete_for_user(tx, user.id).await?;
    for statement in [
        // Cascades to profile_devices, profile_sync_copies and profile_stats_parts.
        "DELETE FROM profile_memberships WHERE user_id = ?",
        "DELETE FROM user_roles WHERE user_id = ?",
        "DELETE FROM channel_admins WHERE user_id = ?",
        "DELETE FROM room_invitations WHERE user_id = ?",
        "DELETE FROM read_states WHERE user_id = ?",
        "DELETE FROM message_nonces WHERE user_id = ?",
        "DELETE FROM topic_followers WHERE user_id = ?",
        "DELETE FROM message_followers WHERE user_id = ?",
    ] {
        sqlx::query(statement)
            .bind(user.id)
            .execute(&mut *tx)
            .await
            .map_err(db::Error::from)?;
    }
    crate::apps::change::forget_member(tx, user.id).await?;
    let invites = invites::revoke_by_creator(tx, user.id, now).await?;
    let gone = users::tombstone(tx, user.id, now).await?;
    // After the tombstone, which is what stops this account from counting.
    let groups = channels::delete_empty_groups_of(tx, user.id, now).await?;
    let details = serde_json::json!({ "username": user.username }).to_string();
    match actor {
        None => system_audit(tx, "user.delete", Some(user.id), &details).await?,
        Some(actor) => {
            audit(
                &mut *tx,
                actor,
                "user.delete",
                "user",
                Some(user.id),
                &details,
            )
            .await?;
        }
    }
    Ok(Removed {
        user: gone,
        sessions,
        invites,
        groups,
    })
}

/// Grants the seeded Admin role. The running process keeps its permission
/// snapshot until it restarts.
pub async fn grant_admin(pool: &db::Pool, username: &str) -> Result<bool, Error> {
    let mut guard = pool.write().await;
    let mut tx = guard.begin().await.map_err(db::Error::from)?;
    let user = users::get_by_username(&mut tx, username)
        .await?
        .ok_or(Error::NotFound("unknown user"))?;
    let held = db::roles::roles_for_user(&mut tx, user.id).await?;
    if held.iter().any(|role| role.id == db::ADMIN_ROLE_ID) {
        return Ok(false);
    }
    db::roles::assign(&mut tx, user.id, db::ADMIN_ROLE_ID).await?;
    system_audit(&mut tx, "role.grant-admin", Some(user.id), "{}").await?;
    tx.commit().await.map_err(db::Error::from)?;
    Ok(true)
}

async fn active_ban(perms: &PermissionService, user: Id) -> Result<bool, Error> {
    let mut conn = perms.pool().read().await?;
    let now = Timestamp::now();
    let bans = bans::list_for_user(&mut conn, user).await?;
    Ok(bans
        .iter()
        .any(|ban| ban.lifted_at.is_none() && ban.expires_at.is_none_or(|expires| expires > now)))
}

fn reason_text(text: &str) -> Result<Option<String>, Error> {
    if text.chars().count() > MAX_REASON {
        return Err(Error::Invalid("reason must be at most 500 characters"));
    }
    let trimmed = text.trim();
    if trimmed.is_empty() {
        Ok(None)
    } else {
        Ok(Some(trimmed.to_owned()))
    }
}

fn reason_json(reason: Option<&str>) -> String {
    serde_json::json!({ "reason": reason.unwrap_or("") }).to_string()
}

fn use_cap(max_uses: Option<u32>) -> Result<Option<i64>, Error> {
    match max_uses {
        Some(0) => Err(Error::Invalid("max uses must be at least 1")),
        Some(value) => Ok(Some(i64::from(value))),
        None => Ok(None),
    }
}

fn future_expiry(raw: Option<i64>, message: &'static str) -> Result<Option<Timestamp>, Error> {
    let Some(millis) = raw else {
        return Ok(None);
    };
    if millis <= Timestamp::now().as_millis() {
        return Err(Error::Invalid(message));
    }
    Ok(Some(Timestamp::from_millis(millis)))
}

fn required_id(bytes: &[u8], message: &'static str) -> Result<Id, Error> {
    id_from_bytes(bytes).map_err(|_| Error::Invalid(message))
}

fn notice(msg: server_envelope::Msg) -> v1::ServerEnvelope {
    v1::ServerEnvelope {
        request_id: 0,
        msg: Some(msg),
    }
}

fn empty() -> CommandReply {
    CommandReply {
        ack: ack::Result::Empty(v1::Empty {}),
        events: Vec::new(),
    }
}

fn replied(ack: ack::Result, event: server_envelope::Msg) -> CommandReply {
    CommandReply {
        ack,
        events: vec![event],
    }
}

fn wire_invite(invite: &db::Invite, code: Option<String>) -> v1::Invite {
    v1::Invite {
        id: id_to_bytes(invite.id),
        install_revision: code
            .as_ref()
            .and_then(|_| crate::install::release())
            .map(|r| r.revision.to_owned()),
        code: code.unwrap_or_default(),
        created_by: id_to_bytes(invite.created_by),
        max_uses: invite.max_uses.and_then(|value| u32::try_from(value).ok()),
        uses: u32::try_from(invite.uses).unwrap_or(u32::MAX),
        expires_at: invite.expires_at.map(Timestamp::as_millis),
        created_at: invite.created_at.as_millis(),
        revoked_at: invite.revoked_at.map(Timestamp::as_millis),
    }
}

async fn system_audit(
    conn: &mut sqlx::SqliteConnection,
    action: &str,
    target_id: Option<Id>,
    details: &str,
) -> Result<(), Error> {
    audit_log::insert(
        conn,
        NewAuditEntry {
            id: Id::generate(),
            actor_id: None,
            action: action.to_owned(),
            target_kind: "user".to_owned(),
            target_id,
            details: details.to_owned(),
        },
    )
    .await?;
    Ok(())
}

async fn audit(
    conn: &mut sqlx::SqliteConnection,
    actor: Id,
    action: &str,
    target_kind: &str,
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
