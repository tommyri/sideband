//! Connection ownership, authentication, bounded commands, and session resume.

use crate::{
    ClientEvent, ConnectionState, Error, StateStore,
    state::WelcomePages,
    storage::{MemoryStorage, Storage},
};
use bytes::Bytes;
use parking_lot::RwLock;
use ss_net::{
    control::{ClientControl, Reply},
    pins::{PinStore, ServerId},
};
use ss_proto::v1::{self, client_envelope::Msg, server_envelope::Msg as Event};
use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    future::Future,
    pin::Pin,
    sync::Arc,
    time::{Duration, SystemTime},
};
use tokio::{
    sync::{broadcast, mpsc, oneshot, watch},
    task::JoinHandle,
    time::{Instant, timeout},
};

pub(crate) const DEADLINE: Duration = Duration::from_secs(10);
const RECONNECT_CLOSE_CODE: u32 = 73;
/// Server application close codes (`02-protocol.md` §1.1) after which the
/// client does not reconnect, whether or not the event sent in front of the
/// close (`Kicked`, `Banned`, `SessionRevoked`) arrived first.
const CLOSE_KICKED: u32 = 3;
const CLOSE_BANNED: u32 = 4;
const CLOSE_SIGNED_OUT: u32 = 6;
/// Server shutting down: reconnect, starting the backoff over.
const CLOSE_SHUTDOWN: u32 = 1;
/// Media rate limit: reconnect, but do not count the session as stable.
const CLOSE_RATE_LIMITED: u32 = 5;
/// Message sends queued while reconnecting, at most. Further sends fail
/// with `Capacity` until the connection is back.
const MAX_PENDING: usize = 100;
/// A session that lasted this long resets the reconnect backoff. Shorter
/// ones keep climbing it, so a server that drops every resume at once is
/// not hammered every two seconds.
const STABLE_SESSION: Duration = Duration::from_secs(30);
/// Longest server-stated wait (`retry_after_ms`) the client honours as given.
const MAX_STATED_WAIT: Duration = Duration::from_mins(10);
/// Bounds for the wait before a rate-limited leave is sent again. The server
/// shows the member in voice until then.
const MIN_LEAVE_RETRY: Duration = Duration::from_millis(10);
const MAX_LEAVE_RETRY: Duration = Duration::from_secs(1);
/// A send whose Ack never came is replayed with its nonce only this long
/// after it first went out. The server deduplicates nonces for five
/// minutes; after that a replay could store the message twice, so its
/// caller gets `Timeout` (outcome unknown) instead. Sends queued while
/// offline never went out and are not limited.
const REPLAY_WINDOW: Duration = Duration::from_mins(4);
/// Pages fetched per channel when resyncing after a reconnect.
const RESYNC_PAGES: usize = 4;
/// `429` refusals one resync page waits out before the resync backs off.
const RESYNC_RATE_LIMITS: u32 = 3;

/// One host, QUIC port, and HTTPS port. HTTPS uses the QUIC identity's pin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerAddr {
    /// Bare DNS hostname or IP address (IPv6 brackets are accepted).
    pub host: String,
    /// QUIC UDP port.
    pub port: u16,
    /// HTTPS TCP port. [`ServerAddr::new`] uses the QUIC port, which is where
    /// `ss-server init`, the Compose files, and NGINX put HTTPS; set it only
    /// for a server whose `bind_http` port differs.
    pub https_port: u16,
}
impl ServerAddr {
    /// Construct and validate the host/port identity. HTTPS uses `port` too.
    pub fn new(host: impl Into<String>, port: u16) -> Result<Self, Error> {
        let host = host
            .into()
            .trim_start_matches('[')
            .trim_end_matches(']')
            .trim_end_matches('.')
            .to_ascii_lowercase();
        ServerId::new(&host, port)?;
        Ok(Self {
            host,
            port,
            https_port: port,
        })
    }
    /// Normalized key for persistence and multi-server ownership.
    pub fn id(&self) -> Result<ServerId, Error> {
        Ok(ServerId::new(&self.host, self.port)?)
    }
}

/// Authentication material; deliberately does not implement Debug.
pub enum Credentials {
    /// Load a saved session from the host's Storage implementation.
    Saved,
    /// Authenticate with a previously issued token.
    Session(String),
    /// Server-scoped membership and device credentials.
    Profile(Box<crate::profile::ProfileCredentials>),
    /// A bot token (`docs/bots.md`). Reconnects use it again; it is never
    /// saved to `Storage`, and HTTPS history needs a session, so a bot's
    /// cached history is not re-read after a reconnect and messages sent in
    /// between stay a gap.
    Bot(String),
}

/// Profile signatures need the verified connection's TLS exporter.
enum Handshake {
    Ready(v1::hello::Auth),
    Profile(Box<crate::profile::ProfileCredentials>),
}

pub(crate) struct Command {
    pub message: Msg,
    pub generation: u64,
    pub replayable: bool,
    /// For `JoinVoice`: how many leaves were requested before it. It replaces
    /// those, and any later leave ends it.
    pub leaves: Option<u64>,
    pub reply: oneshot::Sender<Result<v1::Ack, Error>>,
}

#[derive(Debug, Clone)]
pub(crate) struct IncomingMedia {
    pub bytes: Bytes,
    pub at: std::time::Instant,
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct TransportStats {
    pub rtt: Duration,
    pub lost_packets: u64,
}

#[derive(Clone)]
pub(crate) struct MediaLink {
    pub(crate) diagnostics: Arc<parking_lot::Mutex<crate::diagnostics::History>>,
    pub(crate) video: Arc<parking_lot::Mutex<crate::media::viewer::Hub>>,
    pub(crate) audio_clocks: Arc<parking_lot::Mutex<BTreeMap<u32, crate::media::AudioClock>>>,
    pub(crate) capture_clock: Arc<parking_lot::Mutex<Option<crate::media::AudioClock>>>,
    outgoing: broadcast::Sender<Bytes>,
    incoming: broadcast::Sender<IncomingMedia>,
    stats: Arc<RwLock<TransportStats>>,
    quic: Arc<RwLock<Option<quinn::Connection>>>,
}

impl MediaLink {
    pub(crate) fn new() -> Self {
        let (outgoing, _) = broadcast::channel(256);
        let (incoming, _) = broadcast::channel(512);
        Self {
            video: Arc::default(),
            diagnostics: Arc::default(),
            audio_clocks: Arc::default(),
            capture_clock: Arc::default(),
            outgoing,
            incoming,
            stats: Arc::new(RwLock::new(TransportStats::default())),
            quic: Arc::new(RwLock::new(None)),
        }
    }

    pub fn send(&self, packet: Bytes) {
        let _ = self.outgoing.send(packet);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<IncomingMedia> {
        self.incoming.subscribe()
    }

    pub fn stats(&self) -> TransportStats {
        *self.stats.read()
    }

    pub fn quic(&self) -> Option<quinn::Connection> {
        self.quic.read().clone()
    }

    fn connected(&self, connection: Option<&ss_net::Connection>) {
        *self.quic.write() = connection.map(|value| value.quic().clone());
    }

    /// Datagram I/O and path stats for one connection, on a task of its own.
    /// A command awaiting its Ack, a reconnect step, or a message resync never
    /// delays audio, and each arrival is stamped as it leaves QUIC. Ends when
    /// the connection closes; `Live` also aborts it when dropped.
    fn pump(&self, quic: quinn::Connection) -> JoinHandle<()> {
        let mut outgoing = self.outgoing.subscribe();
        let incoming = self.incoming.clone();
        let video = self.video.clone();
        let link = quic.stable_id();
        let stats = self.stats.clone();
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(Duration::from_millis(500));
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                tokio::select! {
                    packet = quic.read_datagram() => {
                        let Ok(bytes) = packet else { return };
                        let at = std::time::Instant::now();
                        if ss_net::media::is_app_audio(&bytes) {
                            video.lock().offer_audio(link, &bytes, at);
                        } else {
                            let _ = incoming.send(IncomingMedia { bytes, at });
                        }
                    }
                    packet = outgoing.recv() => match packet {
                        Ok(packet) => { let _ = quic.send_datagram(packet); }
                        Err(broadcast::error::RecvError::Lagged(_)) => {}
                        Err(broadcast::error::RecvError::Closed) => return,
                    },
                    _ = tick.tick() => {
                        *stats.write() = TransportStats {
                            rtt: quic.rtt(),
                            lost_packets: quic.stats().path.lost_packets,
                        };
                    }
                }
            }
        })
    }
}

/// Credentials and the trust decision verified by their QUIC connection.
#[derive(Clone)]
pub(crate) struct AuthSession {
    pub token: String,
    /// Ephemeral bearer for this live transport. Never persist it.
    pub http_token: String,
    pub trust: ss_net::pins::TrustPolicy,
    /// `token` is a bot token, not a session token.
    pub bot: bool,
}

/// One independently owned client. Drop aborts its worker, which drops the
/// control router and closes QUIC. No worker retains an Arc back to Client.
pub struct Client {
    pub(crate) commands: mpsc::Sender<Command>,
    pub(crate) store: StateStore,
    pub(crate) events: broadcast::Sender<ClientEvent>,
    pub(crate) auth: Arc<RwLock<Option<AuthSession>>>,
    pub(crate) address: ServerAddr,
    pub(crate) storage: Arc<dyn Storage>,
    pub(crate) media: MediaLink,
    #[cfg(test)]
    pub(crate) clock: Clock,
    /// Counts [`Self::defer_voice_leave`] requests.
    leaves: watch::Sender<u64>,
    worker: JoinHandle<()>,
}

