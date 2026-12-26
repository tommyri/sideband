//! Limits for profile photos, shared by the desktop app and the server.

/// Longest side of a square profile photo, in pixels.
pub const MAX_SIDE: u32 = 512;
/// Largest JPEG a client keeps and uploads. Base64 makes it a third larger, and
/// that must leave room for the memberships in a 512 KiB synced profile copy.
pub const MAX_UPLOAD: usize = 144 * 1024;
/// Largest JPEG the server stores after encoding an upload again.
pub const MAX_STORED: usize = 256 * 1024;
