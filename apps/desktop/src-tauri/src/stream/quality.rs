//! Sender recommendations and live controls. No capture handles cross IPC.
use super::{ApiError, ShareView, Sharing, error, lock, native};
use serde::Serialize;
use ss_video::{
    EncoderConfig, EncoderProbe, Preset, PresetSupport, ProbeResult, Size, Source, rate::RateReason,
};
use std::time::{Duration, Instant};
use tokio::sync::oneshot;

pub(super) fn name(preset: Preset) -> &'static str {
    match preset {
        Preset::Hd30 => "720p30",
        Preset::FullHd30 => "1080p30",
        Preset::FullHd60 => "1080p60",
        Preset::QuadHd30 => "1440p30",
        Preset::QuadHd60 => "1440p60",
    }
}

pub(super) fn parse(id: &str) -> Result<Preset, ApiError> {
    Preset::ALL
        .into_iter()
        .find(|p| name(*p) == id)
        .ok_or_else(|| error("Unknown stream preset"))
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Advice {
    pub(super) available: Vec<&'static str>,
    recommended: Option<&'static str>,
    upload_bps: Option<u64>,
    probes: Vec<Attempt>,
}

impl Advice {
    pub(super) fn for_source(source: &Source, probes: &Probes, upload_bps: Option<u64>) -> Self {
        let size = Size::new(source.width, source.height);
        Self {
            available: probes.available.iter().map(|p| name(p.preset)).collect(),
            recommended: Preset::recommend(&probes.available, size, upload_bps).map(name),
            upload_bps,
            probes: probes.attempts.clone(),
        }
    }
}

/// No driver strings, filenames or source identifiers cross this boundary.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Attempt {
    preset: &'static str,
    backend: &'static str,
    result: &'static str,
    elapsed_ms: u32,
}