impl Client {
    /// Connect without saving sessions across process lifetimes. An untrusted
    /// or changed certificate returns the ss-net error before credentials leave.
    pub async fn connect(
        address: ServerAddr,
        credentials: Credentials,
        pins: Arc<dyn PinStore>,
    ) -> Result<Self, Error> {
        Self::connect_with_storage(
            address,
            credentials,
            pins,
            Arc::new(MemoryStorage::default()),
        )
        .await
    }

    /// Connect with host persistence. Profile keys are not retained after Welcome.
    pub async fn connect_with_storage(
        address: ServerAddr,
        credentials: Credentials,
        pins: Arc<dyn PinStore>,
        storage: Arc<dyn Storage>,
    ) -> Result<Self, Error> {
        let key = address.id()?;
        let bot = matches!(credentials, Credentials::Bot(_));
        let expected_member = match &credentials {
            Credentials::Profile(profile) => profile.expected_user(),
            _ => None,
        };
        let credential = match credentials {
            Credentials::Saved => {
                let storage = storage.clone();
                let token = tokio::task::spawn_blocking(move || storage.session(&key))
                    .await
                    .map_err(|e| Error::Storage(e.to_string()))??
                    .ok_or(Error::Disconnected)?;
                Handshake::Ready(v1::hello::Auth::SessionToken(token))
            }
            Credentials::Session(token) => Handshake::Ready(v1::hello::Auth::SessionToken(token)),
            Credentials::Bot(token) => Handshake::Ready(v1::hello::Auth::BotToken(token)),
            Credentials::Profile(keys) => Handshake::Profile(keys),
        };
        let (live, welcome) =
            establish(&address, pins.clone(), credential, &storage, false).await?;
        if let Some(member) = expected_member
            && welcome
                .user
                .as_ref()
                .is_none_or(|user| user.id.as_ref() != member.as_bytes())
        {
            return Err(Error::Protocol(
                "the server returned a different profile membership",
            ));
        }
        let store = StateStore::default();
        let pages = store.welcome(&welcome)?;
        if !bot {
            persist(&storage, &address, &welcome.resume_token).await?;
        }
        let auth = Arc::new(RwLock::new(Some(AuthSession {
            bot,
            http_token: live.http_token(&welcome.resume_token)?,
            token: welcome.resume_token,
            trust: live
                .connection
                .trust_policy()
                .ok_or(Error::Protocol("missing verified trust"))?,
        })));
        let (events, _) = broadcast::channel(256);
        let (commands, command_rx) = mpsc::channel(64);
        let media = MediaLink::new();
        let clock = Clock::default();
        let leaves = watch::Sender::new(0);
        let runner = Runner {
            pages,
            leaves: leaves.subscribe(),
            left: 0,
            address: address.clone(),
            pins: pins.clone(),
            storage: storage.clone(),
            store: store.clone(),
            events: events.clone(),
            auth: auth.clone(),
            desired_voice: None,
            typing: HashMap::new(),
            pending: VecDeque::new(),
            media: media.clone(),
            clock: clock.clone(),
        };
        let worker = tokio::spawn(runner.run(live, command_rx));
        Ok(Self {
            commands,
            store,
            events,
            auth,
            address,
            storage,
            media,
            #[cfg(test)]
            clock,
            leaves,
            worker,
        })
    }
    /// Release this connection’s seat as soon as the control stream is
    /// available, and cancel automatic voice return. Never waits. Chat and its
    /// pending messages keep reconnecting.
    ///
    /// This covers every join requested so far, also one that the server has
    /// yet to answer. A later join stays.
    pub fn defer_voice_leave(&self) {
        self.leaves.send_modify(|leaves| *leaves += 1);
    }

    /// Subscribe, then read `state()` to establish a race-free UI baseline.
    pub fn subscribe(&self) -> broadcast::Receiver<ClientEvent> {
        self.events.subscribe()
    }
    /// Cloneable, read-only shared state handle.
    pub fn state(&self) -> StateStore {
        self.store.clone()
    }
    /// The configured server address.
    pub fn address(&self) -> &ServerAddr {
        &self.address
    }
    /// Trust decision from the authenticated transport for this session.
    pub fn verified_trust(&self) -> Option<ss_net::pins::TrustPolicy> {
        self.auth.read().as_ref().map(|auth| auth.trust)
    }
    /// Close and wait for the owning worker to release its resources.
    pub async fn close(mut self) {
        self.worker.abort();
        let _ = (&mut self.worker).await;
    }
    /// Stop the worker without waiting, for hosts that share the client while
    /// commands await it. Pending commands fail with [`Error::Disconnected`]
    /// and no reconnect follows. Dropping the last owner finishes cleanup.
    pub fn abort(&self) {
        self.worker.abort();
    }

    /// Low-level command escape hatch. Hello, paging and Ping belong to the connection
    /// manager; application commands use correlated Ack/Error replies. Message
    /// sends carry an idempotency nonce and may be queued/replayed on reconnect.
    pub async fn command(&self, mut message: Msg) -> Result<v1::Ack, Error> {
        if matches!(
            message,
            Msg::Hello(_) | Msg::Ping(_) | Msg::ListWelcomePage(_)
        ) {
            return Err(Error::Protocol("connection-owned command"));
        }
        let replayable = make_replayable(&mut message);
        let generation = {
            let state = self.store.read();
            if state.connection != ConnectionState::Connected
                && !(replayable
                    && matches!(
                        &state.connection,
                        ConnectionState::Reconnecting { .. } | ConnectionState::Restoring
                    ))
            {
                return Err(Error::Disconnected);
            }
            state.generation
        };
        let (reply, response) = oneshot::channel();
        let leaves = matches!(message, Msg::JoinVoice(_)).then(|| *self.leaves.borrow());
        self.commands
            .try_send(Command {
                message,
                generation,
                replayable,
                leaves,
                reply,
            })
            .map_err(|error| match error {
                mpsc::error::TrySendError::Closed(_) => Error::Disconnected,
                mpsc::error::TrySendError::Full(_) => {
                    Error::Control(ss_net::control::ControlError::Capacity)
                }
            })?;
        response.await.map_err(|_| Error::Disconnected)?
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        self.worker.abort();
        *self.auth.write() = None;
        self.store.connection(ConnectionState::Disconnected);
        let _ = self
            .events
            .send(ClientEvent::Connection(ConnectionState::Disconnected));
    }
}

/// Owns several independent clients. Removing/dropping a client closes it.
#[derive(Default)]
pub struct ClientSet(BTreeMap<ServerId, Client>);
impl ClientSet {
    /// Add a connected client. Returns the previous owner if replacing one.
    pub fn insert(&mut self, client: Client) -> Result<Option<Client>, Error> {
        Ok(self.0.insert(client.address.id()?, client))
    }
    /// Find a connection by normalized server identity.
    pub fn get(&self, server: &ServerId) -> Option<&Client> {
        self.0.get(server)
    }
    /// Remove a client, transferring ownership to the caller.
    pub fn remove(&mut self, server: &ServerId) -> Option<Client> {
        self.0.remove(server)
    }
    /// Iterate active server ids and clients.
    pub fn iter(&self) -> impl Iterator<Item = (&ServerId, &Client)> {
        self.0.iter()
    }
}

struct Live {
    connection: ss_net::Connection,
    control: Option<ClientControl>,
    incoming: mpsc::Receiver<v1::ServerEnvelope>,
    /// Media pump task, started once this connection may carry voice.
    media: Option<JoinHandle<()>>,
}
impl Drop for Live {
    fn drop(&mut self) {
        if let Some(pump) = &self.media {
            pump.abort();
        }
        self.connection.close(0, b"client session ended");
    }
}
impl Live {
    fn http_token(&self, session: &str) -> Result<String, Error> {
        let grant = ss_net::http_grant(self.connection.quic())
            .ok_or(Error::Protocol("missing HTTP connection grant"))?;
        Ok(format!("{session}.{grant}"))
    }

    fn control(&self) -> &ClientControl {
        self.control
            .as_ref()
            .expect("establish installs the router before returning Live")
    }
    fn start_media(&mut self, link: &MediaLink) {
        if self.media.is_none() {
            self.media = Some(link.pump(self.connection.quic().clone()));
        }
    }
}

async fn establish(
    address: &ServerAddr,
    pins: Arc<dyn PinStore>,
    handshake: Handshake,
    storage: &Arc<dyn Storage>,
    reconnect: bool,
) -> Result<(Live, v1::Welcome), Error> {
    timeout(DEADLINE, async {
        let connection = ss_net::client::connect(&address.host, address.port, pins).await?;
        let auth = match handshake {
            Handshake::Ready(auth) => auth,
            Handshake::Profile(keys) => {
                let mut binding = [0; 32];
                connection
                    .quic()
                    .export_keying_material(&mut binding, ss_proto::profile::EXPORTER_LABEL, &[])
                    .map_err(|_| Error::Protocol("profile TLS channel binding unavailable"))?;
                keys.hello(&address.id()?, &binding)?
            }
        };
        let mut live = Live {
            connection,
            control: None,
            incoming: mpsc::channel(1).1,
            media: None,
        };
        let (control, incoming) = ClientControl::start(live.connection.open_control().await?);
        live.control = Some(control);
        live.incoming = incoming;
        let paged_welcome = !matches!(auth, v1::hello::Auth::BotToken(_));
        let mut response = live
            .control()
            .request(Msg::Hello(v1::Hello {
                protocol_version: ss_proto::PROTOCOL_VERSION,
                client_name: "Sideband".into(),
                client_version: env!("CARGO_PKG_VERSION").into(),
                os: std::env::consts::OS.into(),
                auth: Some(auth),
                paged_welcome,
                server_password: String::new(),
            }))
            .await?;
        // A bot never answers a member challenge. Only consult the credential
        // store after the verified peer has actually required a password.
        if paged_welcome
            && let Some(Event::Error(error)) = &response.msg
            && error.code == i32::from(v1::ErrorCode::ServerPasswordRequired)
            && let Some(answer) = password_answer(address, storage, reconnect).await?
        {
            response = live.control().request(answer).await?;
        }
        match response.msg {
            Some(Event::Welcome(welcome)) if !welcome.resume_token.is_empty() => {
                if !paged_welcome && welcome.paging.is_some() {
                    return Err(Error::Protocol("unexpected paged Welcome"));
                }
                Ok((live, welcome))
            }
            Some(Event::Error(error)) => Err(error.into()),
            _ => Err(Error::Protocol(
                "expected authenticated Welcome with session token",
            )),
        }
    })
    .await
    .map_err(|_| Error::Timeout)?
}

