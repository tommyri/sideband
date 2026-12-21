//! Read raw channel overrides using the authenticated, pinned HTTPS connection.
use crate::{Client, Error, http::read_bounded};
use serde::{Deserialize, Serialize};
/// A stored per-role override. Masks are decimal strings to preserve all 64 bits.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelOverride {
    /// Role ULID.
    pub role_id: String,
    /// Explicit allows.
    pub allow: String,
    /// Explicit denials.
    pub deny: String,
}
/// A draft change limited to a single channel. Preview never writes it.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProposedOverride {
    /// Channel ULID.
    pub channel: String,
    /// Role ULID.
    pub role_id: String,
    /// Explicit allowed permissions as decimal bits.
    pub allow: String,
    /// Explicit denied permissions as decimal bits.
    pub deny: String,
}

/// Ordered evidence for effective room permissions.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessReasons {
    /// The room requires an individual invitation this member lacks.
    pub invite_required: bool,
    /// The member bypasses channel overrides.
    pub administrator: bool,
    /// Relevant explicit rules, lowest priority first.
    pub rules: Vec<ChannelOverride>,
}

/// Effective role permissions. Channel keys are limited to rooms visible to the manager.
#[derive(Deserialize, Serialize)]
pub struct RoleAccess {
    /// Decimal server mask, including the automatic baseline.
    pub server: String,
    /// Decimal masks by room id. A hidden room has no access.
    pub channels: std::collections::HashMap<String, String>,
    /// Existing access in the same snapshot, before applying the draft.
    pub current: std::collections::HashMap<String, String>,
    /// Why each draft mask applies.
    pub reasons: std::collections::HashMap<String, AccessReasons>,
}

impl Client {
    /// Resolve a draft assignment without mutating it.
    pub async fn role_access(
        &self,
        member: ss_core::Id,
        roles: &[String],
        proposed: Option<ProposedOverride>,
    ) -> Result<RoleAccess, Error> {
        let session = self.http_session()?;
        let url = session
            .base
            .join(&format!("api/v1/members/{member}/role-access"))
            .map_err(|_| Error::Protocol("invalid origin"))?;
        let response = session
            .http
            .post(url)
            .bearer_auth(&session.token)
            .timeout(std::time::Duration::from_secs(10))
            .header("content-type", "application/json")
            .body(serde_json::to_vec(
                &serde_json::json!({"roles":roles,"proposed":proposed}),
            )?)
            .send()
            .await?;
        let access: RoleAccess =
            serde_json::from_slice(&read_bounded(response, 1024 * 1024).await?)?;
        for mask in std::iter::once(&access.server)
            .chain(access.channels.values())
            .chain(access.current.values())
        {
            mask.parse::<u64>()
                .map_err(|_| Error::Protocol("invalid permissions"))?;
        }
        Ok(access)
    }

    async fn room_resource(&self, channel: ss_core::Id, resource: &str) -> Result<Vec<u8>, Error> {
        let session = self.http_session()?;
        let url = session
            .base
            .join(&format!("api/v1/channels/{channel}/{resource}"))
            .map_err(|_| Error::Protocol("invalid origin"))?;
        let response = session
            .http
            .get(url)
            .bearer_auth(&session.token)
            .timeout(std::time::Duration::from_secs(10))
            .send()
            .await?;
        read_bounded(response, 1024 * 1024).await
    }

    /// Individual and administrative admissions for a private room the caller manages.
    pub async fn room_access(&self, channel: ss_core::Id) -> Result<RoomAccess, Error> {
        Ok(serde_json::from_slice(
            &self.room_resource(channel, "room-access").await?,
        )?)
    }

    /// Explicit appointments, visible to server-wide channel managers.
    pub async fn room_admins(&self, channel: ss_core::Id) -> Result<Vec<String>, Error> {
        Ok(serde_json::from_slice(
            &self.room_resource(channel, "admins").await?,
        )?)
    }

    /// Role access rules for a channel the caller manages.
    pub async fn channel_overrides(
        &self,
        channel: ss_core::Id,
    ) -> Result<Vec<ChannelOverride>, Error> {
        let body = self.room_resource(channel, "overrides").await?;
        let rows: Vec<ChannelOverride> = serde_json::from_slice(&body)?;
        for row in &rows {
            let _ = row
                .role_id
                .parse::<ss_core::Id>()
                .map_err(|_| Error::Protocol("invalid role"))?;
            row.allow
                .parse::<u64>()
                .map_err(|_| Error::Protocol("invalid allow"))?;
            row.deny
                .parse::<u64>()
                .map_err(|_| Error::Protocol("invalid deny"))?;
        }
        Ok(rows)
    }
}

/// Member identifiers for the private-room Access panel.
#[derive(Deserialize)]
pub struct RoomAccess {
    /// Members with an individual invitation.
    pub invited: Vec<String>,
    /// Members admitted through room or server administration.
    pub administrators: Vec<String>,
}
