//! Desktop-owned persistence. Tokens never cross the webview bridge.
use crate::state::lock;
use serde::{Deserialize, Serialize};
use ss_client_core::{Error, ServerAddr, storage::Storage};
use ss_net::pins::ServerId;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
};

#[derive(Clone, Serialize, Deserialize)]
pub struct SavedServer {
    pub id: String,
    pub host: String,
    pub port: u16,
    pub https_port: u16,
    /// The server's own name, refreshed on every connect.
    pub label: String,
    /// The member's name for a server outside every local profile. Names for
    /// profile memberships sync with the profile instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_name: Option<String>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Data {
    servers: Vec<SavedServer>,
    // A paired membership can outlive the local entry on Home.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    hidden_servers: std::collections::BTreeSet<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    device_names: BTreeMap<String, String>,
    sessions: BTreeMap<String, String>,
    // Credential identifiers only. The values themselves are in the OS vault.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    password_items: BTreeMap<String, BTreeMap<String, String>>,
    // Identifiers of saved passwords for removed servers that the OS vault
    // still has to delete.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    forgotten_passwords: std::collections::BTreeSet<String>,
    last: Option<String>,
    #[serde(default)]
    volumes: BTreeMap<String, f32>,
    #[serde(default)]
    notifications: ss_client_core::notifications::Preferences,
    #[serde(default)]
    activity: ss_client_core::activity::Preferences,
    #[serde(default)]
    muted: BTreeMap<String, bool>,
}

impl Data {
    /// Old keys were server/friend. Resolve them against the sessions that
    /// existed at startup, before signing in could add a different listener.
    /// Never guess when multiple profiles (or no sessions) match. The next
    /// normal atomic write persists the migration.
    fn scope_volumes(&mut self) {
        let old = self
            .volumes
            .extract_if(.., |key, _| {
                key.split_once('/')
                    .is_some_and(|(_, user)| !user.contains('/'))
            })
            .collect::<Vec<_>>();
        for (key, gain) in old {
            let Some((server, user)) = key.split_once('/') else {
                continue;
            };
            let prefix = format!("{server}/profile/");
            let mut listeners = self
                .sessions
                .keys()
                .filter(|k| k.as_str() == server || k.starts_with(&prefix));
            if let (Some(listener), None) = (listeners.next(), listeners.next()) {
                let scope = if listener == server {
                    format!("{server}/saved")
                } else {
                    listener.clone()
                };
                self.volumes
                    .entry(format!("{scope}/{user}"))
                    .or_insert(gain);
            }
        }
    }
}

/// Reads copy from memory and never wait for the disk. Writes are serialized
/// by `writer`, which is held while the file is written and synced; `data` is
/// held only to copy or replace the in-memory value. Write methods block, so
/// async callers run them on a blocking worker ([`DesktopStorage::write`]).
pub struct DesktopStorage {
    path: PathBuf,
    data: Mutex<Data>,
    writer: Mutex<()>,
}

impl DesktopStorage {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, Error> {
        let path = path.as_ref().to_path_buf();
        let mut data = match std::fs::read(&path) {
            Ok(bytes) => {
                serde_json::from_slice(&bytes).map_err(|e| Error::Storage(e.to_string()))?
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Data::default(),
            Err(e) => return Err(Error::Storage(e.to_string())),
        };
        data.scope_volumes();
        Ok(Self {
            path,
            data: Mutex::new(data),
            writer: Mutex::new(()),
        })
    }

    /// Run a blocking storage write from async code without stalling a
    /// runtime thread on the file sync.
    pub async fn write<T: Send + 'static>(
        self: &Arc<Self>,
        change: impl FnOnce(&Self) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, Error> {
        let storage = Arc::clone(self);
        tauri::async_runtime::spawn_blocking(move || change(&storage))
            .await
            .map_err(|e| Error::Storage(e.to_string()))?
    }

    fn data(&self) -> std::sync::MutexGuard<'_, Data> {
        lock(&self.data)
    }

