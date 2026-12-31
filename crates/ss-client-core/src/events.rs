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
    /// Authenticated and ready for commands. Members and video may still arrive.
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
    Failed(ConnectionFailure),
}

/// A terminal failure and any machine-readable reason supplied by the server.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct ConnectionFailure {
    message: String,
    code: Option<v1::ErrorCode>,
}

impl From<&crate::Error> for ConnectionFailure {
    fn from(error: &crate::Error) -> Self {
        Self {
            message: error.to_string(),
            code: match error {
                crate::Error::Server { code, .. } => v1::ErrorCode::try_from(*code).ok(),
                _ => None,
            },
        }
    }
}

impl From<&str> for ConnectionFailure {
    fn from(message: &str) -> Self {
        Self {
            message: message.into(),
            code: None,
        }
    }
}

impl ConnectionState {
    /// A password challenge that paused automatic reconnect until explicit action.
    pub fn server_password_error(&self) -> Option<u32> {
        let Self::Failed(failure) = self else {
            return None;
        };
        match failure.code? {
            reason @ (v1::ErrorCode::ServerPasswordRequired
            | v1::ErrorCode::ServerPasswordInvalid) => Some(reason as u32),
            _ => None,
        }
    }
}

/// Subscribe before reading the state snapshot. On broadcast lag, read the
/// snapshot again: notifications are invalidations, not the source of truth.
#[derive(Debug, Clone)]
pub enum ClientEvent {
    /// Initial state replaced (including after reconnect).
    Resynced,
    /// Channel tree, DMs, or resolved permissions changed.
    ChannelsChanged,
    /// Cached messages changed: a live event, a reaction, or history that
    /// was loaded. It does not say that any message has a new text.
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
    /// A live event edited or deleted this message, cached or not. Text
    /// copied from it earlier, such as a search result, is out of date.
    /// Never sent for loaded history, new messages or reactions.
    MessageRevised {
        /// Message identifier.
        message: Id,
    },
    /// A message in this channel was pinned or unpinned: read its pins again.
    /// Deleting a pinned message sends only [`Self::MessageRevised`].
    PinsChanged {
        /// The channel.
        channel: Id,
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
        /// True when only this session ended, and nobody was kicked.
        signed_out: bool,
        /// What an administrator did, when that ended it.
        cause: v1::SignOutCause,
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
        /// Active packet route.
        media_id: u32,
        /// Monotone within one publication.
        revision: u64,
        /// Full lane probes, including ones waiting for a keyframe.
        full_probes: u32,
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
    /// The custom emoji set or its limits changed, or must be fetched
    /// (`EmojiCreated`, `EmojiDeleted`, `EmojiLimitsChanged`, or a fetch by
    /// [`crate::Client::sync_emoji`]). Read the set from
    /// [`crate::State::emoji`].
    EmojiChanged(crate::emoji::EmojiChange),
    /// Public identity is already updated. Managers should refresh the
    /// editable snapshot, preserving unsaved changes.
    ServerSettingsChanged(v1::ServerSettingsChanged),
    /// Current reaction limits after a save.
    ReactionLimitsChanged(v1::ReactionLimitsChanged),
    /// The viewer-specific Welcome page needs an authenticated refresh.
    WelcomePageChanged,
    /// Refetch the period when the composer or Storage is open.
    UploadPeriodChanged,
    /// Refresh posting status for this member, without logging the reason.
    MemberTimeoutChanged {
        /// Member whose timeout was applied or lifted.
        user: ss_core::Id,
    },
    /// This member followed or unfollowed a topic, here or on another device.
    TopicFollowChanged {
        /// `Message.topic.id`.
        topic: ss_core::Id,
        /// Whether they follow it now.
        followed: bool,
    },
    /// What this member may see of an app they watch, or what changed in it.
    AppUpdate(Box<ss_proto::v1::AppUpdate>),
    /// An app they watched is gone, or they can't use it any more. Holds the
    /// `watch_id`.
    AppWatchEnded(u32),
    /// Every app here that this member may know about, after `WatchApps`.
    AppsUpdated(Vec<ss_proto::v1::InstalledApp>),
}
