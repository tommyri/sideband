//! `UpdateProfile`.
//!
//! An empty display name keeps the current one. Changing it requires
//! `CHANGE_NICKNAME`. An empty avatar id clears the picture. A present id
//! must be a file this user uploaded.

use std::sync::Arc;

use sqlx::Connection;
use ss_core::{Id, Permissions};
use ss_proto::{
    v1::{self, ack, server_envelope},
    validate::{id_from_bytes, id_to_bytes},
};

use super::{CommandReply, Error};
use crate::{
    db::{self, EVERYONE_ROLE_ID, UserProfile, attachments, roles, users},
    perms::PermissionService,
    registry::ConnectionRegistry,
};

/// Display names longer than this are rejected.
const MAX_DISPLAY: usize = 64;

/// Profile commands for the authenticated control stream.
pub struct Profiles {
    perms: Arc<PermissionService>,
    registry: Arc<ConnectionRegistry>,
}

impl Profiles {
    pub(crate) fn new(perms: Arc<PermissionService>, registry: Arc<ConnectionRegistry>) -> Self {
        Self { perms, registry }
    }

    /// `Some` when `msg` is `UpdateProfile`.
    pub async fn dispatch(
        &self,
        actor: Id,
        msg: &v1::client_envelope::Msg,
    ) -> Option<Result<CommandReply, Error>> {
        let v1::client_envelope::Msg::UpdateProfile(command) = msg else {
            return None;
        };
        Some(self.update(actor, command).await)
    }

    async fn update(&self, actor: Id, command: &v1::UpdateProfile) -> Result<CommandReply, Error> {
        let mut writer = self.perms.pool().write().await;
        let mut conn = writer.begin().await.map_err(db::Error::from)?;
        let current = users::get(&mut conn, actor)
            .await?
            .ok_or(Error::NotFound("unknown user"))?;
        let display_name = chosen_name(&current.display_name, &command.display_name)?;
        if display_name != current.display_name {
            self.perms
                .check(actor, None, Permissions::CHANGE_NICKNAME)
                .map_err(|_| Error::Forbidden("missing change nickname"))?;
        }
        let avatar_attachment_id = match &command.avatar_attachment_id {
            None => current.avatar_attachment_id,
            Some(bytes) if bytes.is_empty() => None,
            Some(bytes) => {
                let id = id_from_bytes(bytes)
                    .map_err(|_| Error::Invalid("avatar id must be 16 bytes"))?;
                Some(owned_avatar(&mut conn, actor, id).await?)
            }
        };
        if command.avatar_attachment_id.is_some() {
            if command.avatar_revision <= 0 {
                return Err(Error::Invalid("missing photo revision"));
            }
            if !users::advance_photo(&mut conn, actor, command.avatar_revision).await? {
                return Err(Error::Conflict("a newer profile photo was saved"));
            }
        }
        let updated = users::set_profile(
            &mut conn,
            actor,
            UserProfile {
                display_name,
                avatar_attachment_id,
            },
        )
        .await?;
        let member = member(&mut conn, &updated, self.registry.presence(actor)).await?;
        conn.commit().await.map_err(db::Error::from)?;
        Ok(CommandReply {
            ack: ack::Result::User(wire_user(&updated)),
            events: vec![server_envelope::Msg::MemberUpdated(v1::MemberUpdated {
                member: Some(member),
            })],
        })
    }
}

/// Wire member for `user`: profile, role ids lowest first with `@everyone`,
/// and `presence`. `MemberUpdated` and `MemberJoined` carry it.
pub(crate) async fn member(
    conn: &mut sqlx::SqliteConnection,
    user: &db::User,
    presence: v1::Presence,
) -> Result<v1::Member, Error> {
    Ok(v1::Member {
        user: Some(wire_user(user)),
        roles: role_ids(conn, user.id).await?,
        presence: Some(presence),
    })
}

fn chosen_name(current: &str, requested: &str) -> Result<String, Error> {
    if requested.trim().is_empty() {
        return Ok(current.to_owned());
    }
    crate::text::name(requested, MAX_DISPLAY).map_err(|error| match error {
        crate::text::NameError::Length => Error::Invalid("display name is too long"),
        crate::text::NameError::Hidden => Error::Invalid("display name is not valid"),
    })
}

async fn owned_avatar(conn: &mut sqlx::SqliteConnection, actor: Id, id: Id) -> Result<Id, Error> {
    let file = attachments::get(conn, id)
        .await?
        .ok_or(Error::NotFound("unknown attachment"))?;
    if file.uploader_id != actor {
        return Err(Error::Forbidden("attachment belongs to someone else"));
    }
    if file.message_id.is_some() || !attachments::is_photo(conn, id).await? {
        return Err(Error::Invalid("use a dedicated profile photo"));
    }
    Ok(id)
}

async fn role_ids(conn: &mut sqlx::SqliteConnection, user: Id) -> Result<Vec<bytes::Bytes>, Error> {
    let mut assigned = roles::roles_for_user(conn, user).await?;
    if !assigned.iter().any(|role| role.id == EVERYONE_ROLE_ID)
        && let Some(everyone) = roles::get(conn, EVERYONE_ROLE_ID).await?
    {
        assigned.push(everyone);
    }
    assigned.sort_by_key(|role| (role.position, role.id));
    Ok(assigned
        .into_iter()
        .map(|role| id_to_bytes(role.id))
        .collect())
}

fn wire_user(user: &db::User) -> v1::User {
    let kind = match user.kind {
        ss_core::UserKind::Bot => v1::UserKind::Bot,
        _ => v1::UserKind::User,
    };
    v1::User {
        deleted: user.deleted_at.is_some(),
        id: id_to_bytes(user.id),
        username: user.username.clone(),
        display_name: user.display_name.clone(),
        avatar_attachment_id: user.avatar_attachment_id.map(id_to_bytes),
        kind: i32::from(kind),
    }
}
