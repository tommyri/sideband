//! Native screen capture and H.264 encoding, independent of transport.

pub mod decode;
#[cfg(feature = "render")]
pub use moq_video::render;
pub use moq_video::{Frame, Size, Surface};
mod h264;
mod preset;
#[cfg(feature = "capture")]
mod publisher;
pub mod rate;
#[cfg(feature = "capture")]
mod renditions;
#[cfg(feature = "capture")]
mod shape;
#[cfg(feature = "capture")]
mod source;

pub use preset::{Preset, PresetSupport, SubscriberHint};
#[cfg(feature = "capture")]
pub use publisher::{Publisher, PublisherConfig, SameSource};
#[cfg(feature = "capture")]
pub use renditions::{
    CodecInfo, EncodedFrame, EncoderConfig, EncoderProbe, EncoderStats, Encoders, LOW_BITRATE,
    LOW_FPS, LOW_GOP, LOW_HEIGHT, LOW_WIDTH, LowRendition, LowState, ProbeResult,
    RenditionCounters, RenditionInfo, Replacement,
};
#[cfg(feature = "capture")]
pub use source::{Source, SourceKind, Thumbnail, list_sources, thumbnail};

/// Package name for architecture checks.
pub const NAME: &str = env!("CARGO_PKG_NAME");

/// Screen capture and encoding failures.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Native capture or encoding failed.
    #[error(transparent)]
    Video(#[from] moq_video::Error),
    /// The encoder did not finish its startup check in time.
    #[error("encoder startup timed out")]
    EncoderTimeout,
    /// A frame-rate numerator or denominator is invalid.
    #[error(transparent)]
    Rate(#[from] moq_video::FrameRateError),
    /// The selected source stopped producing frames.
    #[error("capture source ended")]
    SourceEnded,
    /// The encoder emitted a non-IDR access unit before the first group.
    #[error("encoder output did not start with an H.264 IDR")]
    MissingKeyframe,
    /// The newly selected encoder did not yield a picture of the requested size.
    #[error("the first keyframe could not be decoded at the requested resolution")]
    UndecodablePicture,
}

#[cfg(feature = "capture")]
fn micros(at: moq_net::Timestamp) -> Result<u128, Error> {
    Ok(at.as_micros().map_err(moq_video::Error::from)?)
}
