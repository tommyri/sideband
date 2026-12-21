//! Public GIF references. Neither clients nor stored messages need provider URLs.
use serde::{Deserialize, Serialize};

/// A single search result, suitable for a local draft.
#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Gif {
    /// Opaque Gifbox post ID.
    pub id: String,
    /// Text alternative supplied by the provider.
    pub title: String,
}

/// Size bound for a visible search thumbnail or a chat video.
pub const fn max_bytes(small: bool) -> usize {
    (if small { 2 } else { 5 }) * 1024 * 1024
}

/// Only accept one post identifier, never a URL, list, or query fragment.
pub fn valid_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}
