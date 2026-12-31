use crate::{
    connecting::Attempt,
    persistence::ProfileSession,
    profile::Chosen,
    state::AppState,
    types::{
        AdminRemoval, ApiError, AppEvent, AppSnapshot, ApproveFingerprintInput, BridgeMessage,
        ClientEventPayload, ConnectInput, ConnectResult, ConnectionStatus, CreateChannelInput,
        DeviceRoutePayload, HistoryRequest, MicrophoneModePayload, SendMessageInput, ServerSummary,
        SpeakerStatsPayload, VoiceDevicePayload, VoiceStatsPayload,
    },
};
use ss_client_core::{
    Client, ClientEvent, ConnectionState, Credentials, DeviceRoute, Error as ClientError,
    VoiceDeviceState, VoiceStats, v1,
};
use ss_net::{
    Error as NetworkError,
    pins::{PinStore, ServerId, TrustPolicy},
    tls::Fingerprint,
};
use std::{
    str::FromStr,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::broadcast;

pub(crate) fn api_error(error: ClientError) -> ApiError {
    match error {
        ClientError::Network(NetworkError::Untrusted { fingerprint }) => ApiError {
            code: "untrusted_certificate".into(),
            message: "Approve this server certificate before connecting.".into(),
            detail: None,
            fingerprint: Some(fingerprint.to_string()),
            previous_fingerprint: None,
        },
        ClientError::Network(NetworkError::FingerprintChanged { expected, received }) => ApiError {
            code: "fingerprint_changed".into(),
            message: "The server identity changed. Check with your host before connecting.".into(),
            detail: Some(format!("expected {expected}; received {received}")),
            fingerprint: Some(received.to_string()),
            previous_fingerprint: Some(expected.to_string()),
        },
        ClientError::Network(NetworkError::Tls(_)) => ApiError::new(
            "certificate_validation",
            "The server certificate could not be verified.",
        ),
        ClientError::Disconnected => ApiError::new("disconnected", error.to_string()),
        ClientError::Timeout => ApiError::new("timeout", error.to_string()),
        ClientError::Server { code, message, .. } => {
            ApiError::new(format!("server_{code}"), message)
        }
        _ => ApiError::new("client", error.to_string()),
    }
}

/// For administration lists read over HTTPS. A page keeps its rows when a
/// refresh fails, but must drop them when the member may no longer read them.
pub(crate) fn admin_read_error(error: ClientError) -> ApiError {
    use reqwest::StatusCode as Status;
    match &error {
        ClientError::Http(http)
            if matches!(
                http.status(),
                Some(Status::UNAUTHORIZED | Status::FORBIDDEN)
            ) =>
        {
            ApiError::new("forbidden", error.to_string())
        }
        _ => api_error(error),
    }
}

/// Only classify evidence from discovery or the initial sign-in. In particular,
/// a closed control stream is not a missing saved session (`disconnected`).
pub(crate) fn connection_error(error: ClientError) -> ApiError {
    use ss_net::control::ControlError;
    match error {
        ClientError::Network(NetworkError::AddressLookup) => {
            ApiError::new("address_lookup", "Could not look up the server address.")
        }
        ClientError::Network(ref source) if source.is_timeout() => api_error(ClientError::Timeout),
        ClientError::Control(
            ControlError::Closed | ControlError::Read(_) | ControlError::Write(_),
        ) => ApiError::new("connection_lost", "The connection was lost during sign-in."),
        // Preserve existing trust, authentication and protocol decisions.
        ClientError::Network(
            NetworkError::Untrusted { .. }
            | NetworkError::FingerprintChanged { .. }
            | NetworkError::Tls(_),
        )
        | ClientError::Server { .. }
        | ClientError::Disconnected
        | ClientError::Timeout => api_error(error),
        // Transport and storage errors can include an address or a local path.
        _ => ApiError::new("client", "The connection failed."),
    }
}

pub(crate) fn status(state: &ConnectionState) -> ConnectionStatus {
    match state {
        ConnectionState::Disconnected => ConnectionStatus::Disconnected,
        ConnectionState::Connecting => ConnectionStatus::Connecting,
        ConnectionState::Restoring => ConnectionStatus::Restoring,
        ConnectionState::Connected => ConnectionStatus::Connected,
        ConnectionState::Reconnecting { attempt, delay } => ConnectionStatus::Reconnecting {
            attempt: *attempt,
            delay_ms: delay.as_millis().try_into().unwrap_or(u64::MAX),
        },
        ConnectionState::Failed(message) => ConnectionStatus::Failed {
            message: message.to_string(),
            password_error: state.server_password_error(),
        },
    }
}

fn event(event: ClientEvent) -> ClientEventPayload {
    match event {
        // Per-second publisher reports, emoji changes and app updates are
        // filtered out before forwarding.
        ClientEvent::MessageReceived { .. }
        | ClientEvent::SubscriberStats { .. }
        | ClientEvent::EmojiChanged(_)
        | ClientEvent::AppUpdate(_)
        | ClientEvent::AppWatchEnded(_)
        | ClientEvent::AppsUpdated(_)
        | ClientEvent::Resynced => ClientEventPayload::Resynced,
        ClientEvent::ChannelsChanged => ClientEventPayload::ChannelsChanged,
        ClientEvent::MessagesChanged { channel } => ClientEventPayload::MessagesChanged {
            channel: channel.to_string(),
        },
        ClientEvent::MessageRevised { message } => ClientEventPayload::MessageRevised {
            message: message.to_string(),
        },
        ClientEvent::PinsChanged { channel } => ClientEventPayload::PinsChanged {
            channel: channel.to_string(),
        },
        ClientEvent::VoiceChanged => ClientEventPayload::VoiceChanged,
        ClientEvent::VoiceStats(stats) => ClientEventPayload::VoiceStats {
            stats: voice_stats(stats),
        },
        ClientEvent::VoiceDevice(state) => ClientEventPayload::VoiceDevice {
            state: voice_device(state),
        },
        ClientEvent::MembersChanged => ClientEventPayload::MembersChanged,
        ClientEvent::ReadStatesChanged => ClientEventPayload::ReadStatesChanged,
        ClientEvent::InvitesChanged => ClientEventPayload::InvitesChanged,
        ClientEvent::ServerSettingsChanged(_) => ClientEventPayload::ServerSettingsChanged,
        ClientEvent::WelcomePageChanged => ClientEventPayload::WelcomePageChanged,
        ClientEvent::UploadPeriodChanged => ClientEventPayload::UploadPeriodChanged,
        ClientEvent::MemberTimeoutChanged { user } => ClientEventPayload::MemberTimeoutChanged {
            user: user.to_string(),
        },
        ClientEvent::ReactionLimitsChanged(_) => ClientEventPayload::ReactionLimitsChanged,
        ClientEvent::TopicFollowChanged { topic, followed } => {
            ClientEventPayload::TopicFollowChanged {
                topic: topic.to_string(),
                followed,
            }
        }
        ClientEvent::Typing { channel, user } => ClientEventPayload::Typing {
            channel: channel.to_string(),
            user: user.to_string(),
        },
        ClientEvent::Connection(value) => ClientEventPayload::Connection {
            status: status(&value),
        },
        ClientEvent::Notice(message) => ClientEventPayload::Notice { message },
        ClientEvent::Removed {
            banned,
            cause,
            reason,
            ..
        } => ClientEventPayload::Removed {
            banned,
            by_admin: match cause {
                v1::SignOutCause::DeviceRemoved => Some(AdminRemoval::Device),
                v1::SignOutCause::AccountDeleted => Some(AdminRemoval::Account),
                v1::SignOutCause::Unspecified => None,
            },
            reason,
        },
        ClientEvent::KeyframeRequested { track, .. } => {
            ClientEventPayload::KeyframeRequested { track }
        }
        ClientEvent::SubscriberHint {
            track,
            max_height,
            max_fps,
            viewer_count,
        } => ClientEventPayload::SubscriberHint {
            track,
            max_height,
            max_fps,
            viewer_count,
        },
        ClientEvent::ServerError(error) => ClientEventPayload::ServerError {
            code: error.code,
            message: error.message,
            retry_after_ms: error.retry_after_ms,
        },
    }
}

pub(crate) fn voice_stats(stats: VoiceStats) -> VoiceStatsPayload {
    VoiceStatsPayload {
        speakers: stats
            .speakers
            .into_iter()
            .map(|speaker| SpeakerStatsPayload {
                track: speaker.track,
                user: speaker.user.to_string(),
                jitter_delay_ms: duration_ms(speaker.jitter_delay),
                lost: speaker.lost,
                plc: speaker.plc,
                speaking: speaker.speaking,
            })
            .collect(),
        encoder_bitrate: stats.encoder_bitrate,
        rtt_ms: duration_ms(stats.rtt),
        underruns: stats.underruns,
        overruns: stats.overruns,
        processing_latency_ms: duration_ms(stats.processing_latency),
        processing_over_budget: stats.processing_over_budget,
        output_rms: stats.output_rms,
    }
}

fn voice_device(state: VoiceDeviceState) -> VoiceDevicePayload {
    match state {
        VoiceDeviceState::PermissionDenied => VoiceDevicePayload::PermissionDenied,
        VoiceDeviceState::SilentInput { permission_denied } => {
            VoiceDevicePayload::SilentInput { permission_denied }
        }
        VoiceDeviceState::LowQualityInput { sample_rate } => {
            VoiceDevicePayload::LowQualityInput { sample_rate }
        }
        VoiceDeviceState::InputHeard { low_quality } => {
            VoiceDevicePayload::InputHeard { low_quality }
        }
        VoiceDeviceState::AppleVoiceProcessing { microphone_mode } => {
            VoiceDevicePayload::AppleVoiceProcessing {
                microphone_mode: match microphone_mode {
                    ss_audio::device::MicrophoneMode::Standard => MicrophoneModePayload::Standard,
                    ss_audio::device::MicrophoneMode::WideSpectrum => {
                        MicrophoneModePayload::WideSpectrum
                    }
                    ss_audio::device::MicrophoneMode::VoiceIsolation => {
                        MicrophoneModePayload::VoiceIsolation
                    }
                    ss_audio::device::MicrophoneMode::Unknown => MicrophoneModePayload::Unknown,
                },
            }
        }
        VoiceDeviceState::MutedSpeech { active } => VoiceDevicePayload::MutedSpeech { active },
        VoiceDeviceState::Unavailable { message, .. } => {
            VoiceDevicePayload::Unavailable { message }
        }
        VoiceDeviceState::Routes { capture, playback } => VoiceDevicePayload::Routes {
            capture: device_route(capture),
            playback: device_route(playback),
        },
    }
}

fn device_route(route: DeviceRoute) -> DeviceRoutePayload {
    match route {
        DeviceRoute::Wanted => DeviceRoutePayload::Wanted,
        DeviceRoute::Fallback => DeviceRoutePayload::Fallback,
        DeviceRoute::Missing => DeviceRoutePayload::Missing,
    }
}

fn duration_ms(duration: std::time::Duration) -> u64 {
    duration.as_millis().try_into().unwrap_or(u64::MAX)
}

pub(crate) fn parse_server_id(value: &str) -> Result<ServerId, ApiError> {
    Ok(ss_client_core::profile::parse_server_id(value)?)
}

/// The next event to forward, or `None` once the client is gone. When the
/// forwarder fell behind and the channel dropped events, says `Resynced`
/// instead: the webview then re-reads every view, since it cannot tell what
/// it missed.
async fn next_event(receiver: &mut broadcast::Receiver<ClientEvent>) -> Option<ClientEvent> {
    match receiver.recv().await {
        Ok(incoming) => Some(incoming),
        Err(broadcast::error::RecvError::Lagged(_)) => Some(ClientEvent::Resynced),
        Err(broadcast::error::RecvError::Closed) => None,
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_millis().try_into().unwrap_or(u64::MAX))
        .unwrap_or_default()
}

fn id(value: &str) -> Result<ss_core::Id, ApiError> {
    ss_core::Id::from_str(value).map_err(|error| ApiError::new("invalid_id", error.to_string()))
}

fn id_bytes(value: &str) -> Result<bytes::Bytes, ApiError> {
    Ok(id(value)?.as_bytes().to_vec().into())
}

/// A sign-in the server accepted. Nothing is saved or published yet.
struct SignedIn<'a> {
    client: Client,
    /// `None` for a session saved outside every local profile.
    profile: Option<Chosen>,
    session: std::sync::Arc<ProfileSession>,
    remember: Option<ss_client_core::profile::selection::Remember<'a>>,
}

