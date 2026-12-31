//! A playback session belongs to a watched track, independent of its presentation.
use crate::{
    commands::parse_server_id,
    state::{AppState, lock},
    types::ApiError,
    viewer_gpu::Gpu,
    viewer_host::Child,
};
use serde::Serialize;
use ss_client_core::media::{PlaybackQuality, ShareMix, Step, Switcher, VideoSubscription};
use ss_video::decode::{Playout, Timing, VideoDecoder, delta};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tauri::{Emitter, Manager, State};
use tokio::sync::watch;

pub mod presentation;

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

/// Local milliseconds from Watch or the most recent resume. A group may
/// reach the subscription during admission, before the player starts.
#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Startup {
    admitted: Option<u64>,
    header: Option<u64>,
    decoded: Option<u64>,
    scheduled: Option<u64>,
    submitted: Option<u64>,
    motion: Option<u64>,
    repair: Option<u64>,
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewerStats {
    pub label: String,
    pub server: String,
    pub track: u32,
    pub backend: String,
    pub state: String,
    pub fps: f64,
    pub bitrate: f64,
    pub dropped: u64,
    pub decode_errors: u64,
    pub decoded: u64,
    pub scheduled: u64,
    /// Distinct pictures submitted to a native surface. Physical display is not observable.
    pub submitted: u64,
    pub replaced: u64,
    pub late_drops: u64,
    pub input_rendition: Option<u8>,
    /// Newest decoded picture minus mixed audio, before the scheduler runs.
    pub input_skew_ms: Option<i32>,
    /// From starting this playback route to the first scheduled picture.
    pub first_picture_ms: Option<u64>,
    #[serde(rename = "startupMs")]
    startup: Startup,
    received_bytes: u64,
    groups: u64,
    queued: u32,
    visible: bool,
    discarded_candidates: u64,
    repair_failures: u64,
    header_peak: usize,
    header_timeouts: u64,
    draw_attempts: u64,
    longest_gap_ms: u64,
    stalled_ms: u64,
    /// Rendition on screen: 0 full, 1 low.
    pub rendition: u8,
    pub height: u32,
    /// Estimated video minus mixed-audio time; hardware output latency is excluded.
    pub skew_ms: Option<i32>,
}
impl ViewerStats {
    fn clear_picture(&mut self, state: &str) {
        self.state = state.into();
        self.height = 0;
        self.fps = 0.;
        self.bitrate = 0.;
        self.skew_ms = None;
        self.input_skew_ms = None;
        self.input_rendition = None;
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Window placement, pending pixels, layout and transport quality are independent viewer properties"
)]
pub struct Watching {
    label: String,
    track: u32,
    popped: bool,
    state: String,
    picture_ready: bool,
    quality: &'static str,
    tile_limited: bool,
    receiving_low: bool,
    full: Option<Level>,
    low: Option<Level>,
    received: Option<Level>,
    sound: Option<ShareSound>,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct ShareSound {
    #[serde(flatten)]
    mix: ShareMix,
    deafened: bool,
}

fn sound(sub: &VideoSubscription) -> Option<ShareSound> {
    Some(ShareSound {
        mix: sub.share_mix()?,
        deafened: sub.share_deafened(),
    })
}

#[derive(Clone, Copy, Debug, Serialize)]
struct Level {
    height: u32,
    fps: f64,
}
impl From<&ss_client_core::v1::Rendition> for Level {
    fn from(value: &ss_client_core::v1::Rendition) -> Self {
        Self {
            height: value.height,
            fps: f64::from(value.fps),
        }
    }
}

/// The quality level a picture belongs to, by the height of the 16:9 frame it
/// fills. A wide window at 1080p has fewer lines than that.
fn level(size: ss_video::Size) -> u32 {
    size.height.max(size.width.saturating_mul(9).div_ceil(16))
}

#[derive(Clone, Default)]
struct Output {
    target: Option<Arc<Child>>,
    paused: bool,
    closed: bool,
}

struct Viewer {
    stats: Mutex<ViewerStats>,
    subscription: std::sync::Weak<VideoSubscription>,
    quality: Mutex<&'static str>,
    output: watch::Sender<Output>,
    tile: watch::Sender<Option<(u32, u32)>>,
    popped: AtomicBool,
    overlay: AtomicBool,
}
impl Viewer {
    fn new(
        server: String,
        track: u32,
        label: String,
        subscription: std::sync::Weak<VideoSubscription>,
    ) -> Arc<Self> {
        Arc::new(Self {
            subscription,
            quality: Mutex::new("auto"),
            stats: Mutex::new(ViewerStats {
                server,
                track,
                label,
                state: "connecting".into(),
                ..Default::default()
            }),
            output: watch::Sender::new(Output::default()),
            tile: watch::Sender::new(None),
            popped: AtomicBool::new(false),
            overlay: AtomicBool::new(false),
        })
    }

