//! Message reactions (#79): the limits and the wire form of reaction emoji.
//!
//! The rows live in `message_reactions` ([`crate::db::reactions`]); the
//! commands are in `handlers/reactions.rs`. The adjustable [`Limits`] live in
//! `server_settings` and are clamped, when read, to the operator's ceilings
//! from `config.toml` ([`crate::config::LimitsConfig::reaction_ceilings`]),
//! which may lower but never raise [`Limits::MAX_CEILINGS`].

use std::collections::HashMap;

use sqlx::SqliteConnection;
use ss_core::{Id, reaction::ReactionEmoji};
use ss_proto::v1::{self, reaction_emoji::Kind};

use crate::db::{self, reactions::Summary, settings};

/// `server_settings` key of the different-emoji-per-message limit.
pub const MAX_EMOJI_KEY: &str = "reaction_max_emoji";
/// `server_settings` key of the per-member-per-message limit.
pub const MAX_PER_MEMBER_KEY: &str = "reaction_max_per_member";
/// Largest `ListReactions` page.
pub const MAX_PAGE: usize = 100;

/// The adjustable reaction limits, or the operator's ceilings for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Most different emoji on one message.
    pub emoji_per_message: u32,
    /// Most emoji one member may add to one message.
    pub per_member: u32,
}

impl Limits {
    /// A fresh server's limits, the figures reported for Slack (#79).
    pub const DEFAULT: Self = Self {
        emoji_per_message: 50,
        per_member: 23,
    };

    /// The ceilings `config.toml` starts with, and the most it may set:
    /// they bound a message's reaction summary, so a history page stays
    /// within its byte budget and a search page within the client's cap
    /// with room to spare.
    pub const MAX_CEILINGS: Self = Self {
        emoji_per_message: 100,
        per_member: 50,
    };

    /// Each value moved into `1..=` its ceiling.
    #[must_use]
    pub fn clamped(self, ceilings: Self) -> Self {
        Self {
            emoji_per_message: self
                .emoji_per_message
                .clamp(1, ceilings.emoji_per_message.max(1)),
            per_member: self.per_member.clamp(1, ceilings.per_member.max(1)),
        }
    }

    /// The wire form.
    #[must_use]
    pub fn to_proto(self) -> v1::ReactionLimits {
        v1::ReactionLimits {
            emoji_per_message: self.emoji_per_message,
            per_member: self.per_member,
        }
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// The limits in force: the stored values, or the defaults where one is
/// missing or unreadable, clamped to `ceilings`.
pub async fn limits(conn: &mut SqliteConnection, ceilings: Limits) -> Result<Limits, db::Error> {
    let read = async |conn: &mut SqliteConnection, key: &str, default: u32| {
        Ok::<u32, db::Error>(
            settings::get(conn, key)
                .await?
                .and_then(|setting| setting.value.trim().parse().ok())
                .unwrap_or(default),
        )
    };
    let stored = Limits {
        emoji_per_message: read(conn, MAX_EMOJI_KEY, Limits::DEFAULT.emoji_per_message).await?,
        per_member: read(conn, MAX_PER_MEMBER_KEY, Limits::DEFAULT.per_member).await?,
    };
    Ok(stored.clamped(ceilings))
}

/// Stores the values a `SetReactionLimits` names. The caller checked each
/// against its ceiling.
pub async fn store_limits(
    conn: &mut SqliteConnection,
    command: &v1::SetReactionLimits,
) -> Result<(), db::Error> {
    if let Some(value) = command.emoji_per_message {
        settings::set(conn, MAX_EMOJI_KEY, &value.to_string()).await?;
    }
    if let Some(value) = command.per_member {
        settings::set(conn, MAX_PER_MEMBER_KEY, &value.to_string()).await?;
    }
    Ok(())
}

/// The wire form of a stored emoji, in the catalog's spelling.
#[must_use]
pub fn wire_emoji(emoji: &ReactionEmoji) -> v1::ReactionEmoji {
    let kind = match emoji {
        ReactionEmoji::Unicode(_) => Kind::Unicode(emoji.spelling().to_owned()),
        ReactionEmoji::Custom(name) => Kind::Custom(name.clone()),
    };
    v1::ReactionEmoji { kind: Some(kind) }
}

/// The wire form of stored emoji text. Text that is not a stored emoji
/// (it cannot be written) is sent as Unicode as it is.
#[must_use]
pub fn wire_stored(text: &str) -> v1::ReactionEmoji {
    ReactionEmoji::from_stored(text).map_or_else(
        || v1::ReactionEmoji {
            kind: Some(Kind::Unicode(text.to_owned())),
        },
        |emoji| wire_emoji(&emoji),
    )
}

/// Wire summaries of one message's reactions.
#[must_use]
pub fn wire_summaries(summaries: &[Summary]) -> Vec<v1::ReactionSummary> {
    summaries
        .iter()
        .map(|summary| v1::ReactionSummary {
            emoji: Some(wire_stored(&summary.emoji)),
            count: u32::try_from(summary.count).unwrap_or(u32::MAX),
            me: summary.me,
        })
        .collect()
}

/// Fills `reactions` on each message of a history page or search result, as
/// `viewer` sees them.
pub async fn attach(
    conn: &mut SqliteConnection,
    messages: &mut [v1::Message],
    viewer: Id,
) -> Result<(), db::Error> {
    let ids: Vec<Id> = messages
        .iter()
        .filter_map(|message| ss_proto::validate::id_from_bytes(&message.id).ok())
        .collect();
    let mut found = summaries(conn, &ids, viewer).await?;
    for message in messages {
        if let Ok(id) = ss_proto::validate::id_from_bytes(&message.id)
            && let Some(list) = found.remove(&id)
        {
            message.reactions = wire_summaries(&list);
        }
    }
    Ok(())
}

/// Per-message summaries for `viewer`.
pub async fn summaries(
    conn: &mut SqliteConnection,
    messages: &[Id],
    viewer: Id,
) -> Result<HashMap<Id, Vec<Summary>>, db::Error> {
    db::reactions::summaries(conn, messages, viewer).await
}

#[cfg(test)]
mod tests {
    use super::Limits;

    #[test]
    fn limits_clamp_into_one_to_the_ceiling() {
        let ceilings = Limits {
            emoji_per_message: 10,
            per_member: 3,
        };
        assert_eq!(Limits::DEFAULT.clamped(ceilings), ceilings);
        assert_eq!(
            Limits {
                emoji_per_message: 0,
                per_member: 0
            }
            .clamped(ceilings),
            Limits {
                emoji_per_message: 1,
                per_member: 1
            }
        );
        assert_eq!(
            Limits::DEFAULT.clamped(Limits::MAX_CEILINGS),
            Limits::DEFAULT
        );
    }
}