/// Read the credentials and sign in. This can wait for the network and for
/// the person to answer a credential store prompt, so it runs without a lock
/// and stops when the attempt is cancelled.
async fn authenticate<'a>(
    state: &AppState,
    attempt: &Attempt,
    key: &ServerId,
    input: &'a ConnectInput,
) -> Result<SignedIn<'a>, ApiError> {
    let address = crate::onboarding::checked_address(&input.host, input.port, input.https_port)?;
    if input.startup.is_some()
        && (input.mode != "linkedProfile"
            || input.profile_id.is_none()
            || state.client(key).is_some())
    {
        return Err(api_error(ClientError::Disconnected));
    }
    let is_profile = matches!(input.mode.as_str(), "profile" | "linkedProfile");
    let profile_id = input.profile_id.as_deref().unwrap_or("primary");
    let remember = if input.default_revision.is_some() || input.remember_revision.is_some() {
        crate::profile::selection::read(&state.profile_path)?
            .choices(key, false)?
            .resolve_sign_in(
                is_profile.then_some(profile_id),
                input.default_revision.as_deref(),
                input.remember_revision.as_deref(),
            )?
    } else {
        None
    };
    let (credentials, profile, session) = match input.mode.as_str() {
        "saved" => (
            Credentials::Saved,
            None,
            ProfileSession::resume(state.storage.clone(), key).map_err(api_error)?,
        ),
        "profile" | "linkedProfile" => {
            let path = crate::profile::selection::path_for(&state.profile_path, profile_id)?;
            // Before the keys are read, so that a profile replaced meanwhile
            // never passes for this one.
            let chosen = Chosen::read(profile_id, path, input.mode == "linkedProfile")?;
            crate::profile::catalog::seed_trust(&chosen.path, &*state.pins, key)?;
            let sign_in = if let Some(startup) = &input.startup {
                crate::profile::SignIn::Startup {
                    user_id: startup.user_id.clone(),
                }
            } else if input.mode == "linkedProfile" {
                crate::profile::SignIn::SavedMembership
            } else {
                crate::profile::SignIn::WithUsername {
                    username: input.username.clone(),
                    invite: input.invite_code.clone(),
                }
            };
            let credentials = attempt
                .run(crate::profile::credentials(
                    state.relay_keys.clone(),
                    chosen.path.clone(),
                    key.clone(),
                    sign_in,
                ))
                .await?;
            let mut session = ProfileSession::new(state.storage.clone());
            session.password = Some(crate::profile::server_password::Password::new(
                &chosen.path,
                profile_id,
                key,
                input.server_password.clone(),
                input.remember_password.unwrap_or(false),
            )?);
            (credentials, Some(chosen), session)
        }
        _ => return Err(ApiError::new("invalid", "Unknown authentication mode.")),
    };
    let session = std::sync::Arc::new(session);
    let client = attempt
        .run(sign_in(
            state,
            address,
            credentials,
            session.clone(),
            input.invitation_identity.as_deref(),
        ))
        .await?;
    Ok(SignedIn {
        client,
        profile,
        session,
        remember,
    })
}

