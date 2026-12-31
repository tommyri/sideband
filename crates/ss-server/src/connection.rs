//! Authenticated control-stream owner.
//!
//! The voice spike in the crate root still accepts any username. This server
//! requires [`auth`] and then answers `Ping`, presence, profile, role, channel,
//! direct message, text, and voice commands. Events are delivered to the actor on the command reply and
//! published for every other visible session. Media datagrams are forwarded
//! only to members of the same voice channel. Voice and presence changes are
//! the exception: every session, the actor's included, takes them from the
//! bus, in the order they happened. The actor gets the reply first.
//!
//! Each command runs on its own task while the session keeps draining the
//! event bus, so a command that waits on the database does not make the
//! session fall behind. Commands from one connection still run one at a
//! time, in order. A command that has started runs to the end and publishes
//! its events from its own task even if its connection closes meanwhile, so
//! a committed change is never left without its reload or its event. A
//! registration, and the first sign-in of a bot the operator CLI created
//! while the server ran, are announced with `MemberJoined`. DM channel events go only
//! to that DM's members and are
//! applied from the event itself; role, override and guild channel changes
//! make each session diff its guild channel view, at most once per
//! [`REFRESH_DEBOUNCE`] for a burst.

use crate::{
    Error, MAX_CONNECTIONS,
    auth::{self, Auth},
    events::{Cause, EventBus, ServerEvent},
    handlers::{
        Apps, Bots, Channels, DirectMessages, EmojiCommands, Messages, Moderation, Presence,
        Profiles, Roles, Topics, Webhooks,
    },
    limits::{self, KeyedLimiter, PeerSessions, quota},
    media::{self, ForwardOutcome, Forwarder},
    perms::PermissionService,
    registry::{self, ClientInfo, ConnectionRegistry, Kick, Registration},
    snapshot, storage,
    voice::{Filled, Voice},
};
use prost::Message;
use ss_core::{Id, Permissions, Timestamp};
use ss_net::{
    Connection,
    control::{ControlError, ServerStream},
    server::Endpoint,
};
use ss_proto::{
    v1::{self, client_envelope::Msg, server_envelope},
    validate::{id_from_bytes, id_to_bytes},
};
use std::{
    collections::{BTreeMap, HashSet},
    net::IpAddr,
    sync::Arc,
    time::Duration,
};
use tokio::{
    sync::{broadcast, mpsc, watch},
    task::JoinSet,
    time::{Instant, timeout},
};

mod bots;
mod paging;
#[cfg(test)]
mod voice_order;

pub(crate) use bots::StreamFilter;

const OPEN_TIMEOUT: Duration = Duration::from_secs(10);
const NOTICE_TIMEOUT: Duration = Duration::from_secs(1);
/// Lets the notice frame leave the socket before `CONNECTION_CLOSE`.
const NOTICE_GRACE: Duration = Duration::from_millis(100);
/// How long a session waits after a role, override or guild channel change
/// before it diffs its channel view, so a burst of changes costs one diff.
/// An event that names a channel flushes a pending diff first
/// ([`announce_channel`]).
pub const REFRESH_DEBOUNCE: Duration = Duration::from_millis(100);

/// Identity and permission cache for one accepted control stream.
#[derive(Clone)]
pub struct AuthedContext {
    /// Account that passed `Hello`.
    pub user_id: Id,
    /// This QUIC connection, distinct from the account.
    pub conn_id: Id,
    /// The login session whose token authenticated this connection.
    pub session_id: Id,
    /// OR of the user's roles at Hello. Command checks use [`crate::perms`],
    /// so a role change applies on the next command without reconnecting.
    pub perms_cache: Permissions,
}

impl AuthedContext {
    fn new(authed: &auth::Authenticated, conn_id: Id) -> Self {
        Self {
            user_id: authed.user.id,
            conn_id,
            session_id: authed.session_id,
            perms_cache: authed.permissions,
        }
    }
}

/// Accept loop that authenticates `Hello` before dispatching.
pub struct Server {
    pool: Arc<crate::db::Pool>,
    auth: Arc<Auth>,
    sessions: Arc<auth::Sessions>,
    perms: Arc<PermissionService>,
    roles: Roles,
    dms: DirectMessages,
    channels: Channels,
    messages: Messages,
    webhooks: Arc<Webhooks>,
    topics: Topics,
    apps: Apps,
    bots: Arc<Bots>,
    profiles: Profiles,
    emoji: EmojiCommands,
    reactions: crate::handlers::Reactions,
    pins: crate::handlers::Pins,
    /// The per-member custom emoji add limit, for the HTTPS add route.
    emoji_adds: crate::emoji::AddWindow,
    presence: Presence,
    moderation: Moderation,
    voice: Arc<Voice>,
    media: Arc<Forwarder>,
    registry: Arc<ConnectionRegistry>,
    bus: EventBus,
    files: storage::Store,
    thumbnails: Arc<crate::previews::Thumbnails>,
    stop: watch::Sender<bool>,
    connects: KeyedLimiter<IpAddr>,
    hellos: KeyedLimiter<IpAddr>,
    commands: KeyedLimiter<Id>,
    peers: PeerSessions,
    /// Full channel-view recomputations, for tests and diagnostics.
    channel_views: std::sync::atomic::AtomicU64,
    /// Holds a sign-in between its subscription and its list of voice seats.
    #[cfg(test)]
    snapshot_gate: crate::handlers::bots::Gate,
    /// Holds a command that took effect before anyone is told.
    #[cfg(test)]
    effect_gate: crate::handlers::bots::Gate,
    /// Holds a session that is about to send a command's reply.
    #[cfg(test)]
    reply_gate: crate::handlers::bots::Gate,
    /// Between a voice room a session was just sent and who is in it.
    #[cfg(test)]
    room_gate: crate::handlers::bots::Gate,
}

struct Answer {
    frames: Vec<v1::ServerEnvelope>,
    events: Vec<server_envelope::Msg>,
}

impl Server {
    /// Enable GIF posts and authenticated search with the same provider.
    #[must_use]
    pub fn with_gifbox_key(mut self, key: Option<String>) -> Self {
        self.messages.gifbox = key.and_then(crate::http::gifs::Provider::new);
        self
    }

    /// Keeps preview images in `folder` across restarts, in at most `bytes`.
    /// Call it after the preview settings are saved: it reads the host rules.
    #[must_use]
    pub async fn with_thumbnail_cache(mut self, folder: std::path::PathBuf, bytes: u64) -> Self {
        let cache = crate::previews::Thumbnails::open(&self.pool, folder, bytes).await;
        self.thumbnails = Arc::new(cache);
        self
    }

    /// Loads permissions, then shares `pool` with CLI helpers and repository calls.
    pub async fn open(pool: Arc<crate::db::Pool>) -> Result<Self, crate::db::Error> {
        Self::open_with(pool, storage::UploadPolicy::default()).await
    }

    /// Like [`Self::open`], with the upload cap from configuration.
    pub async fn open_with(
        pool: Arc<crate::db::Pool>,
        policy: storage::UploadPolicy,
    ) -> Result<Self, crate::db::Error> {
        let perms = Arc::new(PermissionService::open(Arc::clone(&pool)).await?);
        let bus = EventBus::new();
        let registry = Arc::new(ConnectionRegistry::new(
            registry::SLOW_CONSUMER_AFTER,
            bus.clone(),
        ));
        let (voice, media) = Voice::open(Arc::clone(&perms), Arc::clone(&registry), bus.clone());
        let (stop, _) = watch::channel(false);
        let files = storage::Store::open_with_policy(Arc::clone(&pool), policy).await?;
        // The operator may have changed a ceiling, and so the limits in
        // force: clients refetch them on a new marker.
        crate::emoji::advertise_at_start(&pool, files.emoji_ceilings()).await?;
        files.start_expiry(bus.clone(), stop.subscribe());
        let messages = Messages::new(Arc::clone(&perms), Arc::clone(&pool), bus.clone());
        let webhooks = Arc::new(Webhooks::new(
            Arc::clone(&perms),
            messages.previews(),
            bus.clone(),
        ));
        webhooks.start_groups(stop.subscribe());
        let auth = Arc::new(Auth::new(Arc::clone(&pool)));
        let sessions = Arc::clone(&auth.sessions);
        let bots = Arc::new(Bots::new(Arc::clone(&perms), Arc::clone(&sessions)));
        Ok(Self {
            pool: Arc::clone(&pool),
            auth,
            bots: Arc::clone(&bots),
            sessions: Arc::clone(&sessions),
            roles: Roles::new(Arc::clone(&perms)),
            dms: DirectMessages::new(Arc::clone(&perms), bus.clone()),
            channels: Channels::new(Arc::clone(&perms)),
            messages,
            webhooks,
            topics: Topics::new(Arc::clone(&perms)),
            apps: Apps::start(
                Arc::clone(&perms),
                Arc::clone(&registry),
                bus.clone(),
                stop.subscribe(),
            ),
            profiles: Profiles::new(Arc::clone(&perms), Arc::clone(&registry)),
            emoji: EmojiCommands::new(Arc::clone(&perms), files.clone()),
            reactions: crate::handlers::Reactions::new(
                Arc::clone(&perms),
                bus.clone(),
                files.clone(),
            ),
            pins: crate::handlers::Pins::new(Arc::clone(&perms), bus.clone()),
            emoji_adds: crate::emoji::AddWindow::default(),
            presence: Presence::new(Arc::clone(&registry)),
            moderation: Moderation::new(
                Arc::clone(&perms),
                Arc::clone(&registry),
                Arc::clone(&voice),
                Arc::clone(&sessions),
                bots,
            ),
            files,
            thumbnails: Arc::default(),
            perms,
            voice,
            media,
            registry,
            bus,
            stop,
            connects: KeyedLimiter::new(quota(limits::CONNECT_BURST, limits::CONNECT_PERIOD)),
            hellos: KeyedLimiter::new(quota(limits::HELLO_BURST, limits::HELLO_PERIOD)),
            commands: KeyedLimiter::new(quota(limits::COMMAND_BURST, limits::COMMAND_PERIOD)),
            peers: PeerSessions::default(),
            channel_views: std::sync::atomic::AtomicU64::new(0),
            #[cfg(test)]
            snapshot_gate: crate::handlers::bots::Gate::default(),
            #[cfg(test)]
            effect_gate: crate::handlers::bots::Gate::default(),
            #[cfg(test)]
            reply_gate: crate::handlers::bots::Gate::default(),
            #[cfg(test)]
            room_gate: crate::handlers::bots::Gate::default(),
        })
    }

