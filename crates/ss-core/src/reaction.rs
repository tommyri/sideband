//! Reaction emoji: one Unicode emoji from the shared catalog, or the name of
//! a server's custom emoji.
//!
//! A Unicode reaction is valid when it is exactly one entry of
//! [`crate::emoji::CATALOG_JSON`]: an entry's `emoji` sequence or one of its
//! `skins` (complete sequences for the skin-tone variants). Other fields of
//! an entry are ignored. Strings of several emoji, text, and sequences the
//! catalog does not list are refused.
//!
//! Variation selector 16 (U+FE0F, emoji presentation) is optional in how
//! people and keyboards type many emoji: `❤` and `❤️` are the same heart.
//! Sequences are therefore compared with every U+FE0F removed, on both the
//! typed and the catalog side; that form is the reaction's [`key`], which
//! the server stores, so the same emoji typed two ways is one reaction and a
//! catalog regenerated with or without the selectors still matches what is
//! stored. Clients are sent the catalog's own spelling
//! ([`ReactionEmoji::spelling`]). U+FE0E (text presentation) is not removed:
//! a sequence that asks for text presentation is not an emoji reaction.
//!
//! A custom reaction carries the emoji's name under the
//! [`crate::emoji::normalize_name`] rule, lowercase and without colons. It is
//! stored as `:name:`, as message text names it, so the reaction outlives
//! the emoji and shows as `:name:` text after the emoji is removed.

use std::{collections::HashMap, sync::LazyLock};

use crate::emoji::{CATALOG_JSON, NameError, normalize_name};

/// U+FE0F, the emoji presentation selector, removed when comparing.
pub const EMOJI_PRESENTATION: char = '\u{FE0F}';

/// Longest Unicode reaction accepted, in UTF-8 bytes. The longest standard
/// sequences (kiss and couple sequences with two skin tones) are about 35.
pub const MAX_UNICODE_BYTES: usize = 64;

/// The comparison key of a Unicode sequence: the sequence with every U+FE0F
/// removed.
#[must_use]
pub fn key(sequence: &str) -> String {
    sequence
        .chars()
        .filter(|c| *c != EMOJI_PRESENTATION)
        .collect()
}

/// The Unicode sequences a reaction may use, by [`key`].
#[derive(Debug, Default, Clone)]
pub struct Catalog {
    /// Key to the catalog's spelling. The first entry with a key wins.
    by_key: HashMap<String, String>,
}

impl Catalog {
    /// Reads a catalog in the shape of [`CATALOG_JSON`]: a top-level
    /// `emoji` array whose entries have an `emoji` sequence and may have a
    /// `skins` array of complete sequences. Every other field is ignored.
    pub fn parse(json: &str) -> Result<Self, serde_json::Error> {
        #[derive(serde::Deserialize)]
        struct File {
            emoji: Vec<Entry>,
        }
        #[derive(serde::Deserialize)]
        struct Entry {
            #[serde(default)]
            emoji: Option<String>,
            #[serde(default)]
            skins: Vec<String>,
        }
        let file: File = serde_json::from_str(json)?;
        let mut by_key = HashMap::new();
        for entry in file.emoji {
            for sequence in entry.emoji.into_iter().chain(entry.skins) {
                let key = key(&sequence);
                if key.is_empty() || key.len() > MAX_UNICODE_BYTES {
                    continue;
                }
                by_key.entry(key).or_insert(sequence);
            }
        }
        Ok(Self { by_key })
    }

    /// The catalog's spelling of `sequence`, compared without U+FE0F, or
    /// `None` when it lists no such emoji.
    #[must_use]
    pub fn spelling(&self, sequence: &str) -> Option<&str> {
        self.by_key.get(&key(sequence)).map(String::as_str)
    }

    /// Whether `sequence` is one emoji of this catalog.
    #[must_use]
    pub fn contains(&self, sequence: &str) -> bool {
        self.spelling(sequence).is_some()
    }

    /// How many distinct sequences the catalog lists.
    #[must_use]
    pub fn len(&self) -> usize {
        self.by_key.len()
    }

    /// Whether the catalog lists no sequence.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_key.is_empty()
    }
}

static SHARED: LazyLock<Catalog> = LazyLock::new(|| {
    // `emoji.rs` tests the file; a broken one accepts no Unicode reaction
    // rather than taking a process down.
    Catalog::parse(CATALOG_JSON).unwrap_or_default()
});

/// The shared catalog, parsed once.
#[must_use]
pub fn catalog() -> &'static Catalog {
    &SHARED
}