/// Save what the server confirmed, unless the attempt was cancelled or the
/// profile changed while it waited. The caller closes the client on failure.
async fn save_sign_in(
    state: &AppState,
    attempt: &Attempt,
    key: &ServerId,
    signed_in: &mut SignedIn<'_>,
) -> Result<(), ApiError> {
    let _write = attempt.wait(state.profile_writes.lock()).await?;
    attempt.check()?;
    let SignedIn {
        client,
        profile,
        session,
        remember,
    } = signed_in;
    let Some(profile) = profile else {
        return session.bind_saved(key).map_err(api_error);
    };
    profile.check(key, false)?;
    // A write that has started always finishes. If the attempt is cancelled
    // meanwhile, for example during a prompt to save the server password,
    // only its connection ends now.
    let save = async {
        let (owner, user) = crate::profile::catalog::remember_at(&profile.path, client).await?;
        state.profile_sync.nudge();
        session.bind(key, &owner, &user).map_err(api_error)?;
        session.clone().accept_password(key).await?;
        if let Some(change) = remember.take() {
            crate::profile::selection::record_success(&state.profile_path, change)?;
        }
        Ok(())
    };
    tokio::pin!(save);
    tokio::select! {
        result = &mut save => result,
        () = attempt.cancelled() => {
            client.abort();
            save.await
        }
    }
}

