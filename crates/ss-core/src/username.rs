//! Username policy shared by registration and saved memberships.
//! Keep the desktop typing checks in onboarding/validation.ts in sync.
use std::{collections::HashSet, sync::LazyLock};

use icu_normalizer::ComposingNormalizerBorrowed;
use icu_properties::{
    CodePointMapData, CodePointSetData,
    props::{DefaultIgnorableCodePoint, GeneralCategory, GeneralCategoryGroup as Group},
};
use unicode_segmentation::UnicodeSegmentation;

/// Bound pathological combining sequences while allowing 32 of the longest emoji.
pub const MAX_BYTES: usize = 32 * 35;

// Exact sequences only. Joiners, selectors and tag characters are never
// stripped before validation or allowed between arbitrary letters.
static EMOJI: LazyLock<HashSet<&str>> =
    LazyLock::new(|| include_str!("../data/username-emoji.txt").lines().collect());

fn word_cluster(cluster: &str) -> bool {
    let categories = CodePointMapData::<GeneralCategory>::new();
    let hidden = CodePointSetData::new::<DefaultIgnorableCodePoint>();
    cluster.chars().enumerate().all(|(i, ch)| {
        let category = categories.get(ch);
        !hidden.contains(ch)
            && (Group::Letter.contains(category)
                || Group::Number.contains(category)
                || (i > 0
                    && matches!(
                        category,
                        GeneralCategory::NonspacingMark | GeneralCategory::SpacingMark
                    )))
    })
}

/// Return the case-preserving NFC spelling of a valid username.
#[must_use]
pub fn normalize(raw: &str) -> Option<String> {
    let name = ComposingNormalizerBorrowed::new_nfc().normalize(raw);
    if name.len() > MAX_BYTES {
        return None;
    }
    let mut count = 0;
    for cluster in name.graphemes(true) {
        count += 1;
        if count > 32
            || !(matches!(cluster, "_" | ".") || word_cluster(cluster) || EMOJI.contains(cluster))
        {
            return None;
        }
    }
    (count >= 3).then(|| name.into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_emoji_counts_once() {
        for emoji in EMOJI.iter() {
            let name = emoji.repeat(32);
            assert_eq!(
                normalize(&name).as_deref(),
                Some(name.as_str()),
                "{emoji:?}"
            );
        }
    }

    #[test]
    fn username_examples_match_desktop() {
        let examples: serde_json::Value =
            serde_json::from_str(include_str!("../data/username-tests.json")).unwrap();
        for key in ["valid", "invalid"] {
            for name in examples[key].as_array().unwrap() {
                let name = name.as_str().unwrap();
                assert_eq!(normalize(name).is_some(), key == "valid", "{name:?}");
            }
        }
        assert_eq!(normalize("A\u{30a}se").as_deref(), Some("Åse"));
        assert!(normalize(&format!("abc{}", "\u{301}".repeat(MAX_BYTES))).is_none());
    }
}
