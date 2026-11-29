//! A member's own profile devices on one server.
use crate::{
    Client, Error,
    http::{HttpSession, read_bounded},
};
use ss_core::profile_devices::{DeviceRemoved, MemberDevice, MemberDevices, RemoveDevice};
use std::time::Duration;

const LIST: &str = "api/v1/me/profile-devices";
const REMOVE: &str = "api/v1/me/profile-devices/remove";
// A removal retried in the background must not hold up the next server.
const TIMEOUT: Duration = Duration::from_secs(10);

/// Device management for one profile session, from a live connection or a
/// saved profile bearer.
pub struct ProfileDevices {
    session: HttpSession,
}

impl ProfileDevices {
    /// Bind a saved profile bearer to its original address and current trust policy.
    pub fn new(
        address: &crate::ServerAddr,
        trust: ss_net::pins::TrustPolicy,
        token: String,
    ) -> Result<Self, Error> {
        Ok(Self {
            session: HttpSession::verified(address, trust, token)?,
        })
    }

    /// The active devices on this profile session's membership.
    pub async fn list(&self) -> Result<Vec<MemberDevice>, Error> {
        let url = self
            .session
            .base
            .join(LIST)
            .map_err(|_| Error::Protocol("invalid profile devices URL"))?;
        let response = self
            .session
            .http
            .get(url)
            .bearer_auth(&self.session.token)
            .timeout(TIMEOUT)
            .send()
            .await?;
        check(response.status().as_u16())?;
        let listed: MemberDevices =
            serde_json::from_slice(&read_bounded(response, 64 * 1024).await?)
                .map_err(|_| Error::Protocol("invalid profile device list"))?;
        Ok(listed.devices)
    }

    /// Remove another device of this membership by its server-specific key.
    /// Retrying after a lost reply is safe. Without a key, this only cancels
    /// outstanding recovery grants. Returns the new grant generation.
    pub async fn remove(&self, key: Option<&[u8; 32]>) -> Result<u64, Error> {
        let url = self
            .session
            .base
            .join(REMOVE)
            .map_err(|_| Error::Protocol("invalid profile devices URL"))?;
        let body = serde_json::to_vec(&RemoveDevice {
            key: key.map(|key| key.to_vec()),
        })
        .map_err(|_| Error::Protocol("invalid device removal"))?;
        let response = self
            .session
            .http
            .post(url)
            .bearer_auth(&self.session.token)
            .header("content-type", "application/json")
            .timeout(TIMEOUT)
            .body(body)
            .send()
            .await?;
        check(response.status().as_u16())?;
        let removed: DeviceRemoved =
            serde_json::from_slice(&read_bounded(response, 1024).await?)
                .map_err(|_| Error::Protocol("invalid device removal reply"))?;
        Ok(removed.grant_generation)
    }
}

impl Client {
    /// Device management through this connection's session.
    pub fn profile_device_access(&self) -> Result<ProfileDevices, Error> {
        Ok(ProfileDevices {
            session: self.http_session()?,
        })
    }

    /// The active devices on this profile session's membership.
    pub async fn profile_devices(&self) -> Result<Vec<MemberDevice>, Error> {
        self.profile_device_access()?.list().await
    }

    /// See [`ProfileDevices::remove`].
    pub async fn remove_profile_device(&self, key: Option<&[u8; 32]>) -> Result<u64, Error> {
        self.profile_device_access()?.remove(key).await
    }
}

fn check(status: u16) -> Result<(), Error> {
    match status {
        200 => Ok(()),
        401 | 403 => Err(Error::Protocol(
            "Sign in to this server with your profile before managing devices.",
        )),
        400 => Err(Error::Protocol("This computer can't remove itself here.")),
        404 => Err(Error::Protocol(
            "This server doesn't offer device management, or the device belongs to another member.",
        )),
        _ => Err(Error::Protocol(
            "Could not reach the server's device list. Retry to check again.",
        )),
    }
}