async fn password_answer(
    address: &ServerAddr,
    storage: &Arc<dyn Storage>,
    reconnect: bool,
) -> Result<Option<Msg>, Error> {
    let storage = Arc::clone(storage);
    let server = address.id()?;
    let password = tokio::task::spawn_blocking(move || storage.server_password(&server, reconnect))
        .await
        .map_err(|_| Error::Storage("could not check server password".into()))??;
    Ok(password.map(|server_password| {
        Msg::Hello(v1::Hello {
            protocol_version: ss_proto::PROTOCOL_VERSION,
            server_password,
            ..Default::default()
        })
    }))
}

async fn persist(
    storage: &Arc<dyn Storage>,
    address: &ServerAddr,
    token: &str,
) -> Result<(), Error> {
    let storage = storage.clone();
    let address = address.clone();
    let token = token.to_owned();
    tokio::task::spawn_blocking(move || {
        storage.save_session(&address.id()?, &token)?;
        storage.save_last_server(&address)
    })
    .await
    .map_err(|e| Error::Storage(e.to_string()))?
}

fn is_new_live_message(view: &crate::State, message: &v1::Message) -> bool {
    let Ok(channel) = ss_core::Id::try_from(message.channel_id.as_ref()) else {
        return false;
    };
    // A message a resync page brought in before its own live event is still
    // new: the page is read from the database and can overtake the event.
    let unannounced = |cache: &crate::state::MessageCache| {
        ss_core::Id::try_from(message.id.as_ref()).is_ok_and(|key| cache.unannounced(key))
    };
    !view.messages.get(&channel).is_some_and(|cache| {
        cache
            .ordered()
            .iter()
            .chain(cache.deleted().iter())
            .any(|cached| cached.id == message.id)
            && !unannounced(cache)
    }) && view
        .conversation(channel)
        .is_none_or(|channel| channel.last_message_id.as_ref() != Some(&message.id))
}

/// The message this event deleted or gave a new text. An update also brings a
/// link preview or drops an expired file, which leaves `edited_at` as it was:
/// absent unless the message was edited before. An edited message then counts
/// again, which is harmless. The cached text cannot tell them apart, because a
/// history page can overtake the event.
fn revised_message(event: &Event) -> Option<ss_core::Id> {
    let message = match event {
        Event::MessageUpdated(update) => update.message.as_ref().filter(|m| m.edited_at.is_some()),
        Event::MessageDeleted(delete) => delete.message.as_ref(),
        _ => None,
    }?;
    ss_core::Id::try_from(message.id.as_ref()).ok()
}

struct Runner {
    pages: Option<WelcomePages>,
    address: ServerAddr,
    pins: Arc<dyn PinStore>,
    storage: Arc<dyn Storage>,
    store: StateStore,
    events: broadcast::Sender<ClientEvent>,
    auth: Arc<RwLock<Option<AuthSession>>>,
    desired_voice: Option<v1::JoinVoice>,
    leaves: watch::Receiver<u64>,
    /// How many of the requested leaves are done or replaced by a join.
    left: u64,
    typing: HashMap<Vec<u8>, Instant>,
    pending: VecDeque<Pending>,
    media: MediaLink,
    clock: Clock,
}

/// A replayable command waiting for the connection. `sent` is when it
/// first went out; `None` if it never reached the server.
struct Pending {
    command: Command,
    sent: Option<ClockSample>,
}

/// The one request whose Ack the connection loop is waiting for. Commands run
/// one at a time, in order; the wait is a select branch like any other.
struct InFlight<'a> {
    request: Request,
    sent: ClockSample,
    reply: Pin<Box<dyn Future<Output = Result<v1::Ack, Error>> + Send + 'a>>,
}

enum Request {
    Command(Box<Command>),
    /// Covers this many of the leaves requested so far.
    Leave(u64),
}

/// Why reconnect setup stopped when the server removed this session. The state
/// says so already.
const REMOVED: &str = "session removed by server";

