//! A picker entry may carry a native window identity. Only a boolean
//! crosses the picker bridge. No audio is opened for a preview.
use serde::{Serialize, Serializer};
use ss_client_core::media::{ScreenShareError, ScreenShareHandle, ScreenShareSession};
use ss_video::{PublisherConfig, Source};
#[cfg(target_os = "macos")]
use {
    ss_client_core::media::{AppAudioControl, AppAudioError, AppAudioTarget},
    std::sync::Arc,
};

#[derive(Clone, Default)]
pub(super) enum Scope {
    #[default]
    VideoOnly,
    #[cfg(target_os = "macos")]
    Window(AppAudioTarget),
}

impl Scope {
    pub fn resolve(source: &Source) -> Self {
        #[cfg(target_os = "macos")]
        if source.kind == ss_video::SourceKind::Window
            && let Some(name) = source.app.as_deref()
            && let Ok(window) = source.id.parse()
            && let Some(target) = AppAudioTarget::for_window(window)
            && target.has_name(name)
        {
            return Self::Window(target);
        }
        // Never substitute a monitor mix or a different application.
        // A display needs guaranteed exclusion of Sideband and its helpers.
        #[cfg(not(target_os = "macos"))]
        let _ = source;
        Self::VideoOnly
    }

    pub fn available(&self) -> bool {
        !matches!(self, Self::VideoOnly)
    }

    pub async fn start(
        &self,
        handle: ScreenShareHandle,
        config: PublisherConfig,
    ) -> Result<ScreenShareSession, ScreenShareError> {
        let (session, _) = match self {
            Self::VideoOnly => ScreenShareSession::start_owned(handle, config).await?,
            #[cfg(target_os = "macos")]
            Self::Window(target) => {
                ScreenShareSession::start_owned_with_app_audio(handle, config, target.clone())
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
    #[cfg(target_os = "macos")]
    Failed(AppAudioError),
    #[cfg(target_os = "macos")]
    Capture(Arc<AppAudioControl>),
}

impl Live {
    pub fn attach(session: &ScreenShareSession) -> Self {
        #[cfg(target_os = "macos")]
        {
            if let Some(control) = session.app_audio_control() {
                return Self::Capture(control);
            }
            if let Some(Err(error)) = session.app_audio_status() {
                return Self::Failed(error);
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = session;
        Self::Off
    }

    pub fn stop(&self) {
        #[cfg(target_os = "macos")]
        if let Self::Capture(control) = self {
            control.stop();
        }
    }

    // Read at snapshot time, independently of video frame delivery.
    fn status(&self) -> &'static str {
        #[cfg(target_os = "macos")]
        {
            let failure = match self {
                Self::Off => return "off",
                Self::Failed(error) => *error,
                Self::Capture(control) => match control.status() {
                    None => return "off",
                    Some(Ok(())) => return "on",
                    Some(Err(error)) => error,
                },
            };
            match failure {
                AppAudioError::Denied => "denied",
                AppAudioError::Restricted => "restricted",
                _ => "lost",
            }
        }
        #[cfg(not(target_os = "macos"))]
        "off"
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
    fn no_display_portal_or_anonymous_window_can_inherit_an_app() {
        for kind in [
            ss_video::SourceKind::Display,
            ss_video::SourceKind::Portal,
            ss_video::SourceKind::Window,
        ] {
            let source = Source {
                kind,
                id: "8".into(),
                app: None,
                label: "Test".into(),
                width: 800,
                height: 600,
            };
            assert!(!Scope::resolve(&source).available());
        }
        assert_eq!(Live::Off.status(), "off");
    }

    #[cfg(target_os = "macos")]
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
