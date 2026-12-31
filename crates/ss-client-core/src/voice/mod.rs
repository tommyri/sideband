//! Voice-session orchestration for headless and desktop clients.

mod bitrate;
mod cue;
mod graph;
mod host;
mod membership;
mod playback;
mod speech;
mod worker;

pub use cue::{Clip, Cue, fade_out};
pub use membership::Membership;
pub use speech::{Heard, Speech, SpeechTotals};
pub use worker::released;

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, atomic::Ordering},
    time::Duration,
};

use parking_lot::{Mutex, RwLock};
use ss_audio::{
    device::{CaptureChannel, DeviceId},
    processing::ProcessingConfig,
    vad,
};
use ss_core::{Id, Permissions, VoiceProfile};
use ss_proto::{v1, validate::id_to_bytes};
use tokio::{
    sync::{broadcast, oneshot},
    task::JoinHandle,
};

use crate::{
    Client, ClientEvent, ConnectionState, Error, StateStore,
    connection::{Command, TransportStats},
    sound_pack::SoundPack,
    state::id,
    storage::{PlaybackSettings, Storage},
};

use self::{
    bitrate::{BitrateRule, LinkCounters},
    graph::TrackSpec,
    worker::{Shared, Update, WorkerHandle},
};

/// Pause before a track list that did not reach the worker is tried again. It
/// doubles up to [`TRACK_RETRY_MAX`].
const TRACK_RETRY_FIRST: Duration = Duration::from_millis(20);
const TRACK_RETRY_MAX: Duration = Duration::from_secs(2);

type AckReceiver = oneshot::Receiver<Result<v1::Ack, Error>>;

/// Where capture samples come from. Test and silent sources avoid hardware.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AudioSource {
    /// Open the configured or default system devices.
    #[default]
    Device,
    /// Deterministic 440 Hz tone for integration tests.
    Test,
    /// Clocked silence for a receiving-only test client.
    Silent,
}

/// System device backend used for a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DeviceBackend {
    /// Portable cpal capture/playback plus the optional T-053 software chain.
    #[default]
    Portable,
    /// Apple's full-duplex VoiceProcessingIO AEC/NS/AGC path.
    ///
    /// This follows the macOS system-default devices and forces the T-053
    /// software processing chain off to avoid processing the signal twice.
    AppleVoiceProcessing {
        /// Bypass Apple's processing while retaining the duplex Audio Unit.
        bypass: bool,
        /// Enable Apple's automatic gain control.
        automatic_gain_control: bool,
    },
}

/// How capture opens and closes a talk burst.
#[derive(Debug, Clone, Copy, Default)]
pub enum TalkGate {
    /// The host calls [`VoiceSession::set_ptt`].
    #[default]
    PushToTalk,
    /// T-052 energy/neural detection with pre-roll and hangover.
    VoiceActivation(vad::Config),
    /// Always transmit unless muted or deafened.
    OpenMic,
}

/// Device, processing, and gate settings for one call.
#[derive(Debug, Clone)]
pub struct AudioConfig {
    /// Real devices, a deterministic tone, or silence.
    pub source: AudioSource,
    /// Input device; None follows the system default.
    pub input_device: Option<DeviceId>,
    /// Which inputs of the device make up mono capture. Default: the first.
    /// Apple's VoiceProcessingIO picks its own.
    pub input_channel: CaptureChannel,
    /// Output device; None follows the system default.
    pub output_device: Option<DeviceId>,
    /// Portable devices or Apple's full-duplex voice-processing path.
    pub device_backend: DeviceBackend,
    /// Push-to-talk, VAD, or open microphone.
    pub gate: TalkGate,
    /// Tail retained after push-to-talk is released.
    pub release_delay: Duration,
    /// Optional AEC/noise-suppression/gain chain. Default is bypassed.
    pub processing: ProcessingConfig,
    /// Join self-muted.
    pub start_muted: bool,
    /// Join self-deafened.
    pub start_deafened: bool,
    /// Master playback gain, including cues (0..=2).
    pub master_gain: f32,
    /// Cue gain before master volume (0..=1).
    pub cue_gain: f32,
    /// Attenuation of remote users while transmitting (0..=0.5).
    pub attenuation: f32,
    /// Adaptive receive buffer bounds, 20..=200 ms.
    pub jitter_min: Duration,
    /// Maximum receive buffering, at least jitter_min.
    pub jitter_max: Duration,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            source: AudioSource::Device,
            input_device: None,
            input_channel: CaptureChannel::FIRST,
            output_device: None,
            device_backend: DeviceBackend::Portable,
            gate: TalkGate::PushToTalk,
            release_delay: ss_input::DEFAULT_RELEASE_DELAY,
            processing: ProcessingConfig::default(),
            start_muted: false,
            start_deafened: false,
            master_gain: 1.0,
            cue_gain: 1.0,
            attenuation: 0.0,
            jitter_min: Duration::from_millis(20),
            jitter_max: Duration::from_millis(200),
        }
    }
}

/// One remote speaker's current playout diagnostics.
#[derive(Debug, Clone)]
pub struct SpeakerStats {
    /// Server-assigned track id.
    pub track: u32,
    /// Publishing user.
    pub user: Id,
    /// Applied jitter-buffer delay.
    pub jitter_delay: Duration,
    /// Source frames committed as lost.
    pub lost: u64,
    /// Decoder packet-loss-concealment calls.
    pub plc: u64,
    /// Arrival/flag based speaking indicator.
    pub speaking: bool,
}

/// Snapshot published every 500 ms through [`ClientEvent::VoiceStats`].
#[derive(Debug, Clone, Default)]
pub struct VoiceStats {
    /// Per-track receiver diagnostics.
    pub speakers: Vec<SpeakerStats>,
    /// Current encoder bitrate after adaptation.
    pub encoder_bitrate: u32,
    /// Encoded voice frames handed to the transport since the call started.
    pub sent_packets: u64,
    /// Smoothed QUIC round-trip time.
    pub rtt: Duration,
    /// Playback ring underruns.
    pub underruns: u64,
    /// Capture ring overruns.
    pub overruns: u64,
    /// Added processing latency.
    pub processing_latency: Duration,
    /// Processing frames that exceeded the real-time budget.
    pub processing_over_budget: u64,
    /// Latest mixed-output RMS; useful to headless clients and tests.
    pub output_rms: f32,
}

