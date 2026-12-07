//! Custom emoji names and the built-in emoji catalog.
//!
//! A message names a custom emoji as `:name:`. [`normalize_name`] is the rule
//! the server enforces and clients render by: 2 to 32 characters of
//! `a-z 0-9 _ + -` after lowercasing ASCII letters, starting and ending with
//! a letter or digit, with at least one letter, and not a JavaScript object
//! property name ([`RESERVED_NAMES`]). The edges and the letter keep
//! `12:30:45` and Markdown emphasis such as `_ab_` from reading as emoji.
//!
//! [`CATALOG_JSON`] is the built-in catalog the desktop app also reads
//! (`data/emoji-catalog.json`). A custom emoji may not take a built-in name.

/// Shortest custom emoji name, in characters.
pub const MIN_NAME: usize = 2;
/// Longest custom emoji name, in characters.
pub const MAX_NAME: usize = 32;

/// JavaScript `Object.prototype` property names, lowercased. A name that a
/// client might look up in a plain object is refused, so no client can
/// resolve `:constructor:` to something that is not an emoji. Names that
/// start or end with `_` are refused by the shape rule anyway; they are
/// listed so the list stays complete.
pub const RESERVED_NAMES: &[&str] = &[
    "__definegetter__",
    "__definesetter__",
    "__lookupgetter__",
    "__lookupsetter__",
    "__proto__",
    "constructor",
    "hasownproperty",
    "isprototypeof",
    "propertyisenumerable",
    "tolocalestring",
    "tostring",
    "valueof",
];

/// The built-in emoji catalog shared with the desktop app: a JSON object
/// whose `emoji` array lists `{ "name", "emoji" }` entries in suggestion
/// order.
pub const CATALOG_JSON: &str = include_str!("../data/emoji-catalog.json");

/// Why [`normalize_name`] refused a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NameError {
    /// Fewer than [`MIN_NAME`] or more than [`MAX_NAME`] characters.
    #[error("name must be 2 to 32 characters")]
    Length,
    /// A character outside `a-z 0-9 _ + -`, an edge that is not a letter or
    /// digit, or no letter at all.
    #[error(
        "name may use only a-z, 0-9, _, + and -, must start and end with a letter or digit, and must contain a letter"
    )]
    Shape,
    /// One of [`RESERVED_NAMES`].
    #[error("name is reserved")]
    Reserved,
}

/// The stored, lowercase form of a custom emoji name, or why it is refused.
///
/// Only ASCII letters are lowercased; any other character outside the
/// allowed set is refused rather than folded.
pub fn normalize_name(raw: &str) -> Result<String, NameError> {
    let count = raw.chars().count();
    if !(MIN_NAME..=MAX_NAME).contains(&count) {
        return Err(NameError::Length);
    }
    let name = raw.to_ascii_lowercase();
    let bytes = name.as_bytes();
    let allowed = bytes
        .iter()
        .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'+' | b'-'));
    let edges = [bytes.first(), bytes.last()]
        .into_iter()
        .all(|edge| edge.is_some_and(u8::is_ascii_alphanumeric));
    let letter = bytes.iter().any(u8::is_ascii_lowercase);
    if !(allowed && edges && letter) {
        return Err(NameError::Shape);
    }
    if RESERVED_NAMES.contains(&name.as_str()) {
        return Err(NameError::Reserved);
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::{CATALOG_JSON, NameError, RESERVED_NAMES, normalize_name};

    #[test]
    fn names_follow_the_shape_rule() {
        for (raw, stored) in [
            ("ok", "ok"),
            ("PartyParrot", "partyparrot"),
            ("party_parrot", "party_parrot"),
            ("a+1", "a+1"),
            ("thumbs-up-2", "thumbs-up-2"),
            ("2fast", "2fast"),
            ("x1", "x1"),
            (&"a".repeat(32), &"a".repeat(32)),
        ] {
            assert_eq!(normalize_name(raw).as_deref(), Ok(stored), "{raw}");
        }
        for (raw, error) in [
            ("a", NameError::Length),
            ("", NameError::Length),
            (&"a".repeat(33) as &str, NameError::Length),
            ("12", NameError::Shape),
            ("123456", NameError::Shape),
            ("_ab_", NameError::Shape),
            ("_ab", NameError::Shape),
            ("ab_", NameError::Shape),
            ("+ab", NameError::Shape),
            ("ab-", NameError::Shape),
            ("a b", NameError::Shape),
            ("a:b", NameError::Shape),
            ("a.b", NameError::Shape),
            ("ébc", NameError::Shape),
            ("ab\u{0}", NameError::Shape),
            ("constructor", NameError::Reserved),
            ("ToString", NameError::Reserved),
            ("valueOf", NameError::Reserved),
            ("__proto__", NameError::Shape),
        ] {
            assert_eq!(normalize_name(raw), Err(error), "{raw:?}");
        }
    }

    #[test]
    fn every_reserved_name_is_lowercase() {
        for name in RESERVED_NAMES {
            assert_eq!(*name, name.to_ascii_lowercase());
        }
    }

    #[test]
    fn the_catalog_lists_unique_names_with_an_emoji_each() {
        let catalog: serde_json::Value = serde_json::from_str(CATALOG_JSON).unwrap();
        let entries = catalog["emoji"].as_array().unwrap();
        assert_eq!(entries.len(), 31, "#99 grows the catalog, not T-120");
        let mut seen = std::collections::HashSet::new();
        for entry in entries {
            let name = entry["name"].as_str().unwrap();
            assert!(!entry["emoji"].as_str().unwrap().is_empty(), "{name}");
            assert_eq!(name, name.to_ascii_lowercase(), "{name}");
            assert!(seen.insert(name), "{name} is listed twice");
        }
        assert!(seen.contains("smile") && seen.contains("+1"));
    }
}
