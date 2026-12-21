//! Voice-session orchestration for headless and desktop clients.

mod cue;
mod graph;
mod host;
mod membership;
mod worker;

pub use cue::Cue;
pub use membership::Membership;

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
    state::id,
    storage::Storage,
};

use self::{
    graph::TrackSpec,
    worker::{Shared, Update, WorkerHandle},
};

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
    /// A stream could not be reopened.
    Unavailable(String),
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
    pub async fn start(client: &Client, channel: Id, config: AudioConfig) -> Result<Self, Error> {
        // Validate the destination before changing membership.
        channel_profile(&client.store, channel)?;
        let events = client.subscribe();
        client
            .join_voice(v1::JoinVoice {
                channel_id: id_to_bytes(channel),
                self_mute: config.start_muted,
                self_deaf: config.start_deafened,
            })
            .await?;
        Self::attach(client, channel, config, events, None).await
    }

    /// Bind audio to a seat already granted by the server. Only an explicit
    /// join may wait for a new seat. A follow stays on the same connection.
    async fn attach(
        client: &Client,
        mut channel: Id,
        config: AudioConfig,
        mut events: broadcast::Receiver<ClientEvent>,
        following: Option<Id>,
    ) -> Result<Self, Error> {
        let deadline = tokio::time::Instant::now() + super::connection::DEADLINE;
        let (initial, connection) = loop {
            if let Some(conn) = following {
                channel = current_seat(&client.store, conn)?;
            }
            let tracks = load_tracks(
                &client.store,
                client.storage.clone(),
                client.address.id()?,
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
            tokio::time::timeout_at(deadline, events.recv())
                .await
                .map_err(|_| Error::Timeout)?
                .map_err(|_| Error::Disconnected)?;
        };
        let (profile, bitrate) = channel_profile(&client.store, channel)?;
        let requested = Arc::new(Mutex::new(SelfState {
            muted: config.start_muted,
            deaf: config.start_deafened,
            revision: 0,
        }));
        let worker = match worker::start(
            profile,
            bitrate,
            config,
            client.media.clone(),
            client.events.clone(),
        )
        .await
        {
            Ok(worker) => worker,
            Err(error) => {
                let _ = client.leave_voice(v1::LeaveVoice {}).await;
                return Err(Error::Voice(error));
            }
        };
        client.media.video.lock().bind_deafen(&worker.shared.deaf);
        let _ = worker.updates.try_send(Update::Tracks {
            own: initial.own,
            remote: initial.remote,
        });
        let stats = Arc::new(RwLock::new(VoiceStats::default()));
        let mut tasks = spawn_tasks(
            client,
            channel,
            &worker,
            Arc::clone(&stats),
            events,
            profile,
            bitrate,
        );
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
            server: client.address.id()?,
            worker: Some(worker),
            tasks,
            stats,
            requested,
            connection: Mutex::new(connection),
        })
    }

    /// Follow a moderator move reported by [`Self::reconcile`]. The reported
    /// `channel` can already be stale. Bind to the current seat, muted, with
    /// its profile and bitrate. Keep live deafen and the host's cue switches.
    ///
    /// Devices are released first when no one else holds the session.
    pub async fn follow(
        self: Arc<Self>,
        client: &Client,
        channel: Id,
        config: AudioConfig,
    ) -> Result<Self, Error> {
        if !self.commands.same_channel(&client.commands) {
            return Err(Error::Protocol("follow needs the call's own client"));
        }
        let connection = self.connection();
        let _ = current_seat(&client.store, connection)?;
        let config = AudioConfig {
            start_muted: true,
            start_deafened: self.self_deafened(),
            ..config
        };
        self.release_ptt();
        // SetVoiceState targets only this connection's existing seat. A
        // JoinVoice here could undo another move or reclaim a lost seat.
        // Supersede outstanding unmute requests before stopping this worker.
        let muted = self.request_self_state(Some(true), Some(config.start_deafened));
        let cues = self
            .worker
            .as_ref()
            .map(|worker| worker.shared.cue_mask.load(Ordering::Relaxed));
        match Arc::try_unwrap(self) {
            Ok(mut session) => session.shutdown().await,
            Err(shared) => {
                // A host may still hold a snapshot of the previous session.
                // It must not replay its flags on a later reconnect.
                for task in &shared.tasks {
                    task.abort();
                }
                if let Some(worker) = &shared.worker {
                    worker.stop();
                }
            }
        }
        muted.await?;
        let session = Self::attach(
            client,
            channel,
            config,
            client.subscribe(),
            Some(connection),
        )
        .await?;
        if let (Some(mask), Some(worker)) = (cues, &session.worker) {
            worker.shared.cue_mask.store(mask, Ordering::Relaxed);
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

    /// Capture energy before processing/gating, in dBFS. No PCM crosses the bridge.
    pub fn input_level(&self) -> f32 {
        self.worker
            .as_ref()
            .map_or(-96.0, |w| w.shared.stats.read().input_dbfs)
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

    /// Persist and apply a remote user's 0–200% volume.
    pub async fn set_user_volume(&self, user: Id, percent: u16) -> Result<(), Error> {
        if percent > 200 {
            return Err(Error::Voice(
                "user volume must be within 0..=200".to_owned(),
            ));
        }
        let gain = f32::from(percent) / 100.0;
        let storage = self.storage.clone();
        let server = self.server.clone();
        let muted = tokio::task::spawn_blocking(move || {
            storage.save_user_volume(&server, user, gain)?;
            storage.user_muted(&server, user)
        })
        .await
        .map_err(|error| Error::Storage(error.to_string()))??;
        self.store.local_playback_changed();
        if let Some(worker) = &self.worker {
            let _ = worker.updates.try_send(Update::User { user, gain, muted });
        }
        Ok(())
    }

    /// Persist and apply a local-only mute for a remote user.
    pub async fn set_user_muted(&self, user: Id, muted: bool) -> Result<(), Error> {
        let storage = self.storage.clone();
        let server = self.server.clone();
        let gain = tokio::task::spawn_blocking(move || {
            storage.save_user_muted(&server, user, muted)?;
            Ok::<_, Error>(storage.user_volume(&server, user)?.unwrap_or(1.0))
        })
        .await
        .map_err(|error| Error::Storage(error.to_string()))??;
        self.store.local_playback_changed();
        if let Some(worker) = &self.worker {
            let _ = worker.updates.try_send(Update::User { user, gain, muted });
        }
        Ok(())
    }

    /// Apply device preferences and the voice server’s mute in one worker update.
    pub fn set_sounds(&self, prefs: &crate::notifications::Preferences) {
        if let Some(worker) = &self.worker {
            worker
                .shared
                .cue_mask
                .store(cue::mask(prefs, self.server.as_str()), Ordering::Relaxed);
        }
    }

    /// Preview on the existing playback stream without changing any switches.
    pub fn preview_sound(&self, cue: Cue) -> bool {
        self.worker.as_ref().is_some_and(|worker| {
            worker.shared.cue_mask.load(Ordering::Relaxed) & cue::PREVIEW != 0
                && worker.updates.try_send(Update::Preview(cue)).is_ok()
        })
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
                    shared.set_speaking_allowed(may_speak(&store.read(), channel));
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
            settings.insert(
                user,
                (
                    storage
                        .user_volume(&server, user)?
                        .unwrap_or(1.0)
                        .clamp(0.0, 2.0),
                    storage.user_muted(&server, user)?,
                ),
            );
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

#[allow(clippy::too_many_arguments)]
fn spawn_tasks(
    client: &Client,
    channel: Id,
    worker: &WorkerHandle,
    published: Arc<RwLock<VoiceStats>>,
    mut events: broadcast::Receiver<ClientEvent>,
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

    let store = client.store.clone();
    let storage = client.storage.clone();
    let server = client.address.id().ok();
    let updates = worker.updates.clone();
    let track_task = tokio::spawn(async move {
        while let Ok(event) = events.recv().await {
            if !matches!(event, ClientEvent::VoiceChanged | ClientEvent::Resynced) {
                continue;
            }
            let Some(server) = server.clone() else { break };
            if let Ok(tracks) = load_tracks(&store, storage.clone(), server, channel).await {
                let _ = updates.try_send(Update::Tracks {
                    own: tracks.own,
                    remote: tracks.remote,
                });
            }
        }
    });

    let shared = Arc::clone(&worker.shared);
    let updates = worker.updates.clone();
    let media = client.media.clone();
    let event_tx = client.events.clone();
    let stats_task = tokio::spawn(async move {
        let params = profile.encoder_params();
        let mut current = bitrate;
        let mut previous_lost = 0;
        let mut previous_sent = 0;
        let mut bad_ticks = 0_u8;
        let mut clean_ticks = 0_u8;
        let mut tick = tokio::time::interval(Duration::from_millis(500));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tick.tick().await;
            let worker_stats = shared.stats.read().clone();
            let transport = media.stats();
            let delta_lost = transport.lost_packets.saturating_sub(previous_lost);
            let delta_sent = worker_stats
                .graph
                .sent_packets
                .saturating_sub(previous_sent);
            previous_lost = transport.lost_packets;
            previous_sent = worker_stats.graph.sent_packets;
            let high_loss =
                delta_sent > 0 && delta_lost.saturating_mul(100) > delta_sent.saturating_mul(8);
            if high_loss {
                bad_ticks = bad_ticks.saturating_add(1);
                clean_ticks = 0;
            } else if delta_lost == 0 {
                clean_ticks = clean_ticks.saturating_add(1);
                bad_ticks = 0;
            } else {
                bad_ticks = 0;
                clean_ticks = 0;
            }
            if bad_ticks >= 10 && current > params.min_bitrate_bps {
                current = (current.saturating_mul(4) / 5).max(params.min_bitrate_bps);
                let _ = updates.try_send(Update::Bitrate(current));
                bad_ticks = 0;
            } else if clean_ticks >= 60 && current < bitrate {
                current = bitrate;
                let _ = updates.try_send(Update::Bitrate(current));
                clean_ticks = 0;
            }
            let snapshot = public_stats(&worker_stats, transport);
            *published.write() = snapshot.clone();
            let _ = event_tx.send(ClientEvent::VoiceStats(snapshot));
        }
    });
    vec![media_task, track_task, stats_task]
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
}
