use crate::{
    state::AppState,
    types::{
        ApiError, AppEvent, AppSnapshot, ApproveFingerprintInput, BridgeMessage,
        ClientEventPayload, ConnectInput, ConnectResult, ConnectionStatus, CreateChannelInput,
        DeviceRoutePayload, HistoryRequest, MicrophoneModePayload, SendMessageInput, ServerSummary,
        SpeakerStatsPayload, VoiceDevicePayload, VoiceStatsPayload,
    },
};
use ss_client_core::{
    Client, ClientEvent, ConnectionState, Credentials, DeviceRoute, Error as ClientError,
    ServerAddr, VoiceDeviceState, VoiceStats,
};
use ss_net::{
    Error as NetworkError,
    pins::{PinStore, ServerId},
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
        },
        ClientError::Network(NetworkError::FingerprintChanged { expected, received }) => ApiError {
            code: "fingerprint_changed".into(),
            message: "The server certificate changed. Verify it before replacing the pin.".into(),
            detail: Some(format!("expected {expected}; received {received}")),
            fingerprint: Some(received.to_string()),
        },
        ClientError::Disconnected => ApiError::new("disconnected", error.to_string()),
        ClientError::Timeout => ApiError::new("timeout", error.to_string()),
        ClientError::Server { code, message, .. } => {
            ApiError::new(format!("server_{code}"), message)
        }
        _ => ApiError::new("client", error.to_string()),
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
            message: message.clone(),
        },
    }
}

