//! HTTPS routes that do not fit a single control frame.
//!
//! An app's file goes through [`apps`]. History pagination is [`messages`]. The bot API is [`bots`]. The audit log is [`audit`]. Uploads and
//! downloads are [`attachments`]. Incoming posts are [`webhooks`]. The public
//! description is [`info`]. Health and metrics are [`internal`]. `run` binds
//! the listeners; tests call routers directly. The sign-in check and errors of
//! the routes for members are [`member`].

pub(crate) mod apps;
pub mod attachments;
pub mod audit;
pub mod bots;
pub mod emoji;
pub(crate) mod gifs;
pub mod hardening;
pub mod info;
pub mod internal;
pub mod invites;
pub(crate) mod join;
pub(crate) mod member;
pub mod messages;
pub mod moderation_admin;
mod pairing;
pub mod pins;
pub mod profile_devices;
pub mod profile_sync;
pub mod role_admin;
pub mod search;
pub mod server_settings;
pub mod text_stats;
pub mod webhook_admin;
pub mod webhooks;