/// Device conditions that need UI action or explanation.
#[derive(Debug, Clone)]
pub enum VoiceDeviceState {
    /// Stored microphone permission denied capture.
    PermissionDenied,
    /// Capture delivered only zeroes for its first second.
    SilentInput {
        /// Whether the OS explicitly reports permission denied.
        permission_denied: bool,
    },
    /// A Bluetooth/hands-free path opened at speech-band quality.
    LowQualityInput {
        /// Granted hardware sample rate.
        sample_rate: u32,
    },
    /// The microphone that is open delivers sound, so it is no longer silent.
    InputHeard {
        /// It is still on a speech-band path.
        low_quality: bool,
    },
    /// Apple's voice-processing path is active; the software chain is off.
    AppleVoiceProcessing {
        /// Control Center mode currently effective on this audio route.
        microphone_mode: ss_audio::device::MicrophoneMode,
    },
    /// Apple detected speech while the processed microphone uplink was muted.
    MutedSpeech {
        /// `true` when speech began and `false` when it ended.
        active: bool,
    },
    /// A stream could not be opened, or stopped working.
    Unavailable {
        /// The stream; `None` when one unit carries both.
        direction: Option<DeviceDirection>,
        /// A fixed category ([`ss_audio::device::Error::category`]), safe to log.
        cause: &'static str,
        /// The full error, for the person using the app.
        message: String,
    },
    /// Where the capture and playback streams are. Sent when the call's
    /// devices open and whenever either changes: a missing device is
    /// [`DeviceRoute::Missing`] while it is retried, a missing selected
    /// device runs on the system default as [`DeviceRoute::Fallback`], and
    /// both are [`DeviceRoute::Wanted`] once recovered. With Apple's
    /// VoiceProcessingIO both carry the state of its one unit.
    Routes {
        /// Microphone.
        capture: DeviceRoute,
        /// Speakers or headphones.
        playback: DeviceRoute,
    },
}

/// Microphone or output; see [`VoiceDeviceState::Unavailable`].
pub use ss_audio::device::Direction as DeviceDirection;
/// Where one direction's stream is; see [`VoiceDeviceState::Routes`].
pub use ss_audio::device::Route as DeviceRoute;

/// Owns one joined channel's device, codec, network, and stats workers.
pub struct VoiceSession {
    channel: Id,
    commands: tokio::sync::mpsc::Sender<Command>,
    store: StateStore,
    storage: Arc<dyn Storage>,
    server: ss_net::pins::ServerId,
    worker: Option<WorkerHandle>,
    tasks: Vec<JoinHandle<()>>,
    stats: Arc<RwLock<VoiceStats>>,
    requested: Arc<Mutex<SelfState>>,
    /// The connection holding the seat. A reconnect that did not resume the
    /// lease changes it; [`Self::reconcile`] keeps it current.
    connection: Mutex<Id>,
}

/// The latest self-mute/deafen request. `revision` orders requests so only
/// the newest one may open the gate when its acknowledgement arrives.
#[derive(Debug, Clone, Copy, Default)]
struct SelfState {
    muted: bool,
    deaf: bool,
    revision: u64,
}

impl SelfState {
    const fn message(self) -> v1::SetVoiceState {
        v1::SetVoiceState {
            self_mute: self.muted,
            self_deaf: self.deaf,
        }
    }
}

impl VoiceSession {
    /// Join a channel, start devices/codecs, and bind them to this client.
    ///
    /// Drop the future to cancel. The seat is then released, also when the
    /// server accepts the join later, and audio that was starting stops.
    pub async fn start(client: &Client, channel: Id, config: AudioConfig) -> Result<Self, Error> {
        // Validate the destination before changing membership.
        channel_profile(&client.store, channel)?;
        let events = client.subscribe();
        let seat = Seat(Some(client));
        let joined = client
            .join_voice(v1::JoinVoice {
                channel_id: id_to_bytes(channel),
                self_mute: config.start_muted,
                self_deaf: config.start_deafened,
            })
            .await;
        if let Err(error) = joined {
            // Only a refusal says for sure that there is no new seat.
            if matches!(error, Error::Server { .. }) {
                seat.keep();
            }
            return Err(error);
        }
        let session = Self::attach(client, channel, config, events, None).await;
        if session.is_err() {
            release_seat(client).await;
        }
        seat.keep();
        session
    }

    /// Bind audio to a seat already granted by the server. Only an explicit
    /// join may wait for a new seat. A follow stays on the same connection.
    /// The caller releases the seat if this fails.
    async fn attach(
        client: &Client,
        mut channel: Id,
        config: AudioConfig,
        mut events: broadcast::Receiver<ClientEvent>,
        following: Option<Id>,
    ) -> Result<Self, Error> {
        let server = client.address.id()?;
        let deadline = tokio::time::Instant::now() + super::connection::DEADLINE;
        let (initial, connection) = loop {
            if let Some(conn) = following {
                channel = current_seat(&client.store, conn)?;
            }
            let tracks = load_tracks(
                &client.store,
                client.storage.clone(),
                server.clone(),
                channel,
            )
            .await?;
            if let Some(conn) = following {
                // Resolving per-user audio settings can yield to another move.
                if current_seat(&client.store, conn)? != channel {
                    if tokio::time::Instant::now() >= deadline {
                        return Err(Error::Timeout);
                    }
                    continue;
                }
                if tracks.own_conn.is_some_and(|own| own != conn) {
                    return Err(Error::Voice("voice seat changed connection".into()));
                }
            }
            if let Some(conn) = tracks.own_conn {
                break (tracks, conn);
            }
            match tokio::time::timeout_at(deadline, events.recv())
                .await
                .map_err(|_| Error::Timeout)?
            {
                // After a lag the missed events are in the state already.
                Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => return Err(Error::Disconnected),
            }
            // The next look at the state covers everything queued so far.
            events = events.resubscribe();
        };
        let (profile, bitrate) = channel_profile(&client.store, channel)?;
        let requested = Arc::new(Mutex::new(SelfState {
            muted: config.start_muted,
            deaf: config.start_deafened,
            revision: 0,
        }));
        // A join reports a missing device. A moved member never asked for new
        // devices, so theirs may be missing for now.
        let opening = if following.is_some() {
            worker::Opening::Available
        } else {
            worker::Opening::Chosen
        };
        let worker = worker::start(
            profile,
            bitrate,
            config,
            opening,
            client.media.clone(),
            client.events.clone(),
            host::system(),
        )
        .await
        .map_err(Error::Voice)?;
        client.media.video.lock().bind_deafen(&worker.shared.deaf);
        let _ = worker.updates.try_send(Update::Tracks {
            own: initial.own,
            remote: initial.remote,
        });
        let stats = Arc::new(RwLock::new(VoiceStats::default()));
        let mut tasks = spawn_tasks(client, &worker, Arc::clone(&stats), profile, bitrate);
        tasks.push(tokio::spawn(forward_tracks(
            client.store.clone(),
            client.storage.clone(),
            server.clone(),
            channel,
            worker.updates.clone(),
            events,
        )));
        tasks.push(watch_speaking_rights(
            client,
            channel,
            Arc::clone(&worker.shared),
        ));
        tasks.push(reconcile_after_reconnect(client, Arc::clone(&requested)));
        Ok(Self {
            channel,
            commands: client.commands.clone(),
            store: client.store.clone(),
            storage: client.storage.clone(),
            server,
            worker: Some(worker),
            tasks,
            stats,
            requested,
            connection: Mutex::new(connection),
        })
    }