fn event(event: ClientEvent) -> ClientEventPayload {
    match event {
        // Per-second publisher reports and emoji changes are filtered out
        // before forwarding.
        ClientEvent::MessageReceived { .. }
        | ClientEvent::SubscriberStats { .. }
        | ClientEvent::EmojiChanged(_)
        | ClientEvent::Resynced => ClientEventPayload::Resynced,
        ClientEvent::ChannelsChanged => ClientEventPayload::ChannelsChanged,
        ClientEvent::MessagesChanged { channel } => ClientEventPayload::MessagesChanged {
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
        ClientEvent::Typing { channel, user } => ClientEventPayload::Typing {
            channel: channel.to_string(),
            user: user.to_string(),
        },
        ClientEvent::Connection(value) => ClientEventPayload::Connection {
            status: status(&value),
        },
        ClientEvent::Notice(message) => ClientEventPayload::Notice { message },
        ClientEvent::Removed { banned, reason } => ClientEventPayload::Removed { banned, reason },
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
        VoiceDeviceState::Unavailable(message) => VoiceDevicePayload::Unavailable { message },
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
    let (host, port) = if let Some(rest) = value.strip_prefix('[') {
        let (host, port) = rest
            .split_once("]:")
            .ok_or_else(|| ApiError::new("invalid_server", "Invalid server identity."))?;
        (host, port)
    } else {
        value
            .rsplit_once(':')
            .ok_or_else(|| ApiError::new("invalid_server", "Invalid server identity."))?
    };
    let port = port.parse::<u16>().map_err(|error| {
        ApiError::new("invalid_server", "Invalid server port.").with_detail(error.to_string())
    })?;
    ServerId::new(host, port).map_err(|error| ApiError::new("invalid_server", error.to_string()))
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

fn check_profile_selection(
    state: &AppState,
    input: &ConnectInput,
    key: &ServerId,
    is_profile: bool,
    profile_id: &str,
) -> Result<(), ApiError> {
    if let Some(expected) = input
        .default_revision
        .as_ref()
        .or(input.remember_revision.as_ref())
    {
        let choices = crate::profile::selection::choices(&state.profile_path, key)?;
        if !is_profile
            || expected != &choices.revision
            || (input.default_revision.is_some()
                && choices.default_id.as_deref() != Some(profile_id))
        {
            return Err(crate::profile::selection::changed());
        }
    }
    Ok(())
}

pub(crate) async fn connect_client(
    state: &AppState,
    input: ConnectInput,
) -> Result<(Client, Option<String>), ApiError> {
    let key = ServerId::new(&input.host, input.port)
        .map_err(|e| ApiError::new("invalid_server", e.to_string()))?;
    crate::voice::stop(state, Some(key.as_str())).await?;
    let mut address = ServerAddr::new(&input.host, input.port).map_err(api_error)?;
    address.https_port = input.https_port;
    if input.port == 0 || input.https_port == 0 {
        return Err(ApiError::new("invalid_server", "Invalid port."));
    }
    let is_profile = matches!(input.mode.as_str(), "profile" | "linkedProfile");
    let profile_id = input.profile_id.as_deref().unwrap_or("primary");
    let path = if is_profile {
        crate::profile::selection::path_for(&state.profile_path, profile_id)?
    } else {
        state.profile_path.clone()
    };
    check_profile_selection(state, &input, &key, is_profile, profile_id)?;
    let credentials = match input.mode.as_str() {
        "saved" => Credentials::Saved,
        "profile" | "linkedProfile" => {
            crate::profile::catalog::seed_trust(&path, &*state.pins, &key)?;
            let sign_in = if input.mode == "linkedProfile" {
                crate::profile::SignIn::SavedMembership
            } else {
                crate::profile::SignIn::WithUsername {
                    username: input.username,
                    invite: input.invite_code,
                }
            };
            crate::profile::credentials(
                state.relay_keys.clone(),
                path.clone(),
                key.clone(),
                sign_in,
            )
            .await?
        }
        _ => return Err(ApiError::new("invalid", "Unknown authentication mode.")),
    };
    let scoped = is_profile.then(|| {
        std::sync::Arc::new(crate::persistence::ProfileSession::new(
            state.storage.clone(),
        ))
    });
    let store: std::sync::Arc<dyn ss_client_core::storage::Storage> = match &scoped {
        Some(s) => s.clone(),
        None => state.storage.clone(),
    };
    let client = Client::connect_with_storage(address, credentials, state.pins.clone(), store)
        .await
        .map_err(api_error)?;
    if let Some(scoped) = scoped {
        let verified = async {
            let (owner, user) = crate::profile::catalog::remember_at(&path, &client).await?;
            state.profile_sync.nudge();
            scoped.bind(&key, &owner, &user).map_err(api_error)?;
            if let Some(revision) = input.remember_revision {
                crate::profile::selection::choose(
                    &state.profile_path,
                    &key,
                    Some(profile_id),
                    &revision,
                )?;
            }
            Ok::<_, ApiError>(())
        }
        .await;
        if let Err(error) = verified {
            client.close().await;
            return Err(error);
        }
    }
    Ok((client, is_profile.then(|| profile_id.to_owned())))
}

#[tauri::command]
pub async fn connect(
    app: AppHandle,
    state: State<'_, AppState>,
    input: ConnectInput,
) -> Result<ConnectResult, ApiError> {
    let _operation = state.operations.lock().await;
    let (client, profile_id) = connect_client(&state, input).await?;
    let address = client.address();
    let server_id = address.id().map_err(api_error)?.as_str().to_owned();
    let label = client
        .state()
        .read()
        .server
        .as_ref()
        .map_or_else(|| address.host.clone(), |s| s.name.clone());
    let labelled = (server_id.clone(), label.clone());
    state
        .storage
        .write(move |storage| storage.label(&labelled.0, labelled.1))
        .await
        .map_err(api_error)?;
    if state.storage.notifications().dnd {
        client
            .set_presence(crate::notifications::presence(&client.state(), true))
            .await
            .map_err(api_error)?;
    }
    let mut receiver = client.subscribe();
    let emoji_events = client.subscribe();
    let event_server_id = server_id.clone();
    let notification_store = client.state();
    let view_events = notification_store.subscribe_views();
    let key = address.id().map_err(api_error)?;
    let (previous, source) = {
        let _publication = state.emoji.store.publication(&key).await;
        let mut clients = state.clients();
        let previous = clients
            .insert_session(client, profile_id)
            .map_err(api_error)?;
        (
            previous,
            std::sync::Arc::downgrade(clients.get(&key).expect("just inserted")),
        )
    };
    crate::views::watch_server(app.clone(), key.clone(), source.clone(), view_events);
    state.directory_changed();
    crate::emoji::watch(app.clone(), key.clone(), source.clone(), emoji_events);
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
            crate::notifications::observe(&app, &event_server_id, &notification_store, &incoming)
                .await;
            // Per-second publisher reports stay inside the capture worker.
            // The emoji watcher sends catalog changes through `ss://emoji`.
            if matches!(
                incoming,
                ClientEvent::MessageReceived { .. }
                    | ClientEvent::SubscriberStats { .. }
                    | ClientEvent::EmojiChanged(_)
            ) {
                continue;
            }
            let _ = app.emit(
                "ss://event",
                AppEvent {
                    server_id: event_server_id.clone(),
                    occurred_at_ms: now_ms(),
                    event: event(incoming),
                },
            );
        }
    });
    if let Some(previous) = previous {
        crate::state::close(previous).await;
    }
    Ok(ConnectResult {
        server_id,
        label,
        status: ConnectionStatus::Connected,
    })
}