    fn summary(&self, server: &str) -> Option<Watching> {
        let sub = self.subscription.upgrade();
        // A snapshot can remove the controls before the decoder exits.
        if sub.as_ref().is_some_and(|s| !s.valid()) {
            self.close();
            return None;
        }
        let track = sub.as_ref().and_then(|s| s.current_track());
        let stats = lock(&self.stats);
        (stats.server == server && !self.output.borrow().closed).then(|| Watching {
            label: stats.label.clone(),
            track: stats.track,
            popped: self.popped.load(Ordering::Acquire),
            state: if track.as_ref().is_some_and(|t| t.media_id == 0) {
                "private".into()
            } else {
                stats.state.clone()
            },
            // Let the webview place the child as soon as a frame is queued.
            // Waiting for "playing" here would deadlock its first presentation.
            picture_ready: stats.height > 0,
            quality: *lock(&self.quality),
            receiving_low: stats.rendition == 1,
            tile_limited: sub
                .as_ref()
                .is_some_and(|s| s.fits_lower_level(*self.tile.borrow())),
            sound: sub
                .as_deref()
                .filter(|_| {
                    track
                        .as_ref()
                        .is_some_and(|t| t.media_id != 0 && t.app_audio)
                })
                .and_then(sound),
            full: track
                .as_ref()
                .and_then(|t| t.renditions.first())
                .map(Level::from),
            low: sub
                .as_ref()
                .and_then(|s| s.data_saver_rendition())
                .as_ref()
                .map(Level::from),
            received: (stats.height > 0 && stats.state == "playing").then_some(Level {
                height: stats.height,
                fps: stats.fps.round(),
            }),
        })
    }

    fn close(&self) {
        let last = self.output.send_replace(Output {
            closed: true,
            ..Default::default()
        });
        if let Some(child) = last.target {
            child.hide();
        }
    }
}

#[derive(Default)]
pub struct Viewers(Mutex<BTreeMap<String, Arc<Viewer>>>);
impl Viewers {
    /// Keep one row per track, including paused mini-player alternatives.
    /// The server address and native window label stay local.
    pub(crate) fn diagnostics(&self, server: &str) -> Vec<serde_json::Value> {
        lock(&self.0)
            .values()
            .filter_map(|view| {
                let s = lock(&view.stats);
                (s.server == server && !view.output.borrow().closed).then(|| {
                    serde_json::json!({
                        "track":s.track,"state":s.state,"backend":s.backend,"fps":s.fps,
                        "bitrate":s.bitrate,"dropped":s.dropped,"decodeErrors":s.decode_errors,
                        "decoded":s.decoded,"scheduled":s.scheduled,"submitted":s.submitted,"replaced":s.replaced,
                        "lateDrops":s.late_drops,"inputSkewMs":s.input_skew_ms,
                        "inputRendition":s.input_rendition,"quality":*lock(&view.quality),
                        "firstPictureMs":s.first_picture_ms,"startupMs":s.startup,
                        "receivedBytes":s.received_bytes, "groups":s.groups,"discardedCandidates":s.discarded_candidates,
                        "repairFailures":s.repair_failures,"headerPeak":s.header_peak,
                        "headerTimeouts":s.header_timeouts,"drawAttempts":s.draw_attempts,
                        "longestGapMs":s.longest_gap_ms,"stalledMs":s.stalled_ms,
                        "rendition":s.rendition,"skewMs":s.skew_ms,
                        "popped":view.popped.load(Ordering::Acquire)
                    })
                })
            })
            .collect()
    }

    /// Every open viewer for the member's own stats: its label, server and
    /// track, and whether it is playing.
    pub(crate) fn recorded(&self) -> Vec<(String, String, u32, bool)> {
        lock(&self.0)
            .iter()
            .filter(|(_, viewer)| !viewer.output.borrow().closed)
            .map(|(label, viewer)| {
                let stats = lock(&viewer.stats);
                let playing = stats.state == "playing";
                (label.clone(), stats.server.clone(), stats.track, playing)
            })
            .collect()
    }

    pub(crate) fn watching(&self, server: &str) -> Vec<Watching> {
        lock(&self.0)
            .values()
            .filter_map(|v| v.summary(server))
            .collect()
    }
    fn get(&self, label: &str) -> Result<Arc<Viewer>, ApiError> {
        lock(&self.0)
            .get(label)
            .cloned()
            .ok_or_else(|| error("The share has ended."))
    }
}

fn error(e: impl std::fmt::Display) -> ApiError {
    ApiError::new("viewer", e.to_string())
}

#[tauri::command]
#[allow(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command arguments by value"
)]
pub fn stream_viewers(state: State<'_, Viewers>) -> Vec<ViewerStats> {
    lock(&state.0)
        .values()
        .map(|v| lock(&v.stats).clone())
        .collect()
}

#[tauri::command]
pub async fn playback_quality(
    state: State<'_, Viewers>,
    label: String,
    quality: String,
) -> Result<(), ApiError> {
    let viewer = state.get(&label)?;
    let subscription = viewer
        .subscription
        .upgrade()
        .ok_or_else(|| error("The share has ended."))?;
    let (choice, name) = match quality.as_str() {
        "auto" => (PlaybackQuality::Auto, "auto"),
        "dataSaver" => (PlaybackQuality::DataSaver, "dataSaver"),
        "preferFull" => (PlaybackQuality::PreferFull, "preferFull"),
        _ => return Err(error("Unknown playback quality.")),
    };
    subscription.set_quality(choice).await.map_err(error)?;
    *lock(&viewer.quality) = name;
    Ok(())
}