    /// Installs an app from its file, for these roles or for everyone, and
    /// returns its id.
    pub async fn install_app(
        &self,
        actor: Id,
        file: Vec<u8>,
        only_for: Option<Vec<Id>>,
        posts_in: Option<Id>,
    ) -> Result<Id, crate::handlers::Error> {
        let installed = self.apps.install(actor, file.into(), only_for, posts_in);
        Ok(installed.await?)
    }

    /// Commands about apps, for the routes that take a file.
    pub(crate) fn apps(&self) -> &Apps {
        &self.apps
    }

    /// Caps concurrent sessions, pending handshakes included, per address.
    /// The default is [`limits::SESSIONS_PER_IP`]. Live sessions stay open.
    pub fn limit_sessions_per_ip(&self, max: usize) {
        self.peers.set_max(max);
    }

    /// Opaque-media counters for the authenticated router.
    pub fn media_stats(&self) -> media::Stats {
        self.media.stats()
    }

    /// Video publication and relay counters.
    pub fn stream_stats(&self) -> media::streams::Stats {
        self.voice.streams().stats()
    }

    /// How many times a session has recomputed its whole channel view since
    /// start. Each one reads every live channel.
    #[must_use]
    pub fn channel_view_count(&self) -> u64 {
        self.channel_views
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Members currently sitting in a voice channel.
    #[must_use]
    pub fn voice_members(&self) -> usize {
        self.voice.member_count()
    }

    /// History, uploads, audit, incoming webhooks, and the bot API. `run`
    /// binds this.
    pub fn public_routes(self: &Arc<Self>) -> axum::Router {
        let auth = Arc::clone(&self.auth);
        let perms = Arc::clone(&self.perms);
        // Attachment and emoji uploads share the upload rate and transfers.
        let uploads = crate::http::attachments::Shared::new(&self.files);
        let thumbnails = Arc::clone(&self.thumbnails);
        crate::http::messages::router_with(Arc::clone(&auth), Arc::clone(&perms), thumbnails)
            .merge(crate::http::gifs::router(
                Arc::clone(&auth),
                self.messages.gifbox.clone(),
            ))
            .merge(crate::http::moderation_admin::router(
                Arc::clone(&auth),
                Arc::clone(&perms),
            ))
            .merge(crate::http::profile_devices::router(
                Arc::clone(&auth),
                Arc::clone(&self.pool),
                Arc::clone(&self.sessions),
            ))
            .merge(crate::http::pins::router(
                Arc::clone(&auth),
                Arc::clone(&perms),
            ))
            .merge(crate::http::search::router(
                Arc::clone(&auth),
                Arc::clone(&perms),
            ))
            .merge(crate::http::text_stats::router(
                Arc::clone(&auth),
                Arc::clone(&perms),
            ))
            .merge(crate::http::audit::router(
                Arc::clone(&auth),
                Arc::clone(&perms),
            ))
            .merge(crate::http::invites::router(
                Arc::clone(&auth),
                Arc::clone(&perms),
            ))
            .merge(crate::http::profile_sync::router(
                Arc::clone(&auth),
                Arc::clone(&self.pool),
            ))
            .merge(crate::http::server_settings::router(
                Arc::clone(&auth),
                Arc::clone(&perms),
                self.files.clone(),
                self.bus.clone(),
            ))
            .merge(crate::http::role_admin::router(
                Arc::clone(&auth),
                Arc::clone(&perms),
            ))
            .merge(crate::http::webhook_admin::router(
                Arc::clone(&auth),
                Arc::clone(&perms),
            ))
            .merge(crate::http::webhooks::manager_router(
                Arc::clone(&auth),
                Arc::clone(&perms),
                Arc::clone(&self.webhooks),
            ))
            .merge(crate::http::attachments::router_shared(
                auth,
                perms,
                self.files.clone(),
                uploads.clone(),
            ))
            .merge(self.webhook_routes())
            .merge(crate::http::bots::router(Arc::clone(self)))
            .merge(crate::http::emoji::router(Arc::clone(self), uploads))
            .merge(crate::http::apps::router(Arc::clone(self)))
    }

    /// Incoming-webhook routes. `run` binds HTTP; tests call this directly.
    pub fn webhook_routes(&self) -> axum::Router {
        crate::http::webhooks::router(Arc::clone(&self.webhooks))
    }

    /// File store used by upload routes. The process does not bind HTTP yet.
    #[must_use]
    pub fn files(&self) -> storage::Store {
        self.files.clone()
    }

    /// Session-token sign-in, for HTTPS routes that take a member's bearer.
    pub(crate) fn auth(&self) -> &Auth {
        &self.auth
    }

    /// The per-member custom emoji add limit.
    pub(crate) fn emoji_adds(&self) -> &crate::emoji::AddWindow {
        &self.emoji_adds
    }

    /// Publishes an event an HTTPS route caused to every session and stream.
    pub(crate) fn publish_event(&self, msg: server_envelope::Msg) {
        self.bus.publish(None, msg);
    }

    /// Live connections, presence, and the slow-consumer timer.
    pub fn registry(&self) -> &ConnectionRegistry {
        &self.registry
    }

    /// Test hook: keeps every sign-in waiting after its connection is
    /// registered and before its snapshot's read point, until the guard is
    /// dropped. New messages wait too (it is the bus hold).
    #[doc(hidden)]
    pub async fn hold_sign_ins(&self) -> tokio::sync::RwLockWriteGuard<'_, ()> {
        self.bus.hold().await
    }

    /// Logout, revoke, and the session sweep and prune timer.
    pub fn sessions(&self) -> &auth::Sessions {
        &self.sessions
    }

    /// Notifies every connection, closes them, and stops [`Self::run`].
    pub fn shutdown(&self) {
        self.registry.shutdown();
        let _ = self.stop.send(true);
    }

    /// Accepts up to [`MAX_CONNECTIONS`] peers. Dropping this future closes them.
    pub async fn run(self: Arc<Self>, endpoint: Endpoint) {
        let mut tasks = JoinSet::new();
        let mut stop = self.stop.subscribe();
        if *stop.borrow() {
            return;
        }
        let _sweeper = AbortOnDrop(tokio::spawn(Arc::clone(&self.sessions).run()));
        loop {
            tokio::select! {
                biased;
                changed = stop.changed() => {
                    if changed.is_err() || *stop.borrow() {
                        break;
                    }
                }
                incoming = endpoint.accept() => {
                    let Some(incoming) = incoming else { break };
                    // A spoofed source address must not take a session or
                    // per-address slot. A stateless Retry costs the server
                    // nothing; only a peer that echoes it gets counted.
                    if !incoming.remote_address_validated() {
                        incoming.retry_or_refuse();
                        continue;
                    }
                    if tasks.len() >= MAX_CONNECTIONS {
                        incoming.refuse();
                        continue;
                    }
                    let peer = incoming.remote_address().ip();
                    let Some(slot) = self.peers.acquire(peer) else {
                        incoming.refuse();
                        continue;
                    };
                    // Last, so that only accepted connections are counted.
                    if self.connects.check(&limits::peer_key(peer)).is_err() {
                        incoming.refuse();
                        continue;
                    }
                    let server = Arc::clone(&self);
                    tasks.spawn(async move {
                        let _slot = slot;
                        let result = async {
                            let connection = timeout(OPEN_TIMEOUT, incoming.accept())
                                .await
                                .map_err(|_| Error::Timeout)??;
                            Box::pin(server.session(connection)).await
                        }
                        .await;
                        if let Err(error) = result {
                            tracing::debug!(%error, "authenticated session ended");
                        }
                    });
                }
                _ = tasks.join_next(), if !tasks.is_empty() => {}
            }
        }
        let _ = timeout(Duration::from_secs(2), async {
            while tasks.join_next().await.is_some() {}
        })
        .await;
        tasks.shutdown().await;
    }

    async fn session(self: &Arc<Self>, mut connection: Connection) -> Result<(), Error> {
        let mut conn_id = Id::generate();
        let peer = connection.quic().remote_address().ip();
        let _close = CloseOnDrop(connection.quic().clone());
        let discard = connection.discard_datagrams();
        let (mut stream, hello, request_id, authed) = tokio::select! {
            biased;
            opened = self.sign_in(&mut connection, peer) => opened?,
            never = discard => match never {},
        };
        crate::observe::record_session();
        let (outbound, outgoing) = mpsc::channel(registry::OUTBOUND_CAPACITY);
        let direct = Arc::new(registry::DirectQueue::default());
        let (kicks, kick_rx) = mpsc::channel(1);
        let quic = connection.quic().clone();
        // Resumes a leased seat when the member may still hold it.
        conn_id = self
            .voice
            .connect(conn_id, &authed.resume_token, authed.user.id, quic.clone());
        let _attached =
            self.sessions
                .attach(conn_id, authed.session_id, kicks.clone(), quic.clone());
        self.registry.register(Registration {
            conn_id,
            user_id: authed.user.id,
            connection: quic.clone(),
            outbound: outbound.clone(),
            direct: Arc::clone(&direct),
            kicks,
            client: ClientInfo {
                name: hello.client_name.clone(),
                version: hello.client_version.clone(),
                os: hello.os.clone(),
            },
        });
        let unregister = Unregister {
            registry: Arc::clone(&self.registry),
            conn_id,
        };
        let mut voice_guard = VoiceGuard {
            voice: Arc::clone(&self.voice),
            conn_id,
            user_id: authed.user.id,
            resume_token: authed.resume_token.clone(),
            reconnect: false,
        };
        let context = AuthedContext::new(&authed, conn_id);
        let paged = hello.paged_welcome && !authed.bot;
        // The bus subscription starts at the snapshot's read point.
        let result = match self
            .prepare_welcome(
                &connection,
                &mut stream,
                &authed,
                conn_id,
                request_id,
                paged,
            )
            .await
        {
            Ok((welcome, voice, mut subscription)) => {
                // Before the `Welcome`, so the client never waits for it.
                connection.allow_media();
                self.pump(
                    &context,
                    stream,
                    Pump {
                        outbound,
                        outgoing,
                        direct,
                        kicks: kick_rx,
                        quic: quic.clone(),
                        voice,
                    },
                    &mut subscription,
                    request_id,
                    welcome,
                )
                .await
            }
            Err(error) => Err(error),
        };
        voice_guard.reconnect = reconnectable(close_reason(&quic).await);
        drop(unregister);
        drop(voice_guard);
        result
    }