    /// Follow a moderator move reported by [`Self::reconcile`]. The reported
    /// `channel` can already be stale. Bind to the current seat, muted, with
    /// its profile and bitrate. Keep the audio settings in use, live deafen
    /// and the host's cue switches. The system default stands in for a chosen
    /// device that is missing, until it is back.
    ///
    /// Devices are released first when no one else holds the session.
    ///
    /// The previous session is used up either way, so a failed follow leaves
    /// voice, also when the member was moved again meanwhile: no audio is left
    /// for the seat in any room. Leaving covers this connection only. A seat
    /// that another device took over stays. Dropping the future leaves too, also
    /// one that was never polled.
    pub fn follow(
        self: Arc<Self>,
        client: &Client,
        channel: Id,
    ) -> impl Future<Output = Result<Self, Error>> + Send {
        let own = self.commands.same_channel(&client.commands);
        // Not inside the future, which can be dropped before its first poll.
        let seat = Seat(own.then_some(client));
        async move {
            if !own {
                return Err(Error::Protocol("follow needs the call's own client"));
            }
            let session = self.rebind(client, channel).await;
            if session.is_err() {
                release_seat(client).await;
            }
            seat.keep();
            session
        }
    }

    /// The steps of [`Self::follow`], which releases the seat if one fails.
    async fn rebind(self: Arc<Self>, client: &Client, channel: Id) -> Result<Self, Error> {
        let connection = self.connection();
        let _ = current_seat(&client.store, connection)?;
        let worker = self
            .worker
            .as_ref()
            .ok_or_else(|| Error::Voice("voice worker is stopped".to_owned()))?;
        let config = AudioConfig {
            start_muted: true,
            start_deafened: self.self_deafened(),
            ..worker.shared.config.lock().clone()
        };
        self.release_ptt();
        // SetVoiceState targets only this connection's existing seat. A
        // JoinVoice here could undo another move or reclaim a lost seat.
        // Supersede outstanding unmute requests before stopping this worker.
        let muted = self.request_self_state(Some(true), Some(config.start_deafened));
        let cues = self.worker.as_ref().map(|worker| {
            let mask = worker.shared.cue_mask.load(Ordering::Relaxed);
            (mask, worker.shared.sounds.lock().clone())
        });
        self.stop().await;
        muted.await?;
        let session = Self::attach(
            client,
            channel,
            config,
            client.subscribe(),
            Some(connection),
        )
        .await?;
        if let (Some((mask, sounds)), Some(worker)) = (cues, &session.worker) {
            worker.shared.cue_mask.store(mask, Ordering::Relaxed);
            *worker.shared.sounds.lock() = sounds;
        }
        Ok(session)
    }

    /// Reconcile the call with its seat; hosts call this at UI cadence and
    /// act on the answer. Reads only the call's own state and never waits.
    ///
    /// While the connection retries, this releases push-to-talk. A host
    /// that combines several PTT inputs resets them as well.
    pub fn reconcile(&self) -> Membership {
        self.with_membership(|membership, _| membership)
    }

    /// Project a seat and its revision under the same state read lock.
    /// The callback must not re-enter the store or block.
    pub fn with_membership<T>(&self, project: impl FnOnce(Membership, &crate::State) -> T) -> T {
        let state = self.store.read();
        // A stopped client cannot report its state any more.
        if self.commands.is_closed() {
            return project(Membership::Ended, &state);
        }
        let membership = membership::membership(&state, &mut self.connection.lock(), self.channel);
        if membership == Membership::Retrying {
            self.release_ptt();
        }
        project(membership, &state)
    }

    /// The connection holding the call's seat, as of the last
    /// [`Self::reconcile`].
    pub fn connection(&self) -> Id {
        *self.connection.lock()
    }

    /// Current joined channel.
    pub const fn channel(&self) -> Id {
        self.channel
    }

    /// Open or release the external push-to-talk gate.
    pub fn set_ptt(&self, pressed: bool) {
        if let Some(worker) = &self.worker {
            worker.set_ptt(pressed);
        }
    }

    /// Close PTT immediately, ignoring its release tail (permission loss/suspension).
    pub fn release_ptt(&self) {
        if let Some(worker) = &self.worker {
            worker.release_ptt();
        }
    }

    /// Switch between portable devices and Apple's VoiceProcessingIO backend
    /// without leaving the voice channel.
    pub async fn set_device_backend(&self, backend: DeviceBackend) -> Result<(), Error> {
        let worker = self
            .worker
            .as_ref()
            .ok_or_else(|| Error::Voice("voice worker is stopped".to_owned()))?;
        let (reply, response) = oneshot::channel();
        worker
            .updates
            .try_send(Update::DeviceBackend { backend, reply })
            .map_err(|_| Error::Voice("voice worker update queue is unavailable".to_owned()))?;
        response
            .await
            .map_err(|_| Error::Voice("voice worker stopped while switching devices".to_owned()))?
            .map_err(Error::Voice)
    }

    /// Apply audio preferences on the worker without changing channel membership.
    /// A device-open failure restores the previous device configuration.
    pub async fn configure(&self, config: AudioConfig) -> Result<(), Error> {
        let worker = self
            .worker
            .as_ref()
            .ok_or_else(|| Error::Voice("voice worker stopped".into()))?;
        let (reply, response) = oneshot::channel();
        worker
            .updates
            .try_send(Update::Configure { config, reply })
            .map_err(|_| Error::Voice("audio update queue unavailable".into()))?;
        response
            .await
            .map_err(|_| Error::Voice("audio worker stopped".into()))?
            .map_err(Error::Voice)
    }

    /// Raw input and the voice detector's processed level in dBFS, when available.
    pub fn input_levels(&self) -> (f32, Option<f32>) {
        self.worker.as_ref().map_or((-96.0, None), |worker| {
            let stats = worker.shared.stats.read();
            (stats.input_dbfs, stats.activation_dbfs)
        })
    }

    /// Whether self-mute currently holds the local microphone gate closed.
    pub fn self_muted(&self) -> bool {
        self.worker
            .as_ref()
            .is_some_and(|worker| worker.shared.muted.load(Ordering::Relaxed))
    }

    /// Whether self-deafen currently silences playback and holds the gate closed.
    pub fn self_deafened(&self) -> bool {
        self.worker
            .as_ref()
            .is_some_and(|worker| worker.shared.deaf.load(Ordering::Relaxed))
    }

    /// Close the microphone before leaving. The departure has its own sound.
    pub fn mute_for_leave(&self) {
        if let Some(worker) = &self.worker {
            worker.shared.muted.store(true, Ordering::Relaxed);
        }
        drop(self.set_self_mute(true));
    }