/// Sign in and save the result, as [`connect`] does before it publishes.
#[cfg(test)]
pub(crate) async fn connect_client(
    state: &AppState,
    input: ConnectInput,
) -> Result<(Client, Option<String>), ApiError> {
    let key = ServerId::new(&input.host, input.port).unwrap();
    let attempt = state.attempts.begin(&key, None);
    let mut signed_in = authenticate(state, &attempt, &key, &input).await?;
    save_sign_in(state, &attempt, &key, &mut signed_in).await?;
    Ok((signed_in.client, signed_in.profile.map(|p| p.id)))
}

/// Bind the initial handshake to the reviewed invitation. Commit its
/// identity only once authentication and membership checks have succeeded.
pub(crate) async fn sign_in(
    state: &AppState,
    address: ss_client_core::ServerAddr,
    credentials: Credentials,
    store: std::sync::Arc<dyn ss_client_core::storage::Storage>,
    identity: Option<&str>,
) -> Result<Client, ApiError> {
    let key = address.id().map_err(api_error)?;
    let invitation = if let Some(identity) = identity {
        let pins = crate::onboarding::profile_pins(state, &key, false)?;
        Some(crate::onboarding::verify_invitation(&address, pins, identity).await?)
    } else {
        None
    };
    let pins: std::sync::Arc<dyn PinStore> = match &invitation {
        Some(verified) => verified.clone(),
        None => state.pins.clone(),
    };
    let client = Client::connect_with_storage(address, credentials, pins, store)
        .await
        .map_err(connection_error)?;
    if let Some(verified) = invitation
        && let Err(error) = verified.remember()
    {
        client.close().await;
        return Err(error);
    }
    Ok(client)
}

fn public_server_name(store: &ss_client_core::StateStore) -> Option<String> {
    store.read().server.as_ref().map(|s| s.name.clone())
}

// Status projections already use the current public name. Keep its offline
// fallback in sync without changing any local alias.
async fn sync_server_label(
    app: &AppHandle,
    store: &ss_client_core::StateStore,
    server_id: &str,
    saved_label: &mut String,
) {
    if let Some(name) = public_server_name(store).filter(|name| name != saved_label) {
        let id = server_id.to_owned();
        let next = name.clone();
        if app
            .state::<AppState>()
            .storage
            .write(move |storage| storage.label(&id, next))
            .await
            .is_ok()
        {
            *saved_label = name;
        }
    }
}

async fn prepare_session(
    state: &AppState,
    client: &Client,
    key: &ServerId,
) -> Result<(String, ss_client_core::v1::SetPresence), ApiError> {
    let label =
        public_server_name(&client.state()).unwrap_or_else(|| client.address().host.clone());
    let server_id = key.as_str().to_owned();
    let saved = label.clone();
    state
        .storage
        .write(move |storage| storage.label(&server_id, saved))
        .await
        .map_err(api_error)?;
    let presence = crate::activity::presence(state, key, client);
    if presence != ss_client_core::activity::online() {
        client
            .set_presence(presence.clone())
            .await
            .map_err(api_error)?;
    }
    Ok((label, presence))
}

#[tauri::command]
pub async fn connect(
    app: AppHandle,
    state: State<'_, AppState>,
    input: ConnectInput,
    membership_only: Option<bool>,
    expected_user_id: Option<String>,
) -> Result<ConnectResult, ApiError> {
    let (result, published) = connect_session(
        &state,
        input,
        membership_only.unwrap_or(false),
        expected_user_id,
    )
    .await?;
    if let Some(published) = published {
        watch_session(app, published, &result);
    }
    Ok(result)
}

/// A client that just replaced the active one for its server, with the
/// streams that must not miss its first events.
pub(crate) struct Published {
    key: ServerId,
    source: std::sync::Weak<Client>,
    store: ss_client_core::StateStore,
    events: broadcast::Receiver<ClientEvent>,
    emoji_events: broadcast::Receiver<ClientEvent>,
    app_events: broadcast::Receiver<ClientEvent>,
    view_events: broadcast::Receiver<ss_client_core::state::views::Change>,
}

