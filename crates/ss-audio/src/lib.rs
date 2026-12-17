//! Voice capture, encode, receive, and playback.
//!
//! Device I/O, resampling, the Opus wrapper, the jitter buffer, and the
//! mixer live here. Nothing in this crate opens a socket.

pub mod app_audio;
pub mod codec;
pub mod device;
pub mod jitter;
pub mod mixer;
pub mod processing;
pub mod receive;
pub mod resample;
pub mod vad;

/// Package name. Dependents reference this so the crate graph stays linked.
pub const NAME: &str = "ss-audio";

/// Crates this layer is built on.
#[must_use]
pub const fn foundation() -> &'static [&'static str] {
    &[ss_core::NAME]
}

#[allow(unsafe_code)]
pub mod platform {
    //! Operating-system audio backends.
    //!
    //! `unsafe` is allowed in this module for CoreAudio, WASAPI, and
    //! PipeWire bindings. Every `unsafe` block needs a `// SAFETY:` comment.

    #[cfg(target_os = "macos")]
    pub(crate) mod macos;
    #[cfg(all(feature = "share-audio", target_os = "macos"))]
    mod macos_app_audio;
    #[cfg(all(
        feature = "share-audio",
        any(target_os = "macos", target_os = "windows")
    ))]
    pub mod share;
    #[cfg(all(feature = "share-audio", target_os = "windows"))]
    mod windows_app_audio;
    // Test Windows source identity and packet math on every test host without recording.
    #[cfg(all(test, not(target_os = "windows")))]
    #[path = "windows_app_audio/identity.rs"]
    mod windows_identity;
    #[cfg(all(test, not(target_os = "windows")))]
    #[path = "windows_app_audio/pcm.rs"]
    mod windows_pcm;
}

#[cfg(test)]
mod tests {
    #[test]
    fn name_matches_package() {
        assert_eq!(crate::NAME, env!("CARGO_PKG_NAME"));
    }

    #[test]
    fn sits_on_core() {
        assert_eq!(crate::foundation(), ["ss-core"]);
    }
}
