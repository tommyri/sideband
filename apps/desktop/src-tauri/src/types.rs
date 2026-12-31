use crate::{
    cards::BridgeCardPart,
    topics::{BridgeGroup, BridgeTopic},
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub enum ConnectionStatus {
    Disconnected,
    Connecting,
    Connected,
    Restoring,
    Reconnecting {
        attempt: u32,
        #[ts(rename = "delayMs", type = "number")]
        delay_ms: u64,
    },
    Failed {
        message: String,
        #[serde(rename = "passwordError", skip_serializing_if = "Option::is_none")]
        #[ts(rename = "passwordError", optional)]
        password_error: Option<u32>,
    },
}

#[derive(Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ConnectInput {
    pub host: String,
    pub port: u16,
    pub https_port: u16,
    pub username: String,
    pub mode: String,
    pub invite_code: String,
    #[ts(optional)]
    pub server_password: Option<String>,
    #[ts(optional)]
    pub remember_password: Option<bool>,
    #[ts(optional)]
    pub invitation_identity: Option<String>,
    #[ts(optional)]
    pub profile_id: Option<String>,
    #[ts(optional)]
    pub remember_revision: Option<String>,
    #[ts(optional)]
    pub default_revision: Option<String>,
    #[ts(optional)]
    pub startup: Option<StartupAttempt>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct StartupAttempt {
    pub attempt: String,
    pub user_id: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ConnectResult {
    pub server_id: String,
    pub label: String,
    pub status: ConnectionStatus,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ApproveFingerprintInput {
    pub host: String,
    pub port: u16,
    pub fingerprint: String,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ServerSummary {
    pub id: String,
    /// The server's own name. Text for other people, such as invitations, uses it.
    pub label: String,
    /// The member's own name for the server, shown in its place on this device.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub local_name: Option<String>,
    /// Whether the member's name follows a profile to paired devices.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub name_syncs: bool,
    pub host: String,
    pub port: u16,
    pub https_port: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub profile_username: Option<String>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile_selection: Option<ServerProfileSelection>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub connected_profile_id: Option<String>,
    /// Mentions and direct messages.
    pub unread: u32,
    /// Other new messages, outside muted channels.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub other_unread: bool,
    pub status: ConnectionStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stamp: Option<crate::views::ViewStamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub appearance: Option<ServerAppearance>,
    // Home override on this computer, independent of a paired profile's name.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub device_name: Option<String>,
}

/// Public identity projected from the same read as the status stamp. The
/// revision also changes when an icon is replaced by another public icon.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ServerAppearance {
    pub name: String,
    pub has_public_icon: bool,
    pub revision: String,
}

impl ServerAppearance {
    pub fn read(state: &ss_client_core::State) -> Option<Self> {
        let server = state.server.as_ref()?;
        let views = &state.views;
        Some(Self {
            name: server.name.clone(),
            has_public_icon: server.has_public_icon,
            revision: format!(
                "{}:{}",
                views.cursor().generation,
                views.revision(ss_client_core::state::views::View::Status)
            ),
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct SavedMembership {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub password_saved: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub username: Option<String>,
    pub profile_id: String,
    pub user_id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ServerProfileSelection {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub conflict: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub unavailable: bool,
    pub memberships: Vec<SavedMembership>,
    pub default_id: Option<String>,
    pub revision: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ProbeInput {
    pub host: String,
    pub port: u16,
    pub https_port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent public metadata and local trust flags on the bridge."
)]
pub struct ServerProbe {
    pub name: String,
    pub capabilities: Vec<String>,
    pub has_public_icon: bool,
    pub registration_mode: String,
    pub server_password_required: bool,
    pub fingerprint: String,
    pub previous_fingerprint: Option<String>,
    pub trusted: bool,
    pub public_certificate: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct AppSnapshot {
    // Browser previews and pre-migration fixtures may omit the cursor.
    #[ts(as = "Option<f64>", optional)]
    pub directory_revision: u64,
    pub servers: Vec<ServerSummary>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct ApiError {
    pub code: String,
    pub message: String,
    pub detail: Option<String>,
    pub fingerprint: Option<String>,
    pub previous_fingerprint: Option<String>,
}

impl ApiError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            detail: None,
            fingerprint: None,
            previous_fingerprint: None,
        }
    }

    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct SpeakerStatsPayload {
    pub track: u32,
    pub user: String,
    #[ts(type = "number")]
    pub jitter_delay_ms: u64,
    #[ts(type = "number")]
    pub lost: u64,
    #[ts(type = "number")]
    pub plc: u64,
    pub speaking: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct VoiceStatsPayload {
    pub speakers: Vec<SpeakerStatsPayload>,
    pub encoder_bitrate: u32,
    #[ts(type = "number")]
    pub rtt_ms: u64,
    #[ts(type = "number")]
    pub underruns: u64,
    #[ts(type = "number")]
    pub overruns: u64,
    #[ts(type = "number")]
    pub processing_latency_ms: u64,
    #[ts(type = "number")]
    pub processing_over_budget: u64,
    pub output_rms: f32,
}

#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub enum MicrophoneModePayload {
    Standard,
    WideSpectrum,
    VoiceIsolation,
    Unknown,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub enum VoiceDevicePayload {
    PermissionDenied,
    SilentInput {
        permission_denied: bool,
    },
    LowQualityInput {
        sample_rate: u32,
    },
    /// The microphone that is open delivers sound, so it is no longer silent.
    InputHeard {
        low_quality: bool,
    },
    AppleVoiceProcessing {
        microphone_mode: MicrophoneModePayload,
    },
    MutedSpeech {
        active: bool,
    },
    Unavailable {
        message: String,
    },
    /// Where the call's microphone and output streams are. Sent when the
    /// call's devices open and on every change.
    Routes {
        capture: DeviceRoutePayload,
        playback: DeviceRoutePayload,
    },
}

/// `wanted`: on the chosen device (or the system default when none is
/// chosen). `fallback`: the chosen device is gone and the system default
/// stands in. `missing`: no device; reconnecting.
#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub enum DeviceRoutePayload {
    Wanted,
    Fallback,
    Missing,
}

/// What an administrator removed to end this session.
#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub enum AdminRemoval {
    /// This device, from the member's account.
    Device,
    /// The member's account.
    Account,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub enum ClientEventPayload {
    Resynced,
    ChannelsChanged,
    MessagesChanged {
        channel: String,
    },
    MessageRevised {
        message: String,
    },
    PinsChanged {
        channel: String,
    },
    VoiceChanged,
    VoiceStats {
        stats: VoiceStatsPayload,
    },
    VoiceDevice {
        state: VoiceDevicePayload,
    },
    MembersChanged,
    ReadStatesChanged,
    InvitesChanged,
    Typing {
        channel: String,
        user: String,
    },
    Connection {
        status: ConnectionStatus,
    },
    Notice {
        message: String,
    },
    Removed {
        banned: bool,
        /// What an administrator removed, unless this was a kick or a ban.
        #[ts(rename = "byAdmin")]
        by_admin: Option<AdminRemoval>,
        reason: String,
    },
    KeyframeRequested {
        track: u32,
    },
    SubscriberHint {
        track: u32,
        #[ts(rename = "maxHeight")]
        max_height: u32,
        #[ts(rename = "maxFps")]
        max_fps: u32,
        #[ts(rename = "viewerCount")]
        viewer_count: u32,
    },
    ServerError {
        code: i32,
        message: String,
        /// How long the server asked the client to wait, if it said.
        #[serde(rename = "retryAfterMs")]
        retry_after_ms: Option<u32>,
    },
    // Keep privileged settings and actor names out of the general event log.
    // The authorized dialog reads its latest snapshot on invalidation.
    ServerSettingsChanged,
    ReactionLimitsChanged,
    WelcomePageChanged,
    UploadPeriodChanged,
    MemberTimeoutChanged {
        user: String,
    },
    /// This member followed or unfollowed a topic on another device.
    TopicFollowChanged {
        topic: String,
        followed: bool,
    },
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct AppEvent {
    pub server_id: String,
    #[ts(type = "number")]
    pub occurred_at_ms: u64,
    pub event: ClientEventPayload,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct SendMessageInput {
    // Draft selections in UTF-16 code units, as used by the text field.
    #[ts(optional)]
    pub emoji_selections: Option<Vec<BridgeEmojiRef>>,
    pub server_id: String,
    pub channel_id: String,
    pub content: String,
    pub reply_to: Option<String>,
    #[ts(optional)]
    pub gif_id: Option<String>,
    /// Only in the chat beside an app.
    #[ts(optional)]
    pub about: Option<BridgeAbout>,
    pub attachment_ids: Vec<String>,
    pub nonce: Option<String>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct CreateChannelInput {
    #[ts(optional)]
    pub invite_only: Option<bool>,
    pub server_id: String,
    pub kind: i32,
    pub name: String,
    pub parent_id: Option<String>,
    pub position: i32,
    pub topic: Option<String>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct HistoryRequest {
    pub server_id: String,
    pub channel_id: String,
    pub before: Option<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
#[allow(clippy::struct_excessive_bools)] // Independent facts about one message.
pub struct BridgeMessage {
    pub deleted: bool,
    pub id: String,
    pub channel_id: String,
    pub author_name: Option<String>,
    pub author_id: Option<String>,
    pub username: Option<String>,
    pub reply_to: Option<String>,
    pub content: String,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number | null")]
    pub edited_at: Option<i64>,
    pub attachment_count: u32,
    pub attachments: Vec<BridgeAttachment>,
    pub previews: Vec<BridgePreview>,
    /// One counter per emoji, in the server's order (#79). Absent when the
    /// message has none or the server lacks reactions.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<BridgeReaction>>", optional)]
    pub reactions: Vec<BridgeReaction>,
    /// Moves on every reaction event for this message, so a list of who
    /// reacted is read again even when no count changed. Absent while 0.
    #[serde(skip_serializing_if = "is_zero")]
    #[ts(as = "Option<u32>", optional)]
    pub reactions_revision: u32,
    // ID bindings in UTF-16 units. Missing or empty means no custom emoji.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<BridgeEmojiRef>>", optional)]
    pub emoji_refs: Vec<BridgeEmojiRef>,
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gif_id: Option<String>,
    /// Shown instead of `content` when present.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<BridgeCardPart>>", optional)]
    pub card: Vec<BridgeCardPart>,
    /// A bot or webhook wrote it. Marked, so it can't pass for a person.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub app: bool,
    /// A manager sent this webhook post to try it out. Marked for everyone.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub test: bool,
    /// It is pinned in its channel.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub pinned: bool,
    /// What members can follow to hear about more posts like this one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub topic: Option<BridgeTopic>,
    /// Set when the message stands for posts that went out together.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub group: Option<BridgeGroup>,
    /// What it is about, in the chat beside an app.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub about: Option<BridgeAbout>,
    /// The app that posted it. Its card for this round shows in place of the words.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub app_post: Option<BridgeAppPost>,
}

/// A message that an app gets when a round is done.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct BridgeAppPost {
    pub app: String,
    /// The date the round started.
    pub round: String,
}

/// An entry in the app that a chat stands beside.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct BridgeAbout {
    pub list: String,
    pub id: String,
    /// A row in it, from 0. `None` is all of the entry.
    pub row: Option<u32>,
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if passes a reference"
)]
const fn is_zero(value: &u32) -> bool {
    *value == 0
}

/// One shortcode in the desktop's text, with a nullable permanent ID.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct BridgeEmojiRef {
    pub start: u32,
    pub length: u32,
    pub emoji_id: Option<String>,
}

/// One emoji's reactions on a message, as this member sees them.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct BridgeReaction {
    /// The emoji as a message holds it: the Unicode sequence as the server
    /// spells it, or `:name:` for a custom emoji.
    pub emoji: String,
    /// The same emoji for comparing: Unicode without U+FE0F, or the
    /// stable custom key (c:ULID or l:ULID).
    pub key: String,
    /// A custom emoji of the server, by ID; it may have been removed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub custom: bool,
    /// How many members reacted with it; at least 1.
    pub count: u32,
    /// This member is one of them.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub me: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum AttachmentRemoval {
    Expired,
    Removed,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct BridgeAttachment {
    pub id: String,
    pub filename: String,
    pub mime: String,
    #[ts(type = "number")]
    pub size: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub height: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, inline)]
    pub removal: Option<AttachmentRemoval>,
}
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct BridgePreview {
    pub url: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub image_url: Option<String>,
    pub site_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, inline)]
    pub details: Option<BridgeLinkDetails>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BridgeLinkDetails {
    pub author: Option<String>,
    pub handle: Option<String>,
    pub published: Option<String>,
    pub duration: Option<u32>,
    pub count: Option<u32>,
    pub images: u8,
    pub avatar: bool,
    pub kind: Option<String>,
    pub quote: Option<String>,
    pub quote_author: Option<String>,
    pub facts: Vec<String>,
    pub starts: Option<String>,
    pub icon: bool,
    pub landed: Option<String>,
    pub format: Option<String>,
    #[ts(type = "number | null")]
    pub size: Option<u64>,
}