#[cfg(test)]
impl Published {
    pub fn is_active(&self, state: &AppState) -> bool {
        state
            .client(&self.key)
            .is_some_and(|client| self.source.ptr_eq(&std::sync::Arc::downgrade(&client)))
    }
}

/// One connection attempt. It takes no lock while it waits for the network or
/// the credential store. Each step that saves or publishes something checks
/// under its lock that the attempt and the profile are still wanted. A client
/// that comes too late is closed.
pub(crate) async fn connect_session(
    state: &AppState,
    input: ConnectInput,
    enroll: bool,
    expected_user_id: Option<String>,
) -> Result<(ConnectResult, Option<Published>), ApiError> {
    let key = crate::onboarding::checked_address(&input.host, input.port, input.https_port)?
        .id()
        .map_err(api_error)?;
    let startup = input.startup.as_ref().map(|s| s.attempt.clone());
    let attempt = state.attempts.begin(&key, startup.clone());
    let _turn = attempt.wait(state.attempts.turn(&key)).await?;
    if enroll || expected_user_id.is_some() {
        let choices = crate::profile::selection::read(&state.profile_path)?.choices(&key, false)?;
        let chosen = choices
            .profiles
            .iter()
            .find(|p| Some(&p.id) == input.profile_id.as_ref());
        // A profile slot may have been removed or reused since confirmation.
        if chosen.is_none_or(|p| p.user_id != expected_user_id)
            || input.remember_revision.is_some()
            || input.startup.is_some()
            || (enroll && (input.mode != "profile" || expected_user_id.is_some()))
            || (!enroll && input.mode != "linkedProfile")
        {
            return Err(ApiError::new(
                "membership_changed",
                "This account changed. Review the profiles and try again.",
            ));
        }
    }
    let mut signed_in = authenticate(state, &attempt, &key, &input).await?;
    if let Err(error) = save_sign_in(state, &attempt, &key, &mut signed_in).await {
        signed_in.client.close().await;
        return Err(error);
    }
    let SignedIn {
        client, profile, ..
    } = signed_in;
    state.directory_changed();
    if enroll {
        // The verified membership is saved. Do not publish this temporary
        // client or disturb the session, voice or share in use.
        let label =
            public_server_name(&client.state()).unwrap_or_else(|| client.address().host.clone());
        client.close().await;
        let status = state
            .client(&key)
            .map_or(ConnectionStatus::Disconnected, |c| {
                status(&c.state().read().connection)
            });
        return Ok((
            ConnectResult {
                server_id: key.as_str().to_owned(),
                label,
                status,
            },
            None,
        ));
    }
    let (label, sent) = match attempt.run(prepare_session(state, &client, &key)).await {
        Ok(prepared) => prepared,
        Err(error) => {
            client.close().await;
            return Err(error);
        }
    };
    let published =
        publish_session(state, &attempt, client, profile.as_ref(), startup, &key).await?;
    // Do Not Disturb and the activity can change before that reaches the new
    // client.
    if let Some(client) = published.source.upgrade()
        && !crate::activity::same(&crate::activity::presence(state, &key, &client), &sent)
    {
        let _ = crate::activity::send(state, &client, true).await;
    }
    Ok((
        ConnectResult {
            server_id: key.as_str().to_owned(),
            label,
            status: ConnectionStatus::Connected,
        },
        Some(published),
    ))
}

/// Only a fully authenticated session can replace the active client and its
/// event streams, and only while nobody has cancelled it.
async fn publish_session(
    state: &AppState,
    attempt: &Attempt,
    client: Client,
    profile: Option<&Chosen>,
    startup: Option<String>,
    key: &ServerId,
) -> Result<Published, ApiError> {
    let events = client.subscribe();
    let emoji_events = client.subscribe();
    let app_events = client.subscribe();
    let store = client.state();
    let view_events = store.subscribe_views();
    let ready = async {
        // Removing a profile checks under this lock that no server uses it.
        let write = attempt.wait(state.profile_writes.lock()).await?;
        let operation = attempt.wait(state.operations.lock()).await?;
        attempt.check()?;
        if let Some(profile) = profile {
            profile.check(key, true)?;
        }
        crate::voice::stop(state, Some(key.as_str())).await;
        let publication = state.emoji.store.publication(key).await;
        Ok::<_, ApiError>((write, operation, publication))
    }
    .await;
    let guards = match ready {
        Ok(guards) => guards,
        Err(error) => {
            client.close().await;
            return Err(error);
        }
    };
    let inserted = {
        let mut clients = state.clients();
        // Quitting takes no lock but this one, after it ends every attempt.
        match attempt.check() {
            Ok(()) => {
                let previous = clients
                    .insert_session(client, profile.map(|p| p.id.clone()), startup)
                    .map_err(api_error)?;
                let source = std::sync::Arc::downgrade(clients.get(key).expect("just inserted"));
                Ok((previous, source))
            }
            Err(error) => Err((client, error)),
        }
    };
    drop(guards);
    let (previous, source) = match inserted {
        Ok(inserted) => inserted,
        Err((client, error)) => {
            client.close().await;
            return Err(error);
        }
    };
    state.diagnostics.record("Server connected");
    state.directory_changed();
    if let Some(previous) = previous {
        crate::state::close(previous).await;
    }
    Ok(Published {
        key: key.clone(),
        source,
        store,
        events,
        emoji_events,
        app_events,
        view_events,
    })
}

