//! Control-stream command handlers.
//!
//! [`roles`] answers role and override commands. [`presence`] answers
//! `SetPresence`. [`profile`] answers `UpdateProfile`. [`dm`] answers
//! direct messages. [`bots`] answers bot account commands. `emoji` answers
//! the custom emoji list, removal and limits. `reactions` answers message
//! reactions and their limits, and publishes its own events. `topics` answers
//! what a member follows, [`pins`] pins and unpins messages, `apps` what an app keeps, and `waiting` sends webhook posts that waited as a
//! group. The connection sends
//! the ack, then the event, and publishes the event for other sessions.
//! Changes to voice seats and presence publish themselves instead
//! ([`crate::events`]).

mod apps;
pub mod bots;
mod channels;
mod dm;
pub(crate) mod emoji;
pub(crate) mod messages;
mod moderation;
pub mod pins;
mod presence;
mod profile;
pub(crate) mod reactions;
mod roles;
mod topics;
mod waiting;
mod webhooks;

pub(crate) use apps::{Apps, Refusal};
pub(crate) use bots::Bots;
pub use channels::Channels;
pub(crate) use dm::DirectMessages;
pub use emoji::EmojiCommands;
pub use messages::Messages;
pub(crate) use moderation::Moderation;
pub use moderation::{DeletedAccount, ban_account, delete_account, grant_admin, unban_account};
pub use pins::Pins;
pub use presence::Presence;
pub(crate) use profile::{Profiles, member};
pub use reactions::Reactions;
pub use roles::{CommandReply, Error, Roles};
pub(crate) use topics::Topics;
pub use webhooks::Webhooks;
pub(crate) use webhooks::{Accepted, PostError};
