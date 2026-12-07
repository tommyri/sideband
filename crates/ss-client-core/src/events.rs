//! Notifications describe changes already applied to the state store.

use ss_core::Id;
use ss_proto::v1;
use std::time::Duration;

use crate::voice::{VoiceDeviceState, VoiceStats};

/// Lifecycle of one server connection.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ConnectionState {
    /// No live connection; an explicit connect is needed.
    #[default]
    Disconnected,
    /// The initial TLS/authentication exchange is running.
    Connecting,
    /// Authenticated, with a complete snapshot applied.
    Connected,
    /// Waiting before the next session-resume attempt.
    Reconnecting {
        /// Consecutive failed attempts, starting at one.
        attempt: u32,
        /// Delay before trying again.
        delay: Duration,
    },
    /// Resume authenticated and installed a fresh snapshot. Message sends are accepted
    /// with their nonce while voice membership and pending acknowledgements settle.
    Restoring,
    /// Authentication, certificate approval, or a protocol failure needs the host.
    Failed(String),
}

/// Subscribe before reading the state snapshot. On broadcast lag, read the
/// snapshot again: notifications are invalidations, not the source of truth.
#[derive(Debug, Clone)]
pub enum ClientEvent {
    /// Full snapshot replaced (including after reconnect).
    Resynced,
    /// Channel tree, DMs, or resolved permissions changed.
    ChannelsChanged,
    /// Cached messages changed.
    MessagesChanged {
        /// Affected channel.
        channel: Id,
    },
    /// A newly received live message, never history or snapshot hydration.
    MessageReceived {
        /// Destination channel.
        channel: Id,
        /// Message identifier; hosts must project the current cache before notifying.
        message: Id,
    },
    /// Voice memberships or tracks changed.
    VoiceChanged,
    /// Voice diagnostics, refreshed every 500 ms while joined.
    VoiceStats(VoiceStats),
    /// A device condition needs UI attention.
    VoiceDevice(VoiceDeviceState),
    /// Profiles, roles, or presence changed.
    MembersChanged,
    /// Own read cursors changed.
    ReadStatesChanged,
    /// Invite list changed.
    InvitesChanged,
    /// Ephemeral typing indication.
    Typing {
        /// Destination.
        channel: Id,
        /// Typing member.
        user: Id,
    },
    /// Lifecycle changed.
    Connection(ConnectionState),
    /// Server informational text.
    Notice(String),
    /// The server removed this session; automatic reconnect stops.
    Removed {
        /// True for a ban.
        banned: bool,
        /// Server-supplied reason.
        reason: String,
    },
    /// A viewer asked this publisher for a keyframe on a video track.
    KeyframeRequested {
        /// Published track id.
        track: u32,
        /// Rendition that needs it (0 is the full one).
        rendition: u32,
    },
    /// Per-rendition delivery report for a video track this client publishes.
    SubscriberStats {
        /// Published track id.
        track: u32,
        /// One entry per announced rendition.
        renditions: Vec<ss_proto::v1::RenditionStats>,
    },
    /// Aggregate viewer preferences for a video track this client publishes.
    SubscriberHint {
        /// Published track id.
        track: u32,
        /// Highest requested height; zero means uncapped.
        max_height: u32,
        /// Highest requested frame rate; zero means uncapped.
        max_fps: u32,
        /// Current number of viewers.
        viewer_count: u32,
    },
    /// An unsolicited server error.
    ServerError(v1::Error),
    /// A custom emoji was added or removed, or the emoji limits changed
    /// (`EmojiCreated`, `EmojiDeleted`, `EmojiLimitsChanged`). The client
    /// does not keep the emoji set yet; the desktop emoji work (#78) will,
    /// applying an event only when its `previous_revision` is the marker it
    /// holds.
    EmojiChanged,
}