impl Runner {
    fn status(&self, state: ConnectionState) {
        self.store.connection(state.clone());
        let _ = self.events.send(ClientEvent::Connection(state));
    }
    fn event(&mut self, event: v1::ServerEnvelope) -> Result<bool, Error> {
        let message = event.msg.ok_or(Error::Protocol("empty event"))?;
        if let Some(pages) = &mut self.pages {
            pages.observe(&message)?;
        }
        if let Event::VoiceStateUpdated(update) = &message {
            self.follow_own_voice(update);
        }
        let received = match &message {
            v1::server_envelope::Msg::MessageCreated(created) => created
                .message
                .as_ref()
                .filter(|message| is_new_live_message(&self.store.read(), message))
                .cloned(),
            _ => None,
        };
        let revised = revised_message(&message);
        let pins = match &message {
            Event::MessagePinned(e) => Some(&e.channel_id),
            Event::MessageUnpinned(e) => Some(&e.channel_id),
            _ => None,
        }
        .and_then(|channel| ss_core::Id::try_from(channel.as_ref()).ok());
        let route = match &message {
            Event::TrackAdded(t) => Some((t.track_id, t.media_id, t.app_audio)),
            Event::TrackRemoved(t) => Some((t.track_id, 0, false)),
            _ => None,
        };
        let event = self.store.apply(message)?;
        if let Some((id, media, audio)) = route {
            self.media.video.lock().update(id, media, audio);
        }
        let removed = matches!(event, ClientEvent::Removed { .. });
        let _ = self.events.send(event);
        if let Some(message) = revised {
            let _ = self.events.send(ClientEvent::MessageRevised { message });
        }
        if let Some(channel) = pins {
            let _ = self.events.send(ClientEvent::PinsChanged { channel });
        }
        if let Some(message) = received
            && let (Ok(channel), Ok(message)) = (
                ss_core::Id::try_from(message.channel_id.as_ref()),
                ss_core::Id::try_from(message.id.as_ref()),
            )
        {
            let _ = self
                .events
                .send(ClientEvent::MessageReceived { channel, message });
        }
        Ok(removed)
    }
    async fn run(mut self, mut live: Live, mut commands: mpsc::Receiver<Command>) {
        live.start_media(&self.media);
        self.media.connected(Some(&live.connection));
        let mut resync = None;
        // Reconnect attempts since the last stable session; sets the backoff.
        let mut level = 0_u32;
        loop {
            let started = Instant::now();
            let outcome = self
                .connected(&mut live, &mut commands, resync.take())
                .await;
            // Read first: quinn's `close` replaces the peer's reason.
            let code = close_code(live.connection.quic());
            let cause = match (code, &outcome) {
                (Some(CLOSE_SHUTDOWN), _) => "Server shut down",
                (Some(CLOSE_RATE_LIMITED), _) => "Media rate limited",
                (Some(CLOSE_KICKED), _) => "Removed from server",
                (Some(CLOSE_BANNED), _) => "Banned from server",
                (Some(CLOSE_SIGNED_OUT), _) => "Session revoked",
                (_, Ok(())) => "Session ended",
                (_, Err(Error::Timeout)) => "Request timed out",
                (_, Err(Error::Protocol(_))) => "Protocol error",
                (_, Err(Error::Server { .. })) => "Server refused session",
                _ => "Connection interrupted",
            };
            self.media.diagnostics.lock().disconnected(cause);
            if outcome.as_ref().is_err_and(|error| !terminal(error)) {
                live.connection
                    .close(RECONNECT_CLOSE_CODE, b"client reconnecting");
            }
            // An announced shutdown starts the backoff over: the server is
            // restarting, not dropping this client. Otherwise only a stable
            // session does, and never a media rate-limit close.
            if code == Some(CLOSE_SHUTDOWN)
                || (started.elapsed() >= STABLE_SESSION && code != Some(CLOSE_RATE_LIMITED))
            {
                level = 0;
            }
            self.media.connected(None);
            self.pages = None;
            drop(live);
            match outcome {
                Ok(()) => {
                    self.status(ConnectionState::Disconnected);
                    return;
                }
                Err(ref error) if terminal(error) => {
                    self.status(ConnectionState::Failed(error.into()));
                    return;
                }
                Err(_) => {}
            }
            let Some((next, next_resync)) = self.reconnect(&mut commands, &mut level).await else {
                return;
            };
            live = next;
            resync = next_resync;
        }
    }
    /// Resume the session until it works, a refusal is final, or the host
    /// drops the client. A `RATE_LIMITED` refusal waits as long as the
    /// server says; other failures back off from `level`.
    async fn reconnect(
        &mut self,
        commands: &mut mpsc::Receiver<Command>,
        level: &mut u32,
    ) -> Option<(Live, Option<Resync>)> {
        let session = self.auth.read().clone();
        let Some(session) = session else {
            self.status(ConnectionState::Disconnected);
            return None;
        };
        let mut token = session.token;
        let mut attempt = 0_u32;
        let mut stated = None;
        loop {
            attempt = attempt.saturating_add(1);
            *level = level.saturating_add(1);
            let delay = stated.take().map_or_else(|| backoff(*level), stated_delay);
            let reconnecting = ConnectionState::Reconnecting { attempt, delay };
            self.status(reconnecting.clone());
            while_reconnecting(tokio::time::sleep(delay), commands, &mut self.pending).await?;
            let result = while_reconnecting(
                establish(
                    &self.address,
                    self.pins.clone(),
                    Handshake::Ready(if session.bot {
                        v1::hello::Auth::BotToken(token.clone())
                    } else {
                        v1::hello::Auth::ResumeToken(token.clone())
                    }),
                    &self.storage,
                    true,
                ),
                commands,
                &mut self.pending,
            )
            .await?;
            let error = match result {
                Ok((mut next, welcome)) => {
                    let floors = self.store.resync_floors();
                    match self
                        .resume(&mut next, &welcome, reconnecting, &mut token, commands)
                        .await
                    {
                        Ok(trust) => {
                            let resync = self.reopened(trust, floors);
                            return Some((next, resync));
                        }
                        Err(error) => {
                            self.media.connected(None);
                            drop(next);
                            error
                        }
                    }
                }
                Err(error) => error,
            };
            if matches!(error, Error::Protocol(REMOVED)) {
                self.status(ConnectionState::Disconnected);
                return None;
            }
            if terminal(&error) {
                self.status(ConnectionState::Failed((&error).into()));
                return None;
            }
            stated = match error {
                Error::Server { retry_after, .. } => retry_after,
                _ => None,
            };
        }
    }
    /// Whether this client signed in with a bot token.
    fn bot(&self) -> bool {
        self.auth.read().as_ref().is_some_and(|session| session.bot)
    }
    /// Install a resumed session and rejoin voice before `Connected`. The
    /// message resync is not part of this: it runs once connected.
    async fn resume(
        &mut self,
        next: &mut Live,
        welcome: &v1::Welcome,
        reconnecting: ConnectionState,
        token: &mut String,
        commands: &mut mpsc::Receiver<Command>,
    ) -> Result<ss_net::pins::TrustPolicy, Error> {
        self.pages = self.store.install(welcome, reconnecting)?;
        let bot = self.bot();
        if !bot {
            let (storage, address) = (self.storage.clone(), self.address.clone());
            self.draining(
                &mut next.incoming,
                persist(&storage, &address, &welcome.resume_token),
            )
            .await?;
        }
        token.clone_from(&welcome.resume_token);
        let trust = next
            .connection
            .trust_policy()
            .ok_or(Error::Protocol("missing verified trust"))?;
        *self.auth.write() = Some(AuthSession {
            http_token: next.http_token(&welcome.resume_token)?,
            token: welcome.resume_token.clone(),
            trust,
            bot,
        });
        self.status(ConnectionState::Restoring);
        if !self.leaving() {
            self.restore_voice(next, commands).await?;
        }
        // Leave can arrive while the server is answering the automatic join.
        if self.leaving() {
            let control = next.control.as_ref().ok_or(Error::Disconnected)?;
            let InFlight { request, reply, .. } = self.leave(control);
            let result = self.draining(&mut next.incoming, reply).await;
            if let Request::Leave(leaves) = request {
                // The connection loop repeats a leave that was rate-limited.
                self.released(leaves, result)?;
            }
        }
        // Publish the live state as media starts, even if an older send still awaits its Ack.
        self.typing.clear();
        self.media.connected(Some(&next.connection));
        self.media.diagnostics.lock().reconnected();
        next.start_media(&self.media);
        let _ = self.events.send(ClientEvent::Resynced);
        self.status(ConnectionState::Connected);
        self.flush_pending(next).await?;
        Ok(trust)
    }
    /// Start fetching messages missed while offline, alongside live events and audio.
    fn reopened(
        &self,
        trust: ss_net::pins::TrustPolicy,
        floors: Vec<(ss_core::Id, ss_core::Id)>,
    ) -> Option<Resync> {
        // History pages take a session bearer; a bot keeps its cache.
        if self.bot() || floors.is_empty() {
            return None;
        }
        let address = self.address.clone();
        let token = self.auth.read().as_ref()?.http_token.clone();
        Some(Resync::start(
            move || crate::history::History::new(&address, trust, &token),
            self.store.clone(),
            floors,
            self.events.clone(),
        ))
    }
    /// Serve one live connection until it ends. A message send whose Ack
    /// never arrived is queued for replay with its nonce.
    async fn connected(
        &mut self,
        live: &mut Live,
        commands: &mut mpsc::Receiver<Command>,
        mut resync: Option<Resync>,
    ) -> Result<(), Error> {
        let Live {
            connection,
            control,
            incoming,
            ..
        } = live;
        let control = control.as_ref().ok_or(Error::Disconnected)?;
        let quic = connection.quic().clone();
        let mut inflight = None;
        let outcome = self
            .serve(
                control,
                &quic,
                incoming,
                commands,
                &mut resync,
                &mut inflight,
            )
            .await;
        if let Some(InFlight {
            request: Request::Command(command),
            sent,
            ..
        }) = inflight
            && command.replayable
        {
            self.pending.push_front(Pending {
                command: *command,
                sent: Some(sent),
            });
        }
        outcome
    }
    /// The connection loop. Every source is its own branch and no branch
    /// awaits another, so a slow Ack holds up neither events nor the
    /// heartbeat. Datagrams are not here at all: see [`MediaLink::pump`].
    async fn serve<'a>(
        &mut self,
        control: &'a ClientControl,
        quic: &quinn::Connection,
        incoming: &mut mpsc::Receiver<v1::ServerEnvelope>,
        commands: &mut mpsc::Receiver<Command>,
        resync: &mut Option<Resync>,
        inflight: &mut Option<InFlight<'a>>,
    ) -> Result<(), Error> {
        let mut heartbeat = tokio::time::interval(Duration::from_secs(1));
        heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut last_tick = self.clock.sample();
        // Keep one request alive across select iterations. It borrows this
        // control stream and is cancelled when we stop serving it.
        let page = welcome_page(control, self.pages.as_ref().and_then(WelcomePages::request));
        tokio::pin!(page);
        let mut leaves = self.leaves.clone();
        // Not before this, after the server refused a leave for now.
        let mut leave_at = Instant::now();
        loop {
            // Before the next command, which can be a new join.
            let leaving = inflight.is_none() && self.leaving();
            if leaving && leave_at <= Instant::now() {
                *inflight = Some(self.leave(control));
            }
            tokio::select! {
                _ = heartbeat.tick() => {
                    let now = self.clock.sample();
                    if clock_jumped(last_tick, now) {
                        return Err(Error::Disconnected);
                    }
                    last_tick = now;
                }
                _ = quic.closed() => return self.ended(quic, incoming),
                // Go around again, to release the seat.
                Ok(()) = leaves.changed(), if inflight.is_none() => {}
                () = tokio::time::sleep_until(leave_at), if leaving && inflight.is_none() => {}
                event = incoming.recv() => {
                    let Some(event) = event else { return self.ended(quic, incoming) };
                    if self.live_event(event, resync)? { return Ok(()); }
                }
                result = &mut page, if self.pages.is_some() => {
                    // The router delivers Acks separately. Apply already
                    // queued events first, including removal and revocation.
                    for _ in 0..incoming.len() {
                        let Ok(event) = incoming.try_recv() else { break };
                        if self.live_event(event, resync)? { return Ok(()); }
                    }
                    if quic.close_reason().is_some() {
                        return self.ended(quic, incoming);
                    }
                    // An out-of-process revocation can be found by this
                    // request before a SessionRevoked notice reaches us.
                    if matches!(&result, Err(Error::Server { code, .. })
                        if *code == i32::from(v1::ErrorCode::Unauthenticated)) {
                        self.removed(false, true, "signed out: this session was ended");
                        return Ok(());
                    }
                    self.apply_welcome_page(result?)?;
                    page.set(welcome_page(control, self.pages.as_ref().and_then(WelcomePages::request)));
                }
                result = reply(inflight), if inflight.is_some() => {
                    match inflight.take() {
                        Some(InFlight { request: Request::Command(command), sent, .. }) => {
                            self.finish(*command, sent, result)?;
                        }
                        Some(InFlight { request: Request::Leave(leaves), .. }) => {
                            // The close can be why there is no answer.
                            let closed = !matches!(result, Ok(_) | Err(Error::Server { .. }))
                                && quic.close_reason().is_some();
                            if closed {
                                return self.ended(quic, incoming);
                            }
                            if let Some(wait) = self.released(leaves, result)? {
                                leave_at = Instant::now() + wait;
                            }
                        }
                        None => {}
                    }
                }
                command = commands.recv(), if inflight.is_none() => {
                    let Some(command) = command else { return Ok(()); };
                    *inflight = self.begin(control, command);
                }
                page = next_page(resync), if resync.is_some() => match (page, resync.as_ref()) {
                    (Some(page), Some(active)) => {
                        let ResyncPage { channel, span, messages, merged } = page;
                        let live = active.live.take();
                        let messages = reconcile(&live, messages);
                        let held = |key: &ss_core::Id| live.contains_key(key);
                        let result =
                            self.store.resync(active.generation, channel, span, messages, held);
                        if result.is_ok() {
                            let _ = self.events.send(ClientEvent::MessagesChanged { channel });
                        }
                        let _ = merged.send(result.is_ok());
                    }
                    _ => *resync = None,
                },
            }
        }
    }
    fn live_event(
        &mut self,
        event: v1::ServerEnvelope,
        resync: &mut Option<Resync>,
    ) -> Result<bool, Error> {
        if let Some(active) = resync {
            active.live.observe(&event);
        }
        self.event(event)
    }

    fn apply_welcome_page(&mut self, page: v1::WelcomePage) -> Result<(), Error> {
        let pages = self.pages.as_mut().ok_or(Error::StateChanged)?;
        if let Some(event) = self.store.welcome_page(pages, page)? {
            let _ = self.events.send(event);
        }
        if pages.complete() {
            self.pages = None;
        }
        Ok(())
    }

    /// The connection is gone. Frames already read still count (a queued
    /// `Kicked` says more than a close code); then the server's close code
    /// tells a kick, ban or sign-out, which end the session, from a
    /// shutdown, slow-consumer or rate-limit close, which reconnect.
    fn ended(
        &mut self,
        quic: &quinn::Connection,
        incoming: &mut mpsc::Receiver<v1::ServerEnvelope>,
    ) -> Result<(), Error> {
        while let Ok(event) = incoming.try_recv() {
            if self.event(event)? {
                return Ok(());
            }
        }
        let (banned, signed_out, reason) = match close_code(quic) {
            Some(CLOSE_KICKED) => (false, false, "Kicked from the server"),
            Some(CLOSE_BANNED) => (true, false, "Banned from the server"),
            Some(CLOSE_SIGNED_OUT) => (false, true, "Signed out"),
            _ => return Err(Error::Disconnected),
        };
        self.removed(banned, signed_out, reason);
        Ok(())
    }

    fn removed(&self, banned: bool, signed_out: bool, reason: &str) {
        self.store.removed();
        let _ = self.events.send(ClientEvent::Removed {
            banned,
            signed_out,
            cause: v1::SignOutCause::Unspecified,
            reason: reason.to_owned(),
        });
    }
    /// Send `command`, or answer it at once when it is stale or throttled.
    fn begin<'a>(&self, control: &'a ClientControl, command: Command) -> Option<InFlight<'a>> {
        if command.reply.is_closed() {
            return None;
        }
        if command
            .leaves
            .is_some_and(|before| before < *self.leaves.borrow())
        {
            let _ = command.reply.send(Err(Error::Disconnected));
            return None;
        }
        if command.generation != self.store.read().generation && !command.replayable {
            let _ = command.reply.send(Err(Error::Disconnected));
            return None;
        }
        if let Msg::Typing(typing) = &command.message
            && self
                .typing
                .get(typing.channel_id.as_ref())
                .is_some_and(|last| last.elapsed() < Duration::from_secs(5))
        {
            let _ = command.reply.send(Ok(v1::Ack {
                request_id: 0,
                result: Some(v1::ack::Result::Empty(v1::Empty {})),
            }));
            return None;
        }
        let reply = Box::pin(call(control, command.message.clone()));
        Some(InFlight {
            request: Request::Command(Box::new(command)),
            sent: self.clock.sample(),
            reply,
        })
    }
    /// Deliver a command's outcome. `Err` ends this connection.
    fn finish(
        &mut self,
        command: Command,
        sent: ClockSample,
        result: Result<v1::Ack, Error>,
    ) -> Result<(), Error> {
        if result.is_ok() {
            self.accepted(&command);
        }
        let stop = result
            .as_ref()
            .err()
            .is_some_and(|error| !matches!(error, Error::Server { .. }) && terminal(error));
        let retry = result
            .as_ref()
            .err()
            .is_some_and(|e| !matches!(e, Error::Server { .. }));
        if retry && command.replayable {
            self.pending.push_back(Pending {
                command,
                sent: Some(sent),
            });
            return Err(Error::Disconnected);
        }
        let _ = command.reply.send(result);
        if stop {
            return Err(Error::Protocol("command ended the session"));
        }
        if retry {
            return Err(Error::Disconnected);
        }
        Ok(())
    }
    /// Run one command during reconnect setup, before the connection loop.
    /// Audio is unaffected because the media pump is its own task.
    async fn execute(&mut self, live: &mut Live, message: Msg) -> Result<v1::Ack, Error> {
        let Live {
            control, incoming, ..
        } = live;
        let control = control.as_ref().ok_or(Error::Disconnected)?;
        self.draining(incoming, call(control, message)).await
    }
    /// Await one reconnect-setup step while applying events. The router
    /// waits for room when its event queue is full, and a reply behind those
    /// events waits with them: a step that awaited a reply without draining
    /// would stall until the server closed it as a slow consumer.
    async fn draining<T>(
        &mut self,
        incoming: &mut mpsc::Receiver<v1::ServerEnvelope>,
        step: impl Future<Output = Result<T, Error>>,
    ) -> Result<T, Error> {
        tokio::pin!(step);
        loop {
            tokio::select! {
                result = &mut step => return result,
                event = incoming.recv() => {
                    if self.event(event.ok_or(Error::Disconnected)?)? {
                        return Err(Error::Protocol(REMOVED));
                    }
                }
            }
        }
    }
    async fn flush_pending(&mut self, live: &mut Live) -> Result<(), Error> {
        while let Some(Pending { command, sent }) = self.pending.pop_front() {
            if command.reply.is_closed() {
                continue;
            }
            let now = self.clock.sample();
            if sent.is_some_and(|sent| since(sent, now) > REPLAY_WINDOW) {
                // The server may have stored it and forgotten the nonce.
                let _ = command.reply.send(Err(Error::Timeout));
                continue;
            }
            let result = self.execute(live, command.message.clone()).await;
            if result
                .as_ref()
                .err()
                .is_some_and(|error| !matches!(error, Error::Server { .. }))
            {
                self.pending.push_front(Pending {
                    command,
                    sent: Some(sent.unwrap_or(now)),
                });
                return Err(Error::Disconnected);
            }
            if result.is_ok() {
                self.accepted(&command);
            }
            let _ = command.reply.send(result);
        }
        Ok(())
    }
    /// A leave was requested that no later join has replaced.
    fn leaving(&self) -> bool {
        self.left < *self.leaves.borrow()
    }
    /// Give the seat back. LeaveVoice is idempotent and applies only to this
    /// connection's seat.
    fn leave<'a>(&mut self, control: &'a ClientControl) -> InFlight<'a> {
        self.desired_voice = None;
        InFlight {
            request: Request::Leave(*self.leaves.borrow()),
            sent: self.clock.sample(),
            reply: Box::pin(call(control, Msg::LeaveVoice(v1::LeaveVoice {}))),
        }
    }
    /// Note the answer to a leave that covers the first `leaves` requests.
    /// Returns how long to wait before it is sent again, if the server had too
    /// many commands just now; often those are quick joins and leaves.
    fn released(
        &mut self,
        leaves: u64,
        result: Result<v1::Ack, Error>,
    ) -> Result<Option<Duration>, Error> {
        match result {
            Ok(_) => {}
            Err(error) if rate_limited(&error) => {
                let wait = stated_wait(&error).unwrap_or(MAX_LEAVE_RETRY);
                return Ok(Some(wait.clamp(MIN_LEAVE_RETRY, MAX_LEAVE_RETRY)));
            }
            Err(Error::Server { message, .. }) => {
                let _ = self.events.send(ClientEvent::Notice(format!(
                    "Voice stopped locally. The server refused to release the seat: {message}"
                )));
            }
            Err(error) => return Err(error),
        }
        self.left = self.left.max(leaves);
        Ok(None)
    }
    /// Rejoin voice after a reconnect, unless the server kept this
    /// connection's seat (a resumed lease) or the account's seat is now on
    /// another device. The server gives a user one seat, so joining again
    /// would take it back from that device.
    async fn restore_voice(
        &mut self,
        live: &mut Live,
        commands: &mut mpsc::Receiver<Command>,
    ) -> Result<(), Error> {
        let Some(join) = self.desired_voice.clone() else {
            return Ok(());
        };
        match self.resumed_seat(&join) {
            ResumedSeat::Kept(seat) => {
                self.desired_voice = Some(seat);
                return Ok(());
            }
            ResumedSeat::OtherDevice => {
                self.desired_voice = None;
                let _ = self.events.send(ClientEvent::Notice(
                    "Voice continued on another device".to_owned(),
                ));
                return Ok(());
            }
            ResumedSeat::Gone => {}
        }
        match self.rejoin_with_chat(live, join, commands).await {
            Ok(_) => Ok(()),
            Err(Error::Server { message, .. }) => {
                self.desired_voice = None;
                let _ = self.events.send(ClientEvent::Notice(format!(
                    "Could not rejoin voice: {message}"
                )));
                Ok(())
            }
            Err(error) => Err(error),
        }
    }
    /// An authenticated chat can send during a slow voice rejoin. Preserve message
    /// order when a send from the previous connection still needs nonce replay.
    async fn rejoin_with_chat(
        &mut self,
        live: &mut Live,
        join: v1::JoinVoice,
        commands: &mut mpsc::Receiver<Command>,
    ) -> Result<v1::Ack, Error> {
        let control = live.control.as_ref().ok_or(Error::Disconnected)?;
        let joining = call(control, Msg::JoinVoice(join));
        tokio::pin!(joining);
        loop {
            tokio::select! {
                biased;
                result = &mut joining => return result,
                frame = live.incoming.recv() => {
                    if self.event(frame.ok_or(Error::Disconnected)?)? {
                        return Err(Error::Protocol(REMOVED));
                    }
                }
                command = commands.recv(), if self.pending.is_empty() => {
                    let command = command.ok_or(Error::Disconnected)?;
                    if !command.replayable {
                        let _ = command.reply.send(Err(Error::Disconnected));
                        continue;
                    }
                    if command.reply.is_closed() { continue; }
                    let sent = self.clock.sample();
                    let result = self.draining(&mut live.incoming, call(control, command.message.clone())).await;
                    self.finish(command, sent, result)?;
                }
            }
        }
    }
    /// Where the account's voice seat is in a freshly installed snapshot.
    fn resumed_seat(&self, join: &v1::JoinVoice) -> ResumedSeat {
        let state = self.store.read();
        let Some(user) = state.own_user.as_ref().map(|user| &user.id) else {
            return ResumedSeat::Gone;
        };
        let seated = |voice: &&v1::VoiceState| voice.user_id == *user && voice.channel_id.is_some();
        let Some(conn) = state.own_conn else {
            // Older servers do not say which connection is ours: match the
            // user and channel only.
            return if state
                .voice_states
                .values()
                .filter(seated)
                .any(|voice| voice.channel_id.as_ref() == Some(&join.channel_id))
            {
                ResumedSeat::Kept(join.clone())
            } else {
                ResumedSeat::Gone
            };
        };
        if let Some(voice) = state.voice_states.get(&conn).filter(seated) {
            // A moderator may have moved the leased seat while we were away.
            return ResumedSeat::Kept(v1::JoinVoice {
                channel_id: voice.channel_id.clone().unwrap_or_default(),
                self_mute: voice.self_mute,
                self_deaf: voice.self_deaf,
            });
        }
        if state.voice_states.values().any(|voice| seated(&voice)) {
            ResumedSeat::OtherDevice
        } else {
            ResumedSeat::Gone
        }
    }
    /// Keep the channel to restore in step with what the server says about
    /// this connection's seat: a moderator move changes it, and a removal
    /// (another device took the seat, a kick, lost access) clears it.
    fn follow_own_voice(&mut self, update: &v1::VoiceStateUpdated) {
        let own = self.store.read().own_conn;
        if own.is_none() || crate::state::id(&update.conn_id).ok() != own {
            return;
        }
        self.desired_voice = update.channel_id.clone().map(|channel_id| v1::JoinVoice {
            channel_id,
            self_mute: update.self_mute,
            self_deaf: update.self_deaf,
        });
    }
    fn accepted(&mut self, command: &Command) {
        match &command.message {
            Msg::JoinVoice(join) => {
                // A leave requested while the server was answering still counts.
                self.left = self.left.max(command.leaves.unwrap_or_default());
                self.desired_voice = Some(join.clone());
            }
            Msg::LeaveVoice(_) => self.desired_voice = None,
            Msg::SetVoiceState(state) => {
                if let Some(join) = &mut self.desired_voice {
                    join.self_mute = state.self_mute;
                    join.self_deaf = state.self_deaf;
                }
            }
            Msg::Typing(typing) => {
                self.typing
                    .insert(typing.channel_id.to_vec(), Instant::now());
            }
            _ => {}
        }
    }
}