#[tauri::command]
pub async fn approve_fingerprint(
    state: State<'_, AppState>,
    input: ApproveFingerprintInput,
) -> Result<(), ApiError> {
    let id = ServerId::new(&input.host, input.port)
        .map_err(|error| ApiError::new("invalid_server", error.to_string()))?;
    let fingerprint = Fingerprint::try_from(input.fingerprint)
        .map_err(|error| ApiError::new("invalid_fingerprint", error))?;
    state
        .pins
        .set(&id, fingerprint)
        .map_err(|error| ApiError::new("pin_store", error.to_string()))
}

#[tauri::command]
pub async fn disconnect(state: State<'_, AppState>, server_id: String) -> Result<(), ApiError> {
    let _operation = state.operations.lock().await;
    crate::voice::stop(&state, Some(&server_id)).await?;
    let id = parse_server_id(&server_id)?;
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
    let _operation = state.operations.lock().await;
    let directory_revision = *state.directory.borrow();
    let index = crate::profile::selection::SelectionIndex::read(&state.profile_path)?;
    let members = index.memberships();
    let saved = crate::profile::catalog::server_list(state.storage.servers(), members)?;
    let clients = state.clients();
    let servers = saved
        .into_iter()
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
                    default_id: choices.default_id,
                    revision: choices.revision,
                },
            );
            let store = clients.get(&server).map(|client| client.state());
            let view = store.as_ref().map(ss_client_core::StateStore::read);
            let local_name = index.server_name(&server, saved.local_name.clone());
            Ok(ServerSummary {
                stamp: view.as_ref().map(|v| {
                    crate::views::ViewStamp::snapshot(
                        &server,
                        &v.views,
                        &[View::Status, View::Unread],
                    )
                }),
                name_syncs: index.names_sync(&server),
                local_name,
                id: saved.id,
                label: saved.label,
                host: saved.host,
                port: saved.port,
                https_port: saved.https_port,
                profile_username: default_name.or(profile_username),
                profile_selection: selection,
                unread: view.as_ref().map_or(0, |v| {
                    ss_client_core::unread::unread_conversations(v)
                        .try_into()
                        .unwrap_or(u32::MAX)
                }),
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
        attachment_ids: input
            .attachment_ids
            .iter()
            .map(|value| id_bytes(value))
            .collect::<Result<_, _>>()?,
        nonce: input.nonce,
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
    use super::{ClientEvent, broadcast, next_event, parse_server_id};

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
