//! Shared domain primitives for Sideband.
//!
//! Ids, permissions, channel and user kinds, voice profiles, timestamps, and
//! custom emoji name rules with the built-in emoji catalog, and reaction emoji
//! validation live here.
//! Parsing failures are [`CoreError`]. This crate does not perform network
//! or storage I/O. The optional `sqlx` feature maps [`Id`] to a
//! 16-byte SQLite `BLOB` and decodes upload inventory rows.

#![deny(missing_docs)]

mod channel;
pub mod emoji;
pub mod emoji_refs;
mod error;
pub mod gifs;
mod id;
pub mod pairing;
mod permissions;
pub mod photo;
pub mod profile_devices;
pub mod reaction;
mod timestamp;
pub mod uploads;
mod user;
pub mod username;
mod voice;

pub use channel::ChannelKind;
pub use error::CoreError;
pub use id::Id;
pub use permissions::{PermissionOverride, Permissions};
pub use timestamp::Timestamp;
pub use user::UserKind;
pub use voice::{EncoderParams, OpusApplication, VoiceProfile};

/// Package name. Dependents reference this so the crate graph stays linked.
pub const NAME: &str = "ss-core";

#[cfg(test)]
mod tests {
    #[test]
    fn name_matches_package() {
        assert_eq!(crate::NAME, env!("CARGO_PKG_NAME"));
    }
}