    /// Mute or unmute the microphone and tell the server.
    ///
    /// Muting fails closed: the local gate closes before this returns the
    /// future, whatever the connection is doing, and stays closed if the
    /// server cannot be told. The server is corrected after a reconnect.
    /// Unmuting opens the gate only after the server accepted it. A later
    /// mute or deafen request supersedes a pending one.
    pub fn set_self_mute(
        &self,
        muted: bool,
    ) -> impl Future<Output = Result<(), Error>> + Send + 'static {
        self.request_self_state(Some(muted), None)
    }

    /// Deafen or undeafen and tell the server. Deafening also gates send.
    ///
    /// Like [`Self::set_self_mute`], deafening applies locally first and
    /// undeafening waits for the server.
    pub fn set_self_deaf(
        &self,
        deaf: bool,
    ) -> impl Future<Output = Result<(), Error>> + Send + 'static {
        self.request_self_state(None, Some(deaf))
    }

    fn request_self_state(
        &self,
        muted: Option<bool>,
        deaf: Option<bool>,
    ) -> impl Future<Output = Result<(), Error>> + Send + 'static {
        let shared = self
            .worker
            .as_ref()
            .map(|worker| Arc::clone(&worker.shared));
        let updates = self.worker.as_ref().map(|worker| worker.updates.clone());
        let requested = Arc::clone(&self.requested);
        // Closing, recording the request and queueing it happen together, so
        // concurrent requests reach the server in the order they were made.
        let (revision, sent) = {
            let mut current = requested.lock();
            current.muted = muted.unwrap_or(current.muted);
            current.deaf = deaf.unwrap_or(current.deaf);
            current.revision = current.revision.wrapping_add(1);
            if let (Some(shared), Some(updates)) = (&shared, &updates) {
                close_gate(shared, updates, muted == Some(true), deaf == Some(true));
            }
            (current.revision, self.send_voice_state(*current))
        };
        async move {
            let result = match sent {
                Ok(response) => match response.await {
                    Ok(reply) => reply.map(|_| ()),
                    Err(_) => Err(Error::Disconnected),
                },
                Err(error) => Err(error),
            };
            let mut current = requested.lock();
            if current.revision != revision {
                return result;
            }
            if let (Some(shared), Some(updates)) = (&shared, &updates) {
                if result.is_ok() {
                    open_gate(shared, updates, *current);
                } else {
                    // Only the effective state may be pushed on reconnect.
                    current.muted = shared.muted.load(Ordering::Relaxed);
                    current.deaf = shared.deaf.load(Ordering::Relaxed);
                }
            }
            result
        }
    }

    fn send_voice_state(&self, state: SelfState) -> Result<AckReceiver, Error> {
        send_command(
            &self.store,
            &self.commands,
            v1::client_envelope::Msg::SetVoiceState(state.message()),
        )
    }

    /// Apply device preferences, the voice server’s mute and the sounds to use.
    pub fn set_sounds(&self, prefs: &crate::notifications::Preferences, sounds: SoundPack) {
        if let Some(worker) = &self.worker {
            *worker.shared.sounds.lock() = sounds;
            worker
                .shared
                .cue_mask
                .store(cue::mask(prefs, self.server.as_str()), Ordering::Relaxed);
        }
    }

    /// Preview on the existing playback stream without changing any switches.
    pub fn preview_sound(&self, clip: Clip) -> bool {
        self.worker.as_ref().is_some_and(|worker| {
            worker.shared.cue_mask.load(Ordering::Relaxed) & cue::PREVIEW != 0
                && worker.updates.try_send(Update::Preview(clip)).is_ok()
        })
    }

    pub fn stop_preview(&self) {
        if let Some(worker) = &self.worker {
            let _ = worker.updates.try_send(Update::StopPreview);
        }
    }

    /// Play a voice cue or a message alert authorized by its own server policy.
    pub fn play_cue(&self, cue: Cue) {
        if let Some(worker) = &self.worker {
            let _ = worker.updates.try_send(Update::Cue(cue));
        }
    }

    /// Latest 500 ms diagnostics snapshot.
    pub fn stats(&self) -> VoiceStats {
        self.stats.read().clone()
    }

    /// Hardware rates of the open microphone and output streams; `None` for
    /// one that is not open. Apple's voice processing reports neither.
    pub fn device_rates(&self) -> (Option<u32>, Option<u32>) {
        self.worker.as_ref().map_or((None, None), |worker| {
            let stats = worker.shared.stats.read();
            (stats.input_rate, stats.output_rate)
        })
    }

    /// Extended diagnostics without account identifiers. Reads the same worker
    /// snapshot as CLI voice statistics; CPU values are processing time per frame.
    pub fn diagnostics(&self) -> Option<serde_json::Value> {
        let worker = self.worker.as_ref()?;
        let stats = worker.shared.stats.read().clone();
        let stages: Vec<_> = stats
            .processing_monitor
            .as_ref()
            .map(|m| {
                m.stages().map(|s| serde_json::json!({
            "stage": format!("{:?}", s.stage), "backend":format!("{:?}", s.backend),
            "frames":s.cpu.frames,"lastMs":s.cpu.last.as_secs_f64()*1000.0,
            "meanMs":s.cpu.mean.as_secs_f64()*1000.0,"maxMs":s.cpu.max.as_secs_f64()*1000.0
        })).collect()
            })
            .unwrap_or_default();
        let mut speakers: Vec<_> = stats
            .graph
            .tracks
            .iter()
            .map(|(track, s)| {
                serde_json::json!({
                    "track":track,"jitterDelayMs":s.delay.as_secs_f64()*1000.0,
                    "lost":s.stats.jitter.lost,"late":s.stats.jitter.late,"plc":s.stats.plc,
                    "caughtUp":s.stats.jitter.caught_up
                })
            })
            .collect();
        speakers.sort_by_key(|s| s["track"].as_u64());
        let encoder = channel_profile(&self.store, self.channel)
            .ok()
            .map(|(profile, _)| profile.encoder_params());
        let talk_mode = match stats.gate {
            TalkGate::VoiceActivation(_) => "Voice activation",
            TalkGate::PushToTalk => "Push-to-talk",
            TalkGate::OpenMic => "Open microphone",
        };
        let (echo, suppression, gain) = match stats.device_backend {
            DeviceBackend::Portable => (
                stats.processing.echo_cancellation,
                stats
                    .processing
                    .noise_suppression
                    .backend()
                    .map_or_else(|| "Off".to_owned(), |backend| backend.to_string()),
                stats.processing.gain_control,
            ),
            DeviceBackend::AppleVoiceProcessing {
                bypass,
                automatic_gain_control,
            } => (
                !bypass,
                if bypass {
                    "Off"
                } else {
                    "Apple voice processing"
                }
                .to_owned(),
                !bypass && automatic_gain_control,
            ),
        };
        Some(
            serde_json::json!({"speakers":speakers,"processingStages":stages,
                "codec":"Opus","frameMs":encoder.map(|params|params.frame_size.as_millis()),
                "inputDbfs":stats.input_dbfs,"talkMode":talk_mode,"transmitting":stats.graph.talking,
                "muted":self.self_muted(),"deafened":self.self_deafened(),
                "echoCancellation":echo,"noiseSuppression":suppression,"gainControl":gain,
                "inputRateHz":stats.input_rate,"outputRateHz":stats.output_rate,"backend":stats.backend,
                "playback":{"queueMs":stats.playback.queue.as_secs_f64()*1000.0,
                    "overflow":stats.playback.overflow,"trimmed":stats.playback.trimmed,
                    "padded":stats.playback.padded,"forced":stats.playback.forced},
                "workerRealtime":stats.realtime,
                "workerRealtimeError":stats.realtime_error.as_ref().map(|_|"OS denied real-time priority"),
                "encoderFec":encoder.map(|params|params.inband_fec)
            }),
        )
    }

    /// Lightweight speaking state from the audio worker, independently of the
    /// 500 ms diagnostics interval. Hosts may sample this at UI cadence.
    pub fn speaking_users(&self) -> Vec<Id> {
        let Some(worker) = &self.worker else {
            return Vec::new();
        };
        let stats = worker.shared.stats.read();
        let mut users: BTreeSet<Id> = stats
            .graph
            .tracks
            .values()
            .filter(|track| track.speaking)
            .filter_map(|track| track.user)
            .collect();
        if stats.graph.talking
            && let Some(user) = self.store.read().own_user.as_ref()
            && let Ok(user) = id(&user.id)
        {
            users.insert(user);
        }
        users.into_iter().collect()
    }

    /// How long this member and everyone they heard have talked since this
    /// session started. Unlike [`Self::speaking_users`], a silent open
    /// microphone or a held talk key does not count.
    pub fn speech(&self) -> SpeechTotals {
        self.worker
            .as_ref()
            .map(|worker| worker.shared.stats.read().graph.speech.clone())
            .unwrap_or_default()
    }

    /// Stop capture and playback without telling the server; see
    /// [`Client::defer_voice_leave`]. Waits for the devices to be released
    /// when no one else holds the session.
    pub async fn stop(self: Arc<Self>) {
        match Arc::try_unwrap(self) {
            Ok(mut session) => session.shutdown().await,
            Err(shared) => {
                // A host may still hold a snapshot of the session. It must
                // not replay its flags on a later reconnect.
                for task in &shared.tasks {
                    task.abort();
                }
                if let Some(worker) = &shared.worker {
                    worker.stop();
                }
            }
        }
    }

    /// Leave voice and wait for every worker to release its stream/thread.
    pub async fn leave(mut self) -> Result<(), Error> {
        let result = self
            .command(v1::client_envelope::Msg::LeaveVoice(v1::LeaveVoice {}))
            .await;
        self.shutdown().await;
        result.map(|_| ())
    }

    async fn command(&self, message: v1::client_envelope::Msg) -> Result<v1::Ack, Error> {
        send_command(&self.store, &self.commands, message)?
            .await
            .map_err(|_| Error::Disconnected)?
    }

    async fn shutdown(&mut self) {
        for task in self.tasks.drain(..) {
            task.abort();
        }
        if let Some(worker) = self.worker.take() {
            worker.shutdown().await;
        }
    }
}

