//! HTTPS messages for a member's own profile devices on one server.

use serde::{Deserialize, Serialize};

/// One active device credential on the caller's membership.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberDevice {
    /// Server-specific device public key (32 bytes).
    pub key: Vec<u8>,
    /// Client name recorded at enrollment. Not a computer name.
    pub name: String,
    /// Enrollment time, Unix milliseconds.
    pub enrolled_at: u64,
    /// Whether this device made the request.
    pub current: bool,
}

/// `GET /api/v1/me/profile-devices`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberDevices {
    /// Active devices, oldest first.
    pub devices: Vec<MemberDevice>,
}

/// `POST /api/v1/me/profile-devices/remove`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemoveDevice {
    /// Server-specific public key of the device to remove (32 bytes). `None`
    /// only cancels outstanding recovery grants, for a lost computer whose
    /// key for this server isn't known.
    pub key: Option<Vec<u8>>,
}

/// The server applied the removal, or had already applied it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceRemoved {
    /// The membership's recovery-grant generation after the removal.
    pub grant_generation: u64,
}