    /// Accepts the control stream and authenticates its `Hello`. A refusal is
    /// answered before this returns an error.
    async fn sign_in(
        &self,
        connection: &mut Connection,
        peer: IpAddr,
    ) -> Result<
        (
            ServerStream,
            zeroize::Zeroizing<v1::Hello>,
            u32,
            auth::Authenticated,
        ),
        Error,
    > {
        let mut stream = timeout(OPEN_TIMEOUT, connection.accept_control())
            .await
            .map_err(|_| Error::Timeout)??;
        stream.limit_frames(limits::HELLO_FRAME);
        let (request_id, mut hello) = self.receive_hello(connection, &mut stream, peer).await?;
        match self
            .authenticate(&mut hello, connection.quic(), peer, request_id)
            .await
        {
            Ok(authed) => {
                stream.limit_frames(ss_proto::frame::MAX_FRAME_LEN);
                Ok((stream, hello, request_id, authed))
            }
            Err(envelope) => reject(connection, &mut stream, &envelope).await,
        }
    }

    async fn receive_hello(
        &self,
        connection: &Connection,
        stream: &mut ServerStream,
        peer: IpAddr,
    ) -> Result<(u32, zeroize::Zeroizing<v1::Hello>), Error> {
        let envelope = timeout(OPEN_TIMEOUT, stream.recv())
            .await
            .map_err(|_| Error::Timeout)??;
        let mut request_id = envelope.request_id;
        let Some(Msg::Hello(hello)) = envelope.msg else {
            return reject(connection, stream, &hello_failure(request_id)).await;
        };
        let mut hello = zeroize::Zeroizing::new(hello);
        if let Some(refusal) = hello_refusal(request_id, &hello) {
            return reject(connection, stream, &refusal).await;
        }
        if let Err(wait) = self.hellos.check(&limits::peer_key(peer)) {
            return reject(
                connection,
                stream,
                &v1::ServerEnvelope::rate_limited(request_id, "too many connection attempts", wait),
            )
            .await;
        }
        if !matches!(hello.auth, Some(v1::hello::Auth::BotToken(_))) {
            request_id = password_challenge(&self.pool, stream, &mut hello, request_id).await?;
        }
        Ok((request_id, hello))
    }

    /// Checks the credentials and wipes
    /// them from `hello`. `Err` is the frame to send before closing.
    async fn authenticate(
        &self,
        hello: &mut v1::Hello,
        quic: &quinn::Connection,
        peer: IpAddr,
        request_id: u32,
    ) -> Result<auth::Authenticated, Box<v1::ServerEnvelope>> {
        let profile = match &hello.auth {
            Some(v1::hello::Auth::Profile(auth)) => Some(auth),
            Some(v1::hello::Auth::RecoverProfile(recover)) => recover.proof.as_deref(),
            _ => None,
        };
        let outcome = if let Some(profile) = profile {
            let mut binding = [0; 32];
            if quic
                .export_keying_material(&mut binding, ss_proto::profile::EXPORTER_LABEL, &[])
                .is_ok()
            {
                self.auth
                    .profile_hello(hello, profile, peer, &binding)
                    .await
            } else {
                Err(auth::Error::InvalidProfile)
            }
        } else {
            self.auth.hello(hello).await.map(|user| (user, false))
        };
        zeroize::Zeroize::zeroize(hello);
        if let Ok((authed, registered)) = &outcome
            && (*registered || (authed.bot && self.bots.first_sign_in(authed.user.id)))
        {
            self.announce_member(&authed.user).await;
        }
        outcome.map(|(user, _)| user).map_err(|error| {
            tracing::debug!(%error, "hello rejected");
            Box::new(error_envelope(
                request_id,
                error.code(),
                error.wire_message(),
                error.retry_after(),
            ))
        })
    }

    /// Publishes `MemberJoined` for an account that just registered, or a
    /// bot the operator CLI created while this server ran, on its first
    /// sign-in ([`Bots::first_sign_in`]), before its presence, so connected
    /// clients learn of it without reconnecting. A new QUIC session
    /// subscribes later and is not sent its own.
    async fn announce_member(&self, user: &crate::db::User) {
        let member = match self.pool.read().await {
            Ok(mut conn) => {
                crate::handlers::member(&mut conn, user, self.registry.presence(user.id)).await
            }
            Err(error) => Err(error.into()),
        };
        match member {
            Ok(member) => self.bus.publish(
                None,
                server_envelope::Msg::MemberJoined(v1::MemberJoined {
                    member: Some(member),
                }),
            ),
            Err(error) => tracing::warn!(%error, user_id = %user.id, "new member not announced"),
        }
    }

    /// Builds the `Welcome` and the bus subscription that continues from it:
    /// a message counted in its read states is not delivered again, and of the
    /// voice changes only those after the returned one are.
    async fn prepare_welcome(
        &self,
        connection: &Connection,
        stream: &mut ServerStream,
        authed: &auth::Authenticated,
        conn_id: Id,
        request_id: u32,
        paged: bool,
    ) -> Result<(v1::ServerEnvelope, Filled, broadcast::Receiver<ServerEvent>), Error> {
        let built = snapshot::initial(&self.perms, &self.bus, authed.user.id, paged, |id| {
            self.registry.presence(id)
        })
        .await;
        let (mut snapshot, identity, subscription) = match built {
            Ok(built) => built,
            Err(error) => {
                tracing::debug!(%error, "snapshot failed");
                let envelope = v1::ServerEnvelope::error(
                    request_id,
                    v1::ErrorCode::Internal,
                    "internal error",
                );
                return reject(connection, stream, &envelope).await;
            }
        };
        #[cfg(test)]
        self.snapshot_gate.pass().await;
        // The snapshot build reloaded permissions, which may carry a change
        // made outside this process (the operator CLI). Seats are otherwise
        // rechecked only after role, override and channel commands.
        self.voice.refresh_seats(None);
        let voice = self.voice.fill_welcome(&mut snapshot, authed.user.id);
        let generation = self.auth.profile_grant_generation(authed.session_id).await;
        let mut welcome =
            welcome_envelope(request_id, authed, conn_id, &identity, generation, snapshot);
        if paged {
            paging::select(&mut welcome);
        }
        // Halve the DM page until the frame fits or only its cursor remains.
        // The client loads deferred conversations with `ListDms`.
        let before = welcome.encoded_len();
        let mut after = before;
        let mut removed = 0;
        while after > ss_proto::MAX_FRAME_LEN {
            let Some(server_envelope::Msg::Welcome(v1::Welcome {
                snapshot: Some(snapshot),
                ..
            })) = welcome.msg.as_mut()
            else {
                break;
            };
            if snapshot.direct_messages.is_empty() {
                break;
            }
            let keep = snapshot.direct_messages.len() / 2;
            removed += snapshot.direct_messages.len() - keep;
            snapshot::keep_direct(snapshot, keep);
            after = welcome.encoded_len();
        }
        let oversized = after > ss_proto::MAX_FRAME_LEN;
        crate::observe::record_welcome(before, after, removed, oversized);
        if oversized {
            tracing::warn!(
                before,
                after,
                removed,
                "welcome exceeds one frame without DMs"
            );
            let error = v1::ServerEnvelope::error(
                request_id,
                v1::ErrorCode::Invalid,
                "welcome response is too large",
            );
            return reject(connection, stream, &error).await;
        }
        self.admit_again(connection, stream, authed, request_id)
            .await?;
        Ok((welcome, voice, subscription))
    }

    /// Checks again, once the snapshot is built, what `Hello` checked: the
    /// account is not banned and the session still exists. A ban or revoke
    /// committed before this connection was registered, or by another
    /// process, sent it no kick. Refuses the `Hello` as such a kick would
    /// have: the `Error`, the notice, then the close code.
    async fn admit_again(
        &self,
        connection: &Connection,
        stream: &mut ServerStream,
        authed: &auth::Authenticated,
        request_id: u32,
    ) -> Result<(), Error> {
        let checked = async {
            let mut conn = self.pool.read().await?;
            let now = Timestamp::now();
            let ban = crate::db::bans::active_for_user(&mut conn, authed.user.id, now).await?;
            // A bot signs in with a token, not a session: `session_id` is its
            // `bot_tokens` row, which must still be the bot's live token.
            let alive = if authed.bot {
                crate::db::bots::live_for(&mut conn, authed.user.id)
                    .await?
                    .is_some_and(|token| token.id == authed.session_id)
            } else {
                crate::db::sessions::get(&mut conn, authed.session_id)
                    .await?
                    .is_some_and(|session| auth::session_alive(&session, now))
            };
            Ok::<_, crate::db::Error>((ban, alive))
        }
        .await;
        let kick = match checked {
            Ok((None, true)) => return Ok(()),
            Ok((Some(ban), _)) => Kick {
                notice: event_frame(server_envelope::Msg::Banned(v1::Banned {
                    reason: ban.reason.unwrap_or_default(),
                    expires_at: ban.expires_at.map(Timestamp::as_millis),
                })),
                code: registry::CLOSE_BANNED,
                reason: b"banned",
            },
            Ok((None, false)) => Kick {
                notice: event_frame(server_envelope::Msg::SessionRevoked(v1::SessionRevoked {
                    reason: "signed out: this session was ended".into(),
                    ..Default::default()
                })),
                code: auth::CLOSE_SIGNED_OUT,
                reason: b"signed out",
            },
            Err(error) => {
                tracing::debug!(%error, "sign-in recheck failed");
                let envelope = v1::ServerEnvelope::error(
                    request_id,
                    v1::ErrorCode::Internal,
                    "internal error",
                );
                return reject(connection, stream, &envelope).await;
            }
        };
        let _ = timeout(
            NOTICE_TIMEOUT,
            stream.send(&hello_refused_by(request_id, &kick)),
        )
        .await;
        let _ = timeout(NOTICE_TIMEOUT, stream.send(&kick.notice)).await;
        tokio::time::sleep(NOTICE_GRACE).await;
        connection.quic().close(kick.code.into(), kick.reason);
        Err(Error::Protocol)
    }

