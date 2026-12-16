//! Upload accounting, retention and cleanup contracts shared by the server and clients.
use crate::Id;
use serde::{Deserialize, Serialize};

/// Intervals are measured backwards from the review or sweep time in UTC.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Unit {
    /// UTC days.
    Days,
    /// Seven-day weeks.
    Weeks,
    /// Calendar months.
    Months,
    /// Calendar years.
    Years,
}

/// Only positive intervals are valid. A missing interval means Forever.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Period {
    /// Positive number of units.
    pub value: u32,
    /// Calendar unit.
    pub unit: Unit,
}

/// The effective retention policy and its administration status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Policy {
    /// A missing period keeps uploads forever.
    pub period: Option<Period>,
    /// Opaque revision of this policy.
    pub revision: String,
    /// Upgraded server awaiting its first explicit choice.
    pub needs_choice: bool,
}

/// A single cleanup rule. Hidden uploads are never selectable by ID, channel
/// or uploader, even if a caller knows a private identifier.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Rule {
    /// Explicit attachment IDs.
    Selection {
        /// Up to 1,000 distinct attachment IDs.
        ids: Vec<Id>,
    },
    /// Uploaded strictly before a UTC instant.
    OlderThan {
        /// Unix milliseconds.
        before_ms: i64,
        /// Include private uploads in this cleanup.
        server_wide: bool,
    },
    /// Uploads strictly larger than the given threshold.
    LargerThan {
        /// Threshold in bytes.
        bytes: i64,
        /// Include private uploads in this cleanup.
        server_wide: bool,
    },
    /// Uploads in a visible guild channel.
    Channel {
        /// Channel ID.
        channel_id: Id,
    },
    /// Uploads by a member in visible guild channels.
    Member {
        /// Uploader ID.
        member_id: Id,
    },
}

/// Usage for all message uploads or the subset chosen for a cleanup.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    /// Number of distinct upload IDs.
    pub files: i64,
    /// Sum of the upload sizes.
    pub bytes: i64,
    /// Size counting each stored blob once.
    pub stored_bytes: i64,
    /// Size of the blobs that no other attachment would retain.
    pub reclaimable_bytes: i64,
    /// Number of private uploads included in the total.
    pub private_files: i64,
    /// Sum of their upload sizes.
    pub private_bytes: i64,
}

/// File ordering with a stable ID tie-breaker.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Sort {
    /// Largest upload first.
    Largest,
    /// Earliest upload first.
    Oldest,
}

/// Public metadata for an upload in a visible channel.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
#[serde(rename_all = "camelCase")]
pub struct File {
    /// Attachment ID.
    pub id: Id,
    /// Original upload name.
    pub filename: String,
    /// Bytes.
    pub size: i64,
    /// Upload time in Unix milliseconds.
    pub created_at_ms: i64,
    /// Server channel.
    pub channel_id: Id,
    /// Current channel name.
    pub channel_name: String,
    /// Uploader account.
    pub member_id: Id,
    /// Current display name.
    pub member_name: String,
}

/// The visible entity to group by.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Group {
    /// Visible channel.
    Channel,
    /// Uploader in visible channels.
    Member,
}

/// Upload usage attributed to one visible channel or member.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
#[serde(rename_all = "camelCase")]
pub struct Bucket {
    /// Channel or member ID.
    pub id: Id,
    /// Channel or member display name.
    pub name: String,
    /// Number of uploads.
    pub files: i64,
    /// Sum of upload sizes. A physical blob can be shared across groups.
    pub bytes: i64,
}

/// A proposed operation. Both review and confirmation carry the same change.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Change {
    /// One manual cleanup.
    Cleanup {
        /// Selection or server-side filter.
        rule: Rule,
    },
    /// Replace the retention period.
    Retention {
        /// A missing period keeps uploads forever.
        period: Option<Period>,
        /// Last revision observed by the administrator.
        revision: String,
    },
}