impl Drop for VoiceSession {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
        self.worker.take();
    }
}

/// Releases the seat when it is dropped, unless [`Self::keep`] came first: the
/// caller may cancel at any point while the server or a device answers.
struct Seat<'a>(Option<&'a Client>);

impl Seat<'_> {
    fn keep(mut self) {
        self.0 = None;
    }
}

impl Drop for Seat<'_> {
    fn drop(&mut self) {
        if let Some(client) = self.0 {
            client.defer_voice_leave();
        }
    }
}

/// Give up this connection's seat after its audio failed. If the server cannot
/// be told now, the connection worker releases the seat when it can, and does
/// not rejoin after a reconnect.
async fn release_seat(client: &Client) {
    if client.leave_voice(v1::LeaveVoice {}).await.is_err() {
        client.defer_voice_leave();
    }
}

/// Queue a voice command for the current connection without awaiting it.
fn send_command(
    store: &StateStore,
    commands: &tokio::sync::mpsc::Sender<Command>,
    message: v1::client_envelope::Msg,
) -> Result<AckReceiver, Error> {
    let generation = {
        let state = store.read();
        if state.connection != ConnectionState::Connected {
            return Err(Error::Disconnected);
        }
        state.generation
    };
    let (reply, response) = oneshot::channel();
    commands
        .try_send(Command {
            message,
            generation,
            replayable: false,
            leaves: None,
            reply,
        })
        .map_err(|_| Error::Disconnected)?;
    Ok(response)
}

/// Apply the closing half of a request immediately.
fn close_gate(
    shared: &Shared,
    updates: &std::sync::mpsc::SyncSender<Update>,
    mute: bool,
    deaf: bool,
) {
    if mute && !shared.muted.swap(true, Ordering::Relaxed) {
        let _ = updates.try_send(Update::Cue(Cue::Mute));
    }
    if deaf && !shared.deaf.swap(true, Ordering::Relaxed) {
        let _ = updates.try_send(Update::Cue(Cue::Deafen));
    }
    if mute || deaf {
        shared.cancel_ptt_tail();
    }
}

/// Make the gate match a request the server accepted.
fn open_gate(shared: &Shared, updates: &std::sync::mpsc::SyncSender<Update>, state: SelfState) {
    let unmuted = shared.muted.swap(state.muted, Ordering::Relaxed) && !state.muted;
    let undeafened = shared.deaf.swap(state.deaf, Ordering::Relaxed) && !state.deaf;
    if unmuted || undeafened {
        let _ = updates.try_send(Update::Cue(Cue::Unmute));
    }
}

fn may_speak(state: &crate::State, channel: Id) -> bool {
    state.connection == ConnectionState::Connected
        && state
            .own_conn
            .and_then(|conn| state.voice_states.get(&conn))
            .is_some_and(|seat| {
                !seat.server_mute && seat.channel_id.as_deref() == Some(&channel.as_bytes())
            })
        && state
            .permissions(channel)
            .is_some_and(|p| p.contains(Permissions::VIEW_CHANNEL | Permissions::SPEAK))
}