    fn update(&self, change: impl FnOnce(&mut Data)) -> Result<(), Error> {
        let _writer = lock(&self.writer);
        let mut next = self.data().clone();
        change(&mut next);
        let write = || -> Result<(), Box<dyn std::error::Error>> {
            let parent = self
                .path
                .parent()
                .ok_or("the storage path has no parent directory")?;
            std::fs::create_dir_all(parent)?;
            // Owner-only on Unix; Windows inherits the user's application-data
            // directory ACL. Never store passwords here.
            crate::safe_write::replace(&self.path, &serde_json::to_vec(&next)?)?;
            Ok(())
        };
        write().map_err(|e| Error::Storage(e.to_string()))?;
        *self.data() = next;
        Ok(())
    }

    pub fn notifications(&self) -> ss_client_core::notifications::Preferences {
        self.data().notifications.clone()
    }
    pub fn save_notifications(
        &self,
        preferences: ss_client_core::notifications::Preferences,
    ) -> Result<(), Error> {
        self.update(|data| data.notifications = preferences)
    }

    pub fn activity(&self) -> ss_client_core::activity::Preferences {
        self.data().activity.clone()
    }
    pub fn change_activity(
        &self,
        change: impl FnOnce(&mut ss_client_core::activity::Preferences),
    ) -> Result<(), Error> {
        self.update(|data| change(&mut data.activity))
    }

    pub(crate) fn password_item(&self, server: &ServerId, slot: &str) -> Option<String> {
        self.data()
            .password_items
            .get(server.as_str())?
            .get(slot)
            .cloned()
    }
    /// Vault items left over from removed servers.
    pub(crate) fn forgotten_passwords(&self) -> Vec<String> {
        self.data().forgotten_passwords.iter().cloned().collect()
    }
    /// The vault no longer holds this item.
    pub(crate) fn password_cleared(&self, item: &str) -> Result<(), Error> {
        self.update(|data| {
            data.forgotten_passwords.remove(item);
        })
    }
    /// Saving a password again keeps its vault item, even if removing the
    /// server earlier left that item to be deleted.
    pub(crate) fn set_password_item(
        &self,
        server: &ServerId,
        slot: &str,
        item: Option<String>,
    ) -> Result<(), Error> {
        self.update(|data| {
            let items = data
                .password_items
                .entry(server.as_str().into())
                .or_default();
            if let Some(item) = item {
                data.forgotten_passwords.remove(&item);
                items.insert(slot.into(), item);
            } else {
                items.remove(slot);
                if items.is_empty() {
                    data.password_items.remove(server.as_str());
                }
            }
        })
    }

    pub(crate) fn profile_passwords(&self, slot: &str) -> Vec<String> {
        self.data()
            .password_items
            .values()
            .filter_map(|items| items.get(slot).cloned())
            .collect()
    }

    pub(crate) fn forget_profile(&self, slot: &str, owner: &str) -> Result<(), Error> {
        let segment = format!("/profile/{owner}/");
        self.update(|data| {
            data.sessions.retain(|key, _| !key.contains(&segment));
            data.volumes.retain(|key, _| !key.contains(&segment));
            data.password_items.retain(|_, items| {
                items.remove(slot);
                !items.is_empty()
            });
        })
    }

    pub fn saved_sessions(&self, id: &ServerId) -> Vec<String> {
        let prefix = format!("{}/profile/", id.as_str());
        self.data()
            .sessions
            .iter()
            .filter(|(key, _)| key.as_str() == id.as_str() || key.starts_with(&prefix))
            .map(|(_, v)| v.clone())
            .collect()
    }
    pub fn profile_session(&self, server: &ServerId, slot: &str, member: &str) -> Option<String> {
        self.data()
            .sessions
            .get(&format!("{}/profile/{slot}/{member}", server.as_str()))
            .cloned()
    }

    pub fn hidden(&self, id: &str) -> bool {
        self.data().hidden_servers.contains(id)
    }

    pub fn device_name(&self, id: &str) -> Option<String> {
        self.data().device_names.get(id).cloned()
    }

