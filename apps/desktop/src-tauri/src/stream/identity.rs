//! Keep picker identity on the native side, even for a silent publication.
use ss_video::{Source, SourceKind};

#[cfg(target_os = "macos")]
type Owner = (i32, u64);
#[cfg(target_os = "windows")]
type Owner = ss_audio::platform::share::Window;
#[cfg(target_os = "linux")]
type Owner = (u32, Option<u32>);

#[derive(Clone)]
pub(super) enum Identity {
    Window(Option<Owner>),
    Display(Option<usize>),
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
#[cfg(target_os = "macos")]
fn display(id: &str) -> Option<usize> {
    let id = id.parse::<u32>().ok()?;
    objc2_core_graphics::CGDisplayIsActive(id).then_some(id as usize)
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
            Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR},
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
            (*(data.0 as *mut Vec<usize>)).push(monitor.0 as usize);
        }
        BOOL(1)
    }
    let index = id.strip_prefix("display:")?.parse::<usize>().ok()?;
    let mut handles: Vec<usize> = Vec::new();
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
    handles.get(index).copied()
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
fn display(_id: &str) -> Option<usize> {
    // X11 capture uses the root window. Wayland always reopens the portal.
    use x11rb::connection::Connection;
    let (conn, screen) = x11rb::connect(None).ok()?;
    Some(conn.setup().roots.get(screen)?.root as usize)
}