/// Keep permission checks off the audio thread and independent of the
/// per-user volume reads in the track task. The relay also enforces rights.
fn watch_speaking_rights(client: &Client, channel: Id, shared: Arc<Shared>) -> JoinHandle<()> {
    let mut events = client.subscribe();
    let store = client.store.clone();
    shared.set_speaking_allowed(may_speak(&store.read(), channel));
    let mut generation = store.read().views.cursor().generation;
    tokio::spawn(async move {
        loop {
            match events.recv().await {
                Ok(
                    ClientEvent::VoiceChanged
                    | ClientEvent::ChannelsChanged
                    | ClientEvent::Connection(_)
                    | ClientEvent::Resynced,
                )
                | Err(broadcast::error::RecvError::Lagged(_)) => {
                    let state = store.read();
                    shared.set_speaking_allowed(may_speak(&state, channel));
                    let current = state.views.cursor().generation;
                    if state.connection != ConnectionState::Connected || generation != current {
                        shared.playback.clear_previews();
                        generation = current;
                    }
                }
                Ok(_) => {}
                Err(broadcast::error::RecvError::Closed) => {
                    shared.set_speaking_allowed(false);
                    break;
                }
            }
        }
    })
}

/// A mute made while the server was unreachable only took effect locally.
/// After every reconnect, send the requested state so the server matches.
fn reconcile_after_reconnect(client: &Client, requested: Arc<Mutex<SelfState>>) -> JoinHandle<()> {
    let mut events = client.subscribe();
    let store = client.store.clone();
    let commands = client.commands.clone();
    tokio::spawn(async move {
        loop {
            // A lagged receiver may have missed a reconnect; resending is harmless.
            match events.recv().await {
                Ok(ClientEvent::Connection(ConnectionState::Connected))
                | Err(broadcast::error::RecvError::Lagged(_)) => {}
                Ok(_) => continue,
                Err(broadcast::error::RecvError::Closed) => break,
            }
            let sent = {
                let current = requested.lock();
                send_command(
                    &store,
                    &commands,
                    v1::client_envelope::Msg::SetVoiceState(current.message()),
                )
            };
            if let Ok(response) = sent {
                let _ = response.await;
            }
        }
    })
}

fn current_seat(store: &StateStore, connection: Id) -> Result<Id, Error> {
    let state = store.read();
    if state.connection != ConnectionState::Connected
        || state.own_conn.is_some_and(|own| own != connection)
    {
        return Err(Error::Disconnected);
    }
    let channel = state
        .voice_states
        .get(&connection)
        .and_then(|seat| seat.channel_id.as_ref())
        .ok_or_else(|| Error::Voice("voice seat is gone".into()))?;
    id(channel)
}

fn channel_profile(store: &StateStore, channel: Id) -> Result<(VoiceProfile, u32), Error> {
    let state = store.read();
    let channel = state
        .channels
        .get(&channel)
        .ok_or(Error::Protocol("unknown voice channel"))?;
    if channel.kind != v1::ChannelKind::Voice as i32 {
        return Err(Error::Protocol("channel is not voice"));
    }
    let settings = channel.voice.as_ref();
    let profile = match settings
        .and_then(|settings| v1::VoiceProfile::try_from(settings.profile).ok())
        .unwrap_or(v1::VoiceProfile::Voice)
    {
        v1::VoiceProfile::Music => VoiceProfile::Music,
        v1::VoiceProfile::LowLatency => VoiceProfile::LowLatency,
        v1::VoiceProfile::Unspecified | v1::VoiceProfile::Voice => VoiceProfile::Voice,
    };
    let params = profile.encoder_params();
    let bitrate = settings
        .and_then(|settings| settings.bitrate)
        .unwrap_or(params.default_bitrate_bps);
    if !params.contains_bitrate(bitrate) {
        return Err(Error::Voice(
            "channel bitrate is outside its profile range".to_owned(),
        ));
    }
    Ok((profile, bitrate))
}

struct Tracks {
    own: u32,
    /// The connection publishing `own`, once the seat has a track.
    own_conn: Option<Id>,
    remote: Vec<TrackSpec>,
}

async fn load_tracks(
    store: &StateStore,
    storage: Arc<dyn Storage>,
    server: ss_net::pins::ServerId,
    channel: Id,
) -> Result<Tracks, Error> {
    let (own, tracks) = {
        let state = store.read();
        let own_user = state
            .own_user
            .as_ref()
            .map(|user| id(&user.id))
            .transpose()?
            .ok_or(Error::Protocol("missing own user"))?;
        let mut tracks = Vec::new();
        for track in state.tracks.values() {
            if track.kind != v1::TrackKind::Audio as i32 || id(&track.channel_id)? != channel {
                continue;
            }
            tracks.push((track.track_id, id(&track.user_id)?, id(&track.conn_id)?));
        }
        // The account may be signed in on other devices too; only this
        // connection's track is ours. Older servers do not name our
        // connection, so fall back to the newest track of our user.
        let own = match state.own_conn {
            Some(own_conn) => tracks.iter().find(|(_, _, conn)| *conn == own_conn),
            None => tracks
                .iter()
                .filter(|(_, user, _)| *user == own_user)
                .max_by_key(|(track, _, _)| *track),
        }
        .map(|(track, _, conn)| (*track, *conn));
        (own, tracks)
    };
    let (own, own_conn) = own.map_or((0, None), |(track, conn)| (track, Some(conn)));
    let users: BTreeSet<_> = tracks
        .iter()
        .filter(|(track, _, _)| *track != own)
        .map(|(_, user, _)| *user)
        .collect();
    let settings = tokio::task::spawn_blocking(move || {
        let mut settings = BTreeMap::new();
        for user in users {
            settings.insert(user, storage.playback(&server, user)?);
        }
        Ok::<_, Error>(settings)
    })
    .await
    .map_err(|error| Error::Storage(error.to_string()))??;
    let remote = tracks
        .into_iter()
        .filter(|(track, _, _)| *track != own)
        .map(|(track, user, conn)| {
            let (gain, muted) = settings.get(&user).copied().unwrap_or((1.0, false));
            TrackSpec {
                id: track,
                user,
                conn,
                gain,
                muted,
            }
        })
        .collect();
    Ok(Tracks {
        own,
        own_conn,
        remote,
    })
}

