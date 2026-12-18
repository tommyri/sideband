//! A picker entry may carry a display or window grant. Only a boolean
//! crosses the picker bridge. No audio is opened for a preview.
use serde::{Serialize, Serializer};
use ss_client_core::media::{ScreenShareError, ScreenShareHandle, ScreenShareSession};
use ss_video::{PublisherConfig, Source};
#[cfg(any(target_os = "macos", target_os = "windows"))]
use {
    ss_client_core::media::{AppAudioControl, AppAudioError, AppAudioTarget},
    std::sync::Arc,
};

#[derive(Clone, Default)]
pub(super) enum Scope {
    #[default]
    VideoOnly,
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    Selected(AppAudioTarget),
}

impl Scope {
    pub fn resolve(source: &Source) -> Self {
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        if let Some(target) = AppAudioTarget::resolve(source) {
            return Self::Selected(target);
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let _ = source;
        Self::VideoOnly
    }

    pub fn available(&self) -> bool {
        !matches!(self, Self::VideoOnly)
    }

    pub fn same_app(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::VideoOnly, _) => false,
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            (_, Self::VideoOnly) => false,
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            (Self::Selected(a), Self::Selected(b)) => a.same_app(b),
        }
    }

    pub async fn start(
        &self,
        handle: ScreenShareHandle,
        config: PublisherConfig,
        resume: Option<u32>,
        permitted: impl Fn() -> bool,
    ) -> Result<ScreenShareSession, ScreenShareError> {
        let (session, _) = match self {
            Self::VideoOnly => {
                ScreenShareSession::start_owned(handle, config, resume, permitted).await?
            }
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            Self::Selected(target) => {
                ScreenShareSession::start_owned_with_app_audio(
                    handle,
                    config,
                    target.clone(),
                    resume,
                    permitted,
                )
                .await?
            }
        };
        Ok(session)
    }
}

#[derive(Clone, Default)]
pub(super) enum Live {
    #[default]
    Off,
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    Failed(AppAudioError),
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    Capture(Arc<AppAudioControl>),
}

impl Live {
    pub fn attach(session: &ScreenShareSession) -> Self {
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            if let Some(control) = session.app_audio_control() {
                return Self::Capture(control);
            }
            if let Some(Err(error)) = session.app_audio_status() {
                return Self::Failed(error);
            }
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let _ = session;
        Self::Off
    }

    pub fn stop(&self) {
        match self {
            Self::Off => {}
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            Self::Failed(_) => {}
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            Self::Capture(control) => control.stop(),
        }
    }

    // Read at snapshot time, independently of video frame delivery.
    pub fn status(&self) -> &'static str {
        match self {
            Self::Off => "off",
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            Self::Failed(error) => failure_status(*error),
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            Self::Capture(control) => match control.status() {
                None => "off",
                Some(Ok(())) => "on",
                Some(Err(error)) => failure_status(error),
            },
        }
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn failure_status(error: AppAudioError) -> &'static str {
    match error {
        AppAudioError::Denied => "denied",
        AppAudioError::Restricted => "restricted",
        _ => "lost",
    }
}

impl Serialize for Live {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.status())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_invalid_display_portal_or_anonymous_window_can_grant_audio() {
        for kind in [
            ss_video::SourceKind::Display,
            ss_video::SourceKind::Portal,
            ss_video::SourceKind::Window,
        ] {
            let source = Source {
                kind,
                id: "invalid".into(),
                app: None,
                label: "Test".into(),
                width: 800,
                height: 600,
            };
            assert!(!Scope::resolve(&source).available());
        }
        assert_eq!(Live::Off.status(), "off");
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    #[test]
    fn failures_have_only_local_categories() {
        assert_eq!(Live::Failed(AppAudioError::Denied).status(), "denied");
        assert_eq!(
            Live::Failed(AppAudioError::Restricted).status(),
            "restricted"
        );
        assert_eq!(Live::Failed(AppAudioError::Format).status(), "lost");
        assert_eq!(Live::Failed(AppAudioError::SourceLost).status(), "lost");
    }
}