fn watch_session(app: AppHandle, published: Published, result: &ConnectResult) {
    let Published {
        key,
        source,
        store: notification_store,
        events: mut receiver,
        emoji_events,
        app_events,
        view_events,
    } = published;
    let event_server_id = result.server_id.clone();
    let mut saved_label = result.label.clone();
    crate::profile::photos::on_connect(&app, &key);
    crate::views::watch_server(app.clone(), key.clone(), source.clone(), view_events);
    crate::emoji::watch(app.clone(), key.clone(), source.clone(), emoji_events);
    crate::server_apps::watch(app.clone(), key.clone(), source.clone(), app_events);
    tauri::async_runtime::spawn(async move {
        while let Some(incoming) = next_event(&mut receiver).await {
            // A superseded client's queued events belong to its old membership.
            let active = app.state::<AppState>().client(&key);
            if active
                .as_ref()
                .is_some_and(|current| !source.ptr_eq(&std::sync::Arc::downgrade(current)))
            {
                break;
            }
            if active.is_none()
                && !matches!(
                    incoming,
                    ClientEvent::Connection(ConnectionState::Disconnected)
                )
            {
                continue;
            }
            if matches!(
                incoming,
                ClientEvent::Connection(ConnectionState::Connected)
            ) {
                crate::profile::photos::on_connect(&app, &key);
            }
            app.state::<AppState>().diagnostics.observe(&incoming);
            crate::notifications::observe(&app, &event_server_id, &notification_store, &incoming)
                .await;
            // Per-second publisher reports stay inside the capture worker.
            // The emoji and app watchers send theirs through `ss://emoji` and `ss://apps`.
            if matches!(
                incoming,
                ClientEvent::MessageReceived { .. }
                    | ClientEvent::SubscriberStats { .. }
                    | ClientEvent::EmojiChanged(_)
                    | ClientEvent::AppUpdate(_)
                    | ClientEvent::AppWatchEnded(_)
                    | ClientEvent::AppsUpdated(_)
            ) {
                continue;
            }
            let update_label = matches!(
                incoming,
                ClientEvent::ServerSettingsChanged(_) | ClientEvent::Resynced
            );
            let _ = app.emit(
                "ss://event",
                AppEvent {
                    server_id: event_server_id.clone(),
                    occurred_at_ms: now_ms(),
                    event: event(incoming),
                },
            );
            if update_label {
                sync_server_label(
                    &app,
                    &notification_store,
                    &event_server_id,
                    &mut saved_label,
                )
                .await;
            }
        }
    });
}

#[tauri::command]
pub async fn approve_fingerprint(
    state: State<'_, AppState>,
    input: ApproveFingerprintInput,
) -> Result<(), ApiError> {
    approve_reviewed_fingerprint(state.pins.as_ref(), input)
}

fn approve_reviewed_fingerprint(
    pins: &dyn PinStore,
    input: ApproveFingerprintInput,
) -> Result<(), ApiError> {
    let id = ServerId::new(&input.host, input.port)
        .map_err(|error| ApiError::new("invalid_server", error.to_string()))?;
    let fingerprint = Fingerprint::try_from(input.fingerprint)
        .map_err(|error| ApiError::new("invalid_fingerprint", error))?;
    // Manual approval is first use only, never a way to replace a pin.
    pins.compare_exchange(&id, None, TrustPolicy::PinnedCertificate { fingerprint })
        .map_err(|error| ApiError::new("pin_store", error.to_string()))
}

#[tauri::command]
pub async fn disconnect(
    state: State<'_, AppState>,
    server_id: String,
    startup_attempt: Option<String>,
) -> Result<(), ApiError> {
    disconnect_session(&state, &server_id, startup_attempt).await
}

pub(crate) async fn disconnect_session(
    state: &AppState,
    server_id: &str,
    startup_attempt: Option<String>,
) -> Result<(), ApiError> {
    let id = parse_server_id(server_id)?;
    // Never wait for an attempt to give up. It checks this before it publishes.
    match &startup_attempt {
        Some(attempt) => state.attempts.cancel_startup(attempt),
        None => state.attempts.cancel(&id),
    }
    let _operation = state.operations.lock().await;
    if let Some(attempt) = startup_attempt
        && state
            .clients()
            .session(&id)
            .and_then(|s| s.startup_attempt.as_ref())
            != Some(&attempt)
    {
        return Ok(());
    }
    crate::voice::stop(state, Some(server_id)).await;
    let client = state.clients().remove(&id);
    if let Some(client) = client {
        state.directory_changed();
        crate::state::close(client).await;
    }
    Ok(())
}

