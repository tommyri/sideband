//! Sender recommendations and live controls. No capture handles cross IPC.
use super::{ApiError, Sharing, error, lock, native};
use serde::Serialize;
use ss_video::{EncoderConfig, Preset, PresetSupport, Size, Source, rate::RateReason};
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
}

impl Advice {
    pub(super) fn for_source(
        source: &Source,
        available: &[PresetSupport],
        upload_bps: Option<u64>,
    ) -> Self {
        let size = Size::new(source.width, source.height);
        Self {
            available: available.iter().map(|p| name(p.preset)).collect(),
            recommended: Preset::recommend(available, size, upload_bps).map(name),
            upload_bps,
        }
    }
}

pub(super) async fn probe() -> Result<Vec<PresetSupport>, ApiError> {
    native(|| async {
        let mut available = Vec::new();
        for p in Preset::ALL {
            if let Ok(Ok(support)) =
                tokio::time::timeout(Duration::from_secs(2), EncoderConfig::new(p).probe()).await
            {
                available.push(support);
            }
        }
        Ok(available)
    })
    .await
}

pub(super) struct Change {
    pub preset: Preset,
    pub done: oneshot::Sender<Result<(), String>>,
}

#[tauri::command]
pub async fn change_share_quality(
    state: tauri::State<'_, Sharing>,
    server_id: String,
    preset: String,
) -> Result<(), ApiError> {
    let preset = parse(&preset)?;
    let (done, reply) = oneshot::channel();
    {
        let active = lock(&state.active);
        let active = active
            .as_ref()
            .ok_or_else(|| error("The share has ended."))?;
        let status = lock(&active.status);
        if status.transition.is_some()
            || status.state != "sharing"
            || status.server != server_id
            || !status.quality.available.contains(&name(preset))
        {
            return Err(error("That quality is unavailable."));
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
pub(super) struct Performance(std::sync::Mutex<std::collections::BTreeMap<&'static str, u32>>);

impl Performance {
    pub fn apply(&self, probes: &mut [PresetSupport]) {
        let values = lock(&self.0);
        for support in probes {
            support.sustained_fps = values.get(name(support.preset)).copied();
        }
    }
}

/// Use recent full-lane output. Lifetime averages hide a sudden reduction.
pub(super) struct Meter {
    at: Instant,
    since: Instant,
    work: Duration,
    frames: u64,
    bytes: u64,
}
impl Meter {
    pub fn new() -> Self {
        Self {
            at: Instant::now(),
            since: Instant::now(),
            work: Duration::ZERO,
            frames: 0,
            bytes: 0,
        }
    }
    pub fn sample(
        &mut self,
        status: &mut super::ShareView,
        reason: RateReason,
        performance: &Performance,
    ) {
        self.work += status.encoder.encode_time;
        let elapsed = self.at.elapsed().as_secs_f64();
        if elapsed < 1.0 {
            return;
        }
        let encoder = &status.encoder;
        #[allow(clippy::cast_precision_loss)]
        {
            status.fps = (encoder.frames.saturating_sub(self.frames) as f64 / elapsed).round();
            status.bitrate =
                (encoder.bytes.saturating_sub(self.bytes) as f64 * 8.0 / elapsed).round();
        }
        let duration = self.since.elapsed();
        if duration >= Duration::from_secs(10) {
            // Use sustained output with a saturated source or a saturated
            // encoder. Avoid promoting an idle or network-limited result.
            if let Ok(preset) = parse(status.preset) {
                let fps = u32::try_from(
                    (u128::from(encoder.frames) * 1_000_000 + duration.as_micros() / 2)
                        / duration.as_micros(),
                )
                .unwrap_or_default();
                if fps >= preset.fps()
                    || (self.work >= duration.mul_f64(0.95) && reason == RateReason::Preset)
                {
                    lock(&performance.0).insert(status.preset, fps);
                }
            }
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
    use crate::stream::ShareView;

    #[test]
    fn in_process_measurements_inform_future_picks_and_ignore_idle_content() {
        let history = Performance::default();
        let mut status = ShareView {
            preset: "1440p60",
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
        history.apply(&mut probes);
        assert_eq!(probes[0].sustained_fps, Some(60));
        meter.at -= Duration::from_secs(1);
        meter.since -= Duration::from_secs(10);
        meter.sample(&mut status, RateReason::Uplink, &history);
        history.apply(&mut probes);
        assert_eq!(probes[0].sustained_fps, Some(60));
        assert_eq!(status.limit, Some("upload"));
        assert_eq!(status.fps.to_bits(), 0_f64.to_bits());
    }
}