    async fn pump(
        self: &Arc<Self>,
        context: &AuthedContext,
        stream: ServerStream,
        pump: Pump,
        subscription: &mut broadcast::Receiver<ServerEvent>,
        request_id: u32,
        welcome: v1::ServerEnvelope,
    ) -> Result<(), Error> {
        let (sender, receiver) = stream.split();
        let media_conn = pump.quic.clone();
        let forwarder = Arc::clone(&self.media);
        let media_registry = Arc::clone(&self.registry);
        let media_conn_id = context.conn_id;
        let video_conn = pump.quic.clone();
        let video = self.voice.streams();
        // Boxed to keep the future of a session small.
        let view = Box::new(View::from_welcome(&welcome, pump.voice));
        if let Some(server_envelope::Msg::Welcome(value)) = &welcome.msg
            && let Some(snapshot) = &value.snapshot
        {
            self.registry
                .seed_voice(context.conn_id, registry::VoiceSeen::of(snapshot));
        }
        let write = Outbound {
            sender,
            outgoing: pump.outgoing,
            direct: pump.direct,
            kicks: pump.kicks,
            quic: pump.quic,
            registry: Arc::clone(&self.registry),
        }
        .run(welcome, &self.perms, context.user_id);
        let read = read_inbound(
            self,
            context,
            receiver,
            Queue {
                frames: pump.outbound,
                patience: None,
            },
            subscription,
            request_id,
            view,
        );
        let datagrams = async move {
            loop {
                match media_conn.read_datagram().await {
                    Ok(bytes) => {
                        tokio::task::yield_now().await;
                        if let ForwardOutcome::Disconnect(wait) =
                            forwarder.forward(media_conn_id, &bytes)
                        {
                            media_registry.enqueue(
                                media_conn_id,
                                v1::ServerEnvelope::rate_limited(0, "media bitrate exceeded", wait),
                            );
                            tokio::time::sleep(NOTICE_GRACE).await;
                            media_conn.close(
                                registry::CLOSE_RATE_LIMITED.into(),
                                b"media bitrate exceeded",
                            );
                            return Err(Error::Protocol);
                        }
                    }
                    Err(error) => return Err(Error::Connection(error)),
                }
            }
        };
        tokio::select! {
            result = read => result,
            result = write => result,
            result = datagrams => result,
            result = video.run(media_conn_id, video_conn) => Err(Error::Connection(result)),
        }
    }
}

struct Pump {
    outbound: mpsc::Sender<v1::ServerEnvelope>,
    outgoing: mpsc::Receiver<v1::ServerEnvelope>,
    direct: Arc<registry::DirectQueue>,
    kicks: mpsc::Receiver<Kick>,
    quic: quinn::Connection,
    /// What the `Welcome` says about voice.
    voice: Filled,
}

/// Assemble the authenticated, untrimmed sign-in reply. This may exceed the
/// frame limit. Only `prepare_welcome` trims DMs and admits a reply for sending.
#[must_use]
pub fn welcome_envelope(
    request_id: u32,
    authed: &auth::Authenticated,
    conn_id: Id,
    identity: &v1::ServerSettingsChanged,
    profile_grant_generation: Option<u64>,
    snapshot: v1::Snapshot,
) -> v1::ServerEnvelope {
    v1::ServerEnvelope {
        request_id,
        msg: Some(server_envelope::Msg::Welcome(v1::Welcome {
            user: Some(wire_user(&authed.user)),
            server_info: Some(v1::ServerInfo {
                name: identity.name.clone(),
                has_public_icon: identity.has_public_icon,
                profile_sync: identity.profile_sync,
                version: env!("CARGO_PKG_VERSION").into(),
                features: vec![
                    "auth".into(),
                    "roles".into(),
                    "role-management-v2".into(),
                    "room-administration".into(),
                    "invite-only-rooms".into(),
                    "moderation".into(),
                    "channels".into(),
                    "presence".into(),
                    "voice".into(),
                    "video-streams".into(),
                    "messages".into(),
                    "webhooks".into(),
                    "dms".into(),
                    "dm-unread-counts".into(),
                    "voice-room-chat".into(),
                    "previews".into(),
                    "attachments".into(),
                    "sessions".into(),
                    "profileDevices".into(),
                    "bots".into(),
                    "custom-emoji".into(),
                    "emoji-ids-v2".into(),
                    "reactions".into(),
                    "pins".into(),
                    "topics".into(),
                    "apps".into(),
                ],
            }),
            resume_token: authed.resume_token.clone(),
            snapshot: Some(snapshot),
            conn_id: id_to_bytes(conn_id),
            profile_grant_generation,
            paging: None,
        })),
    }
}

fn wire_user(user: &crate::db::User) -> v1::User {
    let kind = match user.kind {
        ss_core::UserKind::Bot => v1::UserKind::Bot,
        _ => v1::UserKind::User,
    };
    v1::User {
        deleted: user.deleted_at.is_some(),
        id: id_to_bytes(user.id),
        username: user.username.clone(),
        display_name: user.display_name.clone(),
        avatar_attachment_id: user.avatar_attachment_id.map(id_to_bytes),
        kind: kind.into(),
    }
}

/// What this session has told its client about channels.
struct View {
    pager: Option<paging::Pager>,
    /// Guild channels, as last sent. Diffed by [`sync_channels`].
    guild: BTreeMap<Id, v1::Channel>,
    /// DMs the client was sent, by `Welcome`, `ListDms` or an event.
    direct: HashSet<Id>,
    /// When a debounced guild diff is due.
    refresh_at: Option<Instant>,
    /// The last voice change the `Welcome` covers. The subscription is
    /// older than that, so it still holds events up to it.
    voice_change: u64,
    /// Voice rooms shown after the `Welcome`, while older events about them
    /// may still be in the subscription.
    shown: Vec<ShownRoom>,
    /// Voice rooms the client has, where something was kept from it because
    /// the member had no access just then.
    missed: HashSet<Id>,
    /// The voice-state gate of a bot stream. The registry keeps that of a
    /// registered connection.
    seen: Option<registry::VoiceSeen>,
}

/// Who was in a voice room when the client was shown it.
struct ShownRoom {
    room: Id,
    /// The last voice change that list covers.
    change: u64,
    /// The connections in it.
    conns: HashSet<Id>,
}

impl ShownRoom {
    /// Whether the list already tells what `msg`, a change up to
    /// [`Self::change`], announces, or something later. A `TrackRemoved` is
    /// never outdated: track ids are not reused.
    fn covers(&self, msg: &server_envelope::Msg) -> bool {
        voice_conn(msg).is_some_and(|conn| {
            self.conns.contains(&conn) || snapshot::event_channel(msg) == Some(self.room)
        })
    }
}

/// The connection whose seat or new track `msg` announces.
fn voice_conn(msg: &server_envelope::Msg) -> Option<Id> {
    let conn = match msg {
        server_envelope::Msg::VoiceStateUpdated(state) => &state.conn_id,
        server_envelope::Msg::TrackAdded(track) => &track.conn_id,
        _ => return None,
    };
    id_from_bytes(conn).ok()
}

impl View {
    fn from_welcome(welcome: &v1::ServerEnvelope, voice: Filled) -> Self {
        let mut view = Self {
            pager: None,
            guild: BTreeMap::new(),
            direct: HashSet::new(),
            refresh_at: None,
            voice_change: voice.change,
            shown: Vec::new(),
            missed: HashSet::new(),
            seen: None,
        };
        if let Some(server_envelope::Msg::Welcome(value)) = &welcome.msg
            && let Some(snapshot) = &value.snapshot
        {
            view.pager = value.paging.as_ref().map(paging::Pager::new);
            for channel in &snapshot.channels {
                if let Ok(id) = id_from_bytes(&channel.id) {
                    view.guild.insert(id, channel.clone());
                }
            }
            view.direct.extend(
                snapshot
                    .direct_messages
                    .iter()
                    .filter_map(|channel| id_from_bytes(&channel.id).ok()),
            );
        }
        view.miss_rooms(voice.hidden);
        view
    }

    /// Takes the pager back after a command.
    fn set_pager(&mut self, mut pager: Option<paging::Pager>) {
        if let Some(pager) = &mut pager {
            self.miss_rooms(std::mem::take(&mut pager.hidden));
        }
        self.pager = pager;
    }

    /// Notes voice rooms whose people were left out for lack of access. The
    /// next diff takes the room from the client, or shows them after all.
    fn miss_rooms(&mut self, rooms: HashSet<Id>) {
        let before = self.missed.len();
        let guild = &self.guild;
        self.missed
            .extend(rooms.into_iter().filter(|room| guild.contains_key(room)));
        if self.missed.len() > before {
            self.refresh_at
                .get_or_insert_with(|| Instant::now() + REFRESH_DEBOUNCE);
        }
    }

    /// Whether the `Welcome` already showed what `event` announces.
    fn covers(&mut self, event: &ServerEvent) -> bool {
        let Some(news) = &event.voice else {
            return false;
        };
        // Changes come in order, so older lists have done their work.
        self.shown.retain(|shown| shown.change >= news.change);
        news.change <= self.voice_change
    }

    /// Whether `msg`, part of voice change `change`, is in the list of a room
    /// shown since. The connection's own seat never is.
    fn shown_with_room(&self, own: Id, change: Option<u64>, msg: &server_envelope::Msg) -> bool {
        change.is_some_and(|change| {
            voice_conn(msg) != Some(own)
                && self
                    .shown
                    .iter()
                    .any(|shown| change <= shown.change && shown.covers(msg))
        })
    }