impl From<EncoderProbe> for Attempt {
    fn from(probe: EncoderProbe) -> Self {
        Self {
            preset: name(probe.preset),
            backend: if probe.hardware {
                "hardware"
            } else {
                "software"
            },
            result: match probe.result {
                ProbeResult::Supported => "supported",
                ProbeResult::Unavailable => "unavailable",
                ProbeResult::Timeout => "timeout",
                ProbeResult::Failed => "failed",
            },
            elapsed_ms: u32::try_from(probe.elapsed.as_millis()).unwrap_or(u32::MAX),
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct Probes {
    pub(super) available: Vec<PresetSupport>,
    pub(super) attempts: Vec<Attempt>,
}

/// Session-local device capabilities only. Never cache sources, permissions,
/// sound consent, connection measurements or a per-source recommendation.
#[derive(Default)]
pub(super) struct Capabilities(tokio::sync::Mutex<Option<(Instant, Probes)>>);

impl Capabilities {
    pub async fn check(
        &self,
        refresh: bool,
        run: impl AsyncFnOnce() -> Result<Probes, ApiError>,
    ) -> Result<(Instant, Probes), ApiError> {
        // A reopened picker can arrive before its predecessor has finished.
        // Serialize probes so they don't compete for hardware sessions.
        let mut cache = self.0.lock().await;
        if !refresh && let Some((at, probes)) = cache.as_ref() {
            let ttl = if probes.available.len() == Preset::ALL.len() {
                300
            } else {
                30
            };
            if at.elapsed() < Duration::from_secs(ttl) {
                return Ok((*at, probes.clone()));
            }
        }
        *cache = None;
        let probes = run().await?;
        let at = Instant::now();
        if !probes.available.is_empty() {
            *cache = Some((at, probes.clone()));
        }
        Ok((at, probes))
    }

    pub fn invalidate(&self) {
        // Never stall live capture on a new check already in progress.
        if let Ok(mut cache) = self.0.try_lock() {
            *cache = None;
        }
    }
}

pub(super) async fn probe() -> Result<Probes, ApiError> {
    native(|| async {
        let mut probes = Probes::default();
        for preset in Preset::ALL {
            if let Ok(support) = EncoderConfig::new(preset)
                .probe(|attempt| probes.attempts.push(attempt.into()))
                .await
            {
                probes.available.push(support);
            }
        }
        Ok(probes)
    })
    .await
}

pub(super) struct Change {
    pub preset: Preset,
    pub done: oneshot::Sender<Result<(), String>>,
}

impl ShareView {
    fn queue_for_resume(&mut self, preset: Preset) -> Result<(), ApiError> {
        let eligible = match self.reason {
            Some("minimized") => true,
            None | Some("failed") => self.resume_preset.is_some(),
            _ => false,
        };
        if self.state != "paused" || !eligible {
            return Err(error("That quality is unavailable."));
        }
        self.resume_preset = Some(name(preset));
        Ok(())
    }
}

#[tauri::command]
pub async fn change_share_quality(
    state: tauri::State<'_, Sharing>,
    server_id: String,
    id: String,
    preset: String,
) -> Result<(), ApiError> {
    let preset = parse(&preset)?;
    let (done, reply) = oneshot::channel();
    {
        let active = lock(&state.active);
        let active = active
            .as_ref()
            .ok_or_else(|| error("The share has ended."))?;
        let mut status = lock(&active.status);
        if status.transition.is_some()
            || status.id != id
            || status.server != server_id
            || !status.quality.available.contains(&name(preset))
        {
            return Err(error("That quality is unavailable."));
        }
        if status.state != "sharing" {
            return status.queue_for_resume(preset);
        }
        active
            .changes
            .try_send(Change { preset, done })
            .map_err(|_| error("A change is already in progress."))?;
    }
    reply.await.map_err(error)?.map_err(error)
}

/// Keep encoder observations only for this process. A static picture or
/// slow capture alone is never evidence that an encoder can't keep up.
#[derive(Default)]
pub(super) struct Performance(std::sync::Mutex<History>);
type History = std::collections::BTreeMap<(&'static str, bool), u32>;

impl Performance {
    pub fn apply(&self, probes: &mut [PresetSupport], attempts: &[Attempt]) {
        let values = lock(&self.0);
        for support in probes {
            let preset = name(support.preset);
            let hardware = attempts
                .iter()
                .any(|a| a.preset == preset && a.result == "supported" && a.backend == "hardware");
            support.sustained_fps = values.get(&(preset, hardware)).copied();
        }
    }
}

/// Require at least 95% of a busy window to fit the exact frame budget.
fn meets_deadline(samples: &std::collections::VecDeque<Duration>, fps: u32) -> bool {
    samples.len() < 60
        || samples
            .iter()
            .filter(|t| t.as_nanos() * u128::from(fps) > 1_000_000_000)
            .count()
            * 20
            <= samples.len()
}

/// Display recent output from the full lane, or low when it is the only
/// one producing video. Only full-lane work informs future preset choices.
pub(super) struct Meter {
    at: Instant,
    since: Instant,
    work: Duration,
    samples: std::collections::VecDeque<Duration>,
    measured: u64,
    idle: bool,
    low: Option<ss_video::RenditionCounters>,
    base: u64,
    frames: u64,
    bytes: u64,
}
impl Meter {
    pub fn new() -> Self {
        Self {
            at: Instant::now(),
            since: Instant::now(),
            work: Duration::ZERO,
            samples: std::collections::VecDeque::new(),
            measured: 0,
            idle: false,
            low: None,
            base: 0,
            frames: 0,
            bytes: 0,
        }
    }
    pub fn sample(
        &mut self,
        status: &mut ShareView,
        reason: RateReason,
        performance: &Performance,
    ) {
        let encoder = &status.encoder;
        if status.viewers == 0 {
            self.idle = true;
            status.fps = 0.;
            status.bitrate = 0.;
            status.limit = None;
            return;
        }
        if self.idle {
            // Do not average over idle time or reuse a previous audience's sample.
            *self = Self::new();
            self.frames = encoder.frames;
            self.bytes = encoder.bytes;
            self.base = encoder.frames;
            self.measured = encoder.frames;
        }
        let low = encoder.renditions[1];
        let previous_low = self.low.get_or_insert(low);
        if status.encoder.frames > self.measured {
            self.measured = status.encoder.frames;
            self.work += status.encoder.encode_time;
            if self.samples.len() == 600 {
                self.samples.pop_front();
            }
            self.samples.push_back(status.encoder.encode_time);
        }
        let elapsed = self.at.elapsed().as_secs_f64();
        if elapsed < 1.0 {
            return;
        }
        let (frames, bytes) = if encoder.frames == self.frames && low.frames > previous_low.frames {
            (
                low.frames - previous_low.frames,
                low.bytes.saturating_sub(previous_low.bytes),
            )
        } else {
            (
                encoder.frames.saturating_sub(self.frames),
                encoder.bytes.saturating_sub(self.bytes),
            )
        };
        *previous_low = low;
        #[allow(clippy::cast_precision_loss)]
        {
            status.fps = (frames as f64 / elapsed).round();
            status.bitrate = (bytes as f64 * 8.0 / elapsed).round();
        }
        let duration = self.since.elapsed();
        if duration >= Duration::from_secs(10) {
            // Use sustained output with a saturated source or a saturated
            // encoder. Avoid promoting an idle or network-limited result.
            if let Ok(preset) = parse(status.preset) {
                let fps = u32::try_from(
                    (u128::from(encoder.frames.saturating_sub(self.base)) * 1_000_000
                        + duration.as_micros() / 2)
                        / duration.as_micros(),
                )
                .unwrap_or_default();
                if reason == RateReason::Preset
                    && (fps >= preset.fps() || self.work >= duration.mul_f64(0.95))
                {
                    let qualified = if meets_deadline(&self.samples, preset.fps()) {
                        fps
                    } else {
                        fps.min(preset.fps().saturating_sub(1))
                    };
                    lock(&performance.0).insert((status.preset, encoder.hardware), qualified);
                }
            }
            self.base = encoder.frames;
            self.since = Instant::now();
            self.samples.clear();
            self.work = Duration::ZERO;
        }
        status.limit = match reason {
            RateReason::Preset => None,
            RateReason::Viewers => Some("viewers"),
            RateReason::Uplink => Some("upload"),
            RateReason::Recovering => Some("recovering"),
        };
        self.frames = encoder.frames;
        self.bytes = encoder.bytes;
        self.at = Instant::now();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimized_quality_is_pending_until_resume() {
        let mut status = ShareView {
            state: "paused".into(),
            preset: "1080p30",
            ..ShareView::default()
        };
        assert!(status.queue_for_resume(Preset::Hd30).is_err());
        status.reason = Some("minimized");
        status.queue_for_resume(Preset::Hd30).unwrap();
        assert_eq!(status.resume_preset, Some("720p30"));
        assert_eq!(status.preset, "1080p30");
        assert_eq!(status.state, "paused");
        status.reason = None;
        status.queue_for_resume(Preset::FullHd60).unwrap();
        status.reason = Some("closed");
        assert!(status.queue_for_resume(Preset::Hd30).is_err());
        assert_eq!(status.resume_preset, Some("1080p60"));
    }

    #[tokio::test]
    async fn caches_working_presets_only_until_retry_expiry_or_failure() {
        let cache = Capabilities::default();
        let calls = std::cell::Cell::new(0);
        let run = async || {
            calls.set(calls.get() + 1);
            let mut probes = Probes::default();
            if calls.get() != 1 {
                probes.available.push(PresetSupport {
                    preset: Preset::Hd30,
                    sustained_fps: None,
                });
            }
            Ok(probes)
        };
        assert_eq!(cache.check(false, run).await.unwrap().1.available, []);
        let (at, mut first) = cache.check(false, run).await.unwrap();
        first.available[0].sustained_fps = Some(10);
        let (cached_at, cached) = cache.check(false, run).await.unwrap();
        assert_eq!(cached_at, at);
        assert_eq!(cached.available[0].sustained_fps, None);
        assert_eq!(calls.get(), 2);
        cache.check(true, run).await.unwrap();
        assert_eq!(calls.get(), 3);
        cache.0.lock().await.as_mut().unwrap().0 -= Duration::from_secs(31);
        cache.check(false, run).await.unwrap();
        assert_eq!(calls.get(), 4);
        cache.invalidate();
        cache.check(false, run).await.unwrap();
        assert_eq!(calls.get(), 5);
    }

    #[tokio::test]
    async fn reopened_pickers_share_one_check_without_extending_its_lifetime() {
        let cache = Capabilities::default();
        let calls = std::cell::Cell::new(0);
        let run = async || {
            calls.set(calls.get() + 1);
            tokio::task::yield_now().await;
            Ok(Probes {
                available: Preset::ALL
                    .into_iter()
                    .map(|preset| PresetSupport {
                        preset,
                        sustained_fps: None,
                    })
                    .collect(),
                attempts: vec![],
            })
        };
        let (first, second) = tokio::join!(cache.check(false, run), cache.check(false, run));
        assert_eq!(first.unwrap().0, second.unwrap().0);
        assert_eq!(calls.get(), 1);
        cache.0.lock().await.as_mut().unwrap().0 -= Duration::from_secs(290);
        cache.check(false, run).await.unwrap();
        assert_eq!(calls.get(), 1);
        cache.0.lock().await.as_mut().unwrap().0 -= Duration::from_secs(11);
        cache.check(false, run).await.unwrap();
        assert_eq!(calls.get(), 2);
        assert!(
            cache
                .check(true, async || Err(error("failed")))
                .await
                .is_err()
        );
        cache.check(false, run).await.unwrap();
        assert_eq!(calls.get(), 3);
    }

    #[test]
    fn partial_support_keeps_only_usable_levels_and_redacts_probe_details() {
        let source = Source {
            id: "private handle".into(),
            label: "private window".into(),
            app: Some("private app".into()),
            kind: ss_video::SourceKind::Window,
            width: 1920,
            height: 1080,
        };
        let attempt = |preset, hardware, result| {
            Attempt::from(EncoderProbe {
                preset,
                hardware,
                elapsed: Duration::from_millis(12),
                result,
            })
        };
        let mut probes = Probes {
            attempts: vec![
                attempt(Preset::Hd30, true, ProbeResult::Timeout),
                attempt(Preset::Hd30, false, ProbeResult::Supported),
                attempt(Preset::FullHd30, true, ProbeResult::Unavailable),
                attempt(Preset::FullHd30, false, ProbeResult::Failed),
                attempt(Preset::FullHd60, true, ProbeResult::Supported),
            ],
            available: [Preset::Hd30, Preset::FullHd60]
                .map(|preset| PresetSupport {
                    preset,
                    sustained_fps: None,
                })
                .to_vec(),
        };
        let advice = Advice::for_source(&source, &probes, None);
        assert_eq!(advice.available, ["720p30", "1080p60"]);
        assert_eq!(advice.recommended, Some("720p30"));
        let data = serde_json::to_value(advice).unwrap();
        assert!(!data.to_string().contains("private"));
        assert_eq!(
            data["probes"][0],
            serde_json::json!({"preset":"720p30","backend":"hardware","result":"timeout","elapsedMs":12})
        );
        assert_eq!(data["probes"][1]["backend"], "software");
        assert_eq!(data["probes"][1]["result"], "supported");
        assert_eq!(data["probes"][2]["result"], "unavailable");
        assert_eq!(data["probes"][3]["result"], "failed");

        probes.available.clear();
        probes.attempts.retain(|probe| probe.result != "supported");
        let unavailable = Advice::for_source(&source, &probes, None);
        assert_eq!(unavailable.available, [] as [&str; 0]);
        assert_eq!(unavailable.recommended, None);
        assert_eq!(unavailable.probes.len(), 3);
    }

    #[test]
    fn expensive_tail_disqualifies_only_the_saturated_profile() {
        let mut samples = std::collections::VecDeque::from(vec![Duration::from_millis(10); 100]);
        samples.make_contiguous()[..5].fill(Duration::from_millis(17));
        assert!(meets_deadline(&samples, 60));
        samples[5] = Duration::from_millis(17);
        assert!(!meets_deadline(&samples, 60));
        assert!(meets_deadline(&samples, 30));
    }

    #[test]
    fn a_new_audience_waits_for_fresh_metrics_even_if_only_low_is_active() {
        let history = Performance::default();
        let mut status = ShareView {
            preset: "1080p30",
            viewers: 0,
            fps: 30.,
            bitrate: 4_000_000.,
            limit: Some("viewers"),
            ..ShareView::default()
        };
        status.encoder.frames = 600;
        status.encoder.bytes = 10_000_000;
        status.encoder.renditions[1].frames = 200;
        status.encoder.renditions[1].bytes = 500_000;
        let mut meter = Meter::new();
        meter.sample(&mut status, RateReason::Viewers, &history);
        assert_eq!(status.fps.to_bits(), 0_f64.to_bits());
        assert_eq!(status.bitrate.to_bits(), 0_f64.to_bits());
        assert_eq!(status.limit, None);
        meter.at -= Duration::from_secs(60);
        status.viewers = 1;
        meter.sample(&mut status, RateReason::Preset, &history);
        assert_eq!(status.fps.to_bits(), 0_f64.to_bits());
        meter.at -= Duration::from_secs(1);
        status.encoder.renditions[1].frames += 15;
        status.encoder.renditions[1].bytes += 37_500;
        meter.sample(&mut status, RateReason::Preset, &history);
        assert_eq!(status.fps.to_bits(), 15_f64.to_bits());
        assert!((290_000.0..=300_000.0).contains(&status.bitrate));
        assert!(lock(&history.0).is_empty());
    }

    #[test]
    fn in_process_measurements_inform_future_picks_and_ignore_idle_content() {
        let history = Performance::default();
        let mut status = ShareView {
            preset: "1440p60",
            viewers: 1,
            ..ShareView::default()
        };
        let mut meter = Meter::new();
        meter.at -= Duration::from_secs(1);
        meter.since -= Duration::from_secs(10);
        status.encoder.frames = 600;
        status.encoder.bytes = 1_000_000;
        meter.sample(&mut status, RateReason::Preset, &history);
        let mut probes = [PresetSupport {
            preset: Preset::QuadHd60,
            sustained_fps: None,
        }];
        history.apply(&mut probes, &[]);
        assert_eq!(probes[0].sustained_fps, Some(60));
        meter.at -= Duration::from_secs(1);
        meter.since -= Duration::from_secs(10);
        meter.sample(&mut status, RateReason::Uplink, &history);
        history.apply(&mut probes, &[]);
        assert_eq!(probes[0].sustained_fps, Some(60));
        assert_eq!(status.limit, Some("upload"));
        assert_eq!(status.fps.to_bits(), 0_f64.to_bits());
    }
}
