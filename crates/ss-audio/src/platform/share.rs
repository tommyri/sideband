//! Only the backend for the target OS can open a capture.
#[cfg(target_os = "macos")]
pub use super::macos_app_audio::{Capture, Target as Window, display_available, window_identity};
#[cfg(target_os = "windows")]
pub use super::windows_app_audio::{Capture, Window, display_available};

/// Local, intentionally identity-free reasons to continue with video only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// This OS or application bundle cannot request process audio.
    #[error("shared audio capture is unavailable")]
    Unavailable,
    /// The operating system reported a permission error.
    #[error("access to shared sound was denied")]
    Denied,
    /// The publisher cannot send sound in this voice room.
    #[error("sharing sound is restricted")]
    Restricted,
    /// The chosen application or window no longer matches.
    #[error("the selected audio source is unavailable")]
    SourceLost,
    /// The native capture did not start or stopped working.
    #[error("shared audio capture failed")]
    Capture,
    /// The device did not supply the required stream format.
    #[error("unsupported shared audio format")]
    Format,
}