    /// Notes that `msg` was kept from the client for lack of access.
    fn miss(&mut self, msg: &server_envelope::Msg) {
        if voice_conn(msg).is_some()
            && let Some(room) = snapshot::event_channel(msg)
            && self.guild.contains_key(&room)
        {
            self.missed.insert(room);
        }
    }
}

/// The command running for this connection. Dropping it, when the
/// connection closes, detaches the task rather than aborting it: the task
/// may be past its commit, and the reload and publish after it must still
/// happen. Only the reply to the closed connection is lost.
struct Inflight {
    cause: Cause,
    task: tokio::task::JoinHandle<(Answer, Option<paging::Pager>)>,
}

impl Inflight {
    async fn answer(&mut self) -> (Answer, Option<paging::Pager>) {
        match (&mut self.task).await {
            Ok(answer) => answer,
            Err(error) => {
                tracing::warn!(%error, "command task failed");
                (
                    Answer {
                        frames: vec![v1::ServerEnvelope::error(
                            self.cause.request_id,
                            v1::ErrorCode::Internal,
                            "internal error",
                        )],
                        events: Vec::new(),
                    },
                    None,
                )
            }
        }
    }
}

async fn answered(inflight: &mut Option<Inflight>) -> (Answer, Option<paging::Pager>) {
    match inflight {
        Some(inflight) => inflight.answer().await,
        None => std::future::pending().await,
    }
}

async fn due(at: Option<Instant>) {
    match at {
        Some(at) => tokio::time::sleep_until(at).await,
        None => std::future::pending().await,
    }
}

async fn send(outbound: &Queue, frame: v1::ServerEnvelope) -> Result<(), Error> {
    let sent = outbound.frames.send(frame);
    let sent = match outbound.patience {
        Some(patience) => timeout(patience, sent).await.map_err(|_| Error::Timeout)?,
        None => sent.await,
    };
    sent.map_err(|_| Error::Control(ControlError::Closed))
}

/// Frames for one client, in order. A full queue makes the sender wait.
struct Queue {
    frames: mpsc::Sender<v1::ServerEnvelope>,
    /// How long one frame may wait for room. `None` for a connection, whose
    /// writer closes it when the client stops reading.
    patience: Option<Duration>,
}

fn event_frame(msg: server_envelope::Msg) -> v1::ServerEnvelope {
    v1::ServerEnvelope {
        request_id: 0,
        msg: Some(msg),
    }
}