/// The account's voice seat after a resume, from the new snapshot.
enum ResumedSeat {
    /// This connection still holds it; restore this channel from now on.
    Kept(v1::JoinVoice),
    /// Another device signed in to the account holds it.
    OtherDevice,
    /// No seat: join again.
    Gone,
}

async fn while_reconnecting<T>(
    future: impl std::future::Future<Output = T>,
    commands: &mut mpsc::Receiver<Command>,
    pending: &mut VecDeque<Pending>,
) -> Option<T> {
    tokio::pin!(future);
    loop {
        tokio::select! {
            result = &mut future => return Some(result),
            command = commands.recv() => {
                let command = command?;
                if !command.replayable {
                    let _ = command.reply.send(Err(Error::Disconnected));
                } else if pending.len() >= MAX_PENDING {
                    let _ = command.reply.send(Err(Error::Control(
                        ss_net::control::ControlError::Capacity,
                    )));
                } else {
                    pending.push_back(Pending { command, sent: None });
                }
            }
        }
    }
}
/// Whether `error` ends reconnecting. Of the server's refusals only the
/// account and version ones are final; a `RATE_LIMITED` resume, or one the
/// server failed to answer, is tried again (`02-protocol.md` §1.1).
fn terminal(error: &Error) -> bool {
    if let Error::Server { code, .. } = error {
        return matches!(
            v1::ErrorCode::try_from(*code),
            Ok(v1::ErrorCode::Unauthenticated
                | v1::ErrorCode::Banned
                | v1::ErrorCode::Forbidden
                | v1::ErrorCode::ServerPasswordRequired
                | v1::ErrorCode::ServerPasswordInvalid
                | v1::ErrorCode::ProtocolVersion)
        );
    }
    matches!(
        error,
        Error::Protocol(_)
            | Error::Control(
                ss_net::control::ControlError::Protocol(_)
                    | ss_net::control::ControlError::Frame(_)
            )
            | Error::Storage(_)
            | Error::Network(
                ss_net::Error::Untrusted { .. }
                    | ss_net::Error::FingerprintChanged { .. }
                    | ss_net::Error::Config(_)
            )
    )
}
/// The application close code the peer closed with, if it did.
fn close_code(quic: &quinn::Connection) -> Option<u32> {
    match quic.close_reason()? {
        quinn::ConnectionError::ApplicationClosed(close) => {
            u32::try_from(close.error_code.into_inner()).ok()
        }
        _ => None,
    }
}
/// A uniformly random number of milliseconds in `0..=max`.
fn random_millis(max: u64) -> u64 {
    let mut bytes = [0; 8];
    let _ = getrandom::fill(&mut bytes);
    u64::from_le_bytes(bytes) % (max + 1)
}
/// 2, 4, 8, 16, then 24 s, each plus up to a quarter more. The first
/// attempt waits 2–2.5 s and none more than 30 s. The jitter stays at the
/// cap, so clients that lost one server do not come back in lockstep.
fn backoff(attempt: u32) -> Duration {
    let base = (2_000_u64 << attempt.saturating_sub(1).min(4)).min(24_000);
    Duration::from_millis(base + random_millis(base / 4))
}
/// A server-stated wait, plus up to a quarter more so clients refused
/// together spread out. Never shorter than the wait.
fn stated_delay(wait: Duration) -> Duration {
    let wait = wait.min(MAX_STATED_WAIT);
    let millis = u64::try_from(wait.as_millis()).unwrap_or(u64::MAX);
    wait + Duration::from_millis(random_millis(millis / 4))
}

