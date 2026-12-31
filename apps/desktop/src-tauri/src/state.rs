use crate::persistence::DesktopStorage;
use ss_client_core::{Client, Error as ClientError};
use ss_net::pins::{JsonPinStore, ServerId};
use std::{
    collections::BTreeMap,
    sync::{Arc, atomic::AtomicBool},
};
use tokio::sync::Mutex;

pub struct AppState {
    pub(crate) directory: tokio::sync::watch::Sender<u64>,
    pub transfers: Mutex<std::collections::HashMap<String, tokio::sync::watch::Sender<bool>>>,
    /// Synchronous on purpose: its guard cannot be held across an `.await`
    /// in a command (the future would not be `Send`, and clippy's
    /// `await_holding_lock` rejects it elsewhere). Clone a client out with
    /// [`AppState::client`] before awaiting the network.
    clients: std::sync::Mutex<Clients>,
    pub storage: Arc<DesktopStorage>,
    pub profile_path: std::path::PathBuf,
    pub(crate) relay_keys: Arc<crate::profile::relay::RelayKeys>,
    pub(crate) profile_sync: crate::profile::relay::ProfileSync,
    pub relay_selection: Mutex<()>,
    pub pins: Arc<JsonPinStore>,
    /// Serializes changes to the live session: which clients are connected
    /// and what a join starts from.
    ///
    /// Disconnecting and the speaking indicators wait for it, but leaving
    /// voice does not. Never hold it while a server has yet to answer, for a
    /// connection attempt or for the credential store.
    pub operations: Mutex<()>,
    /// Joins in flight, and whose turn it is to use the audio devices.
    pub(crate) joins: crate::voice::Joins,
    /// Serializes read-modify-write of the saved profiles and servers. It may
    /// be held while the person answers a credential store prompt, so take it
    /// before `operations`, never after.
    pub(crate) profile_writes: Mutex<()>,
    pub(crate) attempts: crate::connecting::Attempts,
    pub voice: Mutex<Option<crate::voice::ActiveVoice>>,
    pub(crate) audio_test: crate::audio::LocalAudioTest,
    pub(crate) audio_settings: Arc<crate::audio::settings::Settings>,
    /// Off when closing the main window quits. The window keeps the saved choice.
    pub close_to_tray: AtomicBool,
    /// Custom emoji sets and their image cache, under `emoji/`.
    pub emoji: crate::emoji::Emoji,
    pub(crate) diagnostics: crate::diagnostics::Diagnostics,
    pub(crate) stats: Arc<crate::stats::Stats>,
    pub(crate) sound_packs: Arc<crate::sound_packs::SoundPacks>,
    pub(crate) activity: crate::activity::Activity,
}

impl AppState {
    pub(crate) fn directory_changed(&self) {
        self.directory.send_modify(|revision| *revision += 1);
    }

    pub fn open(path: &std::path::Path) -> Result<Self, Box<dyn std::error::Error>> {
        let diagnostics = crate::diagnostics::Diagnostics::new();
        let audio_settings =
            crate::audio::settings::Settings::open(path, |message| diagnostics.record(message));
        let storage = DesktopStorage::open(path.join("sessions.json"))?;
        let sound_packs = crate::sound_packs::SoundPacks::open(
            path.join("sound-packs"),
            storage.notifications().sound_pack.as_deref(),
        );
        Ok(Self {
            directory: tokio::sync::watch::channel(0).0,
            transfers: Mutex::new(std::collections::HashMap::new()),
            clients: std::sync::Mutex::new(Clients::default()),
            storage: Arc::new(storage),
            profile_path: path.join("profile.json"),
            relay_keys: Arc::default(),
            profile_sync: crate::profile::relay::ProfileSync::default(),
            relay_selection: Mutex::new(()),
            pins: Arc::new(JsonPinStore::open(path.join("pins.json"))?),
            operations: Mutex::new(()),
            joins: crate::voice::Joins::default(),
            profile_writes: Mutex::new(()),
            attempts: crate::connecting::Attempts::default(),
            voice: Mutex::new(None),
            audio_test: crate::audio::LocalAudioTest::default(),
            close_to_tray: AtomicBool::new(true),
            emoji: crate::emoji::Emoji::open(path.join("emoji")),
            audio_settings: Arc::new(audio_settings),
            diagnostics,
            sound_packs: Arc::new(sound_packs),
            activity: crate::activity::Activity::default(),
            stats: Arc::new(crate::stats::Stats::new(path.join("profile.json"))),
        })
    }

    /// The client map, for synchronous reads and ownership changes only.
    pub fn clients(&self) -> std::sync::MutexGuard<'_, Clients> {
        lock(&self.clients)
    }

    /// A shared handle to one server's client. The map lock is released before
    /// this returns, so a stalled server cannot block commands for another.
    pub fn client(&self, server: &ServerId) -> Option<Arc<Client>> {
        self.clients().get(server).cloned()
    }
}

/// Lock a std mutex even if a panic poisoned it. The shell's std mutexes guard
/// registries and caches that each update changes with one assignment or
/// insert, so the value stays usable, and one panic must not make every later
/// command panic.
pub fn lock<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Connected clients by normalized server identity. Commands share a client
/// through an `Arc` while they await it; removal closes it with [`close`].
#[derive(Default)]
pub struct Clients(BTreeMap<ServerId, ClientSession>);

#[derive(Clone)]
pub struct ClientSession {
    pub client: Arc<Client>,
    /// The local profile that authenticated this session. Sessions resumed in `saved` mode have no slot.
    pub profile_id: Option<String>,
    /// A delayed Cancel must not disconnect a subsequent manual session.
    pub startup_attempt: Option<String>,
}

impl Clients {
    /// Add a connected client. Returns the previous one, which the caller
    /// should [`close`].
    pub fn insert_session(
        &mut self,
        client: Client,
        profile_id: Option<String>,
        startup_attempt: Option<String>,
    ) -> Result<Option<Arc<Client>>, ClientError> {
        let server = client.address().id()?;
        let session = ClientSession {
            client: Arc::new(client),
            profile_id,
            startup_attempt,
        };
        Ok(self.0.insert(server, session).map(|s| s.client))
    }
    #[cfg(test)]
    pub fn insert(&mut self, client: Client) -> Result<Option<Arc<Client>>, ClientError> {
        self.insert_session(client, None, None)
    }
    #[cfg(test)]
    pub fn set_profile(&mut self, server: &ServerId, profile: &str) {
        self.0.get_mut(server).unwrap().profile_id = Some(profile.into());
    }
    pub fn session(&self, server: &ServerId) -> Option<&ClientSession> {
        self.0.get(server)
    }
    pub fn get(&self, server: &ServerId) -> Option<&Arc<Client>> {
        self.session(server).map(|s| &s.client)
    }
    pub fn remove(&mut self, server: &ServerId) -> Option<Arc<Client>> {
        self.0.remove(server).map(|s| s.client)
    }
    pub fn iter(&self) -> impl Iterator<Item = (&ServerId, &Arc<Client>)> {
        self.0.iter().map(|(id, s)| (id, &s.client))
    }
}

/// Stop a removed client now, even while a command still holds a handle to
/// it: its pending commands fail as disconnected and it cannot reconnect
/// (or rejoin voice) later. Waits for the worker when this is the last handle.
pub async fn close(client: Arc<Client>) {
    client.abort();
    if let Ok(client) = Arc::try_unwrap(client) {
        client.close().await;
    }
}