/// Why a reaction emoji was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ReactionError {
    /// Not exactly one emoji of the catalog: text, several emoji, an empty
    /// string or a sequence the catalog does not list.
    #[error("a reaction must be a single emoji")]
    NotAnEmoji,
    /// The custom emoji name does not follow the name rule.
    #[error(transparent)]
    Name(#[from] NameError),
}

/// A reaction's emoji, in its stored form.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ReactionEmoji {
    /// A Unicode emoji, by its [`key`].
    Unicode(String),
    /// A custom emoji, by its lowercase name.
    Custom(String),
}

impl ReactionEmoji {
    /// A Unicode reaction that must be one emoji of the shared catalog.
    pub fn unicode(sequence: &str) -> Result<Self, ReactionError> {
        Self::unicode_in(catalog(), sequence)
    }

    /// A Unicode reaction that must be one emoji of `catalog`.
    pub fn unicode_in(catalog: &Catalog, sequence: &str) -> Result<Self, ReactionError> {
        if sequence.len() > MAX_UNICODE_BYTES || !catalog.contains(sequence) {
            return Err(ReactionError::NotAnEmoji);
        }
        Ok(Self::Unicode(key(sequence)))
    }

    /// A Unicode reaction named only to find one already stored (to remove
    /// it or list who added it): any short sequence without `:` or
    /// whitespace, whether or not the catalog still lists it.
    pub fn unicode_stored(sequence: &str) -> Result<Self, ReactionError> {
        let key = key(sequence);
        if key.is_empty()
            || key.len() > MAX_UNICODE_BYTES
            || key
                .chars()
                .any(|c| c == ':' || c.is_whitespace() || c.is_control())
        {
            return Err(ReactionError::NotAnEmoji);
        }
        Ok(Self::Unicode(key))
    }

    /// A custom reaction under the custom emoji name rule. Whether the
    /// server has such an emoji is the caller's check.
    pub fn custom(name: &str) -> Result<Self, ReactionError> {
        Ok(Self::Custom(normalize_name(name)?))
    }

    /// The stored text: the Unicode [`key`], or `:name:`.
    #[must_use]
    pub fn stored(&self) -> String {
        match self {
            Self::Unicode(key) => key.clone(),
            Self::Custom(name) => format!(":{name}:"),
        }
    }

    /// Reads [`Self::stored`] text back.
    #[must_use]
    pub fn from_stored(text: &str) -> Option<Self> {
        if let Some(name) = text
            .strip_prefix(':')
            .and_then(|rest| rest.strip_suffix(':'))
        {
            return (!name.is_empty()).then(|| Self::Custom(name.to_owned()));
        }
        (!text.is_empty()).then(|| Self::Unicode(text.to_owned()))
    }

    /// What clients are sent: the shared catalog's spelling of a Unicode
    /// emoji (its key when the catalog no longer lists it), or the custom
    /// emoji's name.
    #[must_use]
    pub fn spelling(&self) -> &str {
        match self {
            Self::Unicode(key) => catalog().spelling(key).unwrap_or(key),
            Self::Custom(name) => name,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Catalog, ReactionEmoji, ReactionError, catalog, key};
    use crate::emoji::NameError;

    /// A catalog with skin tones and an entry spelled without U+FE0F.
    const FIXTURE: &str = r#"{
        "source": "test",
        "emoji": [
            { "name": "wave", "emoji": "👋", "keywords": ["hello"],
              "skins": ["👋🏻", "👋🏼", "👋🏽", "👋🏾", "👋🏿"] },
            { "name": "thumbsup", "emoji": "👍", "skins": ["👍🏽"] },
            { "name": "+1", "emoji": "👍" },
            { "name": "heart", "emoji": "❤" },
            { "name": "rainbow_flag", "emoji": "🏳️‍🌈", "category": "flags" },
            { "name": "no_emoji_field" }
        ]
    }"#;

    #[test]
    fn todays_catalog_entries_are_single_emoji_reactions() {
        for sequence in ["👍", "😄", "🎉", "✅", "☕", "⚠️", "❤️"] {
            assert_eq!(
                ReactionEmoji::unicode(sequence),
                Ok(ReactionEmoji::Unicode(key(sequence))),
                "{sequence}"
            );
        }
        // `thumbsup` and `+1` are one sequence: one reaction.
        assert!(catalog().len() >= 29, "{}", catalog().len());
    }

