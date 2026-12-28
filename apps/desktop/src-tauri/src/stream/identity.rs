//! Keep picker identity on the native side, even for a silent publication.
use ss_video::{Source, SourceKind};

#[cfg(target_os = "macos")]
type Owner = (i32, u64);
#[cfg(target_os = "windows")]
type Owner = ss_audio::platform::share::Window;
#[cfg(target_os = "linux")]
type Owner = (u32, Option<u32>);

/// The display ID with its vendor, model and serial number.
#[cfg(target_os = "macos")]
type Screen = [u32; 4];
#[cfg(not(target_os = "macos"))]
type Screen = usize;

#[derive(Clone)]
pub(super) enum Identity {
    Window(Option<Owner>),
    Display(Option<Screen>),
    Portal,
}

impl Identity {
    pub fn bind(source: &Source) -> Self {
        match source.kind {
            SourceKind::Window => Self::Window(window(&source.id).map(|w| w.0)),
            SourceKind::Display => Self::Display(display(&source.id)),
            SourceKind::Portal => Self::Portal,
        }
    }

    pub fn unavailable(&self, source: &Source) -> Option<&'static str> {
        #[cfg(target_os = "macos")]
        if !objc2_core_graphics::CGPreflightScreenCaptureAccess() {
            return Some("access");
        }
        match self {
            Self::Window(saved) => match window(&source.id) {
                Some((current, true)) if Some(&current) == saved.as_ref() => None,
                Some((current, false)) if Some(&current) == saved.as_ref() => Some("minimized"),
                _ => Some("closed"),
            },
            Self::Display(saved) if saved.is_none() || *saved != display(&source.id) => {
                Some("closed")
            }
            Self::Display(_) | Self::Portal => None,
        }
    }
}
#[cfg(target_os = "macos")]
use ss_audio::platform::share::window_identity as window;
// macOS can give an ID to another monitor later, so compare the hardware too.
#[cfg(target_os = "macos")]
fn display(id: &str) -> Option<Screen> {
    use objc2_core_graphics::{CGDisplayModelNumber, CGDisplaySerialNumber, CGDisplayVendorNumber};
    let id = id.parse::<u32>().ok()?;
    connected_displays().contains(&id).then(|| {
        [
            id,
            CGDisplayVendorNumber(id),
            CGDisplayModelNumber(id),
            CGDisplaySerialNumber(id),
        ]
    })
}

/// Includes sleeping screens. `CGDisplayIsActive` can't be used here, since it
/// also returns a nonzero value for an ID that doesn't exist.
#[cfg(target_os = "macos")]
#[allow(
    unsafe_code,
    reason = "Core Graphics fills a borrowed list synchronously"
)]
fn connected_displays() -> Vec<u32> {
    use objc2_core_graphics::{CGError, CGGetOnlineDisplayList};
    let mut ids = vec![0; 32];
    let mut count = 0;
    // SAFETY: the list holds as many IDs as the call is told, and both
    // pointers outlive it.
    let result = unsafe { CGGetOnlineDisplayList(32, ids.as_mut_ptr(), &raw mut count) };
    ids.truncate(if result == CGError::Success {
        count as usize
    } else {
        0
    });
    ids
}

#[cfg(target_os = "macos")]
#[test]
fn a_display_is_recognized_by_its_id_and_not_its_position() {
    let source = |id: u32| Source {
        id: id.to_string(),
        label: format!("Screen {id}"),
        app: None,
        kind: SourceKind::Display,
        width: 1,
        height: 1,
    };
    for id in connected_displays() {
        assert_eq!(display(&id.to_string()).unwrap()[0], id);
        // Another monitor took over the ID.
        let other = Identity::Display(Some([id, 0, 0, 0]));
        assert_eq!(other.unavailable(&source(id)).map(|_| ()), Some(()));
    }
    for missing in ["0", "4000000000", "x"] {
        assert_eq!(display(missing), None);
    }
}
#[cfg(target_os = "windows")]
fn window(id: &str) -> Option<(Owner, bool)> {
    Owner::identity(id)
}

