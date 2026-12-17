//! Screen-share presets and viewer-hint selection.

/// Aggregated viewer preference received from the server.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SubscriberHint {
    /// Highest requested height; zero means unrestricted.
    pub max_height: u32,
    /// Highest requested frame rate; zero means unrestricted.
    pub max_fps: u32,
    /// Number of active viewers.
    pub viewer_count: u32,
}

/// Supported capture/encode profiles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Preset {
    /// 2560×1440 at 60 fps and 16 Mb/s.
    QuadHd60,
    /// 2560×1440 at 30 fps and 8 Mb/s.
    QuadHd30,
    /// 1920×1080 at 60 fps and 8 Mb/s.
    FullHd60,
    /// 1920×1080 at 30 fps and 4 Mb/s.
    #[default]
    FullHd30,
    /// 1280×720 at 30 fps and 2 Mb/s.
    Hd30,
}

/// A preset the encoder can open. Sustained performance, when known, is
/// measured under load on this device, never inferred from a static share.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PresetSupport {
    /// Available for manual selection.
    pub preset: Preset,
    /// Sustained frames per second, rounded to the nearest whole frame. One probe frame is insufficient.
    pub sustained_fps: Option<u32>,
}

impl PresetSupport {
    fn keeps_up(self) -> bool {
        // A successful hardware probe alone can substantially overestimate
        // throughput at the top preset, especially with two active streams.
        self.sustained_fps
            .map_or(self.preset != Preset::QuadHd60, |fps| {
                fps >= self.preset.fps()
            })
    }
}

impl Preset {
    /// All manual choices, ordered by resolution then frame rate.
    pub const ALL: [Self; 5] = [
        Self::Hd30,
        Self::FullHd30,
        Self::FullHd60,
        Self::QuadHd30,
        Self::QuadHd60,
    ];

    /// Pick from successfully probed encoders. Leave 20% for voice, a low
    /// rendition, overhead and bursts. With no estimate stay at the default
    /// budget. Never infer spare capacity from a static picture's bitrate.
    /// On equal budgets favor motion. This hint never limits manual choice.
    #[must_use]
    pub fn recommend(
        available: &[PresetSupport],
        source: crate::Size,
        uplink_bps: Option<u64>,
    ) -> Option<Self> {
        let budget = uplink_bps.map_or_else(|| Self::default().bitrate(), |bps| bps - bps / 5);
        let fits = |preset: &Self| {
            (source.width == 0 || preset.width() <= source.width)
                && (source.height == 0 || preset.height() <= source.height)
        };
        available
            .iter()
            .filter(|item| item.keeps_up())
            .map(|item| item.preset)
            // 720p is the smallest output, even for a smaller window.
            .filter(|p| *p == Self::Hd30 || (fits(p) && p.bitrate() <= budget))
            .max_by_key(|p| (p.bitrate(), p.fps()))
    }

    /// Select the largest full preset under a viewer hint, with 720p30 as
    /// the floor. Lower caps are served by the separate low rendition.
    #[must_use]
    pub const fn from_hint(hint: SubscriberHint) -> Self {
        if hint.max_height != 0 && hint.max_height < 1080 {
            Self::Hd30
        } else if hint.max_height >= 1440 {
            if hint.max_fps != 0 && hint.max_fps < 60 {
                Self::QuadHd30
            } else {
                Self::QuadHd60
            }
        } else if (hint.max_fps != 0 && hint.max_fps < 60)
            || (hint.max_height == 0 && hint.max_fps == 0)
        {
            Self::FullHd30
        } else {
            Self::FullHd60
        }
    }

    /// Encoded width.
    #[must_use]
    pub const fn width(self) -> u32 {
        self.height() * 16 / 9
    }

    /// Encoded height.
    #[must_use]
    pub const fn height(self) -> u32 {
        match self {
            Self::QuadHd60 | Self::QuadHd30 => 1440,
            Self::FullHd60 | Self::FullHd30 => 1080,
            Self::Hd30 => 720,
        }
    }

    /// Encoded frame rate.
    #[must_use]
    pub const fn fps(self) -> u32 {
        match self {
            Self::FullHd60 | Self::QuadHd60 => 60,
            Self::FullHd30 | Self::Hd30 | Self::QuadHd30 => 30,
        }
    }

    /// Target bitrate in bits per second.
    #[must_use]
    pub const fn bitrate(self) -> u64 {
        match self {
            Self::QuadHd60 => 16_000_000,
            Self::FullHd60 | Self::QuadHd30 => 8_000_000,
            Self::FullHd30 => 4_000_000,
            Self::Hd30 => 2_000_000,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recommendations_respect_source_uplink_and_supported_presets() {
        use Preset::{FullHd30, FullHd60, Hd30, QuadHd30, QuadHd60};
        let large = crate::Size::new(2560, 1440);
        let probed = |preset| PresetSupport {
            preset,
            sustained_fps: None,
        };
        let mut all = Preset::ALL.map(probed);
        let pick = |available: &[PresetSupport], bps| Preset::recommend(available, large, bps);
        assert_eq!(pick(&all, None), Some(FullHd30));
        assert_eq!(pick(&all, Some(20_000_000)), Some(FullHd60));
        all[4].sustained_fps = Some(59);
        assert_eq!(pick(&all, Some(20_000_000)), Some(FullHd60));
        all[4].sustained_fps = Some(60);
        assert_eq!(pick(&all, Some(20_000_000)), Some(QuadHd60));
        assert_eq!(pick(&all, Some(19_999_990)), Some(FullHd60));
        all[2].sustained_fps = Some(48);
        assert_eq!(pick(&all, Some(10_000_000)), Some(QuadHd30));
        assert_eq!(
            pick(&[FullHd30, QuadHd30].map(probed), Some(10_000_000)),
            Some(QuadHd30)
        );
        assert_eq!(pick(&all, Some(3_000_000)), Some(Hd30));
        assert_eq!(pick(&[], None), None);
        for (width, height) in [(1366, 768), (1280, 1440), (600, 420)] {
            assert_eq!(
                Preset::recommend(&all, crate::Size::new(width, height), Some(50_000_000)),
                Some(Hd30)
            );
        }
    }

    #[test]
    fn presets_follow_viewer_limits() {
        for preset in Preset::ALL {
            assert_eq!(
                Preset::from_hint(SubscriberHint {
                    max_height: preset.height(),
                    max_fps: preset.fps(),
                    viewer_count: 1,
                }),
                preset
            );
        }
        assert_eq!(
            Preset::from_hint(SubscriberHint::default()),
            Preset::FullHd30
        );
        assert_eq!(
            Preset::from_hint(SubscriberHint {
                max_height: 720,
                max_fps: 60,
                viewer_count: 1,
            }),
            Preset::Hd30
        );
        assert_eq!(
            Preset::from_hint(SubscriberHint {
                max_height: 1080,
                max_fps: 30,
                viewer_count: 2,
            }),
            Preset::FullHd30
        );
        assert_eq!(
            Preset::from_hint(SubscriberHint {
                max_height: 1080,
                max_fps: 60,
                viewer_count: 2,
            }),
            Preset::FullHd60
        );
    }
}