    #[test]
    fn text_several_emoji_and_unknown_sequences_are_refused() {
        for sequence in [
            "",
            "a",
            "ok",
            ":smile:",
            "👍👍",
            "👍 ",
            " 👍",
            "😄🎉",
            "👍x",
            "\u{FE0F}",
            "❤\u{FE0E}",
            // A lone skin-tone modifier is a component, not an emoji.
            "\u{1F3FD}",
        ] {
            assert_eq!(
                ReactionEmoji::unicode(sequence),
                Err(ReactionError::NotAnEmoji),
                "{sequence:?}"
            );
        }
        assert_eq!(
            ReactionEmoji::unicode(&"👍".repeat(40)),
            Err(ReactionError::NotAnEmoji)
        );
    }

    #[test]
    fn the_emoji_presentation_selector_is_optional_on_both_sides() {
        // The shared catalog spells the heart with U+FE0F.
        let plain = ReactionEmoji::unicode("\u{2764}").unwrap();
        let selected = ReactionEmoji::unicode("\u{2764}\u{FE0F}").unwrap();
        assert_eq!(plain, selected);
        assert_eq!(plain.stored(), "\u{2764}");
        assert_eq!(plain.spelling(), "\u{2764}\u{FE0F}");
        // The fixture spells it without; typed with one it still matches.
        let fixture = Catalog::parse(FIXTURE).unwrap();
        assert_eq!(fixture.spelling("\u{2764}\u{FE0F}"), Some("\u{2764}"));
        assert_eq!(
            ReactionEmoji::unicode_in(&fixture, "\u{2764}\u{FE0F}"),
            Ok(ReactionEmoji::Unicode("\u{2764}".into()))
        );
        // A selector inside a ZWJ sequence is optional too.
        let flag = ReactionEmoji::unicode_in(&fixture, "🏳‍🌈").unwrap();
        assert_eq!(flag, ReactionEmoji::unicode_in(&fixture, "🏳️‍🌈").unwrap());
    }

    #[test]
    fn skin_tone_variants_come_from_the_skins_array() {
        let fixture = Catalog::parse(FIXTURE).unwrap();
        for sequence in ["👋", "👋🏻", "👋🏿", "👍🏽"] {
            assert!(
                ReactionEmoji::unicode_in(&fixture, sequence).is_ok(),
                "{sequence}"
            );
        }
        // A skin tone the entry does not list, or a bare modifier, is not one.
        for sequence in ["👍🏻", "🏻", "👋🏻👋🏼"] {
            assert_eq!(
                ReactionEmoji::unicode_in(&fixture, sequence),
                Err(ReactionError::NotAnEmoji),
                "{sequence}"
            );
        }
        // Each skin tone is its own reaction.
        assert_ne!(
            ReactionEmoji::unicode_in(&fixture, "👋🏻").unwrap(),
            ReactionEmoji::unicode_in(&fixture, "👋").unwrap()
        );
        // Aliases and entries without a sequence add nothing.
        assert_eq!(fixture.len(), 10);
    }

    #[test]
    fn custom_reactions_follow_the_name_rule_and_store_as_colon_names() {
        let party = ReactionEmoji::custom("PartyParrot").unwrap();
        assert_eq!(party, ReactionEmoji::Custom("partyparrot".into()));
        assert_eq!(party.stored(), ":partyparrot:");
        assert_eq!(party.spelling(), "partyparrot");
        assert_eq!(
            ReactionEmoji::from_stored(":partyparrot:"),
            Some(party.clone())
        );
        assert_eq!(
            ReactionEmoji::custom(":partyparrot:"),
            Err(ReactionError::Name(NameError::Shape))
        );
        assert_eq!(
            ReactionEmoji::custom("a"),
            Err(ReactionError::Name(NameError::Length))
        );
        let heart = ReactionEmoji::unicode("❤️").unwrap();
        assert_eq!(ReactionEmoji::from_stored(&heart.stored()), Some(heart));
        assert_eq!(ReactionEmoji::from_stored(""), None);
    }

    #[test]
    fn a_stored_unicode_reaction_can_be_named_after_the_catalog_drops_it() {
        let gone = ReactionEmoji::unicode_stored("🦩\u{FE0F}").unwrap();
        assert_eq!(gone, ReactionEmoji::Unicode("🦩".into()));
        assert_eq!(gone.spelling(), "🦩");
        for refused in ["", "\u{FE0F}", ":x:", "a b", "\n"] {
            assert_eq!(
                ReactionEmoji::unicode_stored(refused),
                Err(ReactionError::NotAnEmoji),
                "{refused:?}"
            );
        }
    }
}
