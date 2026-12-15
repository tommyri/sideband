use super::{Child, Rect};
use gtk::{gdk, prelude::*};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    ptr::NonNull,
    sync::atomic::{AtomicU64, Ordering},
};
use tauri::Manager;
use wgpu::rwh::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WaylandDisplayHandle,
    WaylandWindowHandle, WindowHandle, XlibDisplayHandle, XlibWindowHandle,
};

// GDK objects stay on the GTK thread. Only the lookup key leaves it.
thread_local! {
    static WINDOWS: RefCell<BTreeMap<u64, gdk::Window>> = const {RefCell::new(BTreeMap::new())};
}
pub(super) struct View {
    id: u64,
    app: tauri::AppHandle,
    pub(super) wayland: bool,
}

impl View {
    pub(super) fn attach(window: &tauri::Window) -> Result<Self, String> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let parent = window
            .gtk_window()
            .map_err(|e| e.to_string())?
            .window()
            .ok_or("No GTK content window")?;
        let wayland = match parent.display().type_().name() {
            "GdkWaylandDisplay" => true,
            "GdkX11Display" => false,
            _ => return Err("Unsupported GTK display".into()),
        };
        let child = gdk::Window::new(
            Some(&parent),
            &gdk::WindowAttr {
                window_type: if wayland {
                    gdk::WindowType::Subsurface
                } else {
                    gdk::WindowType::Child
                },
                width: 1,
                height: 1,
                ..Default::default()
            },
        );
        if !wayland && !child.ensure_native() {
            return Err("No native X11 video window".into());
        }
        child.set_pass_through(true);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        WINDOWS.with(|windows| windows.borrow_mut().insert(id, child));
        Ok(Self {
            id,
            app: window.app_handle().clone(),
            wayland,
        })
    }

    fn window(&self) -> Result<gdk::Window, HandleError> {
        WINDOWS
            .with(|windows| windows.borrow().get(&self.id).cloned())
            .ok_or(HandleError::Unavailable)
    }

    pub(super) fn place(&self, rect: Option<Rect>) -> Result<(), String> {
        let window = self.window().map_err(|e| e.to_string())?;
        if let Some(r) = rect {
            let scale = window.scale_factor().max(1).unsigned_abs();
            let unit = |n| i32::try_from(n).map_err(|_| "Invalid video bounds");
            let (x, y) = (r.x.div_ceil(scale), r.y.div_ceil(scale));
            let right = (r.x + r.width) / scale;
            let bottom = (r.y + r.height) / scale;
            if right <= x || bottom <= y {
                return Err("Video area too small".into());
            }
            window.move_resize(unit(x)?, unit(y)?, unit(right - x)?, unit(bottom - y)?);
            window.show();
            window.raise();
        } else if !self.wayland {
            window.hide();
        }
        Ok(())
    }
}

impl Drop for View {
    #[allow(
        unsafe_code,
        reason = "GDK consumes the owning reference when destroying a native child"
    )]
    fn drop(&mut self) {
        use gtk::glib::translate::IntoGlibPtr;
        let id = self.id;
        let _ = self.app.run_on_main_thread(move || {
            let child = WINDOWS.with(|windows| windows.borrow_mut().remove(&id));
            if let Some(child) = child {
                // SAFETY: the final surface reference has been released and
                // this transfers the owned GdkWindow reference on the GTK thread.
                unsafe {
                    gdk::ffi::gdk_window_destroy(child.into_glib_ptr());
                }
            }
        });
    }
}

impl HasWindowHandle for Child {
    #[allow(
        unsafe_code,
        reason = "Expose the retained native GTK child to wgpu on the UI thread"
    )]
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let win = self.view.window()?;
        // SAFETY: the checked display backend matches the GDK window. The
        // owning child lives until the wgpu surface is dropped.
        unsafe {
            let raw = if self.view.wayland {
                let surface =
                    gdk_wayland_sys::gdk_wayland_window_get_wl_surface(win.as_ptr().cast());
                WaylandWindowHandle::new(NonNull::new(surface).ok_or(HandleError::Unavailable)?)
                    .into()
            } else {
                let xid = gdk_x11_sys::gdk_x11_window_get_xid(win.as_ptr().cast());
                if xid == 0 {
                    return Err(HandleError::Unavailable);
                }
                XlibWindowHandle::new(xid).into()
            };
            Ok(WindowHandle::borrow_raw(raw))
        }
    }
}
impl HasDisplayHandle for Child {
    #[allow(
        unsafe_code,
        reason = "Borrow the display associated with the retained child"
    )]
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        let display = self.view.window()?.display();
        // SAFETY: the backend was checked when the child was created. The
        // GDK window retains this display throughout the surface lifetime.
        unsafe {
            let raw = if self.view.wayland {
                let ptr =
                    gdk_wayland_sys::gdk_wayland_display_get_wl_display(display.as_ptr().cast());
                WaylandDisplayHandle::new(NonNull::new(ptr).ok_or(HandleError::Unavailable)?).into()
            } else {
                let ptr = gdk_x11_sys::gdk_x11_display_get_xdisplay(display.as_ptr().cast());
                XlibDisplayHandle::new(
                    Some(NonNull::new(ptr.cast()).ok_or(HandleError::Unavailable)?),
                    0,
                )
                .into()
            };
            Ok(DisplayHandle::borrow_raw(raw))
        }
    }
}