/// Keep the worker's track list equal to the store's until either side stops.
///
/// Every attempt reads the current state, so one reload covers all the events
/// queued before it, and a retry delivers the newest list. The audio worker
/// is never waited for: a full queue is tried again after a pause.
async fn forward_tracks(
    store: StateStore,
    storage: Arc<dyn Storage>,
    server: ss_net::pins::ServerId,
    channel: Id,
    updates: std::sync::mpsc::SyncSender<Update>,
    mut events: broadcast::Receiver<ClientEvent>,
) {
    loop {
        match events.recv().await {
            Ok(ClientEvent::VoiceChanged | ClientEvent::Resynced)
            | Err(broadcast::error::RecvError::Lagged(_)) => {}
            Ok(_) => continue,
            Err(broadcast::error::RecvError::Closed) => return,
        }
        let mut pause = TRACK_RETRY_FIRST;
        loop {
            // Before the read, so a change during it still wakes this task.
            events = events.resubscribe();
            match load_tracks(&store, storage.clone(), server.clone(), channel).await {
                Ok(tracks) => match updates.try_send(Update::Tracks {
                    own: tracks.own,
                    remote: tracks.remote,
                }) {
                    Ok(()) => break,
                    Err(std::sync::mpsc::TrySendError::Full(_)) => {
                        tracing::debug!("voice worker queue is full; retrying the track list");
                    }
                    Err(std::sync::mpsc::TrySendError::Disconnected(_)) => return,
                },
                // Once per change. A lasting failure must not fill the log.
                Err(error) if pause == TRACK_RETRY_FIRST => {
                    tracing::warn!(%error, "could not load voice tracks; retrying");
                }
                Err(_) => {}
            }
            tokio::time::sleep(pause).await;
            pause = (pause * 2).min(TRACK_RETRY_MAX);
        }
    }
}