// WGC selects by enumeration index. Remember the native monitor handle so
// disconnecting a monitor never implicitly selects the next one at that index.
#[cfg(target_os = "windows")]
#[allow(
    unsafe_code,
    reason = "Synchronous GDI monitor enumeration uses a borrowed context"
)]
fn display(id: &str) -> Option<usize> {
    use windows::{
        Win32::{
            Foundation::{LPARAM, RECT},
            Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO},
            UI::WindowsAndMessaging::MONITORINFOF_PRIMARY,
        },
        core::BOOL,
    };
    unsafe extern "system" fn collect(
        monitor: HMONITOR,
        _: HDC,
        _: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        // SAFETY: EnumDisplayMonitors invokes this synchronously with our vector.
        unsafe {
            (*(data.0 as *mut Vec<HMONITOR>)).push(monitor);
        }
        BOOL(1)
    }
    let index = id.strip_prefix("display:")?.parse::<usize>().ok()?;
    let mut handles: Vec<HMONITOR> = Vec::new();
    // SAFETY: the vector outlives all callbacks.
    unsafe {
        EnumDisplayMonitors(
            None,
            None,
            Some(collect),
            LPARAM((&raw mut handles) as isize),
        )
    }
    .ok()
    .ok()?;
    let mut monitors = Vec::with_capacity(handles.len());
    for handle in handles {
        let mut info = MONITORINFO {
            cbSize: u32::try_from(size_of::<MONITORINFO>()).ok()?,
            ..Default::default()
        };
        // SAFETY: handle was just enumerated and info is the declared size.
        unsafe { GetMonitorInfoW(handle, &raw mut info) }
            .ok()
            .ok()?;
        monitors.push((handle.0 as usize, info.dwFlags & MONITORINFOF_PRIMARY != 0));
    }
    capture_monitor(&mut monitors, index)
}

// moq-video's WGC backend puts the primary monitor first, preserving GDI
// order for the rest. Comparing a raw GDI index can guard the wrong screen.
#[cfg(any(target_os = "windows", test))]
fn capture_monitor(monitors: &mut [(usize, bool)], index: usize) -> Option<usize> {
    monitors.sort_by_key(|&(_, primary)| !primary);
    monitors.get(index).map(|&(handle, _)| handle)
}

#[test]
fn identity_tracks_the_screen_selected_by_wgc_after_monitor_changes() {
    let mut initial = [(77, false), (88, false), (11, true)];
    assert_eq!(capture_monitor(&mut initial, 0), Some(11));
    assert_eq!(capture_monitor(&mut initial, 1), Some(77));
    assert_eq!(capture_monitor(&mut initial, 2), Some(88));
    let mut disconnected = [(88, false), (11, true)];
    assert_ne!(capture_monitor(&mut disconnected, 1), Some(77));
    assert_eq!(capture_monitor(&mut disconnected, 2), None);
}
#[cfg(target_os = "linux")]
fn window(id: &str) -> Option<(Owner, bool)> {
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, MapState};
    let id = id.strip_prefix("x11:")?.parse().ok()?;
    let (conn, _) = x11rb::connect(None).ok()?;
    let attr = conn.get_window_attributes(id).ok()?.reply().ok()?;
    let key = conn
        .intern_atom(true, b"_NET_WM_PID")
        .ok()?
        .reply()
        .ok()?
        .atom;
    let pid = (key != 0)
        .then(|| {
            conn.get_property(false, id, key, AtomEnum::CARDINAL, 0, 1)
                .ok()?
                .reply()
                .ok()?
                .value32()?
                .next()
        })
        .flatten();
    Some(((attr.visual, pid), attr.map_state == MapState::VIEWABLE))
}
#[cfg(target_os = "linux")]
fn display(id: &str) -> Option<usize> {
    // X11 capture selects by position in this list. A monitor's name is the
    // connector it uses. Wayland always reopens the portal.
    use x11rb::{connection::Connection, protocol::randr::ConnectionExt};
    let index = id.strip_prefix("x11:")?.parse::<usize>().ok()?;
    let (conn, screen) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots.get(screen)?.root;
    let monitors = conn
        .randr_get_monitors(root, true)
        .ok()
        .and_then(|request| request.reply().ok())
        .map(|reply| reply.monitors)
        .unwrap_or_default();
    if monitors.is_empty() {
        // Without RandR, capture offers the whole desktop as one display.
        return (index == 0).then_some(root as usize);
    }
    monitors.get(index).map(|monitor| monitor.name as usize)
}