#[tauri::command]
pub async fn get_snapshot(state: State<'_, AppState>) -> Result<AppSnapshot, ApiError> {
    use ss_client_core::state::views::View;
    // Takes no lock: a change that lands while this reads raises the revision,
    // and the webview then reads the list again.
    let directory_revision = *state.directory.borrow();
    let index = crate::profile::selection::read(&state.profile_path)?;
    let members = index.memberships();
    let saved = crate::profile::catalog::server_list(state.storage.servers(), members)?;
    let clients = state.clients();
    let preferences = state.storage.notifications();
    let servers = saved
        .into_iter()
        .filter(|(s, _)| !state.storage.hidden(&s.id))
        .map(|(saved, profile_username)| {
            let server = parse_server_id(&saved.id)?;
            let choices = index.choices(&server, false)?;
            let default_name = choices
                .profiles
                .iter()
                .find(|p| Some(&p.id) == choices.default_id.as_ref())
                .and_then(|p| p.username.clone());
            let selection = (!choices.profiles.is_empty() || choices.unavailable).then_some(
                crate::types::ServerProfileSelection {
                    conflict: choices.conflict,
                    unavailable: choices.unavailable,
                    memberships: choices
                        .profiles
                        .into_iter()
                        .filter_map(|p| {
                            Some(crate::types::SavedMembership {
                                password_saved: state
                                    .storage
                                    .password_item(&server, &p.id)
                                    .map(|_| true),
                                username: p.username,
                                profile_id: p.id,
                                user_id: p.user_id?,
                                name: p.name,
                            })
                        })
                        .collect(),
                    default_id: choices.default_id,
                    revision: choices.revision,
                },
            );
            let store = clients.get(&server).map(|client| client.state());
            let view = store.as_ref().map(ss_client_core::StateStore::read);
            let local_name = index.server_name(&server, saved.local_name.clone());
            let appearance = view
                .as_deref()
                .and_then(crate::types::ServerAppearance::read);
            let mark = view
                .as_deref()
                .map(|v| crate::notifications::server_mark(v, &server, &preferences))
                .unwrap_or_default();
            Ok(ServerSummary {
                stamp: view.as_ref().map(|v| {
                    crate::views::ViewStamp::snapshot(
                        &server,
                        &v.views,
                        &[View::Status, View::Unread],
                    )
                }),
                name_syncs: index.names_sync(&server),
                device_name: state.storage.device_name(&saved.id),
                local_name,
                id: saved.id,
                label: appearance.as_ref().map_or(saved.label, |a| a.name.clone()),
                appearance,
                host: saved.host,
                port: saved.port,
                https_port: saved.https_port,
                profile_username: default_name.or(profile_username),
                profile_selection: selection,
                connected_profile_id: clients.session(&server).and_then(|s| s.profile_id.clone()),
                unread: mark.for_you,
                other_unread: mark.other,
                status: view.map_or(ConnectionStatus::Disconnected, |v| status(&v.connection)),
            })
        })
        .collect::<Result<_, ApiError>>()?;
    Ok(AppSnapshot {
        directory_revision,
        servers,
    })
}

#[tauri::command]
pub async fn send_message(
    state: State<'_, AppState>,
    input: SendMessageInput,
) -> Result<String, ApiError> {
    let server = parse_server_id(&input.server_id)?;
    let command = ss_client_core::v1::SendMessage {
        emoji_bindings: crate::chat::bindings(&input.content, input.emoji_selections, 0)?,
        channel_id: id_bytes(&input.channel_id)?,
        content: input.content,
        reply_to: input.reply_to.as_deref().map(id_bytes).transpose()?,
        gif_id: input.gif_id,
        about: input
            .about
            .map(|about| {
                Ok::<_, ApiError>(ss_client_core::v1::AppEntryRef {
                    entry_id: id_bytes(&about.id)?,
                    list: about.list,
                    row: about.row,
                })
            })
            .transpose()?,
        attachment_ids: input
            .attachment_ids
            .iter()
            .map(|value| id_bytes(value))
            .collect::<Result<_, _>>()?,
        nonce: input.nonce,
        ..Default::default()
    };
    let client = state
        .client(&server)
        .ok_or_else(|| ApiError::new("disconnected", "That server is not connected."))?;
    client
        .send_message(command)
        .await
        .map(|id| id.to_string())
        .map_err(api_error)
}

#[tauri::command]
pub async fn create_channel(
    state: State<'_, AppState>,
    input: CreateChannelInput,
) -> Result<String, ApiError> {
    let server = parse_server_id(&input.server_id)?;
    let command = ss_client_core::v1::CreateChannel {
        kind: input.kind,
        name: input.name,
        parent_id: input.parent_id.as_deref().map(id_bytes).transpose()?,
        position: input.position,
        topic: input.topic,
        voice: None,
    };
    let client = state
        .client(&server)
        .ok_or_else(|| ApiError::new("disconnected", "That server is not connected."))?;
    let result = if input.invite_only == Some(true) {
        client.create_private_channel(command).await
    } else {
        client.create_channel(command).await
    };
    result.map(|id| id.to_string()).map_err(api_error)
}

#[tauri::command]
pub async fn load_history(
    state: State<'_, AppState>,
    request: HistoryRequest,
) -> Result<Vec<BridgeMessage>, ApiError> {
    history(&state, request).await
}