/// Send one command and await its correlated reply.
async fn call(control: &ClientControl, message: Msg) -> Result<v1::Ack, Error> {
    match timeout(DEADLINE, control.call(message))
        .await
        .map_err(|_| Error::Timeout)??
    {
        Reply::Ack(ack) => Ok(ack),
        Reply::Error(error) => Err(error.into()),
    }
}

async fn reply(inflight: &mut Option<InFlight<'_>>) -> Result<v1::Ack, Error> {
    match inflight {
        Some(inflight) => inflight.reply.as_mut().await,
        None => std::future::pending().await,
    }
}

/// Only explicit transient refusals leave a cursor reusable. A lost reply
/// or CONFLICT goes through the usual reconnect path and a fresh Hello.
async fn welcome_page(
    control: &ClientControl,
    request: Option<v1::ListWelcomePage>,
) -> Result<v1::WelcomePage, Error> {
    let Some(request) = request else {
        return std::future::pending().await;
    };
    let mut retries = 0;
    loop {
        // Allow the independent router to send its 15 s idle Ping even
        // while a page is delayed. Normal commands keep their own deadline.
        let response = timeout(
            Duration::from_secs(30),
            control.call(Msg::ListWelcomePage(request.clone())),
        )
        .await
        .map_err(|_| Error::Timeout)??;
        match response {
            Reply::Ack(v1::Ack {
                result: Some(v1::ack::Result::WelcomePage(page)),
                ..
            }) => return Ok(page),
            Reply::Ack(_) => return Err(Error::Protocol("expected a Welcome page")),
            Reply::Error(error) => {
                let code = v1::ErrorCode::try_from(error.code);
                if code == Ok(v1::ErrorCode::Invalid) {
                    return Err(Error::Protocol("server rejected Welcome paging"));
                }
                if retries >= RESYNC_RATE_LIMITS
                    || !matches!(
                        code,
                        Ok(v1::ErrorCode::RateLimited | v1::ErrorCode::Internal)
                    )
                {
                    return Err(error.into());
                }
                retries += 1;
                let wait = error.retry_after_ms.map_or_else(
                    || backoff(retries),
                    |ms| stated_delay(Duration::from_millis(u64::from(ms.max(100)))),
                );
                tokio::time::sleep(wait).await;
            }
        }
    }
}

async fn next_page(resync: &mut Option<Resync>) -> Option<ResyncPage> {
    match resync {
        Some(resync) => resync.pages.recv().await,
        None => std::future::pending().await,
    }
}

/// One history page fetched by a [`Resync`], with the id range it is
/// authoritative for.
struct ResyncPage {
    channel: ss_core::Id,
    span: crate::state::Span,
    messages: Vec<v1::Message>,
    /// Told whether the page was merged; `false` when the channel is gone.
    merged: oneshot::Sender<bool>,
}

/// Re-reads the cached messages of every channel once the client is
/// `Connected` again, newest page first and the displayed channel before the
/// others. Each page replaces the cached messages in its id range, so edits
/// and deletes made while offline show, and new messages come in with it. A
/// channel stops at the page that reaches its oldest cached message, at its
/// first message, or after [`RESYNC_PAGES`] pages; then anything older is
/// dropped and loads again on demand.
///
/// Until a channel's first page is merged its cache does not reach the
/// newest message ([`crate::state::Segment::latest`]), so messages missed
/// while offline are a gap a host can see and fill. A page that fails is
/// tried again, see [`CatchUp::run`]. Pages merge between live events;
/// dropping this (the connection ended) aborts the fetch and its retries.
struct Resync {
    generation: u64,
    pages: mpsc::Receiver<ResyncPage>,
    task: JoinHandle<()>,
    live: LiveChanges,
}

impl Resync {
    fn start(
        build_history: impl Fn() -> Result<crate::history::History, Error>
        + Clone
        + Send
        + Sync
        + 'static,
        store: StateStore,
        floors: Vec<(ss_core::Id, ss_core::Id)>,
        events: broadcast::Sender<ClientEvent>,
    ) -> Self {
        let (sender, pages) = mpsc::channel(1);
        let generation = store.read().generation;
        let live = LiveChanges::default();
        let catch_up = CatchUp {
            build_history,
            history: None,
            store,
            pages: sender,
            live: live.clone(),
            missed: floors.into_iter().map(Missed::new).collect(),
            failures: 0,
        };
        Self {
            generation,
            pages,
            task: tokio::spawn(catch_up.run(events)),
            live,
        }
    }
}

