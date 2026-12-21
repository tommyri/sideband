//! Host-owned persistence. Secrets never appear in Debug or client events.

use crate::{Client, Error, ServerAddr};
use parking_lot::Mutex;
use ss_core::Id;
use ss_net::pins::ServerId;
use std::collections::BTreeMap;

/// The stored voice mix for one listener. A roster must use the same
/// profile-bound storage as the call, without exposing its credentials.
pub trait PlaybackSettings {
    /// Return the confirmed gain and independent local mute. Never a preview.
    fn playback(&self, server: &ServerId, user: Id) -> Result<(f32, bool), Error>;
}

impl<T: Storage + ?Sized> PlaybackSettings for T {
    fn playback(&self, server: &ServerId, user: Id) -> Result<(f32, bool), Error> {
        let gain = self
            .user_volume(server, user)?
            .unwrap_or(1.0)
            .clamp(0.0, 2.0);
        Ok((gain, self.user_muted(server, user)?))
    }
}

impl PlaybackSettings for Client {
    fn playback(&self, server: &ServerId, user: Id) -> Result<(f32, bool), Error> {
        self.storage.playback(server, user)
    }
}

/// Persist sessions and the last server. Calls run on blocking workers, so a
/// host can use a file or OS keychain. Implementations must serialize writes.
/// Certificate persistence uses the separate `ss_net::pins::PinStore` trait.
pub trait Storage: Send + Sync + 'static {
    /// Called only on a verified connection after a server password challenge.
    /// Return a typed value for the initial attempt, or an opted-in saved value.
    fn server_password(
        &self,
        _server: &ServerId,
        _reconnect: bool,
    ) -> Result<Option<String>, Error> {
        Ok(None)
    }
    /// Previously saved session, if any.
    fn session(&self, server: &ServerId) -> Result<Option<String>, Error>;
    /// Save the token from Welcome. A connection grant stays in memory only.
    fn save_session(&self, server: &ServerId, token: &str) -> Result<(), Error>;
    /// Most recently connected server.
    fn last_server(&self) -> Result<Option<ServerAddr>, Error>;
    /// Save the last successfully authenticated server.
    fn save_last_server(&self, server: &ServerAddr) -> Result<(), Error>;
    /// Saved linear playback gain for one remote user.
    fn user_volume(&self, _server: &ServerId, _user: Id) -> Result<Option<f32>, Error> {
        Ok(None)
    }
    /// Save linear playback gain for one remote user.
    fn save_user_volume(&self, _server: &ServerId, _user: Id, _gain: f32) -> Result<(), Error> {
        Ok(())
    }
    /// Whether one remote user is muted only on this client.
    fn user_muted(&self, _server: &ServerId, _user: Id) -> Result<bool, Error> {
        Ok(false)
    }
    /// Save this client's local mute for one remote user.
    fn save_user_muted(&self, _server: &ServerId, _user: Id, _muted: bool) -> Result<(), Error> {
        Ok(())
    }
}

/// Ephemeral storage for tests or callers that do not want saved sessions.
#[derive(Default)]
pub struct MemoryStorage {
    sessions: Mutex<BTreeMap<ServerId, String>>,
    last: Mutex<Option<ServerAddr>>,
    volumes: Mutex<BTreeMap<(ServerId, Id), f32>>,
    muted: Mutex<BTreeMap<(ServerId, Id), bool>>,
}

impl Storage for MemoryStorage {
    fn session(&self, server: &ServerId) -> Result<Option<String>, Error> {
        Ok(self.sessions.lock().get(server).cloned())
    }
    fn save_session(&self, server: &ServerId, token: &str) -> Result<(), Error> {
        self.sessions
            .lock()
            .insert(server.clone(), token.to_owned());
        Ok(())
    }
    fn last_server(&self) -> Result<Option<ServerAddr>, Error> {
        Ok(self.last.lock().clone())
    }
    fn save_last_server(&self, server: &ServerAddr) -> Result<(), Error> {
        *self.last.lock() = Some(server.clone());
        Ok(())
    }
    fn user_volume(&self, server: &ServerId, user: Id) -> Result<Option<f32>, Error> {
        Ok(self.volumes.lock().get(&(server.clone(), user)).copied())
    }
    fn save_user_volume(&self, server: &ServerId, user: Id, gain: f32) -> Result<(), Error> {
        self.volumes.lock().insert((server.clone(), user), gain);
        Ok(())
    }
    fn user_muted(&self, server: &ServerId, user: Id) -> Result<bool, Error> {
        Ok(self
            .muted
            .lock()
            .get(&(server.clone(), user))
            .copied()
            .unwrap_or(false))
    }
    fn save_user_muted(&self, server: &ServerId, user: Id, muted: bool) -> Result<(), Error> {
        self.muted.lock().insert((server.clone(), user), muted);
        Ok(())
    }
}