    pub fn name_on_device(&self, id: String, name: Option<String>) -> Result<(), Error> {
        self.update(|data| {
            if let Some(name) = name {
                data.device_names.insert(id, name);
            } else {
                data.device_names.remove(&id);
            }
        })
    }

    pub fn servers(&self) -> Vec<SavedServer> {
        self.data().servers.clone()
    }

    pub fn label(&self, id: &str, label: String) -> Result<(), Error> {
        self.update(|data| {
            if let Some(server) = data.servers.iter_mut().find(|s| s.id == id) {
                server.label = label;
            }
        })
    }

    /// Keep a name on this computer. Returns false for an unknown server.
    pub fn rename(&self, id: &str, name: Option<String>) -> Result<bool, Error> {
        let mut found = false;
        self.update(|data| {
            if let Some(server) = data.servers.iter_mut().find(|s| s.id == id) {
                server.local_name = name;
                found = true;
            }
        })?;
        Ok(found)
    }

    #[cfg(test)]
    pub fn remove(&self, id: &str) -> Result<(), Error> {
        self.forget_server(id, false)
    }

    /// Forget a server and every password saved for it, in one write. The
    /// vault may be locked now, so its items are only listed for deletion.
    pub fn forget_server(&self, id: &str, keep_accounts: bool) -> Result<(), Error> {
        self.update(|data| {
            if keep_accounts {
                data.hidden_servers.insert(id.to_owned());
            }
            data.device_names.remove(id);
            data.activity.forget(id);
            data.servers.retain(|s| s.id != id);
            data.sessions.remove(id);
            data.sessions
                .retain(|key, _| !key.starts_with(&format!("{id}/profile/")));
            data.forgotten_passwords.extend(
                data.password_items
                    .remove(id)
                    .into_iter()
                    .flat_map(BTreeMap::into_values),
            );
            if data.last.as_deref() == Some(id) {
                data.last = None;
            }
        })
    }

    pub fn reorder(&self, ids: &[String], existing: Vec<SavedServer>) -> Result<(), Error> {
        let unique: std::collections::BTreeSet<_> = ids.iter().collect();
        if ids.len() != existing.len()
            || unique.len() != ids.len()
            || existing.iter().any(|s| !unique.contains(&s.id))
        {
            return Err(Error::Storage(
                "Server order must contain each saved server once.".into(),
            ));
        }
        self.update(|data| {
            for saved in existing {
                if !data.servers.iter().any(|s| s.id == saved.id) {
                    data.servers.push(saved);
                }
            }
            data.servers
                .sort_by_key(|s| ids.iter().position(|id| id == &s.id));
        })
    }
}

impl Storage for DesktopStorage {
    fn user_volume(&self, server: &ServerId, user: ss_core::Id) -> Result<Option<f32>, Error> {
        Ok(self
            .data()
            .volumes
            .get(&format!("{}/saved/{user}", server.as_str()))
            .copied())
    }
    fn save_user_volume(
        &self,
        server: &ServerId,
        user: ss_core::Id,
        gain: f32,
    ) -> Result<(), Error> {
        self.update(|data| {
            data.volumes
                .insert(format!("{}/saved/{user}", server.as_str()), gain);
        })
    }
    fn user_muted(&self, server: &ServerId, user: ss_core::Id) -> Result<bool, Error> {
        Ok(self
            .data()
            .muted
            .get(&format!("{}/{user}", server.as_str()))
            .copied()
            .unwrap_or(false))
    }
    fn save_user_muted(
        &self,
        server: &ServerId,
        user: ss_core::Id,
        muted: bool,
    ) -> Result<(), Error> {
        self.update(|data| {
            data.muted
                .insert(format!("{}/{user}", server.as_str()), muted);
        })
    }
    fn session(&self, server: &ServerId) -> Result<Option<String>, Error> {
        Ok(self.data().sessions.get(server.as_str()).cloned())
    }
    fn save_session(&self, server: &ServerId, token: &str) -> Result<(), Error> {
        self.update(|data| {
            data.sessions
                .insert(server.as_str().to_owned(), token.to_owned());
        })
    }
    fn last_server(&self) -> Result<Option<ServerAddr>, Error> {
        let data = self.data();
        Ok(data
            .servers
            .iter()
            .find(|s| Some(&s.id) == data.last.as_ref())
            .map(|s| ServerAddr {
                host: s.host.clone(),
                port: s.port,
                https_port: s.https_port,
            }))
    }
    fn save_last_server(&self, server: &ServerAddr) -> Result<(), Error> {
        let id = server.id()?.as_str().to_owned();
        self.update(|data| {
            data.hidden_servers.remove(&id);
            if let Some(saved) = data.servers.iter_mut().find(|s| s.id == id) {
                saved.https_port = server.https_port;
            } else {
                data.servers.push(SavedServer {
                    id: id.clone(),
                    host: server.host.clone(),
                    port: server.port,
                    https_port: server.https_port,
                    label: server.host.clone(),
                    local_name: None,
                });
            }
            data.last = Some(id);
        })
    }
}

