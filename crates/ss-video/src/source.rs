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
    /// Opaque native identifier. On macOS a display keeps it for as long as it
    /// is connected. Elsewhere a display's is its position in the list.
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
    /// Open the picked source, and never another screen that took its place.
    pub(crate) async fn open(
        &self,
        config: &mut moq_video::capture::Config,
    ) -> Result<moq_video::capture::Stream, Error> {
        #[cfg(target_os = "macos")]
        if self.kind == SourceKind::Display {
            let position = self.position().await?;
            config.source = moq_video::capture::Source::Display(
                moq_video::capture::DisplaySelection::new(position.clone()),
            );
            let stream = moq_video::capture::open(config).await?;
            // The screens may have changed while the capture was opening.
            if self.position().await? != position {
                return Err(Error::SourceEnded);
            }
            return Ok(stream);
        }
        config.source = self.native();
        Ok(moq_video::capture::open(config).await?)
    }

    /// The window's or display's size right now, if it is still there.
    #[cfg(target_os = "macos")]
    pub(crate) async fn size(&self) -> Option<moq_video::Size> {
        let (width, height) = if self.kind == SourceKind::Display {
            let displays = moq_video::capture::displays().await.ok()?;
            let display = displays
                .into_iter()
                .find(|display| display_id(&display.name) == Some(&self.id))?;
            (display.width, display.height)
        } else {
            let windows = moq_video::capture::windows().await.ok()?;
            let window = windows.into_iter().find(|window| window.id == self.id)?;
            (window.width, window.height)
        };
        Some(moq_video::Size::new(width, height))
    }

    /// Where a display is in the capture library's list right now.
    #[cfg(target_os = "macos")]
    async fn position(&self) -> Result<String, Error> {
        let displays = moq_video::capture::displays().await?;
        position(&self.id, displays.into_iter().map(|d| (d.name, d.id))).ok_or(Error::SourceEnded)
    }

    fn native(&self) -> moq_video::capture::Source {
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
    #[cfg(target_os = "macos")]
    let displays = displays.map(|displays| {
        let displays = displays.into_iter().filter_map(with_display_id);
        displays.collect::<Vec<_>>()
    });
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

/// The `CGDirectDisplayID` in a name such as "Display 2".
#[cfg(target_os = "macos")]
fn display_id(name: &str) -> Option<&str> {
    name.strip_prefix("Display ")
        .filter(|id| id.parse::<u32>().is_ok())
}

/// Replace a display's position with its ID, which only the name tells.
#[cfg(target_os = "macos")]
fn with_display_id(
    mut display: moq_video::capture::Display,
) -> Option<moq_video::capture::Display> {
    display.id = display_id(&display.name)?.to_owned();
    Some(display)
}

#[cfg(target_os = "macos")]
fn position(id: &str, displays: impl IntoIterator<Item = (String, String)>) -> Option<String> {
    displays
        .into_iter()
        .find(|(name, _)| display_id(name) == Some(id))
        .map(|(_, position)| position)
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
    config.width = Some(width);
    config.height = Some(height);
    config.framerate = Some(moq_video::FrameRate::new(5, 1)?);
    config.cursor = moq_video::capture::Cursor::Hidden;
    let mut stream = source.open(&mut config).await?;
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

    #[cfg(target_os = "macos")]
    #[test]
    fn a_display_keeps_its_id_when_the_list_moves() {
        let list = |ids: &[u32]| -> Vec<_> {
            ids.iter()
                .enumerate()
                .map(|(at, id)| (format!("Display {id}"), at.to_string()))
                .collect()
        };
        assert_eq!(position("5", list(&[1, 5, 7])).as_deref(), Some("1"));
        // Display 1 was unplugged. Position 1 is now another screen.
        assert_eq!(position("5", list(&[5, 7])).as_deref(), Some("0"));
        assert_eq!(position("5", list(&[1, 7])), None);
        assert_eq!(display_id("Display 5"), Some("5"));
        assert_eq!(display_id("Studio Display"), None);
    }

    #[cfg(target_os = "macos")]
    #[tokio::test]
    #[ignore = "requires screen-recording permission and an interactive desktop"]
    async fn every_display_opens_by_its_own_id() {
        let mut displays = list_sources().await.unwrap();
        displays.retain(|source| source.kind == SourceKind::Display);
        assert_ne!(displays, []);
        for display in &mut displays {
            assert_eq!(display_id(&display.label), Some(display.id.as_str()));
            thumbnail(display).await.unwrap();
        }
        let mut gone = displays.remove(0);
        gone.id = "4000000000".into();
        assert!(matches!(thumbnail(&gone).await, Err(Error::SourceEnded)));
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