#[tauri::command]
pub async fn open_stream_viewer(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    server_id: String,
    track_id: u32,
) -> Result<Watching, ApiError> {
    let server = parse_server_id(&server_id)?;
    let viewers = app.state::<Viewers>();
    if let Some(view) = viewers
        .watching(&server_id)
        .into_iter()
        .find(|v| v.track == track_id)
    {
        if view.popped {
            presentation::focus(&app, &view.label)?;
        }
        return Ok(view);
    }
    let watch = Instant::now();
    let subscription = state
        .client(&server)
        .ok_or_else(|| error("Server disconnected"))?
        .prepare_video(track_id)
        .map_err(error)?;
    let label = format!("viewer-{}", ss_core::Id::generate());
    let subscription = Arc::new(subscription);
    let viewer = Viewer::new(
        server_id.clone(),
        track_id,
        label.clone(),
        Arc::downgrade(&subscription),
    );
    let (ready, started) = tokio::sync::oneshot::channel();
    let worker = viewer.clone();
    let handle = app.clone();
    let name = label.clone();
    lock(&viewers.0).insert(label.clone(), viewer.clone());
    let thread = std::thread::Builder::new()
        .name("screen-viewer".into())
        .spawn(move || {
            let mut ready = Some(ready);
            let result = play(&subscription, &worker, &mut ready, watch);
            worker.close();
            if let Some(ready) = ready {
                let _ = ready.send(result.clone());
            }
            lock(&handle.state::<Viewers>().0).remove(&name);
            handle
                .state::<AppState>()
                .diagnostics
                .record(if result.is_ok() {
                    "Stopped watching a share"
                } else {
                    "Share playback interrupted"
                });
            if let Some(window) = handle.get_window(&name) {
                let _ = window.destroy();
            }
            if let Err(message) = result {
                let _ = handle.emit_to("main", "ss://viewer-error", (name, message));
            }
        });
    if let Err(e) = thread {
        lock(&viewers.0).remove(&label);
        return Err(error(e));
    }
    started.await.map_err(error)?.map_err(error)?;
    state.diagnostics.record("Watching a share");
    viewer
        .summary(&server_id)
        .ok_or_else(|| error("The share has ended."))
}

fn play(
    subscription: &Arc<VideoSubscription>,
    viewer: &Viewer,
    ready: &mut Option<tokio::sync::oneshot::Sender<Result<(), String>>>,
    watch: Instant,
) -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    runtime.block_on(async {
        let mut decoders = Decoders::default();
        // Queue the authenticated command before opening a thread-affine
        // decoder. Never enable playout until both operations succeed.
        let (admission, backend) = tokio::join!(
            biased;
            subscription.subscribe(),
            async { decoders.0[0].get(subscription, 0, true).map(|d| d.backend().to_owned()) },
        );
        admission.map_err(|e| e.to_string())?;
        let backend = backend?;
        subscription.enable_share_sound();
        {
            let mut stats = lock(&viewer.stats);
            stats.startup.admitted = Some(millis(watch.elapsed()));
            stats.backend = backend;
        }
        if let Some(ready) = ready.take() {
            let _ = ready.send(Ok(()));
        }
        tokio::select! {
            () = feedback(subscription, viewer) => Ok(()),
            result = adapt(subscription, viewer.tile.subscribe()) => result,
            result = run(subscription.clone(), decoders, viewer, watch) => result,
        }
    })
}
async fn feedback(subscription: &VideoSubscription, viewer: &Viewer) {
    let mut previous = [0u64; 5];
    let mut at = Instant::now();
    let mut sequence = 0;
    let mut previous_route = subscription.media_id();
    let mut interval = tokio::time::interval(Duration::from_secs(1));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    interval.tick().await;
    loop {
        interval.tick().await;
        let media_id = subscription.media_id();
        let interval_ms = u32::try_from(at.elapsed().as_millis()).unwrap_or(u32::MAX);
        at = Instant::now();
        sequence += 1;
        let sample = {
            let s = lock(&viewer.stats);
            let totals = [
                s.received_bytes,
                s.decoded,
                s.submitted,
                s.late_drops,
                s.groups,
            ];
            let [received_bytes, decoded, submitted, late_drops, groups] =
                std::array::from_fn(|i| {
                    u32::try_from(totals[i].saturating_sub(previous[i])).unwrap_or(u32::MAX)
                });
            previous = totals;
            ss_client_core::v1::PlaybackSample {
                media_id,
                sequence,
                received_bytes,
                decoded,
                submitted,
                late_drops,
                groups,
                interval_ms,
                queued: s.queued,
                visible: s.visible,
            }
        };
        if media_id != 0 && media_id == previous_route {
            subscription.report_playback(sample).await;
        }
        previous_route = media_id;
    }
}