/// Live creates and edits (`Some`) and deletes (`None`) seen since the
/// outstanding page was asked for, which that page may predate. Nothing is
/// recorded between requests: the server stores a change before it sends
/// the event, so a page asked for later has it.
#[derive(Clone, Default)]
struct LiveChanges(Arc<parking_lot::Mutex<Option<Superseded>>>);

type Superseded = HashMap<ss_core::Id, Option<v1::Message>>;

impl LiveChanges {
    fn begin(&self) {
        *self.0.lock() = Some(HashMap::new());
    }

    fn take(&self) -> Superseded {
        self.0.lock().take().unwrap_or_default()
    }

    fn observe(&self, event: &v1::ServerEnvelope) {
        let (message, gone) = match &event.msg {
            Some(
                Event::MessageCreated(v1::MessageCreated {
                    message: Some(message),
                    ..
                })
                | Event::MessageUpdated(v1::MessageUpdated {
                    message: Some(message),
                    ..
                }),
            ) => (message, false),
            Some(Event::MessageDeleted(v1::MessageDeleted {
                message: Some(message),
                ..
            })) => (message, true),
            _ => return,
        };
        if let Some(live) = self.0.lock().as_mut()
            && let Ok(key) = crate::state::id(&message.id)
        {
            live.insert(key, (!gone).then(|| message.clone()));
        }
    }
}

/// Replace page entries that a live edit or delete has already superseded.
fn reconcile(live: &Superseded, page: Vec<v1::Message>) -> Vec<v1::Message> {
    page.into_iter()
        .filter_map(|message| {
            match crate::state::id(&message.id)
                .ok()
                .and_then(|key| live.get(&key))
            {
                Some(live) => live.clone(),
                None => Some(message),
            }
        })
        .collect()
}

/// A channel whose cached messages have not all been re-read yet.
struct Missed {
    channel: ss_core::Id,
    /// The oldest cached message: how far back to read.
    floor: ss_core::Id,
    /// Pages merged so far, and where the next one ends.
    pages: usize,
    before: Option<ss_core::Id>,
    failures: u32,
    /// Asked for in this round.
    tried: bool,
}

impl Missed {
    const fn new((channel, floor): (ss_core::Id, ss_core::Id)) -> Self {
        Self {
            channel,
            floor,
            pages: 0,
            before: None,
            failures: 0,
            tried: false,
        }
    }
}

/// The task behind a [`Resync`].
struct CatchUp<B> {
    build_history: B,
    history: Option<crate::history::History>,
    store: StateStore,
    pages: mpsc::Sender<ResyncPage>,
    live: LiveChanges,
    missed: Vec<Missed>,
    /// Failed rounds since a page was last merged.
    failures: u32,
}

impl<B> CatchUp<B>
where
    B: Fn() -> Result<crate::history::History, Error> + Clone + Send + Sync + 'static,
{
    /// Rounds over the channels until none is left. After a round with a
    /// failure the pause grows as a reconnect's does ([`backoff`], at most
    /// 30 s), or lasts as long as the server asked if that is longer. The
    /// host hears of the first failure only.
    async fn run(mut self, events: broadcast::Sender<ClientEvent>) {
        let mut told = false;
        while let Err(error) = self.round().await {
            if !told {
                told = true;
                let _ = events.send(ClientEvent::Notice(format!(
                    "Message resync deferred: {error}"
                )));
            }
            self.failures = self.failures.saturating_add(1);
            let pause = backoff(self.failures);
            let stated = stated_wait(&error).map_or(pause, stated_delay);
            tokio::time::sleep(pause.max(stated)).await;
        }
    }

    /// Ask for each channel once. The second failure ends the round: HTTPS
    /// is then most likely down for all of them, and the displayed channel
    /// should not wait for every other one to time out. A single failure
    /// does not, so one unreadable channel holds up no other.
    async fn round(&mut self) -> Result<(), Error> {
        if self.history.is_none() {
            // Building the HTTPS client synchronously here can stall the
            // newly spawned media pump on the same runtime worker.
            let history = tokio::task::spawn_blocking(self.build_history.clone())
                .await
                .map_err(|_| Error::Protocol("history setup failed"))??;
            self.history = Some(history);
        }
        for missed in &mut self.missed {
            missed.tried = false;
        }
        let mut failed = None;
        while let Some(mut missed) = self.next() {
            missed.tried = true;
            if let Err(error) = self.read(&mut missed).await {
                if self.store.displayed(missed.channel).is_none() {
                    continue;
                }
                missed.failures = missed.failures.saturating_add(1);
                self.missed.push(missed);
                if failed.is_some() || rate_limited(&error) {
                    return Err(error);
                }
                failed = Some(error);
            }
        }
        failed.map_or(Ok(()), Err)
    }

    /// Take the next channel to ask for: the one displayed last, then those
    /// that failed least. Channels the user can no longer read are dropped.
    fn next(&mut self) -> Option<Missed> {
        let store = &self.store;
        self.missed
            .retain(|missed| store.displayed(missed.channel).is_some());
        let displayed = |missed: &Missed| store.displayed(missed.channel).unwrap_or(0);
        let last = self.missed.iter().map(displayed).max()?;
        let (at, _) = self
            .missed
            .iter()
            .enumerate()
            .filter(|(_, missed)| !missed.tried)
            .min_by_key(|(_, missed)| {
                let order = displayed(missed);
                (order != last, missed.failures, std::cmp::Reverse(order))
            })?;
        Some(self.missed.remove(at))
    }

    /// Read a channel back from where it stopped, one merged page at a time.
    async fn read(&mut self, missed: &mut Missed) -> Result<(), Error> {
        loop {
            let (messages, partial) = {
                let page = self.page(missed.channel, missed.before).await?;
                (page.messages, page.partial)
            };
            let oldest = messages
                .first()
                .and_then(|first| crate::state::id(&first.id).ok());
            let start = messages.len() < 50 && !partial;
            let covered = oldest.is_none_or(|oldest| oldest <= missed.floor);
            let budget = missed.pages + 1 >= RESYNC_PAGES;
            let span = crate::state::Span {
                // At the channel's first message, or out of pages: nothing
                // older stays.
                from: if start || (budget && !covered) {
                    None
                } else {
                    oldest
                },
                before: missed.before,
            };
            let (merged, outcome) = oneshot::channel();
            let page = ResyncPage {
                channel: missed.channel,
                span,
                messages,
                merged,
            };
            // Not merged: the channel or the connection is gone.
            if self.pages.send(page).await.is_err() || !outcome.await.unwrap_or(false) {
                return Ok(());
            }
            self.failures = 0;
            if start || covered || budget {
                return Ok(());
            }
            missed.pages += 1;
            missed.before = oldest;
        }
    }

    /// One page. A `429` waits as long as the server says, plus up to a
    /// quarter more so clients behind one address spread out, as a refused
    /// resume does; after [`RESYNC_RATE_LIMITS`] of them it is a failure.
    async fn page(
        &self,
        channel: ss_core::Id,
        before: Option<ss_core::Id>,
    ) -> Result<crate::history::Page, Error> {
        let history = self.history.as_ref().ok_or(Error::Disconnected)?;
        let mut refused = 0;
        loop {
            self.live.begin();
            let result = history.page(channel, before, None, None).await;
            if result.is_err() {
                drop(self.live.take());
            }
            match result {
                Err(error) if rate_limited(&error) && refused < RESYNC_RATE_LIMITS => {
                    refused += 1;
                    let wait = stated_wait(&error).unwrap_or(Duration::from_secs(1));
                    tokio::time::sleep(stated_delay(wait)).await;
                    if self.store.displayed(channel).is_none() {
                        return Err(Error::StateChanged);
                    }
                }
                result => return result,
            }
        }
    }
}

const fn stated_wait(error: &Error) -> Option<Duration> {
    match error {
        Error::Server { retry_after, .. } => *retry_after,
        _ => None,
    }
}

fn rate_limited(error: &Error) -> bool {
    matches!(error, Error::Server { code, .. } if *code == i32::from(v1::ErrorCode::RateLimited))
}

impl Drop for Resync {
    fn drop(&mut self) {
        self.task.abort();
    }
}

const CLOCK_JUMP: Duration = Duration::from_secs(3);

/// One heartbeat reading of both clocks.
#[derive(Debug, Clone, Copy)]
struct ClockSample {
    monotonic: Instant,
    wall: SystemTime,
}

/// Heartbeat clock source. Tests skew the wall clock to simulate a sleep.
#[derive(Clone, Default)]
pub(crate) struct Clock {
    /// Seconds added to the wall clock.
    #[cfg(test)]
    pub(crate) wall_skew: Arc<std::sync::atomic::AtomicU64>,
}

impl Clock {
    #[cfg_attr(not(test), allow(clippy::unused_self))]
    fn sample(&self) -> ClockSample {
        let wall = SystemTime::now();
        #[cfg(test)]
        let wall =
            wall + Duration::from_secs(self.wall_skew.load(std::sync::atomic::Ordering::Relaxed));
        ClockSample {
            monotonic: Instant::now(),
            wall,
        }
    }
}

/// Whether the connection missed time between heartbeats: the loop stalled
/// (`Instant` jumped), or the wall clock moved unlike `Instant`. On macOS
/// `Instant` stops during sleep, so only the wall clock shows a sleep there.
/// A wall-clock step of more than three seconds also reconnects; that is
/// harmless.
fn clock_jumped(last: ClockSample, now: ClockSample) -> bool {
    let monotonic = now.monotonic.saturating_duration_since(last.monotonic);
    let drift = match now.wall.duration_since(last.wall) {
        Ok(wall) => wall.abs_diff(monotonic),
        Err(backwards) => backwards.duration() + monotonic,
    };
    monotonic > CLOCK_JUMP || drift > CLOCK_JUMP
}

