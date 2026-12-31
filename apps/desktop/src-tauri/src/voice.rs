//! One desktop-owned audio session. Browsing servers never changes the call.
use crate::{
    commands::api_error,
    state::AppState,
    types::ApiError,
    voice_view::{self, ActiveVoiceView, MemberAction, ServerView, SpeakingView, VoiceMove},
};
use ss_client_core::{
    AudioConfig, Client, ConnectionState, Error, StateStore, VoiceSession, stats::VoiceSample, v1,
    voice::Membership,
};
use ss_core::Id;
use ss_net::pins::ServerId;
use std::{
    str::FromStr,
    sync::{Arc, Weak},
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::MutexGuard;

mod joining;
pub(crate) use joining::{Join, Joins};

pub struct ActiveVoice {
    playback_id: Id,
    pub server: ServerId,
    pub session: Arc<VoiceSession>,
    /// The call's client state, readable without the client map lock.
    pub store: StateStore,
    pub muted: bool,
    pub deafened: bool,
}
impl ActiveVoice {
    fn new(server: ServerId, session: VoiceSession, client: &Client) -> Self {
        Self {
            playback_id: Id::generate(),
            store: client.state(),
            muted: session.self_muted(),
            deafened: session.self_deafened(),
            server,
            session: Arc::new(session),
        }
    }
    /// The connection holding the call's seat; it changes when a reconnect
    /// could not resume the lease.
    pub fn connection(&self) -> Id {
        self.session.connection()
    }
    /// Whether the call's server connection is up. Never waits for a lock.
    pub fn connected(&self) -> bool {
        self.store.read().connection == ConnectionState::Connected
    }
    pub fn release_ptt(&self) {
        self.session.release_ptt();
    }
    /// Mirror the gate the session actually applies.
    fn sync_self_state(&mut self) {
        let old = (self.muted, self.deafened);
        self.muted = self.session.self_muted();
        self.deafened = self.session.self_deafened();
        if old != (self.muted, self.deafened) {
            self.store.local_call_changed();
        }
    }
    /// This moment in the room, for the member's own stats.
    pub(crate) fn recorded(&self, profile: String) -> VoiceSample {
        let room = self.session.channel();
        let own = self.session.connection();
        let (seated, moderated, others, names) =
            self.session.with_membership(|membership, state| {
                let here = |seat: &&v1::VoiceState| {
                    seat.channel_id.as_deref() == Some(room.as_bytes().as_slice())
                };
                let others: std::collections::BTreeSet<Id> = state
                    .voice_states
                    .iter()
                    .filter(|(conn, seat)| **conn != own && here(seat))
                    // Their earlier connection can keep a seat for a while.
                    .filter(|(_, seat)| {
                        state
                            .own_user
                            .as_ref()
                            .is_none_or(|own| own.id != seat.user_id)
                    })
                    .filter_map(|(_, seat)| Id::try_from(seat.user_id.as_ref()).ok())
                    .collect();
                (
                    membership == Membership::Seated,
                    state.voice_states.get(&own).is_some_and(|s| s.server_mute),
                    others.clone(),
                    crate::stats::names(state, [room], others),
                )
            });
        VoiceSample {
            session: self.playback_id.to_string(),
            profile,
            server: self.server.as_str().into(),
            room,
            names,
            seated,
            muted: moderated || self.session.self_muted(),
            deafened: self.session.self_deafened(),
            others,
            speech: self.session.speech(),
        }
    }
    // Stable over roster refreshes. Even rejoining the same room on the
    // same server must invalidate edits from a previous call or login.
    fn playback_session(&self, state: &ss_client_core::State) -> String {
        format!("{}-{}", self.playback_id, state.views.cursor().generation)
    }

    fn view(&self) -> ActiveVoiceView {
        self.session
            .with_membership(|membership, state| ActiveVoiceView {
                playback_session: self.playback_session(state),
                stamp: crate::views::ViewStamp::snapshot(
                    &self.server,
                    &state.views,
                    &[ss_client_core::state::views::View::Call],
                ),
                server_id: self.server.as_str().into(),
                channel_id: self.session.channel().to_string(),
                ready: membership == Membership::Seated,
                muted: self.muted,
                deafened: self.deafened,
            })
    }
}
fn id(value: &str) -> Result<Id, ApiError> {
    Id::from_str(value).map_err(|_| ApiError::new("invalid_id", "Invalid identifier."))
}
fn server_id(value: &str) -> Result<ServerId, ApiError> {
    super::commands::parse_server_id(value)
}
fn disconnected() -> ApiError {
    ApiError::new("disconnected", "Connect to the server first.")
}

/// Leave voice, or a join in progress, on `only_server` or anywhere. Returns
/// once capture and playback have stopped and never waits for a server: the
/// connection worker tells it as soon as it answers.
///
/// Needs no lock but `voice`. Call it before removing or replacing a client.
///
/// Returns the server it left when the leave sound is still due, because it
/// is too long to hold the devices for.
pub async fn stop(state: &AppState, only_server: Option<&str>) -> Option<String> {
    // Before the first wait: a room chosen after this stays. A join that is
    // about to finish sees it, or has published the session that is taken below.
    state.joins.cancel(only_server);
    // The next join opens the devices after this has closed them. When a join
    // has the turn, that one is ending; do not wait for it.
    let _turn = state.joins.try_turn();
    let voice = state.voice.lock().await;
    // Voice can have started to follow a move meanwhile, under this lock.
    state.joins.cancel_unasked(only_server);
    end_session(state, voice, only_server).await
}

/// The part of [`stop`] that a join uses to leave the room before it.
async fn end_session(
    state: &AppState,
    mut voice: MutexGuard<'_, Option<ActiveVoice>>,
    only_server: Option<&str>,
) -> Option<String> {
    let active = {
        if voice
            .as_ref()
            .is_some_and(|v| only_server.is_some_and(|s| s != v.server.as_str()))
        {
            return None;
        }
        let active = voice.take()?;
        active.store.local_call_changed();
        active.session.release_ptt();
        // Close the microphone synchronously, without playing an extra Mute cue.
        active.session.mute_for_leave();
        // Still under the voice lock: a join that finds voice empty must be
        // later than this leave, or the client would drop it.
        if let Some(client) = state.client(&active.server) {
            client.defer_voice_leave();
        }
        drop(voice);
        active
    };
    state.diagnostics.record(crate::diagnostics::VOICE_LEFT);
    let leave = ss_client_core::voice::Cue::Leave;
    let mut due = None;
    if state
        .storage
        .notifications()
        .plays(active.server.as_str(), leave)
    {
        let length = state.sound_packs.current().clip(leave).duration();
        if length <= LONGEST_GOODBYE {
            active.session.play_cue(leave);
            tokio::time::sleep(length + Duration::from_millis(10)).await;
        } else {
            due = Some(active.server.as_str().to_owned());
        }
    }
    active.session.stop().await;
    due
}

/// A longer leave sound, from a sound pack, plays after voice has ended. The
/// next room must not wait for it.
const LONGEST_GOODBYE: Duration = Duration::from_millis(300);

#[tauri::command]
pub async fn get_server_view(
    state: State<'_, AppState>,
    server_id: String,
) -> Result<ServerView, ApiError> {
    let server = self::server_id(&server_id)?;
    let session = state
        .clients()
        .session(&server)
        .cloned()
        .ok_or_else(disconnected)?;
    // The active call carries its own stamp and can be on another server.
    // Release its lock before projecting the roster so PTT never waits on it.
    let active = state.voice.lock().await.as_ref().map(ActiveVoice::view);
    voice_view::snapshot(
        &session.client.state().read(),
        &server,
        session.client.as_ref(),
        active,
        session.profile_id,
    )
}

#[tauri::command]
pub async fn get_view_updates(
    state: State<'_, AppState>,
    server_id: String,
    keys: Vec<crate::views::ViewKey>,
) -> Result<voice_view::Updates, ApiError> {
    let server = self::server_id(&server_id)?;
    let session = state
        .clients()
        .session(&server)
        .cloned()
        .ok_or_else(disconnected)?;
    let active = if keys.contains(&crate::views::ViewKey::Call) {
        state
            .voice
            .lock()
            .await
            .as_ref()
            .filter(|a| a.server == server)
            .map(ActiveVoice::view)
    } else {
        None
    };
    voice_view::updates(
        &session.client.state().read(),
        &server,
        session.client.as_ref(),
        active,
        session.profile_id,
        &state.storage.notifications(),
        &keys,
    )
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RejoinMember {
    user_id: String,
    profile_id: String,
}

#[tauri::command]
pub async fn join_voice(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    server_id: String,
    channel_id: String,
    start_muted: Option<bool>,
    start_deafened: Option<bool>,
    rejoin: Option<RejoinMember>,
) -> Result<(), ApiError> {
    let load = || {
        let mut config = crate::audio::load(&app)?.config()?;
        config.start_muted |= start_muted.unwrap_or(false);
        config.start_deafened |= start_deafened.unwrap_or(false);
        Ok(config)
    };
    join(&state, &server_id, &channel_id, load, rejoin).await
}

#[cfg(test)]
pub(crate) async fn join_with_config(
    state: &AppState,
    server_id: String,
    channel_id: String,
    config: AudioConfig,
    rejoin: Option<RejoinMember>,
) -> Result<(), ApiError> {
    join(state, &server_id, &channel_id, || Ok(config), rejoin).await
}

/// The client for `server`, if this member may join `channel` there now.
fn joinable(state: &AppState, server: &ServerId, channel: Id) -> Result<Arc<Client>, ApiError> {
    let client = state.client(server).ok_or_else(disconnected)?;
    let store = client.state();
    let current = store.read();
    if current.connection != ConnectionState::Connected {
        return Err(disconnected());
    }
    let entry = current
        .channels
        .get(&channel)
        .ok_or_else(|| ApiError::new("invalid", "Unknown channel."))?;
    if entry.kind != v1::ChannelKind::Voice as i32
        || !current.permissions(channel).is_some_and(|p| {
            p.contains(ss_core::Permissions::CONNECT | ss_core::Permissions::VIEW_CHANNEL)
        })
    {
        return Err(ApiError::new("server_2", "You cannot join this channel."));
    }
    drop(current);
    Ok(client)
}

async fn join(
    state: &AppState,
    server_id: &str,
    channel_id: &str,
    config: impl FnOnce() -> Result<AudioConfig, ApiError>,
    rejoin: Option<RejoinMember>,
) -> Result<(), ApiError> {
    // A room that cannot be joined must not end a join in progress.
    let wanted = self::server_id(server_id).and_then(|server| {
        let channel = id(channel_id)?;
        joinable(state, &server, channel)?;
        Ok((server, channel))
    });
    let (server, channel) = match wanted {
        Ok(wanted) => wanted,
        Err(error) => {
            // Any request to join ends the local check.
            state.audio_test.cancel_and_wait().await;
            return Err(error);
        }
    };
    let busy = || ApiError::new("busy", "You’re already in voice.");
    let join = if rejoin.is_some() {
        let join = state.joins.begin_if_idle(&server, channel);
        join.ok_or_else(busy)?
    } else {
        state.joins.begin(&server, channel)
    };
    // The session or join before this one has let go of the devices. Holding
    // the turn keeps a new check from opening them.
    let _turn = join.run(state.joins.turn()).await?;
    join.run(state.audio_test.cancel_and_wait()).await?;
    let mut config = config()?;
    let client = {
        // Revalidate under the same lock as sign-in and disconnect. Whatever
        // changes this client later ends the join.
        let _operation = join.run(state.operations.lock()).await?;
        join.check()?;
        // A delayed post-update rejoin must never replace an intervening call.
        if let Some(member) = rejoin {
            if state.voice.lock().await.is_some() {
                return Err(busy());
            }
            check_member(state, &server, &member)?;
            config.start_muted = true;
        }
        let client = joinable(state, &server, channel)?;
        if state
            .voice
            .lock()
            .await
            .as_ref()
            .is_some_and(|v| v.server == server && v.session.channel() == channel)
        {
            return Ok(());
        }
        end_session(state, state.voice.lock().await, None).await;
        client
    };
    let session = join
        .run(VoiceSession::start(&client, channel, config))
        .await?
        .map_err(api_error)?;
    let active = ActiveVoice::new(server, session, &client);
    let cue = ss_client_core::voice::Cue::Join;
    publish(state, &join, &client, active, cue).await?;
    state.diagnostics.record("Voice connected");
    Ok(())
}

fn check_member(
    state: &AppState,
    server: &ServerId,
    member: &RejoinMember,
) -> Result<(), ApiError> {
    let user = id(&member.user_id)?;
    let clients = state.clients();
    let session = clients.session(server).ok_or_else(disconnected)?;
    let store = session.client.state();
    if session
        .profile_id
        .as_ref()
        .is_some_and(|p| *p != member.profile_id)
        || store
            .read()
            .own_user
            .as_ref()
            .is_none_or(|u| u.id.as_ref() != user.as_bytes())
    {
        return Err(ApiError::new("profile", "Your server membership changed."));
    }
    Ok(())
}

/// Make a session that has started the current one, unless its join ended
/// meanwhile. Then stop it and give the seat back.
async fn publish(
    state: &AppState,
    join: &Join<'_>,
    client: &Client,
    active: ActiveVoice,
    cue: ss_client_core::voice::Cue,
) -> Result<(), ApiError> {
    let mut voice = state.voice.lock().await;
    if let Err(ended) = join.check() {
        drop(voice);
        client.defer_voice_leave();
        active.session.stop().await;
        return Err(ended);
    }
    // Read here: they can have changed while the server was answering.
    active
        .session
        .set_sounds(&state.storage.notifications(), state.sound_packs.current());
    active.session.play_cue(cue);
    active.store.local_call_changed();
    *voice = Some(active);
    Ok(())
}

#[tauri::command]
pub async fn leave_voice<R: tauri::Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> Result<(), ApiError> {
    if let Some(server) = stop(&state, None).await {
        crate::notifications::play_later(&app, server, ss_client_core::voice::Cue::Leave);
    }
    Ok(())
}

/// Mute or deafen the call, or toggle it when `enabled` is `None`.
///
/// Never waits for `operations`, a join or the client map: a connect or
/// network command in flight cannot delay it. Muting and deafening close the
/// gate before the server is told and count as done when the server cannot
/// be reached (the core corrects the server after reconnecting). Unmuting
/// waits for the server and fails if it cannot be told, unless the session
/// ended meanwhile: the server refuses a request that a leave has overtaken.
pub async fn set_self_state(
    state: &AppState,
    deafen: bool,
    enabled: Option<bool>,
) -> Result<(), ApiError> {
    let (session, pending, closing) = {
        let mut voice = state.voice.lock().await;
        let active = voice.as_mut().ok_or_else(disconnected)?;
        let current = if deafen {
            active.deafened
        } else {
            active.muted
        };
        let next = enabled.unwrap_or(!current);
        let pending: std::pin::Pin<Box<dyn Future<Output = _> + Send>> = if deafen {
            Box::pin(active.session.set_self_deaf(next))
        } else {
            Box::pin(active.session.set_self_mute(next))
        };
        active.sync_self_state();
        (Arc::downgrade(&active.session), pending, next)
    };
    // Await without holding the voice lock, so PTT is never delayed.
    let result = pending.await;
    let mut voice = state.voice.lock().await;
    let current = voice
        .as_mut()
        .filter(|active| Weak::ptr_eq(&session, &Arc::downgrade(&active.session)));
    let ended = current.is_none();
    if let Some(active) = current {
        active.sync_self_state();
    }
    drop(voice);
    match result {
        Ok(()) => Ok(()),
        Err(_) if closing || ended => Ok(()),
        Err(error) => Err(api_error(error)),
    }
}

#[tauri::command]
pub async fn voice_control(
    state: State<'_, AppState>,
    action: String,
    enabled: bool,
) -> Result<(), ApiError> {
    match action.as_str() {
        "mute" => set_self_state(&state, false, Some(enabled)).await,
        "deafen" => set_self_state(&state, true, Some(enabled)).await,
        _ => Err(ApiError::new("invalid", "Unknown voice control.")),
    }
}

async fn playback_action(
    state: &AppState,
    server: &ServerId,
    user: Id,
    input: &MemberAction,
) -> Result<(), ApiError> {
    let unavailable = || {
        ApiError::new(
            "disconnected",
            "Join voice on this server to adjust playback.",
        )
    };
    let voice = state.voice.lock().await;
    let active = voice
        .as_ref()
        .filter(|v| &v.server == server)
        .ok_or_else(unavailable)?;
    active.session.with_membership(|membership, current| {
        if membership != Membership::Seated
            || input.playback_session.as_deref() != Some(&active.playback_session(current))
        {
            return Err(unavailable());
        }
        if !current.members.contains_key(&user) {
            active.session.cancel_user_volume(user);
            return Err(ApiError::new("invalid", "Unknown member."));
        }
        if input.action == "previewVolume" {
            active
                .session
                .preview_user_volume(user, volume(&active.session, user, input)?)
                .map_err(api_error)?;
        }
        Ok(())
    })?;
    if input.action == "previewVolume" {
        return Ok(());
    }
    let session = active.session.clone();
    drop(voice);
    if input.action == "volume" {
        session
            .set_user_volume(user, volume(&session, user, input)?)
            .await
            .map_err(api_error)
    } else {
        let enabled = input
            .enabled
            .ok_or_else(|| ApiError::new("invalid", "Missing mute setting."))?;
        session
            .set_user_muted(user, enabled)
            .await
            .map_err(api_error)
    }
}

fn volume(session: &VoiceSession, user: Id, input: &MemberAction) -> Result<u16, ApiError> {
    input.volume.ok_or_else(|| {
        session.cancel_user_volume(user);
        ApiError::new("invalid", "Missing volume.")
    })
}

#[tauri::command]
pub async fn member_action(
    state: State<'_, AppState>,
    input: MemberAction,
) -> Result<(), ApiError> {
    let server = server_id(&input.server_id)?;
    let user = id(&input.user_id)?;
    // A live slider need only wait for the call lock, never network or disk.
    if input.action == "previewVolume" {
        return playback_action(&state, &server, user, &input).await;
    }
    if matches!(input.action.as_str(), "volume" | "localMute") {
        // Saves happen in the order they were made.
        let _operation = state.operations.lock().await;
        return playback_action(&state, &server, user, &input).await;
    }
    // The rest is up to the server, which can take its time. Hold no lock.
    let client = state.client(&server).ok_or_else(disconnected)?;
    let user_id = user.as_bytes().to_vec().into();
    let reason = input.reason.unwrap_or_default();
    // The server rechecks permissions and hierarchy against current state.
    match input.action.as_str() {
        "serverMute" => {
            client
                .server_mute_user(v1::ServerMuteUser {
                    user_id,
                    muted: input.enabled.unwrap_or(false),
                })
                .await
        }
        "move" => {
            client
                .move_user(v1::MoveUser {
                    user_id,
                    channel_id: id(&input
                        .channel_id
                        .ok_or_else(|| ApiError::new("invalid", "Choose a channel."))?)?
                    .as_bytes()
                    .to_vec()
                    .into(),
                })
                .await
        }
        "kick" => client.kick_user(v1::KickUser { user_id, reason }).await,
        "ban" => {
            client
                .ban_user(v1::BanUser {
                    user_id,
                    reason,
                    expires_at: None,
                })
                .await
        }
        _ => return Err(ApiError::new("invalid", "Unknown member action.")),
    }
    .map_err(api_error)
}

/// Speaking uses a small change-only event at 40 ms cadence, not full snapshots.
/// Reconcile removal/moves so stale membership cannot leave capture running.
pub async fn watch(app: AppHandle) {
    let mut tick = tokio::time::interval(Duration::from_millis(40));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut previous = (String::new(), Vec::<String>::new());
    loop {
        tick.tick().await;
        let state = app.state::<AppState>();
        let Ok(operation) = state.operations.try_lock() else {
            continue;
        };
        let now = observe(&app, &state, operation).await;
        if now != previous {
            if !previous.0.is_empty() && previous.0 != now.0 {
                let _ = app.emit(
                    "ss://speaking",
                    SpeakingView {
                        server_id: previous.0.clone(),
                        user_ids: Vec::new(),
                    },
                );
            }
            if !now.0.is_empty() {
                let _ = app.emit(
                    "ss://speaking",
                    SpeakingView {
                        server_id: now.0.clone(),
                        user_ids: now.1.clone(),
                    },
                );
            }
            previous = now;
        }
    }
}

/// One watch tick, called under operations. Returns the speaking users.
/// The core decides what the seat is doing; the shell only acts on it.
async fn observe<R: tauri::Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    operation: MutexGuard<'_, ()>,
) -> (String, Vec<String>) {
    let mut voice = state.voice.lock().await;
    let Some(active) = voice.as_mut() else {
        return (String::new(), Vec::new());
    };
    match active.session.reconcile() {
        Membership::Seated => (
            active.server.as_str().into(),
            active
                .session
                .speaking_users()
                .into_iter()
                .map(|id| id.to_string())
                .collect(),
        ),
        Membership::Retrying => {
            // The core released the gate; forget the held keys as well.
            active.release_ptt();
            (String::new(), Vec::new())
        }
        Membership::Ended => {
            active.store.local_call_changed();
            voice.take();
            let _ = app.emit("ss://voice-session", ());
            (String::new(), Vec::new())
        }
        Membership::Follow { channel } => {
            // A join in progress is a later choice and ends this session
            // itself. A device change comes first; look again on the next tick.
            let join = state.joins.begin_if_idle(&active.server, channel);
            let (Some(turn), Some(join)) = (state.joins.try_turn(), join) else {
                return (String::new(), Vec::new());
            };
            // Following waits for the server. Release the locks, so that PTT,
            // mute, leaving and other servers never wait on it.
            let mut moved = VoiceMove {
                server_id: active.server.as_str().into(),
                channel_id: channel.to_string(),
                ended: false,
                error: None,
            };
            // Before voice ends in the old room, so that the window never
            // shows the member outside voice in between.
            let _ = app.emit("ss://voice-move", moved.clone());
            active.store.local_call_changed();
            let previous = voice.take();
            drop((voice, operation));
            if let Some(previous) = previous {
                moved.error = follow(state, &join, previous, channel)
                    .await
                    .err()
                    .map(api_error);
                let _ = app.emit("ss://voice-session", ());
            }
            moved.ended = true;
            let _ = app.emit("ss://voice-move", moved);
            drop(turn);
            (String::new(), Vec::new())
        }
    }
}

/// Restart voice where a moderator moved it. The core applies the
/// follow rule (muted, the destination's profile) and keeps the audio
/// settings in use, so the saved ones are not read here: a saved device can
/// be missing, and that must not touch any other setting.
async fn follow(
    state: &AppState,
    join: &Join<'_>,
    previous: ActiveVoice,
    channel: Id,
) -> Result<(), Error> {
    let ActiveVoice {
        server, session, ..
    } = previous;
    let client = state.client(&server).ok_or(Error::Disconnected)?;
    // Leaving or choosing another room meanwhile is not an error to report.
    let Ok(followed) = join.run(session.follow(&client, channel)).await else {
        return Ok(());
    };
    let active = ActiveVoice::new(server, followed?, &client);
    let _ = publish(
        state,
        join,
        &client,
        active,
        ss_client_core::voice::Cue::Moved,
    )
    .await;
    Ok(())
}

#[cfg(test)]
mod leaving_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use ss_client_core::{AudioSource, ServerAddr};
    use ss_net::{pins::PinStore, server::Endpoint, tls};

    #[tokio::test]
    async fn join_cancels_the_check_and_waits_for_its_device_to_drop() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::open(dir.path()).unwrap();
        let mut device = state.audio_test.begin().await.unwrap();
        assert!(state.audio_test.begin().await.is_err());
        // Invalid channel on purpose. Even a failed join releases the test
        // and must not open or restart the microphone.
        let join = join_with_config(
            &state,
            "localhost:1234".into(),
            String::new(),
            AudioConfig::default(),
            None,
        );
        tokio::pin!(join);
        tokio::select! {
            biased;
            _ = &mut join => panic!("join did not wait for device release"),
            result = device.changed() => result.unwrap(),
        }
        assert!(*device.borrow());
        drop(device);
        assert_ne!(join.await.unwrap_err().code, "audio");
        assert!(!state.audio_test.in_progress().await);
        assert!(state.voice.lock().await.is_none());
    }

    #[tokio::test]
    async fn a_move_keeps_the_settings_in_use_with_both_saved_devices_missing() {
        use ss_audio::processing::{NoiseSuppression, ProcessingConfig, SuppressionLevel};
        use ss_client_core::TalkGate;
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::open(dir.path()).unwrap();
        let moderator = AppState::open(&dir.path().join("moderator")).unwrap();
        let world = crate::test_support::World::join(&moderator).await;
        let owner = moderator.client(&world.key).unwrap();
        world.join_as_guest(&owner, &state).await;
        let client = state.client(&world.key).unwrap();
        let own =
            Id::try_from(client.state().read().own_user.as_ref().unwrap().id.as_ref()).unwrap();
        let other = owner
            .create_channel(v1::CreateChannel {
                name: "Other".into(),
                kind: v1::ChannelKind::Voice as i32,
                ..Default::default()
            })
            .await
            .unwrap();
        let config = AudioConfig {
            source: AudioSource::Test,
            input_device: Some(ss_audio::device::DeviceId::new("unplugged microphone")),
            output_device: Some(ss_audio::device::DeviceId::new("unplugged headphones")),
            gate: TalkGate::VoiceActivation(ss_audio::vad::Config::default()),
            processing: ProcessingConfig {
                echo_cancellation: true,
                noise_suppression: NoiseSuppression::Sonora(SuppressionLevel::High),
                gain_control: true,
            },
            ..AudioConfig::default()
        };
        join_with_config(
            &state,
            world.key.as_str().into(),
            world.voice.to_string(),
            config,
            None,
        )
        .await
        .unwrap();
        owner
            .move_user(v1::MoveUser {
                user_id: own.as_bytes().to_vec().into(),
                channel_id: other.as_bytes().to_vec().into(),
            })
            .await
            .unwrap();
        let join = state.joins.begin(&world.key, other);
        let previous = state.voice.lock().await.take().unwrap();
        tokio::time::timeout(Duration::from_secs(5), async {
            while previous.session.reconcile() != (Membership::Follow { channel: other }) {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("the move never arrived");

        follow(&state, &join, previous, other).await.unwrap();
        let voice = state.voice.lock().await;
        let active = voice.as_ref().unwrap();
        assert_eq!(active.session.channel(), other);
        assert!(active.muted && active.session.self_muted());
        tokio::time::timeout(Duration::from_secs(2), async {
            while active.session.diagnostics().unwrap()["talkMode"] != "Voice activation" {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("the move reset the microphone mode");
        let settings = active.session.diagnostics().unwrap();
        assert_eq!(settings["echoCancellation"], true);
        assert_eq!(settings["gainControl"], true);
        assert_ne!(settings["noiseSuppression"], "Off");
        drop(voice);
        stop(&state, None).await;
    }

    /// An HTTPS port that accepts connections and never answers, so every
    /// history request stalls until its deadline.
    async fn stalled_https() -> (u16, tokio::task::JoinHandle<()>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let task = tokio::spawn(async move {
            let mut held = Vec::new();
            while let Ok((socket, _)) = listener.accept().await {
                held.push(socket);
            }
        });
        (port, task)
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one end-to-end scenario against a real server"
    )]
    #[tokio::test]
    async fn ptt_and_mute_never_wait_for_slow_requests_or_connect() {
        use crate::input::{apply_ptt, session_identity};
        use ss_client_core::ptt::PttArming;
        let dir = tempfile::tempdir().unwrap();
        let pool = Arc::new(
            ss_server::db::Pool::open(dir.path().join("server.db"))
                .await
                .unwrap(),
        );
        let invite = ss_server::auth::ensure_owner_invite(&pool)
            .await
            .unwrap()
            .unwrap();
        let identity = tls::generate_self_signed(dir.path()).await.unwrap();
        let fingerprint = tls::fingerprint(identity.certificates[0].as_ref());
        let endpoint = Endpoint::bind("127.0.0.1:0".parse().unwrap(), identity).unwrap();
        let server = Arc::new(ss_server::connection::Server::open(pool).await.unwrap());
        let task = tokio::spawn(server.run(endpoint.clone()));
        let (https_port, https) = stalled_https().await;
        let state = AppState::open(&dir.path().join("desktop")).unwrap();
        let mut address =
            ServerAddr::new("127.0.0.1", endpoint.local_addr().unwrap().port()).unwrap();
        address.https_port = https_port;
        let key = address.id().unwrap();
        state.pins.set(&key, fingerprint).unwrap();
        let client = Client::connect_with_storage(
            address.clone(),
            crate::test_support::member(&address, "owner", &invite),
            state.pins.clone(),
            state.storage.clone(),
        )
        .await
        .unwrap();
        let channel = |kind: v1::ChannelKind| {
            *client
                .state()
                .read()
                .channels
                .iter()
                .find(|(_, c)| c.kind == kind as i32)
                .unwrap()
                .0
        };
        let (voice, text) = (
            channel(v1::ChannelKind::Voice),
            channel(v1::ChannelKind::Text),
        );
        let own =
            Id::try_from(client.state().read().own_user.as_ref().unwrap().id.as_ref()).unwrap();
        state.clients().insert(client).unwrap();
        let config = AudioConfig {
            source: AudioSource::Test,
            ..AudioConfig::default()
        };
        join_with_config(&state, key.as_str().into(), voice.to_string(), config, None)
            .await
            .unwrap();
        let session = Arc::clone(&state.voice.lock().await.as_ref().unwrap().session);
        let talking = |expected: bool| {
            let session = Arc::clone(&session);
            async move {
                tokio::time::timeout(Duration::from_secs(2), async {
                    while session.speaking_users().contains(&own) != expected {
                        tokio::time::sleep(Duration::from_millis(5)).await;
                    }
                })
                .await
                .unwrap_or_else(|_| panic!("talking never became {expected}"));
            }
        };
        let mut arming = PttArming::default();
        arming.tick(Some(session_identity(
            state.voice.lock().await.as_ref().unwrap(),
        )));

        // A global PTT press while a history request is stalled opens the gate.
        let history = crate::commands::history(
            &state,
            crate::types::HistoryRequest {
                server_id: key.as_str().into(),
                channel_id: text.to_string(),
                before: None,
            },
        );
        tokio::pin!(history);
        tokio::select! {
            biased;
            result = &mut history => panic!("history did not stall: {:?}", result.err()),
            () = async {
                tokio::time::sleep(Duration::from_millis(200)).await;
                apply_ptt(&state, &mut arming, true, || true).await;
                talking(true).await;
                apply_ptt(&state, &mut arming, false, || true).await;
                talking(false).await;
            } => {}
        }

        // Toggles take effect while a join or another command holds operations.
        let operation = state.operations.lock().await;
        set_self_state(&state, false, None).await.unwrap();
        assert!(session.self_muted());
        assert!(state.voice.lock().await.as_ref().unwrap().muted);
        apply_ptt(&state, &mut arming, true, || true).await;
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(
            !session.speaking_users().contains(&own),
            "muted gate opened"
        );
        set_self_state(&state, false, None).await.unwrap();
        assert!(!state.voice.lock().await.as_ref().unwrap().muted);
        talking(true).await;
        set_self_state(&state, true, Some(true)).await.unwrap();
        assert!(session.self_deafened());
        talking(false).await;
        apply_ptt(&state, &mut arming, false, || true).await;
        set_self_state(&state, true, Some(false)).await.unwrap();
        assert!(!state.voice.lock().await.as_ref().unwrap().deafened);
        drop(operation);

        drop(session);
        stop(&state, None).await;
        https.abort();
        task.abort();
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one end-to-end scenario against a real server"
    )]
    #[tokio::test]
    async fn desktop_voice_switches_releases_and_cancels_reconnect_membership() {
        use ss_client_core::storage::Storage;
        let dir = tempfile::tempdir().unwrap();
        let pool = Arc::new(
            ss_server::db::Pool::open(dir.path().join("server.db"))
                .await
                .unwrap(),
        );
        let invite = ss_server::auth::ensure_owner_invite(&pool)
            .await
            .unwrap()
            .unwrap();
        let identity = tls::generate_self_signed(dir.path()).await.unwrap();
        let fingerprint = tls::fingerprint(identity.certificates[0].as_ref());
        let endpoint = Endpoint::bind("127.0.0.1:0".parse().unwrap(), identity).unwrap();
        let server = Arc::new(ss_server::connection::Server::open(pool).await.unwrap());
        let task = tokio::spawn(server.run(endpoint.clone()));
        let state = AppState::open(&dir.path().join("desktop")).unwrap();
        let address = ServerAddr::new("127.0.0.1", endpoint.local_addr().unwrap().port()).unwrap();
        let key = address.id().unwrap();
        state.pins.set(&key, fingerprint).unwrap();
        let client = Client::connect_with_storage(
            address.clone(),
            crate::test_support::member(&address, "owner", &invite),
            state.pins.clone(),
            state.storage.clone(),
        )
        .await
        .unwrap();
        let first = *client
            .state()
            .read()
            .channels
            .iter()
            .find(|(_, c)| c.kind == v1::ChannelKind::Voice as i32)
            .unwrap()
            .0;
        let second = client
            .create_channel(v1::CreateChannel {
                name: "Second".into(),
                kind: v1::ChannelKind::Voice as i32,
                ..Default::default()
            })
            .await
            .unwrap();
        let own =
            Id::try_from(client.state().read().own_user.as_ref().unwrap().id.as_ref()).unwrap();
        let transport = client.diagnostics().expect("live transport diagnostics");
        assert!(transport.path_mtu_bytes >= 1200);
        assert!(transport.congestion_window_bytes > 0);
        assert!(transport.sent_bytes > 0 && transport.received_bytes > 0);
        assert!(transport.sent_datagrams > 0 && transport.received_datagrams > 0);
        assert_eq!(client.connection_diagnostics().reconnects, 0);
        state.clients().insert(client).unwrap();
        let config = || AudioConfig {
            source: AudioSource::Test,
            ..AudioConfig::default()
        };
        join_with_config(
            &state,
            key.as_str().into(),
            first.to_string(),
            config(),
            None,
        )
        .await
        .unwrap();
        {
            let mut voice = state.voice.lock().await;
            let active = voice.as_mut().unwrap();
            assert_eq!(active.session.speaking_users().len(), 0);
            active.session.set_ptt(true);
            tokio::time::timeout(Duration::from_secs(2), async {
                while !active.session.speaking_users().contains(&own) {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
            })
            .await
            .unwrap();
            let details = active.session.diagnostics().expect("worker diagnostics");
            assert!(
                details["backend"].is_null(),
                "synthetic input must not claim hardware"
            );
            assert!(details["inputRateHz"].is_null());
            assert!(details["encoderFec"].is_boolean());
            assert_eq!(details["codec"], "Opus");
            assert_eq!(details["talkMode"], "Push-to-talk");
            assert!(details["frameMs"].is_number());
            assert!(details["inputDbfs"].is_number());
            assert_eq!(details["transmitting"], true);
            assert!(active.session.input_levels().1.is_none());
            active.release_ptt();
            tokio::time::timeout(Duration::from_millis(100), async {
                while !active.session.speaking_users().is_empty() {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
            })
            .await
            .unwrap();
            // The test tone measures about −15 dBFS. Change sensitivity in the
            // same call and check both the meter and the local speaking event.
            for (threshold_dbfs, transmitting) in [(-10.0, false), (-45.0, true)] {
                let tuned = AudioConfig {
                    gate: ss_client_core::TalkGate::VoiceActivation(ss_audio::vad::Config {
                        threshold_dbfs,
                        ..Default::default()
                    }),
                    master_gain: 0.5,
                    jitter_min: Duration::from_millis(30),
                    ..config()
                };
                active.session.configure(tuned).await.unwrap();
                assert_eq!(active.session.channel(), first);
                tokio::time::timeout(Duration::from_secs(2), async {
                    loop {
                        let (input, detector) = active.session.input_levels();
                        if let Some(level) = detector
                            && active.session.speaking_users().contains(&own) == transmitting
                        {
                            assert!(input > -96.0);
                            assert!((level + 15.0).abs() < 1.0);
                            assert_eq!(level > threshold_dbfs, transmitting);
                            break;
                        }
                        tokio::time::sleep(Duration::from_millis(5)).await;
                    }
                })
                .await
                .unwrap();
            }
            let invalid = AudioConfig {
                master_gain: f32::NAN,
                ..config()
            };
            assert!(active.session.configure(invalid).await.is_err());
            assert_eq!(active.session.channel(), first);
            active.session.set_self_mute(true).await.unwrap();
            tokio::time::timeout(Duration::from_secs(2), async {
                while !active.session.speaking_users().is_empty()
                    || active.session.input_levels().1.is_some()
                {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
            })
            .await
            .unwrap();
        }
        let session = state
            .voice
            .lock()
            .await
            .as_ref()
            .unwrap()
            .view()
            .playback_session;
        let mut edit = MemberAction {
            server_id: key.as_str().into(),
            user_id: own.to_string(),
            action: "previewVolume".into(),
            channel_id: None,
            enabled: None,
            volume: Some(150),
            reason: None,
            playback_session: Some(session),
        };
        let store = state.client(&key).unwrap().state();
        store.local_call_changed();
        let revision = || {
            store
                .read()
                .views
                .revision(ss_client_core::state::views::View::Members)
        };
        let before = revision();
        playback_action(&state, &key, own, &edit).await.unwrap();
        assert_eq!(state.storage.user_volume(&key, own).unwrap(), None);
        assert_eq!(revision(), before);
        edit.action = "volume".into();
        playback_action(&state, &key, own, &edit).await.unwrap();
        assert!(revision() > before);
        let saved = revision();
        edit.action = "localMute".into();
        edit.enabled = Some(true);
        playback_action(&state, &key, own, &edit).await.unwrap();
        assert!(revision() > saved);
        join_with_config(
            &state,
            key.as_str().into(),
            second.to_string(),
            config(),
            None,
        )
        .await
        .unwrap();
        assert_eq!(
            state.voice.lock().await.as_ref().unwrap().session.channel(),
            second
        );
        edit.volume = Some(30);
        edit.enabled = Some(false);
        for action in ["previewVolume", "volume", "localMute"] {
            edit.action = action.into();
            assert!(playback_action(&state, &key, own, &edit).await.is_err());
        }
        let rejoin = |user: Id| {
            Some(RejoinMember {
                user_id: user.to_string(),
                profile_id: "primary".into(),
            })
        };
        assert!(
            join_with_config(
                &state,
                key.as_str().into(),
                first.to_string(),
                config(),
                rejoin(own)
            )
            .await
            .is_err()
        );
        assert_eq!(
            state.voice.lock().await.as_ref().unwrap().session.channel(),
            second
        );
        crate::updates::tests::confirm_voice_restart(&state, key.as_str(), second.to_string())
            .await;
        assert!(state.voice.lock().await.is_none());
        assert!(
            join_with_config(
                &state,
                key.as_str().into(),
                first.to_string(),
                config(),
                rejoin(second)
            )
            .await
            .is_err()
        );
        join_with_config(
            &state,
            key.as_str().into(),
            first.to_string(),
            config(),
            rejoin(own),
        )
        .await
        .unwrap();
        assert!(
            state
                .voice
                .lock()
                .await
                .as_ref()
                .unwrap()
                .session
                .self_muted()
        );
        endpoint.close(0, b"test outage");
        task.abort();
        tokio::time::timeout(Duration::from_secs(3), async {
            loop {
                if state.clients().get(&key).unwrap().state().read().connection
                    != ConnectionState::Connected
                {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
        stop(&state, None).await;
        assert!(state.voice.lock().await.is_none());
        assert!(
            state.clients().get(&key).is_some(),
            "leaving voice during retry must keep the chat client"
        );
        let reopened =
            crate::persistence::DesktopStorage::open(dir.path().join("desktop/sessions.json"))
                .unwrap();
        assert_eq!(reopened.user_volume(&key, own).unwrap(), Some(1.5));
        assert!(reopened.user_muted(&key, own).unwrap());
    }
}
