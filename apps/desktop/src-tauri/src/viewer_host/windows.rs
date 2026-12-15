use super::{Child, Rect};
use std::num::NonZeroIsize;
use tauri::Manager;
use wgpu::rwh::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, Win32WindowHandle, WindowHandle,
};
use windows::{
    Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, HWND_TOP, SWP_HIDEWINDOW, SWP_NOACTIVATE,
            SWP_SHOWWINDOW, SetWindowPos, WINDOW_EX_STYLE, WS_CHILD, WS_CLIPSIBLINGS, WS_DISABLED,
        },
    },
    core::w,
};

pub(super) struct View {
    handle: NonZeroIsize,
    app: tauri::AppHandle,
}

impl View {
    #[allow(
        unsafe_code,
        reason = "Win32 owns this non-interactive child until teardown on the GUI thread"
    )]
    pub(super) fn attach(window: &tauri::Window) -> Result<Self, String> {
        let parent = window.hwnd().map_err(|e| e.to_string())?;
        // SAFETY: STATIC is a built-in class, the parent is the live Tauri
        // content window and there are no pointers to callback data.
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                None,
                WS_CHILD | WS_CLIPSIBLINGS | WS_DISABLED,
                0,
                0,
                1,
                1,
                Some(parent),
                None,
                None,
                None,
            )
        }
        .map_err(|e| e.to_string())?;
        Ok(Self {
            handle: NonZeroIsize::new(hwnd.0 as isize).ok_or("Invalid video window")?,
            app: window.app_handle().clone(),
        })
    }

    #[allow(
        unsafe_code,
        reason = "Position the owned child HWND in physical client coordinates"
    )]
    pub(super) fn place(&self, rect: Option<Rect>) -> Result<(), String> {
        let (x, y, width, height, show) = if let Some(r) = rect {
            let pixel = |n| i32::try_from(n).map_err(|_| "Invalid video bounds");
            (
                pixel(r.x)?,
                pixel(r.y)?,
                pixel(r.width)?,
                pixel(r.height)?,
                SWP_SHOWWINDOW,
            )
        } else {
            (0, 0, 1, 1, SWP_HIDEWINDOW)
        };
        // SAFETY: the handle belongs to this view. Moving it never activates
        // it or takes keyboard focus from the containing webview.
        unsafe {
            SetWindowPos(
                HWND(self.handle.get() as _),
                Some(HWND_TOP),
                x,
                y,
                width,
                height,
                SWP_NOACTIVATE | show,
            )
        }
        .map_err(|e| e.to_string())
    }
}

impl Drop for View {
    #[allow(
        unsafe_code,
        reason = "DestroyWindow must run on the creating GUI thread"
    )]
    fn drop(&mut self) {
        let handle = self.handle;
        let _ = self.app.run_on_main_thread(move || {
            // SAFETY: this is the final owner, after the GPU surface has gone.
            let _ = unsafe { DestroyWindow(HWND(handle.get() as _)) };
        });
    }
}

impl HasWindowHandle for Child {
    #[allow(
        unsafe_code,
        reason = "The surface retains this child for the lifetime of the borrow"
    )]
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let handle = Win32WindowHandle::new(self.view.handle);
        // SAFETY: only the owning View can release this handle.
        Ok(unsafe { WindowHandle::borrow_raw(handle.into()) })
    }
}

impl HasDisplayHandle for Child {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::windows())
    }
}
