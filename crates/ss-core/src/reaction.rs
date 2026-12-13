//! Reaction emoji: one Unicode emoji from the shared catalog, or the ID of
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
//! A custom reaction uses [`CustomKey`]. The fallback name is kept separately
//! for display when the image is unavailable.

use std::{collections::HashMap, sync::LazyLock};

use crate::emoji::CATALOG_JSON;

/// Custom reaction identity in SQLite, HTTP paths and desktop commands.
/// A legacy group never becomes a selectable upload, even if IDs coincide.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
pub struct CustomKey {
    /// Upload ID, or the durable ID allocated during migration.
    pub id: crate::Id,
    /// Only unresolved pre-v2 groups use this namespace.
    pub legacy: bool,
}

impl CustomKey {
    /// Parse a custom key without allowing a name to act as an ID.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        let (prefix, value) = key.split_once(':')?;
        if !matches!(prefix, "c" | "l") || value.len() != 26 {
            return None;
        }
        Some(Self {
            id: value.parse().ok()?,
            legacy: prefix == "l",
        })
    }
}

impl std::fmt::Display for CustomKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", if self.legacy { "l" } else { "c" }, self.id)
    }
}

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
}

/// A reaction's emoji, in its stored form.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ReactionEmoji {
    /// A Unicode emoji, by its [`key`].
    Unicode(String),
    /// A custom upload or a durable legacy group.
    Custom(CustomKey),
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

    /// The canonical database key for this reaction.
    #[must_use]
    pub fn stored(&self) -> String {
        match self {
            Self::Unicode(key) => key.clone(),
            Self::Custom(key) => key.to_string(),
        }
    }

    /// Reads [`Self::stored`] text back.
    #[must_use]
    pub fn from_stored(text: &str) -> Option<Self> {
        if let Some(key) = CustomKey::parse(text) {
            return Some(Self::Custom(key));
        }
        Self::unicode_stored(text).ok()
    }

    /// The catalog spelling of a Unicode reaction. For custom reactions
    /// the caller must use the independently stored display name.
    #[must_use]
    pub fn spelling(&self) -> Option<&str> {
        match self {
            Self::Unicode(key) => Some(catalog().spelling(key).unwrap_or(key)),
            Self::Custom(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Catalog, CustomKey, ReactionEmoji, ReactionError, catalog, key};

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
        assert_eq!(plain.spelling(), Some("\u{2764}\u{FE0F}"));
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
    fn custom_reactions_require_stable_namespaced_ids() {
        let id = crate::Id::generate();
        for legacy in [true, false] {
            let group = ReactionEmoji::Custom(CustomKey { id, legacy });
            assert_eq!(group.spelling(), None);
            assert_eq!(ReactionEmoji::from_stored(&group.stored()), Some(group));
        }
        for bad in [":partyparrot:", "c:partyparrot", "l:", "c:"] {
            assert_eq!(ReactionEmoji::from_stored(bad), None);
        }
        let heart = ReactionEmoji::unicode("❤️").unwrap();
        assert_eq!(ReactionEmoji::from_stored(&heart.stored()), Some(heart));
        assert_eq!(ReactionEmoji::from_stored(""), None);
    }

    #[test]
    fn a_stored_unicode_reaction_can_be_named_after_the_catalog_drops_it() {
        let gone = ReactionEmoji::unicode_stored("🦩\u{FE0F}").unwrap();
        assert_eq!(gone, ReactionEmoji::Unicode("🦩".into()));
        assert_eq!(gone.spelling(), Some("🦩"));
        for refused in ["", "\u{FE0F}", ":x:", "a b", "\n"] {
            assert_eq!(
                ReactionEmoji::unicode_stored(refused),
                Err(ReactionError::NotAnEmoji),
                "{refused:?}"
            );
        }
    }
}