pub(crate) async fn history(
    state: &AppState,
    request: HistoryRequest,
) -> Result<Vec<BridgeMessage>, ApiError> {
    let server = parse_server_id(&request.server_id)?;
    let channel = id(&request.channel_id)?;
    let before = request.before.as_deref().map(id).transpose()?;
    let client = state
        .client(&server)
        .ok_or_else(|| ApiError::new("disconnected", "That server is not connected."))?;
    client
        .load_older(channel, before)
        .await
        .map_err(crate::chat::history_error)?
        .into_iter()
        .map(|message| crate::chat::message_view(&message))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{
        ClientError, ClientEvent, admin_read_error, broadcast, next_event, parse_server_id,
    };

    #[test]
    fn a_refused_admin_read_differs_from_a_failed_one() {
        for (status, expected) in [(401, "forbidden"), (403, "forbidden"), (500, "client")] {
            let response = tauri::http::Response::builder()
                .status(status)
                .body(Vec::<u8>::new())
                .unwrap();
            let refused = reqwest::Response::from(response)
                .error_for_status()
                .unwrap_err();
            assert_eq!(admin_read_error(refused.into()).code, expected);
        }
        assert_eq!(
            admin_read_error(ClientError::Disconnected).code,
            "disconnected"
        );
    }

    #[test]
    fn connection_failures_use_evidence_not_error_text() {
        use super::{ClientError, NetworkError, connection_error};
        use ss_client_core::v1;
        let secret = "lookup timeout: private-host.example:8443/invite";
        for (source, expected) in [
            (NetworkError::AddressLookup.into(), "address_lookup"),
            (ClientError::Timeout, "timeout"),
            (
                ss_net::control::ControlError::Closed.into(),
                "connection_lost",
            ),
            (ClientError::Disconnected, "disconnected"),
            (
                NetworkError::Io(std::io::Error::other(secret)).into(),
                "client",
            ),
            (ClientError::Protocol(secret), "client"),
            (ClientError::Storage(secret.into()), "client"),
        ] {
            let failure = connection_error(source);
            assert_eq!(failure.code, expected);
            assert!(!failure.message.contains(secret));
            assert!(failure.detail.is_none());
        }
        // Only the server's explicit protocol-version response warrants
        // asking a guest to install a different build.
        for (code, expected) in [
            (v1::ErrorCode::ProtocolVersion, "server_9"),
            (v1::ErrorCode::Invalid, "server_4"),
            (v1::ErrorCode::Unauthenticated, "server_1"),
        ] {
            let failure = connection_error(
                v1::Error {
                    code: code.into(),
                    message: "unsupported protocol version".into(),
                    ..Default::default()
                }
                .into(),
            );
            assert_eq!(failure.code, expected);
        }
    }

    #[test]
    fn fingerprint_approval_can_only_record_a_first_visit() {
        use ss_net::pins::{MemoryPinStore, PinStore, ServerId, TrustPolicy};

        let pins = MemoryPinStore::default();
        let id = ServerId::new("friends.example", 443).unwrap();
        let approve = |fingerprint| {
            super::approve_reviewed_fingerprint(
                &pins,
                super::ApproveFingerprintInput {
                    host: "friends.example".into(),
                    port: 443,
                    fingerprint,
                },
            )
        };
        let first = ss_net::tls::fingerprint(b"original");
        let second = ss_net::tls::fingerprint(b"rotation");
        approve(first.to_string()).unwrap();
        assert!(approve(second.to_string()).is_err());
        assert_eq!(pins.get(&id).unwrap(), Some(first));

        pins.compare_exchange(
            &id,
            pins.policy(&id).unwrap(),
            TrustPolicy::PublicCertificate,
        )
        .unwrap();
        assert!(approve(first.to_string()).is_err());
        assert_eq!(
            pins.policy(&id).unwrap(),
            Some(TrustPolicy::PublicCertificate)
        );
    }

    #[test]
    fn settings_events_only_invalidate_the_webview() {
        use ss_client_core::v1;
        let change = v1::SettingsChange {
            revision: "private".into(),
            actor_name: "Mina".into(),
            changed_at_ms: 123,
        };
        let settings = ClientEvent::ServerSettingsChanged(v1::ServerSettingsChanged {
            name: "Live".into(),
            change: Some(change.clone()),
            ..Default::default()
        });
        let limits = ClientEvent::ReactionLimitsChanged(v1::ReactionLimitsChanged {
            settings: Some(v1::ReactionSettings {
                change: Some(change),
                field_changes: vec![v1::SettingsFieldChange {
                    actor_username: "private".into(),
                    ..Default::default()
                }],
                ..Default::default()
            }),
        });
        for (incoming, kind) in [
            (settings, "serverSettingsChanged"),
            (limits, "reactionLimitsChanged"),
        ] {
            assert_eq!(
                serde_json::to_value(super::event(incoming)).unwrap(),
                serde_json::json!({ "kind": kind })
            );
        }
    }

    #[tokio::test]
    async fn a_lagged_forwarder_resyncs_the_webview() {
        let (sender, mut receiver) = broadcast::channel(2);
        for _ in 0..5 {
            sender.send(ClientEvent::MembersChanged).unwrap();
        }
        // Three events were dropped: the webview must re-read everything.
        assert!(matches!(
            next_event(&mut receiver).await,
            Some(ClientEvent::Resynced)
        ));
        assert!(matches!(
            next_event(&mut receiver).await,
            Some(ClientEvent::MembersChanged)
        ));
        assert!(matches!(
            next_event(&mut receiver).await,
            Some(ClientEvent::MembersChanged)
        ));
        drop(sender);
        assert!(next_event(&mut receiver).await.is_none());
    }

    #[test]
    fn parses_stable_ipv4_and_ipv6_server_ids() {
        assert_eq!(
            parse_server_id("[127.0.0.1]:5781").unwrap().as_str(),
            "[127.0.0.1]:5781"
        );
        assert_eq!(
            parse_server_id("[::1]:5781").unwrap().as_str(),
            "[::1]:5781"
        );
    }
}