/// The handshake stages the bearer and the server's address in memory until
/// the returned member ID has been checked. A cancelled sign-in therefore
/// saves nothing. Only this client's reconnect worker sees the staged session.
pub(crate) struct ProfileSession {
    pub(crate) password: Option<crate::profile::server_password::Password>,
    base: Arc<DesktopStorage>,
    // Roster and voice reads must never wait for a token write to finish.
    bound: OnceLock<Bound>,
    token: Mutex<Option<String>>,
    address: Mutex<Option<ServerAddr>>,
}
/// Where a confirmed sign-in keeps its token and its volume levels.
struct Bound {
    session: String,
    listener: String,
}
impl ProfileSession {
    pub fn new(base: Arc<DesktopStorage>) -> Self {
        Self {
            base,
            bound: OnceLock::new(),
            token: Mutex::new(None),
            address: Mutex::new(None),
            password: None,
        }
    }
    /// Resume the session saved for a server outside every local profile.
    pub fn resume(base: Arc<DesktopStorage>, server: &ServerId) -> Result<Self, Error> {
        let session = Self::new(base);
        *lock(&session.token) = session.base.session(server)?;
        Ok(session)
    }
    pub async fn accept_password(
        self: Arc<Self>,
        server: &ServerId,
    ) -> Result<(), crate::types::ApiError> {
        let server = server.clone();
        tokio::task::spawn_blocking(move || {
            if let Some(password) = &self.password {
                password.accept(&self.base, &server)?;
            }
            Ok(())
        })
        .await
        .map_err(|_| {
            crate::types::ApiError::new("password_store", "Could not save the server password.")
        })?
    }
    pub fn bind(&self, server: &ServerId, profile: &str, member: &str) -> Result<(), Error> {
        let key = format!("{}/profile/{profile}/{member}", server.as_str());
        self.bind_to(Bound {
            session: key.clone(),
            listener: key,
        })
    }
    /// Keep a resumed session where it was saved.
    pub fn bind_saved(&self, server: &ServerId) -> Result<(), Error> {
        self.bind_to(Bound {
            session: server.as_str().to_owned(),
            listener: format!("{}/saved", server.as_str()),
        })
    }
    fn bind_to(&self, bound: Bound) -> Result<(), Error> {
        let session = lock(&self.token);
        if self.bound.get().is_some() {
            return Err(Error::Disconnected);
        }
        let token = session.as_ref().ok_or(Error::Disconnected)?;
        if let Some(address) = lock(&self.address).take() {
            self.base.save_last_server(&address)?;
        }
        self.base.update(|data| {
            data.sessions.insert(bound.session.clone(), token.clone());
        })?;
        self.bound.set(bound).map_err(|_| Error::Disconnected)
    }
    fn volume_key(&self, server: &ServerId, user: ss_core::Id) -> Result<String, Error> {
        let listener = self
            .bound
            .get()
            .map(|bound| &bound.listener)
            .filter(|k| k.split_once('/').is_some_and(|(s, _)| s == server.as_str()))
            .ok_or(Error::Disconnected)?;
        Ok(format!("{listener}/{user}"))
    }
}
impl Storage for ProfileSession {
    fn server_password(&self, server: &ServerId, reconnect: bool) -> Result<Option<String>, Error> {
        Ok(self
            .password
            .as_ref()
            .and_then(|password| password.answer(&self.base, server, reconnect)))
    }
    fn session(&self, _: &ServerId) -> Result<Option<String>, Error> {
        Ok(lock(&self.token).clone())
    }
    fn save_session(&self, _: &ServerId, token: &str) -> Result<(), Error> {
        let mut session = lock(&self.token);
        if let Some(bound) = self.bound.get() {
            self.base.update(|data| {
                data.sessions.insert(bound.session.clone(), token.into());
            })?;
        }
        *session = Some(token.into());
        Ok(())
    }
    fn last_server(&self) -> Result<Option<ServerAddr>, Error> {
        self.base.last_server()
    }
    fn save_last_server(&self, server: &ServerAddr) -> Result<(), Error> {
        if self.bound.get().is_some() {
            return self.base.save_last_server(server);
        }
        *lock(&self.address) = Some(server.clone());
        Ok(())
    }
    fn user_volume(&self, s: &ServerId, u: ss_core::Id) -> Result<Option<f32>, Error> {
        let key = self.volume_key(s, u)?;
        Ok(self.base.data().volumes.get(&key).copied())
    }
    fn save_user_volume(&self, s: &ServerId, u: ss_core::Id, g: f32) -> Result<(), Error> {
        let key = self.volume_key(s, u)?;
        self.base.update(|data| {
            data.volumes.insert(key, g);
        })
    }
    fn user_muted(&self, s: &ServerId, u: ss_core::Id) -> Result<bool, Error> {
        self.base.user_muted(s, u)
    }
    fn save_user_muted(&self, s: &ServerId, u: ss_core::Id, m: bool) -> Result<(), Error> {
        self.base.save_user_muted(s, u, m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_client_core::storage::PlaybackSettings;
    use ss_core::Id;

    fn bind(base: &Arc<DesktopStorage>, server: &ServerId, owner: &str) -> ProfileSession {
        let listener = ProfileSession::new(base.clone());
        listener.save_session(server, "token").unwrap();
        listener.bind(server, owner, "local-member").unwrap();
        listener
    }

    #[test]
    fn a_saved_volume_belongs_to_one_device_profile_server_and_friend() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sessions.json");
        let open = || Arc::new(DesktopStorage::open(&path).unwrap());
        let base = open();
        let home = ServerId::new("localhost", 5781).unwrap();
        let away = ServerId::new("localhost", 5782).unwrap();
        let friend = Id::generate();
        let first = bind(&base, &home, "first");
        first.save_user_volume(&home, friend, 0.65).unwrap();
        assert!(first.save_user_volume(&away, friend, 0.1).is_err());
        let second = bind(&base, &home, "second");
        assert_eq!(second.playback(&home, friend).unwrap(), (1.0, false));
        second.save_user_volume(&home, friend, 1.5).unwrap();
        let base = open();
        let first = bind(&base, &home, "first");
        assert_eq!(first.playback(&home, friend).unwrap(), (0.65, false));
        assert_eq!(first.playback(&home, Id::generate()).unwrap(), (1.0, false));
        let elsewhere = bind(&base, &away, "first");
        assert_eq!(elsewhere.playback(&away, friend).unwrap(), (1.0, false));
        base.forget_profile("primary", "first").unwrap();
        let base = open();
        assert_eq!(
            bind(&base, &home, "first").playback(&home, friend).unwrap(),
            (1.0, false)
        );
        assert_eq!(
            bind(&base, &home, "second")
                .playback(&home, friend)
                .unwrap(),
            (1.5, false)
        );
    }

    #[test]
    fn old_levels_migrate_only_for_one_known_listener_before_any_new_sign_in() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sessions.json");
        let base = Arc::new(DesktopStorage::open(&path).unwrap());
        let [one, two, mixed, missing, raw] =
            [1, 2, 3, 4, 5].map(|p| ServerId::new("localhost", p).unwrap());
        let friend = Id::generate();
        bind(&base, &one, "first");
        bind(&base, &two, "first");
        bind(&base, &two, "second");
        bind(&base, &mixed, "first");
        base.save_session(&mixed, "saved").unwrap();
        base.save_session(&raw, "saved").unwrap();
        base.update(|data| {
            for server in [&one, &two, &mixed, &missing, &raw] {
                data.volumes
                    .insert(format!("{}/{friend}", server.as_str()), 0.5);
            }
        })
        .unwrap();
        let base = Arc::new(DesktopStorage::open(&path).unwrap());
        assert_eq!(base.user_volume(&raw, friend).unwrap(), Some(0.5));
        assert_eq!(base.user_volume(&mixed, friend).unwrap(), None);
        let level = |server, owner| {
            bind(&base, server, owner)
                .user_volume(server, friend)
                .unwrap()
        };
        assert_eq!(level(&one, "second"), None);
        assert_eq!(level(&one, "first"), Some(0.5));
        assert_eq!(level(&two, "first"), None);
        assert_eq!(level(&mixed, "first"), None);
        assert_eq!(level(&missing, "first"), None);
        base.forget_profile("secondary", "second").unwrap();
        let base = Arc::new(DesktopStorage::open(&path).unwrap());
        assert_eq!(
            bind(&base, &two, "first")
                .user_volume(&two, friend)
                .unwrap(),
            None
        );
    }