async fn read_inbound(
    server: &Arc<Server>,
    context: &AuthedContext,
    mut receiver: ss_net::control::ControlReceiver<v1::ClientEnvelope>,
    outbound: Queue,
    subscription: &mut broadcast::Receiver<ServerEvent>,
    mut last_request: u32,
    mut view: Box<View>,
) -> Result<(), Error> {
    let mut inflight: Option<Inflight> = None;
    loop {
        tokio::select! {
            (answer, pager) = answered(&mut inflight) => {
                inflight = None;
                view.set_pager(pager);
                finish(server, context, &mut view, &outbound, subscription, answer, None).await?;
            }
            inbound = receiver.recv(), if inflight.is_none() => {
                let envelope = inbound?;
                if envelope.request_id <= last_request {
                    return Err(Error::Protocol);
                }
                last_request = envelope.request_id;
                if let Some(Msg::Ping(ping)) = &envelope.msg {
                    // Ping is exempt, and costs nothing, so keepalive never fails.
                    server.registry.record_rtt(context.conn_id);
                    send(&outbound, pong(envelope.request_id, *ping)).await?;
                    continue;
                }
                if let Err(wait) = server.commands.check(&context.user_id) {
                    let frame = v1::ServerEnvelope::rate_limited(
                        envelope.request_id,
                        "too many commands",
                        wait,
                    );
                    send(&outbound, frame).await?;
                    continue;
                }
                let task_server = Arc::clone(server);
                let task_context = context.clone();
                // Commands run serially. Only the active command can advance
                // this connection's cursors, without a global snapshot cache.
                let mut pager = view.pager.take();
                inflight = Some(Inflight {
                    cause: Cause {
                        conn: context.conn_id,
                        request_id: envelope.request_id,
                    },
                    task: tokio::spawn(async move {
                        let answer = if let (Some(pager), Some(Msg::ListWelcomePage(request))) = (&mut pager, &envelope.msg) {
                            pager.reply(&task_server, &task_context, envelope.request_id, request).await
                        } else {
                            replies(&task_server, &task_context, &envelope).await
                        };
                        publish(&task_server, &task_context, answer.events.clone());
                        (answer, pager)
                    }),
                });
            }
            event = subscription.recv() => {
                match event {
                    // This session's own command made the change, so its reply
                    // is due first. The command is past everything that can
                    // take long: at most its audit row is being committed.
                    Ok(event) if inflight.as_ref().is_some_and(|command| {
                        event.cause == Some(command.cause)
                    }) => {
                        let (answer, pager) = answered(&mut inflight).await;
                        inflight = None;
                        view.set_pager(pager);
                        finish(
                            server, context, &mut view, &outbound, subscription, answer, Some(event),
                        )
                        .await?;
                    }
                    Ok(event) => on_event(server, context, &mut view, &outbound, &event).await?,
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        fell_behind(server, context).await;
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
            () = due(view.refresh_at) => {
                sync_channels(server, context, &mut view, &outbound).await?;
            }
        }
    }
    Ok(())
}

/// Ends a session that fell behind the bus. The writer sends the notice and
/// closes; the session ends with it. Nothing more is read or delivered.
async fn fell_behind(server: &Server, context: &AuthedContext) {
    server.registry.kick_slow(context.conn_id);
    std::future::pending::<()>().await;
}

/// Sends a finished command's reply and updates this session's view. The
/// command's task has already published the events for everyone else.
/// `caused` is an event of this command that the session took from the bus
/// before the reply.
async fn finish(
    server: &Server,
    context: &AuthedContext,
    view: &mut View,
    outbound: &Queue,
    subscription: &mut broadcast::Receiver<ServerEvent>,
    answer: Answer,
    caused: Option<ServerEvent>,
) -> Result<(), Error> {
    #[cfg(test)]
    server.reply_gate.pass().await;
    let refresh = answer.events.iter().any(refreshes_guild);
    for frame in answer.frames {
        if frame.msg.as_ref().is_some_and(channel_event) {
            continue;
        }
        if !reply_visible(server, context, &frame) {
            continue;
        }
        if frame.request_id == 0
            && let Some(msg) = &frame.msg
            && let Some(channel) = snapshot::event_channel(msg)
        {
            announce_channel(server, context, view, outbound, msg, channel).await?;
        }
        if let Some(server_envelope::Msg::Ack(v1::Ack {
            result: Some(v1::ack::Result::DmPage(page)),
            ..
        })) = &frame.msg
        {
            view.direct.extend(
                page.channels
                    .iter()
                    .filter_map(|channel| id_from_bytes(&channel.id).ok()),
            );
        }
        send(outbound, frame).await?;
    }
    if let Some(event) = caused {
        on_event(server, context, view, outbound, &event).await?;
    }
    let direct = answer
        .events
        .iter()
        .any(|event| direct_channel(event).is_some());
    if refresh || direct {
        // Members leave a deleted room before the room goes. A change to a
        // DM comes from the bus too, after the older ones ahead of it there.
        for _ in 0..subscription.len() {
            match subscription.try_recv() {
                Ok(event) => on_event(server, context, view, outbound, &event).await?,
                Err(broadcast::error::TryRecvError::Lagged(_)) => {
                    fell_behind(server, context).await;
                }
                Err(_) => break,
            }
        }
    }
    if refresh {
        sync_channels(server, context, view, outbound).await?;
    }
    Ok(())
}

/// Publishes a command's events. Other sessions only diff their view on a
/// guild channel event and never forward it, so one stands for the whole
/// batch: deleting a category of hundreds of channels must not overflow the
/// bus and close every other session.
///
/// `MessageCreated` is skipped: `Messages::send` published it under the bus
/// hold, before its commit could be seen by a session signing in. So are the
/// events of a DM: `DirectMessages` published them in the order of the
/// commits.
fn publish(server: &Server, context: &AuthedContext, events: Vec<server_envelope::Msg>) {
    let mut guild_published = false;
    for event in events {
        if matches!(event, server_envelope::Msg::MessageCreated(_))
            || direct_channel(&event).is_some()
        {
            continue;
        }
        // The member's own business: straight to their other connections.
        if let server_envelope::Msg::ReadStateUpdated(_)
        | server_envelope::Msg::TopicFollowChanged(_) = &event
        {
            for conn in server.registry.connection_ids(context.user_id) {
                if conn == context.conn_id {
                    continue;
                }
                server.registry.enqueue(conn, event_frame(event.clone()));
            }
            continue;
        }
        if channel_event(&event) {
            if guild_published {
                continue;
            }
            guild_published = true;
        }
        server.bus.publish(Some(context.conn_id), event);
    }
}

/// Handles one bus event for this session.
async fn on_event(
    server: &Server,
    context: &AuthedContext,
    view: &mut View,
    outbound: &Queue,
    event: &ServerEvent,
) -> Result<(), Error> {
    if event.origin == Some(context.conn_id) || view.covers(event) {
        return Ok(());
    }
    let change = event.voice.as_ref().map(|news| news.change);
    if let Some(news) = &event.voice
        && let Some((conn, present)) = &news.direct
        && *conn == context.conn_id
    {
        for msg in present.iter() {
            on_message(server, context, view, outbound, msg, change).await?;
        }
    }
    let followed = followed(event, context.user_id);
    let msg = followed.as_ref().unwrap_or(&event.msg);
    on_message(server, context, view, outbound, msg, change).await
}

/// Delivers one message this session may be due. `change` numbers the voice
/// change it is part of.
async fn on_message(
    server: &Server,
    context: &AuthedContext,
    view: &mut View,
    outbound: &Queue,
    msg: &server_envelope::Msg,
    change: Option<u64>,
) -> Result<(), Error> {
    if direct_channel(msg).is_some() {
        return apply_direct(server, context, view, outbound, msg).await;
    }
    if refreshes_guild(msg) {
        view.refresh_at
            .get_or_insert_with(|| Instant::now() + REFRESH_DEBOUNCE);
    }
    if channel_event(msg) {
        return Ok(());
    }
    if let Some(channel) = snapshot::event_channel(msg) {
        announce_channel(server, context, view, outbound, msg, channel).await?;
    }
    if view.shown_with_room(context.conn_id, change, msg) {
        return Ok(());
    }
    if let Some(frame) = admitted(server, context, view, msg) {
        send(outbound, frame).await?;
    }
    Ok(())
}

/// A new message as a follower of its topic gets it. `None` for everyone
/// else, whose copy says nothing about who follows.
fn followed(event: &ServerEvent, user: Id) -> Option<server_envelope::Msg> {
    let server_envelope::Msg::MessageCreated(created) = &*event.msg else {
        return None;
    };
    event.followers.contains(&user).then(|| {
        server_envelope::Msg::MessageCreated(v1::MessageCreated {
            followed: true,
            ..created.clone()
        })
    })
}

/// Makes sure the client has `channel` before `msg`, an event in it: clients
/// drop what happens in a channel they do not know. Flushes a pending diff.
/// Permissions change before anyone is told of it, so the first event in a
/// new channel can also arrive with no diff pending, even ahead of the reply
/// to the command that made the channel visible.
async fn announce_channel(
    server: &Server,
    context: &AuthedContext,
    view: &mut View,
    outbound: &Queue,
    msg: &server_envelope::Msg,
    channel: Id,
) -> Result<(), Error> {
    // The device hears about this one from the app it stands beside.
    if server.perms.is_app_chat(channel) {
        return Ok(());
    }
    if view.refresh_at.is_some() {
        sync_channels(server, context, view, outbound).await?;
    }
    announce_direct(server, context, view, outbound, channel).await?;
    let known = view.guild.contains_key(&channel) || view.direct.contains(&channel);
    if (!known || view.missed.contains(&channel))
        && snapshot::delivers(&server.perms, context.user_id, msg)
    {
        show_channels(server, context, view, outbound).await?;
    }
    Ok(())
}

/// Sends a DM the client was never told about (it was past the `Welcome`
/// page) before the first event in it.
async fn announce_direct(
    server: &Server,
    context: &AuthedContext,
    view: &mut View,
    outbound: &Queue,
    channel: Id,
) -> Result<(), Error> {
    if view.direct.contains(&channel)
        || !server
            .perms
            .direct_members(channel)
            .is_some_and(|members| members.contains(&context.user_id))
    {
        return Ok(());
    }
    let wire = snapshot::direct_channel(&server.perms, context.user_id, channel)
        .await
        .map_err(|error| {
            tracing::debug!(%error, "dm lookup failed");
            Error::Protocol
        })?;
    let Some(wire) = wire else {
        return Ok(());
    };
    view.direct.insert(channel);
    send(
        outbound,
        event_frame(server_envelope::Msg::ChannelCreated(v1::ChannelCreated {
            channel: Some(wire),
        })),
    )
    .await
}

/// Applies a DM channel event from its own payload: members see it created
/// or updated, a session that knew the DM and is no longer in it sees it
/// deleted, and everyone else sees nothing. No database read.
async fn apply_direct(
    server: &Server,
    context: &AuthedContext,
    view: &mut View,
    outbound: &Queue,
    msg: &server_envelope::Msg,
) -> Result<(), Error> {
    let Some(channel) = direct_channel(msg) else {
        return Ok(());
    };
    let Ok(id) = id_from_bytes(&channel.id) else {
        return Ok(());
    };
    let deleted = matches!(msg, server_envelope::Msg::ChannelDeleted(_));
    let me = id_to_bytes(context.user_id);
    let member = !deleted && channel.member_ids.contains(&me);
    let known = view.direct.contains(&id);
    let out = if member {
        let mut wire = channel.clone();
        wire.effective_permissions = server
            .perms
            .channel_permissions(context.user_id, id)
            .ok()
            .map(|permissions| permissions.bits());
        view.direct.insert(id);
        if known {
            server_envelope::Msg::ChannelUpdated(v1::ChannelUpdated {
                channel: Some(wire),
            })
        } else {
            server_envelope::Msg::ChannelCreated(v1::ChannelCreated {
                channel: Some(wire),
            })
        }
    } else if known {
        view.direct.remove(&id);
        server_envelope::Msg::ChannelDeleted(v1::ChannelDeleted {
            channel: Some(channel.clone()),
        })
    } else {
        return Ok(());
    };
    send(outbound, event_frame(out)).await
}

fn pong(request_id: u32, ping: v1::Ping) -> v1::ServerEnvelope {
    v1::ServerEnvelope {
        request_id,
        msg: Some(server_envelope::Msg::Pong(v1::Pong {
            sent_at: ping.sent_at,
            server_time: Timestamp::now().as_millis(),
        })),
    }
}

fn channel_event(event: &server_envelope::Msg) -> bool {
    matches!(
        event,
        server_envelope::Msg::ChannelCreated(_)
            | server_envelope::Msg::ChannelUpdated(_)
            | server_envelope::Msg::ChannelDeleted(_)
    )
}

/// The channel of a DM or group-DM channel event.
fn direct_channel(event: &server_envelope::Msg) -> Option<&v1::Channel> {
    let channel = match event {
        server_envelope::Msg::ChannelCreated(v1::ChannelCreated { channel })
        | server_envelope::Msg::ChannelUpdated(v1::ChannelUpdated { channel })
        | server_envelope::Msg::ChannelDeleted(v1::ChannelDeleted { channel }) => {
            channel.as_ref()?
        }
        _ => return None,
    };
    matches!(
        v1::ChannelKind::try_from(channel.kind),
        Ok(v1::ChannelKind::Dm | v1::ChannelKind::GroupDm)
    )
    .then_some(channel)
}

/// Whether `event` can change which guild channels a session sees.
fn refreshes_guild(event: &server_envelope::Msg) -> bool {
    (channel_event(event) && direct_channel(event).is_none())
        || matches!(
            event,
            server_envelope::Msg::RoleCreated(_)
                | server_envelope::Msg::RoleUpdated(_)
                | server_envelope::Msg::RoleDeleted(_)
                | server_envelope::Msg::MemberRolesUpdated(_)
        )
}

/// Brings the client's guild channels up to date.
async fn sync_channels(
    server: &Server,
    context: &AuthedContext,
    view: &mut View,
    outbound: &Queue,
) -> Result<(), Error> {
    view.refresh_at = None;
    let current = show_channels(server, context, view, outbound).await?;
    for (id, old) in std::mem::replace(&mut view.guild, current) {
        if !view.guild.contains_key(&id) {
            view.missed.remove(&id);
            match &mut view.seen {
                Some(seen) => seen.forget(id),
                None => server.registry.forget_voice(context.conn_id, id),
            }
            send(
                outbound,
                event_frame(server_envelope::Msg::ChannelDeleted(v1::ChannelDeleted {
                    channel: Some(old),
                })),
            )
            .await?;
        }
    }
    Ok(())
}

/// Sends the guild channels that are new or changed, a new voice room with
/// everyone in it, and returns all the member sees now. Channels that are
/// gone stay until [`sync_channels`]: with no diff pending, the events that
/// empty a deleted room are still to come.
async fn show_channels(
    server: &Server,
    context: &AuthedContext,
    view: &mut View,
    outbound: &Queue,
) -> Result<BTreeMap<Id, v1::Channel>, Error> {
    server
        .channel_views
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let current = snapshot::channel_view(&server.perms, context.user_id)
        .await
        .map_err(|error| {
            tracing::debug!(%error, "channel view failed");
            Error::Protocol
        })?;
    for (id, channel) in &current {
        let old = view.guild.get(id);
        let new = old.is_none();
        let msg = match old {
            None => Some(server_envelope::Msg::ChannelCreated(v1::ChannelCreated {
                channel: Some(channel.clone()),
            })),
            Some(old) if old != channel => {
                Some(server_envelope::Msg::ChannelUpdated(v1::ChannelUpdated {
                    channel: Some(channel.clone()),
                }))
            }
            Some(_) => None,
        };
        if let Some(msg) = msg {
            send(outbound, event_frame(msg)).await?;
            view.guild.insert(*id, channel.clone());
        }
        let voice = channel.kind == i32::from(v1::ChannelKind::Voice);
        if voice && (new || view.missed.contains(id)) {
            show_people(server, context, view, outbound, *id).await?;
        }
    }
    Ok(current)
}

/// Sends who is in voice room `room`, which the client has just been sent,
/// and what they publish. Older events about them are still to come from the
/// bus; [`View::shown_with_room`] leaves those out.
///
/// The client's own seat is not included. It can be the work of a command
/// whose reply is still due, and its events follow that reply.
async fn show_people(
    server: &Server,
    context: &AuthedContext,
    view: &mut View,
    outbound: &Queue,
    room: Id,
) -> Result<(), Error> {
    #[cfg(test)]
    server.room_gate.pass().await;
    view.missed.remove(&room);
    let (present, change) = server.voice.present(room);
    let mut conns = HashSet::new();
    for msg in &present {
        let Some(conn) = voice_conn(msg).filter(|conn| *conn != context.conn_id) else {
            continue;
        };
        // Access can go while a slow client reads this.
        let Some(frame) = admitted(server, context, view, msg) else {
            break;
        };
        send(outbound, frame).await?;
        if matches!(msg, server_envelope::Msg::VoiceStateUpdated(_)) {
            conns.insert(conn);
        }
    }
    view.shown.retain(|shown| shown.room != room);
    view.shown.push(ShownRoom {
        room,
        change,
        conns,
    });
    Ok(())
}

/// Whether an event frame on the actor's own reply may be sent. The ack and
/// error frames always go. Events pass the same checks as fan-out, so a
/// moderator's reply never names a hidden channel, except that the actor
/// always sees events about invites they created.
fn reply_visible(server: &Server, context: &AuthedContext, frame: &v1::ServerEnvelope) -> bool {
    if frame.request_id != 0 {
        return true;
    }
    let Some(msg) = &frame.msg else {
        return true;
    };
    let own_invite = match msg {
        server_envelope::Msg::InviteCreated(v1::InviteCreated { invite })
        | server_envelope::Msg::InviteRevoked(v1::InviteRevoked { invite }) => invite
            .as_ref()
            .is_some_and(|invite| invite.created_by == id_to_bytes(context.user_id)),
        _ => false,
    };
    (own_invite || snapshot::delivers(&server.perms, context.user_id, msg))
        && server.registry.admit_voice(context.conn_id, frame)
}

/// The frame for a bus event that passes the visibility filter and the
/// voice-state gate, and so must be sent to this session. The caller waits
/// for room in the session's queue: a client that reads too slowly falls
/// behind on the bus and is closed, never sent a stream with a frame missing.
fn admitted(
    server: &Server,
    context: &AuthedContext,
    view: &mut View,
    msg: &server_envelope::Msg,
) -> Option<v1::ServerEnvelope> {
    if !snapshot::delivers(&server.perms, context.user_id, msg) {
        view.miss(msg);
        return None;
    }
    let frame = event_frame(for_viewer(server, context, msg));
    let admitted = match &mut view.seen {
        Some(seen) => seen.admit(context.conn_id, &frame),
        None => server.registry.admit_voice(context.conn_id, &frame),
    };
    admitted.then_some(frame)
}

/// Keep administrative metadata out of public member and bot events.
fn for_viewer(
    server: &Server,
    context: &AuthedContext,
    msg: &server_envelope::Msg,
) -> server_envelope::Msg {
    let mut msg = msg.clone();
    let change = match &mut msg {
        server_envelope::Msg::ServerSettingsChanged(profile) => Some(&mut profile.change),
        server_envelope::Msg::ReactionLimitsChanged(event) => {
            event.settings.as_mut().map(|settings| &mut settings.change)
        }
        _ => None,
    };
    if let Some(change) = change
        && !server.perms.can_see_settings_editor(context.user_id)
    {
        *change = None;
    }
    msg
}

/// Writes the session's own queue and frames addressed to it by other tasks,
/// and carries out a kick.
///
/// The reply to `Hello` is the first frame the client reads. Until it is
/// written, frames other tasks addressed to the connection while it signed
/// in wait in its [`registry::DirectQueue`] (with that queue's bounds) and
/// follow the `Welcome`. A kick, ban or revoked session that is already in
/// the kick slot replaces the `Welcome` with the `Error` it implies
/// ([`hello_refused_by`]), so the snapshot is never sent; one that arrives
/// while the `Welcome` is being written follows it. A write that stalls past the
/// slow-consumer grace closes the connection; a kick that arrives during a
/// stalled write closes it without the notice, since the stream is
/// mid-frame.
struct Outbound {
    sender: ss_net::control::ControlSender<v1::ServerEnvelope>,
    outgoing: mpsc::Receiver<v1::ServerEnvelope>,
    direct: Arc<registry::DirectQueue>,
    kicks: mpsc::Receiver<Kick>,
    quic: quinn::Connection,
    registry: Arc<ConnectionRegistry>,
}

impl Outbound {
    async fn run(
        mut self,
        welcome: v1::ServerEnvelope,
        perms: &PermissionService,
        user: Id,
    ) -> Result<(), Error> {
        // A kick that came while the connection signed in wins over its
        // snapshot: the `Hello` is refused instead, and the notice follows.
        if let Ok(kick) = self.kicks.try_recv() {
            let refusal = hello_refused_by(welcome.request_id, &kick);
            let _ = timeout(NOTICE_TIMEOUT, self.sender.send(&refusal)).await;
            self.carry_out(&kick).await;
            return Ok(());
        }
        let mut frame = welcome;
        loop {
            paging::filter_queued_tracks(&mut frame, perms, user);
            if !self.write(&frame).await? {
                break;
            }
            let Some(next) = self.next().await else { break };
            frame = next;
        }
        Ok(())
    }

    /// The next frame to write: a kick before anything (carried out here,
    /// `None`), then frames addressed to the connection, then its own queue.
    /// `None` also when the session has ended.
    async fn next(&mut self) -> Option<v1::ServerEnvelope> {
        loop {
            match self.kicks.try_recv() {
                Ok(kick) => {
                    self.carry_out(&kick).await;
                    return None;
                }
                Err(mpsc::error::TryRecvError::Disconnected) => return None,
                Err(mpsc::error::TryRecvError::Empty) => {}
            }
            if let Some(frame) = self.direct.pop() {
                return Some(frame);
            }
            tokio::select! {
                biased;
                kick = self.kicks.recv() => {
                    self.carry_out(&kick?).await;
                    return None;
                }
                () = self.direct.ready() => {}
                frame = self.outgoing.recv() => return frame,
            }
        }
    }

    /// Writes one frame. `false` when the connection was closed meanwhile,
    /// for a stalled write or a kick.
    async fn write(&mut self, frame: &v1::ServerEnvelope) -> Result<bool, Error> {
        let outcome = {
            let write = timeout(self.registry.slow_after(), self.sender.send(frame));
            tokio::pin!(write);
            tokio::select! {
                biased;
                written = &mut write => Written::Done(written),
                kick = self.kicks.recv() => {
                    let finished = timeout(NOTICE_TIMEOUT, &mut write).await;
                    Written::Kicked(kick.map(Box::new), matches!(finished, Ok(Ok(Ok(())))))
                }
            }
        };
        match outcome {
            Written::Done(Ok(Ok(()))) => return Ok(true),
            Written::Done(Ok(Err(error))) => return Err(Error::Control(error)),
            Written::Done(Err(_)) => {
                crate::observe::record_slow_disconnect();
                notify_and_close(
                    &mut self.sender,
                    &self.quic,
                    &registry::notice("control consumer too slow"),
                    registry::CLOSE_SLOW,
                    b"control consumer too slow",
                )
                .await;
            }
            Written::Kicked(Some(kick), true) => self.carry_out(&kick).await,
            Written::Kicked(kick, _) => {
                if let Some(kick) = kick {
                    self.quic.close(kick.code.into(), kick.reason);
                }
            }
        }
        Ok(false)
    }

    /// Sends the kick's notice, then closes.
    async fn carry_out(&mut self, kick: &Kick) {
        notify_and_close(
            &mut self.sender,
            &self.quic,
            &kick.notice,
            kick.code,
            kick.reason,
        )
        .await;
    }
}

/// The `Hello` refusal a kick that came during sign-in stands for, by the
/// codes of `02-protocol.md` §1.2: a ban and a revoked session are final as
/// they are; a kick is `FORBIDDEN`, final as its close code 3 is; a shutdown
/// or a slow-consumer close is `INTERNAL`, which the client retries.
fn hello_refused_by(request_id: u32, kick: &Kick) -> v1::ServerEnvelope {
    let (code, message) = match kick.code {
        registry::CLOSE_BANNED => (v1::ErrorCode::Banned, "banned".into()),
        registry::CLOSE_KICKED => (v1::ErrorCode::Forbidden, "kicked".into()),
        auth::CLOSE_SIGNED_OUT => (
            v1::ErrorCode::Unauthenticated,
            "signed out: this session was ended".into(),
        ),
        _ => (
            v1::ErrorCode::Internal,
            String::from_utf8_lossy(kick.reason).into_owned(),
        ),
    };
    v1::ServerEnvelope::error(request_id, code, message)
}

enum Written {
    Done(Result<Result<(), ControlError>, tokio::time::error::Elapsed>),
    /// A kick arrived mid-write; `true` when the write then finished.
    Kicked(Option<Box<Kick>>, bool),
}

async fn notify_and_close(
    sender: &mut ss_net::control::ControlSender<v1::ServerEnvelope>,
    quic: &quinn::Connection,
    notice: &v1::ServerEnvelope,
    code: u32,
    reason: &[u8],
) {
    let _ = timeout(NOTICE_TIMEOUT, sender.send(notice)).await;
    tokio::time::sleep(NOTICE_GRACE).await;
    quic.close(code.into(), reason);
}

async fn replies(
    server: &Server,
    context: &AuthedContext,
    envelope: &v1::ClientEnvelope,
) -> Answer {
    let request_id = envelope.request_id;
    tracing::trace!(
        user_id = %context.user_id,
        conn_id = %context.conn_id,
        permissions = context.perms_cache.bits(),
        "dispatch"
    );
    if let Some(Msg::Ping(ping)) = &envelope.msg {
        return Answer {
            frames: vec![pong(request_id, *ping)],
            events: Vec::new(),
        };
    }
    let Some(msg) = &envelope.msg else {
        return Answer {
            frames: vec![unsupported(request_id)],
            events: Vec::new(),
        };
    };
    if let Some(refused) = bot_budget(server, context, request_id) {
        return refused;
    }
    let cause = Cause {
        conn: context.conn_id,
        request_id,
    };
    let caller = auth::sessions_caller(
        context.user_id,
        context.session_id,
        context.conn_id,
        server.perms.is_bot(context.user_id),
    );
    if let Some(result) = server.sessions.dispatch(caller, request_id, msg).await {
        return session_answer(request_id, result);
    }
    if let Some(result) = server.voice.dispatch(cause, context.user_id, msg).await {
        return voice_answer(request_id, result);
    }
    let Some(result) = handle(server, context, cause, msg).await else {
        return Answer {
            frames: vec![unsupported(request_id)],
            events: Vec::new(),
        };
    };
    match result {
        Ok(reply) => {
            #[cfg(test)]
            server.effect_gate.pass().await;
            let events = reply.events;
            // Only a role, grant, override or guild channel change can cost
            // a seat or the speak bit; a chat message must not recheck every
            // seat under the media lock.
            if events.iter().any(refreshes_guild) {
                server.voice.refresh_seats(Some(cause));
            }
            for channel in deleted_channels(&events) {
                server.voice.evacuate(cause, channel);
            }
            let mut frames = vec![v1::ServerEnvelope::ack(request_id, reply.ack)];
            for event in &events {
                frames.push(v1::ServerEnvelope {
                    request_id: 0,
                    msg: Some(event.clone()),
                });
            }
            Answer { frames, events }
        }
        Err(error) => {
            tracing::debug!(%error, "command rejected");
            Answer {
                frames: vec![error_envelope(
                    request_id,
                    error.code(),
                    error.wire_message(),
                    error.retry_after(),
                )],
                events: Vec::new(),
            }
        }
    }
}

/// The handler that answers `msg`, if any does.
async fn handle(
    server: &Server,
    context: &AuthedContext,
    cause: Cause,
    msg: &Msg,
) -> Option<Result<crate::handlers::CommandReply, crate::handlers::Error>> {
    let user = context.user_id;
    if matches!(msg, Msg::GetConnectionStats(_)) {
        let counters = server.registry.sending_path(context.conn_id)?;
        return Some(Ok(crate::handlers::CommandReply {
            ack: v1::ack::Result::ConnectionStats(counters),
            events: Vec::new(),
        }));
    }
    if let Some(result) = server.presence.dispatch(user, cause, msg) {
        return Some(result);
    }
    if let Some(result) = server.moderation.dispatch(user, cause, msg).await {
        if let Msg::BanUser(_) | Msg::UnbanUser(_) | Msg::DeleteMember(_) = msg
            && result.is_ok()
        {
            server.apps.members_changed().await;
        }
        return Some(result);
    }
    if let Some(result) = server.roles.dispatch(user, msg).await {
        return Some(result);
    }
    if let Some(result) = server.dms.dispatch(user, cause, msg).await {
        return Some(result);
    }
    if let Some(result) = server.channels.dispatch(user, msg).await {
        return Some(result);
    }
    if let Some(result) = server.messages.dispatch(user, context.conn_id, msg).await {
        return Some(result);
    }
    if let Some(result) = server.webhooks.dispatch(user, msg).await {
        return Some(result);
    }
    if let Some(result) = server.topics.dispatch(user, msg).await {
        return Some(result);
    }
    if let Some(result) = server.apps.dispatch(user, context.conn_id, msg).await {
        return Some(result);
    }
    if let Some(result) = server.bots.dispatch(user, msg).await {
        return Some(result);
    }
    if let Some(result) = server.profiles.dispatch(user, msg).await {
        return Some(result);
    }
    if let Some(result) = server.emoji.dispatch(user, msg).await {
        return Some(result);
    }
    if let Some(result) = server.reactions.dispatch(user, msg).await {
        return Some(result);
    }
    server.pins.dispatch(user, msg).await
}

/// Bots also spend their own budget, on every transport (T-080).
fn bot_budget(server: &Server, context: &AuthedContext, request_id: u32) -> Option<Answer> {
    let wait = server.bots.spend(context.user_id).err()?;
    Some(Answer {
        frames: vec![v1::ServerEnvelope::rate_limited(
            request_id,
            "bot is sending too many requests",
            wait,
        )],
        events: Vec::new(),
    })
}

/// The rooms have announced the change already ([`crate::voice`]).
fn voice_answer(
    request_id: u32,
    result: Result<v1::ack::Result, crate::handlers::Error>,
) -> Answer {
    match result {
        Ok(ack) => Answer {
            frames: vec![v1::ServerEnvelope::ack(request_id, ack)],
            events: Vec::new(),
        },
        Err(error) => {
            tracing::debug!(%error, "voice command rejected");
            Answer {
                frames: vec![error_envelope(
                    request_id,
                    error.code(),
                    error.wire_message(),
                    error.retry_after(),
                )],
                events: Vec::new(),
            }
        }
    }
}

/// `Ok(None)`: the `Ack` already went out as the connection's last frame.
fn session_answer(
    request_id: u32,
    result: Result<Option<v1::ack::Result>, crate::handlers::Error>,
) -> Answer {
    let frames = match result {
        Ok(None) => Vec::new(),
        Ok(Some(ack)) => vec![v1::ServerEnvelope::ack(request_id, ack)],
        Err(error) => vec![error_envelope(
            request_id,
            error.code(),
            error.wire_message(),
            error.retry_after(),
        )],
    };
    Answer {
        frames,
        events: Vec::new(),
    }
}

fn deleted_channels(events: &[server_envelope::Msg]) -> Vec<Id> {
    events
        .iter()
        .filter_map(|event| {
            let server_envelope::Msg::ChannelDeleted(deleted) = event else {
                return None;
            };
            let channel = deleted.channel.as_ref()?;
            id_from_bytes(&channel.id).ok()
        })
        .collect()
}

/// `Error` for `code`, carrying `retry_after_ms` when the failure is a quota.
fn error_envelope(
    request_id: u32,
    code: v1::ErrorCode,
    message: String,
    retry_after: Option<Duration>,
) -> v1::ServerEnvelope {
    match retry_after {
        Some(wait) => v1::ServerEnvelope::rate_limited(request_id, message, wait),
        None => v1::ServerEnvelope::error(request_id, code, message),
    }
}

/// Ask for a password only after TLS and only when required. The first
/// Hello's identity stays fixed. No accounts are touched during this exchange.
async fn password_challenge(
    pool: &crate::db::Pool,
    stream: &mut ServerStream,
    hello: &mut v1::Hello,
    id: u32,
) -> Result<u32, Error> {
    use crate::db::settings;
    if !hello.server_password.is_empty() {
        return Err(Error::Protocol);
    }
    let required = {
        let mut conn = pool.read().await.map_err(|_| Error::Protocol)?;
        settings::get(&mut conn, settings::SERVER_PASSWORD)
            .await
            .map_err(|_| Error::Protocol)?
            .is_some()
    };
    if !required {
        return Ok(id);
    }
    let error = auth::Error::ServerPasswordRequired;
    stream
        .send(&v1::ServerEnvelope::error(
            id,
            error.code(),
            error.wire_message(),
        ))
        .await?;
    let response = timeout(OPEN_TIMEOUT, stream.recv())
        .await
        .map_err(|_| Error::Timeout)??;
    let Some(Msg::Hello(reply)) = response.msg else {
        return Err(Error::Protocol);
    };
    let mut reply = zeroize::Zeroizing::new(reply);
    if response.request_id <= id
        || hello_refusal(response.request_id, &reply).is_some()
        || reply.auth.is_some()
    {
        return Err(Error::Protocol);
    }
    hello.server_password = std::mem::take(&mut reply.server_password);
    Ok(response.request_id)
}

fn unsupported(request_id: u32) -> v1::ServerEnvelope {
    v1::ServerEnvelope::error(request_id, v1::ErrorCode::Invalid, "unsupported command")
}

/// Why a `Hello` is refused before authentication, if it is.
fn hello_refusal(request_id: u32, hello: &v1::Hello) -> Option<v1::ServerEnvelope> {
    if request_id == 0 {
        return Some(hello_failure(request_id));
    }
    if !ss_proto::is_supported_version(hello.protocol_version) {
        return Some(ss_proto::unsupported_version(request_id));
    }
    None
}

fn hello_failure(request_id: u32) -> v1::ServerEnvelope {
    v1::ServerEnvelope::error(
        request_id,
        v1::ErrorCode::Invalid,
        "first request must be Hello with a nonzero id",
    )
}

async fn reject<T>(
    connection: &Connection,
    stream: &mut ServerStream,
    envelope: &v1::ServerEnvelope,
) -> Result<T, Error> {
    stream.send(envelope).await?;
    // Leave the connection open long enough for the error frame to arrive.
    // `CloseOnDrop` closes it when this session returns.
    let _ = timeout(Duration::from_secs(1), connection.quic().closed()).await;
    Err(Error::Protocol)
}

struct VoiceGuard {
    voice: Arc<Voice>,
    conn_id: Id,
    user_id: Id,
    resume_token: String,
    reconnect: bool,
}

impl Drop for VoiceGuard {
    fn drop(&mut self) {
        if self.reconnect
            && self
                .voice
                .lease(self.resume_token.clone(), self.conn_id, self.user_id)
        {
            return;
        }
        self.voice.detach(self.conn_id);
    }
}

fn reconnectable(reason: Option<quinn::ConnectionError>) -> bool {
    match reason {
        Some(quinn::ConnectionError::ApplicationClosed(close)) => close.error_code != 0_u32.into(),
        Some(quinn::ConnectionError::Reset | quinn::ConnectionError::TimedOut) => true,
        _ => false,
    }
}

async fn close_reason(connection: &quinn::Connection) -> Option<quinn::ConnectionError> {
    match connection.close_reason() {
        Some(reason) => Some(reason),
        None => timeout(Duration::from_secs(1), connection.closed())
            .await
            .ok(),
    }
}

struct Unregister {
    registry: Arc<ConnectionRegistry>,
    conn_id: Id,
}

impl Drop for Unregister {
    fn drop(&mut self) {
        self.registry.unregister(self.conn_id);
    }
}

struct AbortOnDrop(tokio::task::JoinHandle<()>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

struct CloseOnDrop(quinn::Connection);

impl Drop for CloseOnDrop {
    fn drop(&mut self) {
        if self.0.close_reason().is_none() {
            self.0.close(0_u32.into(), b"session ended");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kick(code: u32, reason: &'static [u8]) -> Kick {
        Kick {
            notice: registry::notice("notice"),
            code,
            reason,
        }
    }

    #[test]
    fn a_kick_during_sign_in_refuses_the_hello_with_the_code_it_implies() {
        let cases = [
            (registry::CLOSE_KICKED, v1::ErrorCode::Forbidden),
            (registry::CLOSE_BANNED, v1::ErrorCode::Banned),
            (auth::CLOSE_SIGNED_OUT, v1::ErrorCode::Unauthenticated),
            (registry::CLOSE_SHUTDOWN, v1::ErrorCode::Internal),
            (registry::CLOSE_SLOW, v1::ErrorCode::Internal),
        ];
        for (close, code) in cases {
            let refusal = hello_refused_by(7, &kick(close, b"server shutting down"));
            assert_eq!(refusal.request_id, 7);
            assert!(
                matches!(
                    &refusal.msg,
                    Some(server_envelope::Msg::Error(error))
                        if error.request_id == 7 && error.code == i32::from(code)
                ),
                "close {close}: {refusal:?}"
            );
        }
    }
}