// Coalesce bursts of tile resizes without stalling decode or presentation.
// Removing the size limit (Focus, fullscreen, pop-out) takes priority.
async fn adapt(
    subscription: &VideoSubscription,
    mut changes: watch::Receiver<Option<(u32, u32)>>,
) -> Result<(), String> {
    changes.mark_changed();
    while changes.changed().await.is_ok() {
        let mut tile = *changes.borrow_and_update();
        while tile.is_some() {
            match tokio::time::timeout(Duration::from_millis(120), changes.changed()).await {
                Err(_) => break,
                Ok(Err(_)) => return Ok(()),
                Ok(Ok(())) => tile = *changes.borrow_and_update(),
            }
        }
        subscription
            .set_video_tile(tile)
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Keep reference state per rendition, including software recovery across
/// routine IDRs. A new route drops both slots.
#[derive(Default)]
struct Decoders([DecoderSlot; 2]);

#[derive(Default)]
struct DecoderSlot {
    decoder: Option<VideoDecoder>,
    codec: Option<ss_client_core::v1::Codec>,
    retry: Option<Instant>,
    damaged: bool,
}
impl DecoderSlot {
    fn get(
        &mut self,
        subscription: &VideoSubscription,
        rendition: u8,
        restart: bool,
    ) -> Result<&mut VideoDecoder, String> {
        if self.decoder.is_none() || restart {
            let codec = subscription.codec(rendition).ok_or("Missing video codec")?;
            let retry = self.retry.is_some_and(|at| Instant::now() >= at);
            if self.codec.as_ref() != Some(&codec) || retry || self.decoder.is_none() {
                let software = self.retry.is_some() && !retry;
                self.decoder = Some(
                    VideoDecoder::open(&codec.name, codec.description.clone(), software)
                        .map_err(|e| e.to_string())?,
                );
                self.codec = Some(codec);
                if retry {
                    self.retry = None;
                }
            }
        }
        self.decoder
            .as_mut()
            .ok_or_else(|| "decoder unavailable".to_owned())
    }
}

// One 60 ms sync window at 60 FPS plus the picture due on the next tick.
// Also bound memory for decoders that return many pictures at once.
const MAX_PENDING: usize = 5;

struct Pending {
    picture: ss_video::Frame,
    timestamp: u32,
    decoded_at: Instant,
}

/// Decode and presentation state for one watched track.
struct Playback {
    switcher: Switcher,
    picture: Option<ss_video::Frame>,
    awaiting_draw: bool,
    revision: u64,
    queued: VecDeque<Pending>,
    watch: Instant,
    last_submit: Option<Instant>,
    streak: u8,
    started: Instant,
    timing: Playout,
    last_frame: Instant,
    last_request: Option<Instant>,
    lost: bool,
    rendition: u8,
    bytes: u32,
    frames: u32,
    measure: Instant,
}

/// Position on the sender's wrapping 48 kHz timeline.
fn ticks_48k(micros: u128) -> u32 {
    u32::try_from((micros * 48 / 1000) % (1 << 32)).unwrap_or_default()
}

impl Playback {
    fn new() -> Self {
        Self {
            switcher: Switcher::default(),
            picture: None,
            awaiting_draw: false,
            revision: 0,
            queued: VecDeque::with_capacity(MAX_PENDING),
            watch: Instant::now(),
            last_submit: None,
            streak: 0,
            started: Instant::now(),
            timing: Playout::default(),
            last_frame: Instant::now(),
            last_request: None,
            lost: false,
            rendition: 0,
            bytes: 0,
            frames: 0,
            measure: Instant::now(),
        }
    }

    /// Continue a clean decoder across compatible keyframes.
    fn receive(
        &mut self,
        steps: Vec<Step>,
        subscription: &VideoSubscription,
        decoders: &mut Decoders,
        stats: &Mutex<ViewerStats>,
    ) -> Result<(), String> {
        let burst = steps.len() > 1;
        for step in steps {
            let Step::Frame {
                rendition,
                frame,
                restart,
            } = step
            else {
                // Keep the picture; ask for a keyframe (throttled).
                self.lost = true;
                continue;
            };
            let slot = &mut decoders.0[usize::from(rendition)];
            if slot.damaged && !frame.keyframe {
                continue;
            }
            slot.damaged = false;
            if self.lost || self.rendition != rendition {
                self.rendition = rendition;
                self.reset_queue();
            }
            let decoder = slot.get(subscription, rendition, restart)?;
            if restart {
                lock(stats).backend = decoder.backend().into();
            }
            let size = u32::try_from(frame.payload.len()).unwrap_or(u32::MAX);
            self.bytes = self.bytes.saturating_add(size);
            if let Ok(decoded) = decoder.decode(&frame.payload, frame.timestamp, frame.keyframe) {
                for picture in decoded {
                    self.enqueue(picture, Instant::now(), burst, stats);
                }
            } else {
                lock(stats).decode_errors += 1;
                self.reset_queue();
                self.lost = true;
                decoder.recover().map_err(|e| e.to_string())?;
                lock(stats).backend = decoder.backend().into();
                slot.damaged = true;
                slot.retry = Some(Instant::now() + Duration::from_secs(30));
            }
        }
        Ok(())
    }

    fn reset_queue(&mut self) {
        self.queued.clear();
        self.timing.reset();
    }

    fn enqueue(
        &mut self,
        picture: ss_video::Frame,
        now: Instant,
        burst: bool,
        stats: &Mutex<ViewerStats>,
    ) {
        let mut stats = lock(stats);
        stats.decoded += 1;
        stats
            .startup
            .decoded
            .get_or_insert_with(|| millis(now.duration_since(self.watch)));
        stats.input_rendition = Some(self.rendition);
        if burst {
            // During a lane switch only the last catch-up picture is for display.
            self.queued.clear();
        } else if self.queued.len() == MAX_PENDING {
            self.queued.pop_front();
            stats.replaced += 1;
            stats.dropped += 1;
        }
        self.last_frame = now;
        self.lost = false;
        self.queued.push_back(Pending {
            timestamp: ticks_48k(picture.timestamp.as_micros().unwrap_or_default()),
            picture,
            decoded_at: now,
        });
    }

    /// Show the newest due picture. Keep early pictures until their own
    /// deadline, even as new ones arrive. Never replay a backlog on unmute.
    fn schedule(&mut self, now: Instant, audio: Option<u32>, stats: &Mutex<ViewerStats>) {
        if now.duration_since(self.last_frame) > Duration::from_secs(1) {
            if self.picture.is_some() {
                let mut s = lock(stats);
                self.revision += 1;
                s.height = 0;
                if s.state == "playing" {
                    s.state = "reconnecting".into();
                }
            }
            self.picture = None;
            self.awaiting_draw = false;
            self.reset_queue();
        }
        let Some(latest) = self.queued.back() else {
            return;
        };
        let mut stats = lock(stats);
        stats.input_skew_ms = audio.map(|a| delta(latest.timestamp, a) / 48);
        let mut due = None;
        while let Some(next) = self.queued.front() {
            let age = now.duration_since(next.decoded_at);
            // A blocked display thread must not play out old decoded frames.
            let decision = if age > Duration::from_millis(250) {
                Timing::Drop
            } else {
                self.timing.timing(next.timestamp, now, audio)
            };
            match decision {
                Timing::Wait(_)
                    if age < Playout::SYNC_WINDOW && self.queued.len() < MAX_PENDING =>
                {
                    break;
                }
                Timing::Drop => {
                    self.queued.pop_front();
                    stats.late_drops += 1;
                    stats.dropped += 1;
                }
                Timing::Present | Timing::Wait(_) => {
                    if due.is_some() {
                        stats.replaced += 1;
                        stats.dropped += 1;
                    }
                    due = self.queued.pop_front();
                }
            }
        }
        if let Some(next) = due {
            stats.rendition = self.rendition;
            stats.height = level(next.picture.size());
            stats.skew_ms = audio.map(|a| delta(next.timestamp, a) / 48);
            stats.scheduled += 1;
            stats
                .startup
                .scheduled
                .get_or_insert_with(|| millis(now.duration_since(self.watch)));
            stats.first_picture_ms.get_or_insert_with(|| {
                u64::try_from(now.duration_since(self.started).as_millis()).unwrap_or(u64::MAX)
            });
            self.picture = Some(next.picture);
            self.revision += 1;
            self.awaiting_draw = true;
            self.frames = self.frames.saturating_add(1);
        }
    }

    // Audio, decoding and even a scheduled frame do not prove the viewer
    // saw a picture. Only count a successful native presentation, once.
    fn submitted(&mut self, stats: &Mutex<ViewerStats>) {
        if self.awaiting_draw {
            let mut s = lock(stats);
            s.submitted += 1;
            let now = Instant::now();
            let elapsed = millis(now.duration_since(self.watch));
            s.startup.submitted.get_or_insert(elapsed);
            if let Some(last) = self.last_submit.replace(now) {
                let gap = millis(now.duration_since(last));
                s.longest_gap_ms = s.longest_gap_ms.max(gap);
                s.stalled_ms += gap.saturating_sub(250);
                if gap > 250 {
                    self.streak = 0;
                }
            }
            self.streak = self.streak.saturating_add(1);
            if self.streak >= 3 {
                s.startup.motion.get_or_insert(elapsed);
            }
            if s.state != "playing" {
                s.state = "playing".into();
            }
            self.awaiting_draw = false;
        }
    }

    /// Update the shared statistics and return the optional diagnostic text.
    /// The active webview owns the accessible waiting slate in all views.
    fn overlay(&mut self, stats: &Mutex<ViewerStats>, shown: bool) -> Option<String> {
        let mut s = lock(stats);
        if self.measure.elapsed() >= Duration::from_secs(1) {
            let seconds = self.measure.elapsed().as_secs_f64();
            s.fps = f64::from(self.frames) / seconds;
            s.bitrate = f64::from(self.bytes) * 8.0 / seconds;
            self.frames = 0;
            self.bytes = 0;
            self.measure = Instant::now();
        }
        if shown && self.picture.is_some() {
            Some(format!(
                "{} {} {:.0} FPS {:.1} Mb/s skew {} ms dropped {}",
                s.backend,
                if s.rendition == 0 { "full" } else { "low" },
                s.fps,
                s.bitrate / 1_000_000.0,
                s.skew_ms.map_or_else(|| "n/a".into(), |v| v.to_string()),
                s.dropped
            ))
        } else {
            None
        }
    }

    /// Whether to ask the sender for a keyframe now, at most once a second.
    fn keyframe_due(&mut self) -> bool {
        let due = (self.picture.is_none() || self.lost)
            && self
                .last_request
                .is_none_or(|at| at.elapsed() > Duration::from_secs(1));
        if due {
            self.last_request = Some(Instant::now());
        }
        due
    }
}

pub(crate) async fn renderer(child: Arc<Child>) -> Result<Gpu, String> {
    use crate::viewer_gpu::Target;
    let instance = wgpu::Instance::default();
    let create = instance.clone();
    let target = child.clone();
    let (send, receive) = tokio::sync::oneshot::channel();
    child
        .parent()
        .run_on_main_thread(move || {
            let _ = send.send(target.surface(&create));
        })
        .map_err(|e| e.to_string())?;
    let surface = receive.await.map_err(|e| e.to_string())??;
    Gpu::new(child, instance, surface).await
}

fn begin_route(
    current: u32,
    viewer: &Viewer,
    subscription: &Arc<VideoSubscription>,
    gpu: &mut Option<Gpu>,
) -> Result<(), String> {
    if let Some(surface) = gpu {
        surface.draw(None, None)?;
    }
    if current != 0 {
        // A replacement source can offer different lower resolutions.
        viewer.tile.send_modify(|_| {});
        subscription.enable_share_sound();
    }
    let mut s = lock(&viewer.stats);
    s.clear_picture(if current == 0 {
        "private"
    } else {
        "connecting"
    });
    s.first_picture_ms = None;
    s.received_bytes = 0;
    s.discarded_candidates = 0;
    Ok(())
}

fn render_tick(
    viewer: &Viewer,
    subscription: &VideoSubscription,
    playback: &mut Playback,
    gpu: &mut Option<Gpu>,
) -> Result<(), String> {
    let stats = &viewer.stats;
    let audio = subscription
        .audio_clock()
        .and_then(ss_client_core::media::AudioClock::now);
    playback.schedule(Instant::now(), audio, stats);
    {
        let mut s = lock(stats);
        s.visible = gpu.is_some();
        s.queued = u32::try_from(playback.queued.len()).unwrap_or_default();
    }
    let text = playback.overlay(stats, viewer.overlay.load(Ordering::Relaxed));
    if let Some(gpu) = gpu
        && let Some(submitted) = gpu.draw_changed(
            playback.revision,
            playback.picture.as_ref(),
            text.as_deref(),
        )?
    {
        lock(stats).draw_attempts += 1;
        if submitted {
            playback.submitted(stats);
        }
    }
    Ok(())
}

async fn resume(
    viewer: &Viewer,
    subscription: &VideoSubscription,
    playback: &mut Playback,
    current: u32,
) -> Result<(), String> {
    lock(&viewer.stats).clear_picture(if current == 0 {
        "private"
    } else {
        "connecting"
    });
    playback.watch = Instant::now();
    playback.started = playback.watch;
    // The first group after a hidden interval must already have the new cap.
    let tile = *viewer.tile.borrow();
    subscription
        .set_video_tile(tile)
        .await
        .map_err(|e| e.to_string())?;
    subscription.subscribe().await.map_err(|e| e.to_string())?;
    playback.last_request = Some(Instant::now());
    let mut s = lock(&viewer.stats);
    s.first_picture_ms = None;
    s.startup = Startup {
        admitted: Some(millis(playback.watch.elapsed())),
        ..Startup::default()
    };
    Ok(())
}

type PendingRepair<'a> = std::pin::Pin<Box<dyn Future<Output = bool> + 'a>>;

/// Polled alongside the media loop. Dropping this value cancels the reply
/// waiter without leaving a task able to affect the replacement route.
#[derive(Default)]
struct Repair<'a>(Option<PendingRepair<'a>>);

impl<'a> Repair<'a> {
    fn start<E>(&mut self, request: impl Future<Output = Result<(), E>> + 'a) {
        if self.0.is_none() {
            self.0 = Some(Box::pin(async move {
                matches!(
                    tokio::time::timeout(Duration::from_millis(500), request).await,
                    Ok(Ok(()))
                )
            }));
        }
    }

    async fn completed(&mut self) -> bool {
        let Some(waiter) = &mut self.0 else {
            return std::future::pending().await;
        };
        let ok = waiter.await;
        self.0 = None;
        ok
    }
}

async fn run(
    subscription: Arc<VideoSubscription>,
    mut decoders: Decoders,
    viewer: &Viewer,
    watch: Instant,
) -> Result<(), String> {
    let mut output = viewer.output.subscribe();
    output.mark_changed();
    let mut playback = Playback::new();
    playback.watch = watch;
    let mut repair = Repair::default();
    let mut tick = tokio::time::interval(Duration::from_millis(8));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut gpu: Option<Gpu> = None;
    let mut paused = false;
    let stats = &viewer.stats;
    let mut route = None;
    let mut first: Option<ss_net::media::stream::GroupReader> = None;
    while subscription.valid() {
        let current = subscription.media_id();
        if route != Some(current) {
            if route.is_some() {
                playback = Playback::new();
                decoders = Decoders::default();
                repair = Repair::default();
                lock(stats).startup = Startup::default();
            }
            // Admission and waking a dormant encoder trigger the first IDR.
            playback.last_request = Some(Instant::now());
            route = Some(current);
            begin_route(current, viewer, &subscription, &mut gpu)?;
        }
        if let Some(group) = first.take().filter(|g| g.header.media.track_id == current) {
            let (peak, timeouts) = subscription.header_stats();
            {
                let mut s = lock(stats);
                s.groups += 1;
                s.header_peak = peak;
                s.header_timeouts = timeouts;
                s.startup.header.get_or_insert_with(|| {
                    let at = subscription.first_header().unwrap_or_else(Instant::now);
                    millis(at.saturating_duration_since(playback.watch))
                });
            }
            playback.switcher.offer(group);
        }
        tokio::select! {
            ok = repair.completed() => {
                if !ok { lock(stats).repair_failures += 1; }
            }
            changed = output.changed() => {
                let next = output.borrow_and_update().clone();
                if changed.is_err() || next.closed { break; }
                // A placement change only arrives on host or delivery changes.
                // Resize, scroll and temporary occlusion reuse the surface.
                gpu = None;
                if paused != next.paused {
                    paused = next.paused;
                    if paused {
                        repair = Repair::default();
                        playback = Playback::new();
                        decoders = Decoders::default();
                        subscription.pause().await.map_err(|e| e.to_string())?;
                        lock(stats).clear_picture("paused");
                    } else {
                        resume(viewer,&subscription,&mut playback,current).await?;
                    }
                }
                if let Some(target) = next.target {
                    let mut surface = renderer(target).await?;
                    surface.draw(None,None)?;
                    gpu = Some(surface);
                }
            }
            () = tokio::time::sleep(Duration::from_millis(100)), if paused || current == 0 => {
                // A private route may have lost the surface during its first
                // clear. Retry when revealed, even though media ticks stopped.
                if current == 0 && let Some(surface) = &mut gpu {
                    surface.draw_changed(0, None, None)?;
                }
            }
            _ = tick.tick(), if !paused && current != 0 => {
                if subscription.media_id() != current { continue; }
                if !subscription.valid() { break; }
                render_tick(viewer,&subscription,&mut playback,&mut gpu)?;
                if playback.keyframe_due() {
                    lock(stats).startup.repair.get_or_insert_with(|| millis(playback.watch.elapsed()));
                    repair.start(subscription.request_keyframe());
                }
            }
            next = subscription.next_group(), if !paused => {
                let Some(next) = next else { break };
                if next.header.media.track_id == subscription.media_id() { first = Some(next); }
            }
            steps = playback.switcher.next(), if !paused && current != 0 => {
                if subscription.media_id() != current {continue;}
                playback.receive(steps, &subscription, &mut decoders, stats)?;
                let (bytes,discarded) = playback.switcher.counters();
                let mut s = lock(stats);
                s.received_bytes = bytes;
                if discarded > s.discarded_candidates { playback.last_request = None; }
                s.discarded_candidates = discarded;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_of_any_shape_shows_its_quality_level() {
        for (width, height) in [(1920, 1080), (1920, 710), (790, 1080), (256, 1080)] {
            assert_eq!(super::level(ss_video::Size::new(width, height)), 1080);
        }
        assert_eq!(super::level(ss_video::Size::new(640, 256)), 360);
    }

    fn frame(stamp: u32) -> ss_video::Frame {
        let pixels = moq_video::Surface::rgba(&[0; 16], ss_video::Size::new(2, 2)).unwrap();
        let time = moq_net::Timestamp::from_micros(u64::from(stamp) * 1000 / 48).unwrap();
        ss_video::Frame::new(time, pixels)
    }

    #[tokio::test]
    async fn pending_repair_does_not_hold_frames_or_outlive_its_route() {
        let (reply, held) = tokio::sync::oneshot::channel::<()>();
        let mut repair = Repair::default();
        repair.start(held);
        repair.start(std::future::ready(Ok::<(), ()>(())));
        let stats = Mutex::new(ViewerStats::default());
        let mut playback = Playback::new();
        for n in 0..3 {
            tokio::select! {
                biased;
                _ = repair.completed() => panic!("the first acknowledgement is still held"),
                () = tokio::task::yield_now() => {
                    let stamp = n * 1600;
                    let now = Instant::now();
                    playback.enqueue(frame(stamp),now,false,&stats);
                    playback.schedule(now,Some(stamp),&stats);
                    playback.submitted(&stats);
                }
            }
        }
        assert_eq!(lock(&stats).submitted, 3);
        assert!(lock(&stats).startup.motion.is_some());
        drop(repair);
        assert!(reply.send(()).is_err());
    }

    #[test]
    fn interruptions_only_follow_a_submitted_picture_on_the_current_route() {
        let player = Viewer::new("night".into(), 7, "viewer-a".into(), std::sync::Weak::new());
        let stats = &player.stats;
        let snapshot = || {
            let view = player.summary("night").unwrap();
            (view.state, view.picture_ready)
        };
        let mut p = Playback::new();
        let start = Instant::now();
        let stall = Duration::from_secs(3);
        assert_eq!(snapshot(), ("connecting".into(), false));
        p.enqueue(frame(0), start, false, stats);
        p.schedule(start, Some(0), stats);
        assert_eq!(snapshot(), ("connecting".into(), true));
        // Delayed, hidden or unsuccessful drawing, even after keyframe retries.
        p.schedule(start + stall, None, stats);
        assert!(p.keyframe_due());
        assert_eq!(snapshot(), ("connecting".into(), false));
        for i in 1..=2 {
            let now = start + stall * i;
            p.enqueue(frame(0), now, false, stats);
            p.schedule(now, None, stats);
            p.submitted(stats);
            p.submitted(stats);
            assert_eq!(lock(stats).submitted, u64::from(i));
            assert_eq!(snapshot(), ("playing".into(), true));
            p.schedule(now + stall, None, stats);
            assert_eq!(snapshot(), ("reconnecting".into(), false));
        }
        lock(stats).clear_picture("private");
        assert_eq!(snapshot(), ("private".into(), false));
        lock(stats).clear_picture("connecting");
        let mut next = Playback::new();
        next.schedule(Instant::now() + stall, None, stats);
        assert_eq!(snapshot(), ("connecting".into(), false));
    }

    #[test]
    fn sustained_skew_cannot_starve_picture_with_sound_or_after_deafen() {
        for skew in [-90_i32, 90, 0] {
            let mut playback = Playback::new();
            let stats = Mutex::new(ViewerStats::default());
            let start = Instant::now();
            // Synthetic decoded pictures at 56 FPS. The actual display loop ticks every 8 ms.
            for second in 0..4 {
                let before = playback.frames;
                for ms in (second * 1000..(second + 1) * 1000).step_by(8) {
                    let now = start + Duration::from_millis(ms);
                    let stamp = (u32::MAX - 24_000).wrapping_add(u32::try_from(ms * 48).unwrap());
                    let audio = (second != 1).then(|| stamp.wrapping_add_signed(-skew * 48));
                    if ms == 0 || ms * 56 / 1000 != (ms - 8) * 56 / 1000 {
                        playback.enqueue(frame(stamp), now, false, &stats);
                    }
                    playback.schedule(now, audio, &stats);
                }
                let shown = playback.frames - before;
                assert!(shown >= 48, "{skew} ms, second {second}: {shown} pictures");
                assert!(playback.picture.is_some());
                assert!(lock(&stats).first_picture_ms.unwrap() < 100);
            }
            let stats = lock(&stats);
            assert_eq!(stats.decoded, 224);
            assert_eq!(stats.scheduled, u64::from(playback.frames));
            assert_eq!(stats.dropped, stats.late_drops + stats.replaced);
            if skew == 0 {
                assert_eq!(stats.dropped, 0);
            }
            if skew > 0 {
                assert!(stats.skew_ms.unwrap().abs() <= 60);
            }
        }
    }

    #[test]
    fn early_picture_survives_new_arrivals_until_audio_catches_up() {
        let mut p = Playback::new();
        let stats = Mutex::new(ViewerStats::default());
        let start = Instant::now();
        for i in 0..3_u32 {
            let now = start + Duration::from_millis(u64::from(i) * 20);
            p.enqueue(frame(1920 + i * 960), now, false, &stats);
            p.schedule(now, Some(i * 960), &stats);
        }
        assert_eq!(p.frames, 1);
        assert_eq!(p.queued.len(), 2);
        assert_eq!(lock(&stats).skew_ms, Some(0));
        assert_eq!(lock(&stats).input_skew_ms, Some(40));
        assert_eq!(lock(&stats).dropped, 0);
        // A rendition switch must never show a queued old picture.
        p.reset_queue();
        p.schedule(start + Duration::from_millis(80), Some(3840), &stats);
        assert_eq!(p.frames, 1);
    }

    #[test]
    fn pressure_catches_up_and_stalled_output_requests_a_keyframe() {
        let mut p = Playback::new();
        let stats = Mutex::new(ViewerStats::default());
        let start = Instant::now();
        for i in 0..20 {
            p.enqueue(frame(i * 960), start, false, &stats);
            assert!(p.queued.len() <= MAX_PENDING);
        }
        p.schedule(start, Some(19 * 960), &stats);
        assert_eq!(p.frames, 1);
        assert_eq!(lock(&stats).skew_ms, Some(0));
        assert_eq!(lock(&stats).dropped, 19);
        assert!(!p.keyframe_due());

        p.enqueue(frame(20 * 960), start, false, &stats);
        p.schedule(start + Duration::from_millis(300), None, &stats);
        assert_eq!(p.frames, 1);
        p.schedule(start + Duration::from_secs(2), None, &stats);
        assert!(p.picture.is_none());
        assert!(p.keyframe_due());
        assert!(!p.keyframe_due());
        let resumed = start + Duration::from_secs(3);
        p.enqueue(frame(0), resumed, false, &stats);
        p.schedule(resumed, None, &stats);
        assert_eq!(p.frames, 2);
        assert!(p.picture.is_some());
    }

    #[test]
    fn watching_reuses_only_the_matching_server_and_track_until_close() {
        let viewers = Viewers::default();
        for (server, label) in [("night", "viewer-a"), ("day", "viewer-b")] {
            lock(&viewers.0).insert(
                label.into(),
                Viewer::new(server.into(), 7, label.into(), std::sync::Weak::new()),
            );
        }
        let a = viewers.get("viewer-a").unwrap();
        assert_eq!(viewers.watching("night")[0].label, "viewer-a");
        assert_eq!(viewers.watching("day")[0].label, "viewer-b");
        a.popped.store(true, Ordering::Release);
        lock(&a.stats).skew_ms = Some(-13);
        let rows = viewers.diagnostics("night");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["skewMs"], -13);
        assert_eq!(rows[0]["quality"], "auto");
        assert_eq!(rows[0]["decoded"], 0);
        assert!(rows[0]["firstPictureMs"].is_null());
        assert_eq!(rows[0]["popped"], true);
        assert!(!rows[0].to_string().contains("night"));
        assert!(!rows[0].to_string().contains("viewer-a"));
        assert!(viewers.watching("night")[0].popped);
        assert!(!viewers.watching("day")[0].popped);
        a.close();
        assert_eq!(
            viewers.diagnostics("night"),
            Vec::<serde_json::Value>::new()
        );
        assert!(viewers.watching("night").is_empty());
        assert_eq!(viewers.watching("day")[0].track, 7);
    }
}