    #[test]
    fn a_panic_during_a_write_leaves_storage_usable_and_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let storage = DesktopStorage::open(dir.path().join("sessions.json")).unwrap();
        let server = ServerAddr::new("localhost", 5781).unwrap();
        storage.save_last_server(&server).unwrap();
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            storage.update(|data| {
                data.servers.clear();
                panic!("change failed");
            })
        }));
        assert!(panicked.is_err());
        assert_eq!(storage.servers().len(), 1);
        storage
            .label(server.id().unwrap().as_str(), "Home".into())
            .unwrap();
        assert_eq!(storage.servers()[0].label, "Home");
    }
    /// A `sessions.json` written before notification policy moved to
    /// `ss-client-core` still loads, and saving writes the same shape back.
    #[test]
    fn saved_notification_preferences_keep_their_shape() {
        let sample = serde_json::json!({
            "servers": [{
                "id": "localhost:5781",
                "host": "localhost",
                "port": 5781,
                "https_port": 5782,
                "label": "Home"
            }],
            "sessions": {},
            "last": "localhost:5781",
            "volumes": {},
            "notifications": {
                "desktop": true,
                "previews": false,
                "dnd": true,
                "mutedServers": ["localhost:5781"],
                "channels": {
                    "localhost:5781/01HZX5V4Q4M7K8Y9Z0A1B2C3D4": "all",
                    "localhost:5781/01HZX5V4Q4M7K8Y9Z0A1B2C3D5": "mentions",
                    "localhost:5781/01HZX5V4Q4M7K8Y9Z0A1B2C3D6": "none"
                }
            },
            "muted": {}
        });
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sessions.json");
        std::fs::write(&path, sample.to_string()).unwrap();
        let storage = DesktopStorage::open(&path).unwrap();
        let prefs = storage.notifications();
        assert!(prefs.desktop && !prefs.previews && prefs.dnd);
        assert!(prefs.muted_servers.contains("localhost:5781"));
        assert_eq!(prefs.channels.len(), 3);
        storage.save_notifications(prefs).unwrap();
        let saved: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["notifications"], sample["notifications"]);
        // Files from before notification preferences existed still load.
        std::fs::write(&path, r#"{"servers":[],"sessions":{},"last":null}"#).unwrap();
        let old = DesktopStorage::open(&path).unwrap().notifications();
        assert!(!old.desktop && !old.dnd && old.channels.is_empty());
    }
    /// A name kept on this computer survives the label refresh on connect.
    #[test]
    fn a_local_server_name_survives_reconnecting_and_clears_cleanly() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sessions.json");
        let old = r#"{"servers":[{"id":"localhost:5781","host":"localhost","port":5781,"https_port":5782,"label":"Home"}],"sessions":{},"last":null}"#;
        std::fs::write(&path, old).unwrap();
        let storage = DesktopStorage::open(&path).unwrap();
        assert_eq!(storage.servers()[0].local_name, None);
        assert!(
            storage
                .rename("localhost:5781", Some("Studio".into()))
                .unwrap()
        );
        assert!(!storage.rename("elsewhere:1", Some("x".into())).unwrap());
        storage
            .label("localhost:5781", "Friday Games".into())
            .unwrap();
        let reopened = DesktopStorage::open(&path).unwrap().servers();
        assert_eq!(reopened[0].label, "Friday Games");
        assert_eq!(reopened[0].local_name.as_deref(), Some("Studio"));
        storage.rename("localhost:5781", None).unwrap();
        assert!(
            !std::fs::read_to_string(&path)
                .unwrap()
                .contains("local_name")
        );
    }
    #[test]
    fn home_changes_stay_on_this_device_until_rejoining() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sessions.json");
        let db = DesktopStorage::open(&path).unwrap();
        let server = ServerAddr::new("localhost", 5781).unwrap();
        let id = server.id().unwrap();
        let key = id.as_str();
        db.save_last_server(&server).unwrap();
        db.save_session(&id, "token").unwrap();
        db.rename(key, Some("Friday".into())).unwrap();
        db.name_on_device(key.to_owned(), Some("Games".into()))
            .unwrap();

        let db = DesktopStorage::open(&path).unwrap();
        assert_eq!(db.device_name(key).as_deref(), Some("Games"));
        assert_eq!(db.servers()[0].local_name.as_deref(), Some("Friday"));
        db.forget_server(key, true).unwrap();

        let db = DesktopStorage::open(&path).unwrap();
        assert!(db.hidden(key));
        assert!(db.servers().is_empty());
        assert!(db.device_name(key).is_none());
        assert!(db.session(&id).unwrap().is_none());
        db.save_last_server(&server).unwrap();
        assert!(!DesktopStorage::open(&path).unwrap().hidden(key));
    }

    #[test]
    fn reads_do_not_wait_for_a_write_in_progress() {
        let dir = tempfile::tempdir().unwrap();
        let storage = DesktopStorage::open(dir.path().join("sessions.json")).unwrap();
        let _writing = lock(&storage.writer);
        assert!(storage.servers().is_empty());
        assert!(storage.last_server().unwrap().is_none());
    }
    #[test]
    fn sessions_and_order_survive_restart_and_removal_forgets_token() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sessions.json");
        let storage = DesktopStorage::open(&path).unwrap();
        let a = ServerAddr::new("localhost", 5781).unwrap();
        let b = ServerAddr::new("example.org", 5781).unwrap();
        storage
            .save_session(&a.id().unwrap(), "secret-token")
            .unwrap();
        storage.save_last_server(&a).unwrap();
        storage.save_last_server(&b).unwrap();
        storage
            .reorder(
                &[
                    b.id().unwrap().as_str().into(),
                    a.id().unwrap().as_str().into(),
                ],
                storage.servers(),
            )
            .unwrap();
        let reopened = DesktopStorage::open(&path).unwrap();
        assert_eq!(reopened.servers()[0].host, "example.org");
        assert_eq!(
            reopened.session(&a.id().unwrap()).unwrap().as_deref(),
            Some("secret-token")
        );
        reopened.remove(a.id().unwrap().as_str()).unwrap();
        assert!(
            DesktopStorage::open(&path)
                .unwrap()
                .session(&a.id().unwrap())
                .unwrap()
                .is_none()
        );
        assert!(reopened.reorder(&[], reopened.servers()).is_err());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(path).unwrap().permissions().mode() & 0o077,
                0
            );
        }
    }
}
