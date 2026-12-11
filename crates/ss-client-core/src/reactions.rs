//! Reactions (#79): the `ServerInfo.features` entry and how a host names a
//! reaction's emoji. The commands are [`crate::Client::add_reaction`],
//! [`crate::Client::remove_reaction`], [`crate::Client::list_reactions`],
//! [`crate::Client::get_reaction_limits`] and
//! [`crate::Client::set_reaction_limits`]; `ReactionAdded` and
//! `ReactionRemoved` update the message cache and report
//! [`crate::ClientEvent::MessagesChanged`].
use ss_proto::v1::{self, reaction_emoji::Kind};

/// `ServerInfo.features` entry of a server with reactions.
pub const FEATURE: &str = "reactions";

/// The emoji a host names as a message holds it: `:name:` for a custom
/// emoji (lowercased, as the server stores it), anything else as Unicode.
/// The server validates both.
#[must_use]
pub fn emoji(text: &str) -> v1::ReactionEmoji {
    let custom = text
        .strip_prefix(':')
        .and_then(|rest| rest.strip_suffix(':'))
        .filter(|name| !name.is_empty() && !name.contains(':'));
    v1::ReactionEmoji {
        kind: Some(match custom {
            Some(name) => Kind::Custom(name.to_ascii_lowercase()),
            None => Kind::Unicode(text.to_owned()),
        }),
    }
}

/// The text of a reaction's emoji as a message would hold it: the Unicode
/// sequence, or `:name:`. `None` for an emoji without a kind.
#[must_use]
pub fn text(emoji: &v1::ReactionEmoji) -> Option<String> {
    match emoji.kind.as_ref()? {
        Kind::Unicode(sequence) => Some(sequence.clone()),
        Kind::Custom(name) => Some(format!(":{name}:")),
    }
}

/// One key per reaction as the server counts it: Unicode without U+FE0F,
/// custom names lowercased and in colons, so `❤` and `❤️` are one key.
#[must_use]
pub fn key(emoji: &v1::ReactionEmoji) -> Option<String> {
    match emoji.kind.as_ref()? {
        Kind::Unicode(sequence) => Some(ss_core::reaction::key(sequence)),
        Kind::Custom(name) => Some(format!(":{}:", name.to_ascii_lowercase())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_names_custom_and_unicode_emoji_as_messages_hold_them() {
        assert_eq!(
            emoji(":Tape_Loop:").kind,
            Some(Kind::Custom("tape_loop".into()))
        );
        assert_eq!(emoji("👍🏽").kind, Some(Kind::Unicode("👍🏽".into())));
        // Not a `:name:`: left to the server to refuse as Unicode.
        for odd in ["::", ":", ":a:b:", "a:"] {
            assert_eq!(emoji(odd).kind, Some(Kind::Unicode(odd.into())), "{odd}");
        }
        assert_eq!(text(&emoji(":lgtm:")).as_deref(), Some(":lgtm:"));
        assert_eq!(text(&emoji("🔥")).as_deref(), Some("🔥"));
        assert_eq!(text(&v1::ReactionEmoji { kind: None }), None);
    }

    #[test]
    fn keys_ignore_the_presentation_selector_and_name_case() {
        assert_eq!(key(&emoji("❤️")), key(&emoji("❤")));
        assert_ne!(key(&emoji("❤️")), key(&emoji(":heart:")));
        let shouting = v1::ReactionEmoji {
            kind: Some(Kind::Custom("LGTM".into())),
        };
        assert_eq!(key(&shouting).as_deref(), Some(":lgtm:"));
        assert_eq!(key(&v1::ReactionEmoji { kind: None }), None);
    }
}