fn spawn_tasks(
    client: &Client,
    worker: &WorkerHandle,
    published: Arc<RwLock<VoiceStats>>,
    profile: VoiceProfile,
    bitrate: u32,
) -> Vec<JoinHandle<()>> {
    let mut incoming = client.media.subscribe();
    let incoming_tx = worker.incoming.clone();
    let media_task = tokio::spawn(async move {
        loop {
            match incoming.recv().await {
                Ok(packet) => {
                    let _ = incoming_tx.try_send(packet);
                }
                Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });

    let shared = Arc::clone(&worker.shared);
    let updates = worker.updates.clone();
    let media = client.media.clone();
    let event_tx = client.events.clone();
    let stats_task = tokio::spawn(async move {
        let params = profile.encoder_params();
        let mut rule = BitrateRule::new(params.min_bitrate_bps, bitrate);
        let mut tick = tokio::time::interval(bitrate::CHECK_EVERY);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tick.tick().await;
            let worker_stats = shared.stats.read().clone();
            let transport = media.stats();
            let link = media.quic().as_ref().map(link_counters);
            if let Some(bitrate) = adapt_bitrate(&mut rule, link, &updates) {
                tracing::debug!(
                    bitrate,
                    lost_packets = transport.lost_packets,
                    "voice bitrate changed"
                );
            }
            let snapshot = public_stats(&worker_stats, transport);
            *published.write() = snapshot.clone();
            let _ = event_tx.send(ClientEvent::VoiceStats(snapshot));
        }
    });
    vec![media_task, stats_task]
}

/// Both totals from one snapshot. They count packets of every kind for the
/// whole life of the connection, also across a path change. MTU probes are in
/// Quinn's sent total but never in its lost total, so they are left out.
fn link_counters(quic: &quinn::Connection) -> LinkCounters {
    let path = quic.stats().path;
    LinkCounters {
        connection: quic.stable_id(),
        sent: path.sent_packets.saturating_sub(path.sent_plpmtud_probes),
        lost: path.lost_packets,
    }
}

/// Check the link and pass a change to the worker. Returns the new bitrate
/// once the worker's queue took it. A full queue leaves the rule as it was,
/// so the next check decides again.
fn adapt_bitrate(
    rule: &mut BitrateRule,
    link: Option<LinkCounters>,
    updates: &std::sync::mpsc::SyncSender<Update>,
) -> Option<u32> {
    let bitrate = rule.check(link)?;
    updates.try_send(Update::Bitrate(bitrate)).ok()?;
    rule.accepted(bitrate);
    Some(bitrate)
}

fn public_stats(stats: &worker::WorkerStats, transport: TransportStats) -> VoiceStats {
    let mut speakers: Vec<_> = stats
        .graph
        .tracks
        .iter()
        .filter_map(|(&track, snapshot)| {
            Some(SpeakerStats {
                track,
                user: snapshot.user?,
                jitter_delay: snapshot.delay,
                lost: snapshot.stats.jitter.lost,
                plc: snapshot.stats.plc,
                speaking: snapshot.speaking,
            })
        })
        .collect();
    speakers.sort_by_key(|speaker| speaker.track);
    VoiceStats {
        speakers,
        encoder_bitrate: stats.graph.bitrate,
        sent_packets: stats.graph.sent_packets,
        rtt: transport.rtt,
        underruns: stats.underruns,
        overruns: stats.overruns,
        processing_latency: stats.processing_latency,
        processing_over_budget: stats.processing_over_budget,
        output_rms: stats.graph.output_rms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::MemoryStorage;

    fn wire(id: Id) -> bytes::Bytes {
        id_to_bytes(id)
    }

    #[test]
    fn speaking_requires_our_live_seat_and_effective_channel_permissions() {
        let (conn, channel) = (Id::generate(), Id::generate());
        let mut state = crate::State {
            connection: ConnectionState::Connected,
            own_conn: Some(conn),
            ..Default::default()
        };
        let grants = Permissions::VIEW_CHANNEL | Permissions::SPEAK;
        state.channels.insert(
            channel,
            v1::Channel {
                effective_permissions: Some(grants.bits()),
                ..Default::default()
            },
        );
        assert!(!may_speak(&state, channel));
        state.voice_states.insert(
            conn,
            v1::VoiceState {
                channel_id: Some(wire(channel)),
                ..Default::default()
            },
        );
        assert!(may_speak(&state, channel));
        state.voice_states.get_mut(&conn).unwrap().server_mute = true;
        assert!(!may_speak(&state, channel));
        state.voice_states.get_mut(&conn).unwrap().server_mute = false;
        state
            .channels
            .get_mut(&channel)
            .unwrap()
            .effective_permissions = Some(Permissions::VIEW_CHANNEL.bits());
        assert!(!may_speak(&state, channel));
    }

    /// The account is in the channel from another device too. That device's
    /// track id is higher, but only this connection's track is ours.
    #[tokio::test]
    async fn own_track_is_this_connections_not_the_accounts_newest() {
        let (user, other, channel) = (Id::generate(), Id::generate(), Id::generate());
        let (ours, theirs) = (Id::generate(), Id::generate());
        let track = |track_id, user, conn| v1::Track {
            track_id,
            user_id: wire(user),
            conn_id: wire(conn),
            kind: v1::TrackKind::Audio.into(),
            channel_id: wire(channel),
            ..Default::default()
        };
        let store = StateStore::default();
        store
            .welcome(&v1::Welcome {
                user: Some(v1::User {
                    id: wire(user),
                    ..Default::default()
                }),
                conn_id: wire(ours),
                snapshot: Some(v1::Snapshot {
                    tracks: vec![
                        track(5, user, ours),
                        track(6, other, Id::generate()),
                        track(7, user, theirs),
                    ],
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap();
        let server = ss_net::pins::ServerId::new("example.test", 443).unwrap();
        let tracks = load_tracks(&store, Arc::new(MemoryStorage::default()), server, channel)
            .await
            .unwrap();
        assert_eq!(tracks.own, 5);
        assert_eq!(tracks.own_conn, Some(ours));
        let mut remote: Vec<_> = tracks.remote.iter().map(|spec| spec.id).collect();
        remote.sort_unstable();
        assert_eq!(remote, [6, 7], "the other device is heard like anyone else");
    }

    /// Storage whose saved playback settings can be made unreadable.
    #[derive(Default)]
    struct FlakyStorage {
        failures: std::sync::atomic::AtomicUsize,
        reads: std::sync::atomic::AtomicUsize,
    }

    impl Storage for FlakyStorage {
        fn session(&self, _: &ss_net::pins::ServerId) -> Result<Option<String>, Error> {
            Ok(None)
        }
        fn save_session(&self, _: &ss_net::pins::ServerId, _: &str) -> Result<(), Error> {
            Ok(())
        }
        fn last_server(&self) -> Result<Option<crate::ServerAddr>, Error> {
            Ok(None)
        }
        fn save_last_server(&self, _: &crate::ServerAddr) -> Result<(), Error> {
            Ok(())
        }
        fn user_volume(&self, _: &ss_net::pins::ServerId, _: Id) -> Result<Option<f32>, Error> {
            self.reads.fetch_add(1, Ordering::SeqCst);
            let failed = self
                .failures
                .try_update(Ordering::SeqCst, Ordering::SeqCst, |left| {
                    left.checked_sub(1)
                });
            if failed.is_ok() {
                return Err(Error::Storage("settings are busy".into()));
            }
            Ok(None)
        }
    }

    /// The track task alone, against a store and a stand-in for the worker.
    struct TrackFeed {
        store: StateStore,
        storage: Arc<FlakyStorage>,
        channel: Id,
        events: broadcast::Sender<ClientEvent>,
        updates: std::sync::mpsc::SyncSender<Update>,
        worker: std::sync::mpsc::Receiver<Update>,
        task: JoinHandle<()>,
    }

    impl TrackFeed {
        /// The event queue holds `events` entries and the worker's one.
        fn new(events: usize) -> Self {
            let store = StateStore::default();
            store
                .welcome(&v1::Welcome {
                    user: Some(v1::User {
                        id: wire(Id::generate()),
                        ..Default::default()
                    }),
                    conn_id: wire(Id::generate()),
                    snapshot: Some(v1::Snapshot::default()),
                    ..Default::default()
                })
                .unwrap();
            let storage = Arc::new(FlakyStorage::default());
            let channel = Id::generate();
            let (events, receiver) = broadcast::channel(events);
            let (updates, worker) = std::sync::mpsc::sync_channel(1);
            let task = tokio::spawn(forward_tracks(
                store.clone(),
                storage.clone(),
                ss_net::pins::ServerId::new("example.test", 443).unwrap(),
                channel,
                updates.clone(),
                receiver,
            ));
            Self {
                store,
                storage,
                channel,
                events,
                updates,
                worker,
                task,
            }
        }

        /// Another member joins, as the connection worker reports it.
        fn join(&self, track_id: u32) {
            let event = self
                .store
                .apply(v1::server_envelope::Msg::TrackAdded(v1::TrackAdded {
                    track_id,
                    media_id: track_id,
                    user_id: wire(Id::generate()),
                    conn_id: wire(Id::generate()),
                    kind: v1::TrackKind::Audio.into(),
                    channel_id: wire(self.channel),
                    ..Default::default()
                }))
                .unwrap();
            let _ = self.events.send(event);
        }

        /// The next track list the worker gets, by track id.
        async fn next(&self) -> Vec<u32> {
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    match self.worker.try_recv() {
                        Ok(Update::Tracks { remote, .. }) => {
                            let mut ids: Vec<_> = remote.iter().map(|track| track.id).collect();
                            ids.sort_unstable();
                            return ids;
                        }
                        Ok(_) => {}
                        Err(_) => tokio::time::sleep(Duration::from_millis(5)).await,
                    }
                }
            })
            .await
            .expect("the worker never got the track list")
        }
    }

    impl Drop for TrackFeed {
        fn drop(&mut self) {
            self.task.abort();
        }
    }

    #[tokio::test]
    async fn a_lagged_track_task_reloads_once_and_hears_the_next_member() {
        let feed = TrackFeed::new(4);
        // Nothing yields here, so the task wakes to an overrun queue.
        feed.join(1);
        for _ in 0..20 {
            let _ = feed.events.send(ClientEvent::VoiceChanged);
        }
        assert_eq!(feed.next().await, [1]);
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(feed.worker.try_recv().is_err());
        assert_eq!(
            feed.storage.reads.load(Ordering::SeqCst),
            1,
            "queued events must share one storage read"
        );
        feed.join(2);
        assert_eq!(feed.next().await, [1, 2]);
    }

    #[tokio::test]
    async fn a_failed_track_read_is_retried_without_another_event() {
        let feed = TrackFeed::new(16);
        feed.storage.failures.store(2, Ordering::SeqCst);
        feed.join(1);
        assert_eq!(feed.next().await, [1]);
    }

    /// The list that arrives once there is room is the newest one.
    #[tokio::test]
    async fn a_full_worker_queue_gets_the_newest_tracks_later() {
        let feed = TrackFeed::new(16);
        feed.updates.try_send(Update::Bitrate(1)).unwrap();
        feed.join(1);
        tokio::time::sleep(Duration::from_millis(50)).await;
        feed.join(2);
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(matches!(feed.worker.try_recv(), Ok(Update::Bitrate(1))));
        assert_eq!(feed.next().await, [1, 2]);
    }

    /// A change the worker did not get is not taken as made.
    #[test]
    fn a_full_worker_queue_gets_the_same_bitrate_step_later() {
        let (updates, worker) = std::sync::mpsc::sync_channel(1);
        let mut rule = BitrateRule::new(48_000, 80_000);
        let mut link = LinkCounters {
            connection: 1,
            sent: 0,
            lost: 0,
        };
        let mut check = || {
            let changed = adapt_bitrate(&mut rule, Some(link), &updates);
            link.sent += 25;
            link.lost += 5;
            changed
        };
        updates.try_send(Update::Cue(Cue::Mute)).unwrap();
        for _ in 0..15 {
            assert_eq!(check(), None);
        }
        assert!(matches!(worker.try_recv(), Ok(Update::Cue(Cue::Mute))));
        assert_eq!(check(), Some(64_000));
        assert!(matches!(worker.try_recv(), Ok(Update::Bitrate(64_000))));
    }
}