/// Time between two heartbeat samples, the larger of the two clocks: on
/// macOS `Instant` stops while the machine sleeps.
fn since(earlier: ClockSample, now: ClockSample) -> Duration {
    let monotonic = now.monotonic.saturating_duration_since(earlier.monotonic);
    now.wall
        .duration_since(earlier.wall)
        .map_or(monotonic, |wall| wall.max(monotonic))
}

fn make_replayable(message: &mut Msg) -> bool {
    let Msg::SendMessage(send) = message else {
        return false;
    };
    if send.nonce.as_ref().is_none_or(String::is_empty) {
        send.nonce = Some(ss_core::Id::generate().to_string());
    }
    true
}

#[cfg(test)]
mod pump_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_edits_and_deletions_revise_a_message() {
        let key = ss_core::Id::generate();
        let message = |edited_at| {
            Some(v1::Message {
                id: key.as_bytes().to_vec().into(),
                edited_at,
                ..Default::default()
            })
        };
        let updated = |edited_at| {
            Event::MessageUpdated(v1::MessageUpdated {
                message: message(edited_at),
                nonce: None,
            })
        };
        assert_eq!(revised_message(&updated(Some(1))), Some(key));
        assert_eq!(
            revised_message(&Event::MessageDeleted(v1::MessageDeleted {
                message: message(None),
                nonce: None,
            })),
            Some(key)
        );
        // A late link preview, a new message and a reaction.
        assert_eq!(revised_message(&updated(None)), None);
        assert_eq!(
            revised_message(&Event::MessageCreated(v1::MessageCreated {
                message: message(None),
                nonce: None,
                followed: false,
            })),
            None
        );
        assert_eq!(
            revised_message(&Event::ReactionAdded(v1::ReactionAdded {
                message_id: key.as_bytes().to_vec().into(),
                ..Default::default()
            })),
            None
        );
    }

    #[test]
    fn live_notifications_reject_cached_echoes_and_snapshot_overlap() {
        let channel = ss_core::Id::generate();
        let key = ss_core::Id::generate();
        let message = v1::Message {
            id: key.as_bytes().to_vec().into(),
            channel_id: channel.as_bytes().to_vec().into(),
            ..Default::default()
        };
        let store = StateStore::default();
        store
            .apply(v1::server_envelope::Msg::ChannelCreated(
                v1::ChannelCreated {
                    channel: Some(v1::Channel {
                        id: channel.as_bytes().to_vec().into(),
                        effective_permissions: Some(ss_core::Permissions::EVERYONE.bits()),
                        ..Default::default()
                    }),
                },
            ))
            .unwrap();
        assert!(is_new_live_message(&store.read(), &message));
        store
            .apply(v1::server_envelope::Msg::MessageCreated(
                v1::MessageCreated {
                    message: Some(message.clone()),
                    ..Default::default()
                },
            ))
            .unwrap();
        assert!(!is_new_live_message(&store.read(), &message));
        let mut view = crate::State::default();
        view.channels.insert(
            channel,
            v1::Channel {
                last_message_id: Some(message.id.clone()),
                ..Default::default()
            },
        );
        assert!(!is_new_live_message(&view, &message));
        view.channels.clear();
        view.direct_messages.insert(
            channel,
            v1::Channel {
                last_message_id: Some(message.id.clone()),
                ..Default::default()
            },
        );
        assert!(!is_new_live_message(&view, &message));
    }

    #[test]
    fn reconnect_backoff_and_clock_jump_thresholds_are_bounded() {
        assert!(backoff(1) >= Duration::from_secs(2));
        assert!(backoff(1) <= Duration::from_millis(2500));
        assert!(backoff(u32::MAX) <= Duration::from_secs(30));
        let last = ClockSample {
            monotonic: Instant::now(),
            wall: SystemTime::now(),
        };
        let after = |monotonic: Duration, wall: Duration| ClockSample {
            monotonic: last.monotonic + monotonic,
            wall: last.wall + wall,
        };
        let second = Duration::from_secs(1);
        let three = Duration::from_secs(3);
        let over = three + Duration::from_millis(1);
        assert!(!clock_jumped(last, after(three, three)));
        // The loop itself stalled.
        assert!(clock_jumped(last, after(over, over)));
        // macOS sleep: `Instant` saw a second, the wall clock a minute.
        assert!(!clock_jumped(last, after(second, second + three)));
        assert!(clock_jumped(last, after(second, second + over)));
        assert!(clock_jumped(last, after(second, Duration::from_secs(60))));
        // A backward wall-clock step.
        let back = ClockSample {
            monotonic: last.monotonic + second,
            wall: last.wall - Duration::from_secs(3),
        };
        assert!(clock_jumped(last, back));
    }

    #[test]
    fn a_mention_a_resync_page_brought_first_is_counted_and_announced_once() {
        let own = ss_core::Id::generate();
        let channel = ss_core::Id::generate();
        let wire = |id: ss_core::Id| Bytes::from(id.as_bytes().to_vec());
        let store = StateStore::default();
        store
            .welcome(&v1::Welcome {
                user: Some(v1::User {
                    id: wire(own),
                    ..Default::default()
                }),
                snapshot: Some(v1::Snapshot {
                    channels: vec![v1::Channel {
                        id: wire(channel),
                        kind: v1::ChannelKind::Text.into(),
                        effective_permissions: Some(ss_core::Permissions::EVERYONE.bits()),
                        ..Default::default()
                    }],
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap();
        // Written after the snapshot was built, so the snapshot's count
        // does not include it.
        let mention = v1::Message {
            id: wire(ss_core::Id::generate()),
            channel_id: wire(channel),
            author: Some(v1::User {
                id: wire(ss_core::Id::generate()),
                ..Default::default()
            }),
            mentions: vec![wire(own)],
            ..Default::default()
        };
        // The resync page comes from the database over HTTPS and the live
        // event over QUIC: the page can be merged first.
        let generation = store.read().generation;
        resync_page(&store, generation, channel, vec![mention.clone()]);
        let created = || {
            v1::server_envelope::Msg::MessageCreated(v1::MessageCreated {
                message: Some(mention.clone()),
                nonce: None,
                followed: false,
            })
        };
        assert!(
            is_new_live_message(&store.read(), &mention),
            "the live mention would not be notified"
        );
        store.apply(created()).unwrap();
        assert_eq!(
            store
                .read()
                .read_states
                .get(&channel)
                .map(|read| read.mention_count),
            Some(1),
            "the live mention was not counted"
        );
        // An echo of the same event is neither counted nor notified again.
        assert!(!is_new_live_message(&store.read(), &mention));
        store.apply(created()).unwrap();
        assert_eq!(store.read().read_states[&channel].mention_count, 1);
    }

    fn resync_page(
        store: &StateStore,
        generation: u64,
        channel: ss_core::Id,
        page: Vec<v1::Message>,
    ) {
        let whole = crate::state::Span {
            from: None,
            before: None,
        };
        store
            .resync(generation, channel, whole, page, |_| false)
            .unwrap();
    }

    #[test]
    fn backoff_keeps_its_jitter_at_the_cap() {
        let capped: std::collections::BTreeSet<_> = (0..64).map(|_| backoff(20)).collect();
        assert!(capped.iter().all(|delay| *delay <= Duration::from_secs(30)));
        assert!(
            capped.len() > 1,
            "every capped delay was {:?}: clients that failed together retry together",
            capped.first()
        );
    }

    #[test]
    fn only_account_and_version_refusals_end_reconnecting() {
        let server = |code: v1::ErrorCode| {
            Error::from(v1::Error {
                code: code.into(),
                retry_after_ms: Some(1500),
                ..Default::default()
            })
        };
        for code in [
            v1::ErrorCode::Unauthenticated,
            v1::ErrorCode::Banned,
            v1::ErrorCode::Forbidden,
            v1::ErrorCode::ProtocolVersion,
        ] {
            assert!(terminal(&server(code)), "{code:?}");
        }
        for code in [
            v1::ErrorCode::RateLimited,
            v1::ErrorCode::Internal,
            v1::ErrorCode::Invalid,
            v1::ErrorCode::Unspecified,
        ] {
            assert!(!terminal(&server(code)), "{code:?}");
        }
    }

    #[tokio::test]
    async fn the_reconnect_queue_is_bounded() {
        let (sender, mut commands) = mpsc::channel(MAX_PENDING + 1);
        let mut pending = VecDeque::new();
        let mut replies = Vec::new();
        for _ in 0..=MAX_PENDING {
            let (reply, response) = oneshot::channel();
            sender
                .try_send(Command {
                    message: Msg::SendMessage(v1::SendMessage::default()),
                    generation: 0,
                    replayable: true,
                    leaves: None,
                    reply,
                })
                .unwrap();
            replies.push(response);
        }
        while_reconnecting(
            tokio::time::sleep(Duration::from_millis(50)),
            &mut commands,
            &mut pending,
        )
        .await
        .unwrap();
        assert_eq!(pending.len(), MAX_PENDING);
        let overflow = replies.pop().unwrap().await.unwrap();
        assert!(
            matches!(
                overflow,
                Err(Error::Control(ss_net::control::ControlError::Capacity))
            ),
            "{overflow:?}"
        );
    }

    #[test]
    fn only_message_sends_are_made_replayable() {
        let mut send = Msg::SendMessage(v1::SendMessage {
            nonce: None,
            ..Default::default()
        });
        assert!(make_replayable(&mut send));
        let Msg::SendMessage(send) = send else {
            unreachable!()
        };
        assert!(send.nonce.is_some_and(|nonce| !nonce.is_empty()));
        let mut typing = Msg::Typing(v1::Typing::default());
        assert!(!make_replayable(&mut typing));
    }
}
