//! `SetTopicFollowed` and `ListFollowedTopics`, and a new post's topic.
//!
//! What a member follows is theirs alone. `TopicFollowChanged` goes to their
//! own connections, and a post tells each session only about its own member.

use std::sync::Arc;

use ss_core::{Id, Permissions};
use ss_proto::{
    v1::{self, ack, server_envelope},
    validate::{id_from_bytes, id_to_bytes},
};

use super::{CommandReply, Error};
use crate::{
    db::{self, messages, topics},
    perms::PermissionService,
    posts,
};

/// Commands about the topics a member follows.
pub(crate) struct Topics {
    perms: Arc<PermissionService>,
}

impl Topics {
    pub(crate) fn new(perms: Arc<PermissionService>) -> Self {
        Self { perms }
    }

    /// Dispatches the two commands. Other messages return `None`.
    pub(crate) async fn dispatch(
        &self,
        actor: Id,
        msg: &v1::client_envelope::Msg,
    ) -> Option<Result<CommandReply, Error>> {
        match msg {
            v1::client_envelope::Msg::SetTopicFollowed(command) => {
                Some(self.set(actor, command).await)
            }
            v1::client_envelope::Msg::ListFollowedTopics(_) => Some(self.list(actor).await),
            _ => None,
        }
    }

    async fn set(&self, actor: Id, command: &v1::SetTopicFollowed) -> Result<CommandReply, Error> {
        let topic = id_from_bytes(&command.topic_id)
            .map_err(|_| Error::Invalid("topic id must be 16 bytes"))?;
        if self.perms.is_bot(actor) {
            return Err(Error::Forbidden("bots can't follow topics"));
        }
        let mut conn = self.perms.pool().write().await;
        if command.followed {
            let unknown = Error::NotFound("unknown topic");
            let Some((_, channel)) = topics::get(&mut conn, topic).await? else {
                return Err(unknown);
            };
            self.perms
                .check(actor, Some(channel), Permissions::VIEW_CHANNEL)
                .map_err(|_| unknown)?;
            if !topics::follow(&mut conn, actor, topic).await? {
                return Err(Error::Conflict("you can follow at most 500 topics"));
            }
        } else {
            // Also for a channel the member can't see any more.
            topics::unfollow(&mut conn, actor, topic).await?;
        }
        Ok(CommandReply {
            ack: ack::Result::Empty(v1::Empty {}),
            events: vec![server_envelope::Msg::TopicFollowChanged(
                v1::TopicFollowChanged {
                    topic_id: id_to_bytes(topic),
                    followed: command.followed,
                },
            )],
        })
    }

    async fn list(&self, actor: Id) -> Result<CommandReply, Error> {
        let followed = {
            let mut conn = self.perms.pool().read().await?;
            topics::followed(&mut conn, actor).await?
        };
        // A topic's name says something about a channel, so losing the
        // channel hides it. It comes back with the channel.
        let topics = followed
            .into_iter()
            .filter(|topic| {
                self.perms
                    .check(actor, Some(topic.channel_id), Permissions::VIEW_CHANNEL)
                    .is_ok()
            })
            .map(|topic| v1::FollowedTopic {
                topic: Some(v1::Topic {
                    id: id_to_bytes(topic.id),
                    name: topic.name,
                }),
                channel_id: id_to_bytes(topic.channel_id),
                sender: topic.sender,
            })
            .collect();
        Ok(CommandReply {
            ack: ack::Result::FollowedTopics(v1::FollowedTopics { topics }),
            events: Vec::new(),
        })
    }
}

/// Gives a new message its topic, in the transaction that stores it, and
/// returns the members it alerts. A test alerts nobody.
pub(super) async fn attach(
    conn: &mut sqlx::SqliteConnection,
    perms: &PermissionService,
    message: &mut db::Message,
    sender: Id,
    topic: &posts::Topic,
) -> Result<Vec<Id>, db::Error> {
    let channel = message.channel_id;
    let id = topics::named(conn, channel, sender, &topic.key, &topic.name).await?;
    let mut followers = if message.test {
        Vec::new()
    } else {
        topics::followers(conn, id).await?
    };
    followers.retain(|user| {
        perms
            .check(*user, Some(channel), Permissions::VIEW_CHANNEL)
            .is_ok()
    });
    messages::set_topic(conn, message, id, &followers).await?;
    Ok(followers)
}
