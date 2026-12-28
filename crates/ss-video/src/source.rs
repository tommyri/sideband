//! Source picker metadata and thumbnails.

use crate::Error;

/// Kind of shareable source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceKind {
    /// A whole display.
    Display,
    /// One application window.
    Window,
    /// A compositor-owned picker, used by the Wayland portal.
    Portal,
}

/// A display or window offered to the source picker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    /// Opaque native identifier.
    pub id: String,
    /// User-visible display or window name.
    pub label: String,
    /// Application name for a window, if the platform supplies it.
    pub app: Option<String>,
    /// Source kind.
    pub kind: SourceKind,
    /// Native width before preset scaling.
    pub width: u32,
    /// Native height before preset scaling.
    pub height: u32,
}

impl Source {
    pub(crate) fn native(&self) -> moq_video::capture::Source {
        use moq_video::capture::Source as Capture;
        match self.kind {
            SourceKind::Display => {
                Capture::Display(moq_video::capture::DisplaySelection::new(self.id.clone()))
            }
            SourceKind::Window => Capture::Window(self.id.clone()),
            // A new selection asks the user again for every share.
            #[cfg(all(target_os = "linux", feature = "pipewire"))]
            SourceKind::Portal => Capture::Portal(moq_video::capture::portal::Selection::new(
                moq_video::capture::portal::Kind::Screen,
            )),
            #[cfg(not(all(target_os = "linux", feature = "pipewire")))]
            SourceKind::Portal => Capture::Display(moq_video::capture::DisplaySelection::default()),
        }
    }
}

/// Tightly packed RGBA source preview.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thumbnail {
    /// Pixel width.
    pub width: u32,
    /// Pixel height.
    pub height: u32,
    /// RGBA8 rows, `width * 4` bytes each.
    pub rgba: Vec<u8>,
}

/// List displays and on-screen windows. Permission failures remain explicit.
pub async fn list_sources() -> Result<Vec<Source>, Error> {
    // XWayland may also have DISPLAY set. The compositor owns selection
    // for the whole desktop, including windows invisible to X11.
    #[cfg(target_os = "linux")]
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        return Ok(vec![Source {
            id: "portal".into(),
            label: "System picker".into(),
            app: None,
            kind: SourceKind::Portal,
            width: 0,
            height: 0,
        }]);
    }
    let (displays, windows) = tokio::join!(
        moq_video::capture::displays(),
        moq_video::capture::windows()
    );
    let mut sources = displays?
        .into_iter()
        .map(|display| Source {
            id: display.id,
            label: display.name,
            app: None,
            kind: SourceKind::Display,
            width: display.width,
            height: display.height,
        })
        .collect::<Vec<_>>();
    sources.extend(windows?.into_iter().filter_map(|window| {
        window_source(
            window.id,
            &window.title,
            &window.app,
            (window.width, window.height),
        )
    }));
    Ok(sources)
}

fn window_source(
    id: String,
    title: &str,
    app: &str,
    (width, height): (u32, u32),
) -> Option<Source> {
    let title = title.trim();
    let app = app.trim();
    if title.is_empty() || width == 0 || height == 0 {
        return None;
    }
    Some(Source {
        id,
        label: title.to_owned(),
        app: (!app.is_empty()).then(|| app.to_owned()),
        kind: SourceKind::Window,
        width,
        height,
    })
}

/// Capture one frame and return a preview bounded to 320 pixels on either axis.
pub async fn thumbnail(source: &Source) -> Result<Thumbnail, Error> {
    let (width, height) = thumbnail_size(source.width, source.height);
    let mut config = moq_video::capture::Config::default();
    config.source = source.native();
    config.width = Some(width);
    config.height = Some(height);
    config.framerate = Some(moq_video::FrameRate::new(5, 1)?);
    config.cursor = moq_video::capture::Cursor::Hidden;
    let mut stream = moq_video::capture::open(&config).await?;
    let frame = stream.read().await?.ok_or(Error::SourceEnded)?;
    let size = moq_video::Size::new(width, height);
    let frame = frame.resize(size, &moq_video::resize::Config::default())?;
    let rgba = frame
        .surface
        .to_rgba(&moq_video::convert::Config::default())?;
    Ok(Thumbnail {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_data(),
    })
}

fn thumbnail_size(width: u32, height: u32) -> (u32, u32) {
    if width == 0 || height == 0 {
        return (320, 180);
    }
    let scale = |axis: u32| {
        let value = u64::from(axis) * 320 / u64::from(width.max(height));
        u32::try_from(value).expect("bounded by 320").max(2) & !1
    };
    (scale(width), scale(height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbnail_geometry_is_even_and_keeps_aspect() {
        assert_eq!(thumbnail_size(1920, 1080), (320, 180));
        assert_eq!(thumbnail_size(768, 1024), (240, 320));
        assert_eq!(thumbnail_size(1, u32::MAX), (2, 320));
        assert_eq!(thumbnail_size(0, 0), (320, 180));
    }

    #[test]
    fn only_named_windows_with_area_are_offered() {
        let window = |title: &str, width, height| {
            window_source("42".into(), title, " Studio ", (width, height))
        };
        assert!(window(" ", 800, 600).is_none());
        assert!(window("Mixer", 0, 600).is_none());
        assert!(window("Mixer", 800, 0).is_none());
        let source = window(" Mix — 1 ", 800, 600).unwrap();
        assert_eq!(source.label, "Mix — 1");
        assert_eq!(source.app.as_deref(), Some("Studio"));
    }

    #[tokio::test]
    #[ignore = "requires screen-recording permission and an interactive desktop"]
    async fn lists_sources_and_captures_a_thumbnail() {
        let sources = list_sources().await.unwrap();
        let source = sources.first().expect("at least one shareable source");
        let preview = thumbnail(source).await.unwrap();
        assert_eq!(
            preview.rgba.len(),
            preview.width as usize * preview.height as usize * 4
        );
    }
}
