use super::{Child, Rect};
use std::{cell::RefCell, collections::BTreeMap, num::NonZeroIsize, time::Instant};
use tauri::{Emitter, Manager};
use wgpu::rwh::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, Win32WindowHandle, WindowHandle,
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        UI::{
            Input::KeyboardAndMouse::GetDoubleClickTime,
            Shell::{DefSubclassProc, SetWindowSubclass},
            WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, GetSystemMetrics, HTCLIENT, HWND_TOP,
                SM_CXDOUBLECLK, SM_CYDOUBLECLK, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_SHOWWINDOW,
                SetWindowPos, WINDOW_EX_STYLE, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
                WM_MOUSEWHEEL, WM_NCDESTROY, WM_NCHITTEST, WS_CHILD, WS_CLIPSIBLINGS,
            },
        },
    },
    core::w,
};

pub(super) struct View {
    handle: NonZeroIsize,
    app: tauri::AppHandle,
}

// The WebView2 renderer and this HWND need not share an input thread.
// Route only local picture activity, never pointer coordinates, to React.
struct Clicks {
    app: tauri::AppHandle,
    label: String,
    last: Option<(Instant, i32, i32)>,
    wheel: i32,
    activity: Option<Instant>,
}

thread_local! {
    static CLICKS: RefCell<BTreeMap<isize, Clicks>> = const { RefCell::new(BTreeMap::new()) };
}

impl Child {
    #[allow(
        unsafe_code,
        reason = "Install a child-window procedure on its owning thread"
    )]
    pub(crate) fn route_clicks(&self, label: &str) -> Result<(), String> {
        let handle = self.view.handle.get();
        // SAFETY: called immediately after creating the child on the UI
        // thread. No pointer or borrowed Rust state escapes this call.
        unsafe { SetWindowSubclass(HWND(handle as _), Some(picture_event), 1, 0) }
            .ok()
            .map_err(|e| e.to_string())?;
        CLICKS.with_borrow_mut(|map| {
            map.insert(
                handle,
                Clicks {
                    app: self.view.app.clone(),
                    label: label.to_owned(),
                    last: None,
                    wheel: 0,
                    activity: None,
                },
            )
        });
        Ok(())
    }
}

#[allow(
    unsafe_code,
    reason = "Win32 dispatches the subclass on the GUI thread"
)]
unsafe extern "system" fn picture_event(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    let id = hwnd.0 as isize;
    match msg {
        WM_NCHITTEST => return LRESULT(isize::try_from(HTCLIENT).unwrap_or(1)),
        WM_NCDESTROY => {
            CLICKS.with_borrow_mut(|map| map.remove(&id));
        }
        WM_MOUSEMOVE | WM_LBUTTONDOWN => {
            // The native child receives movement instead of the webview.
            // Wake the room toolbar without sending pointer data over IPC.
            let activity = CLICKS.with_borrow_mut(|map| {
                let clicks = map.get_mut(&id)?;
                if msg == WM_MOUSEMOVE
                    && clicks
                        .activity
                        .is_some_and(|last| last.elapsed().as_millis() < 100)
                {
                    return None;
                }
                clicks.activity = Some(Instant::now());
                Some(clicks.app.clone())
            });
            if let Some(app) = activity {
                let _ = app.emit_to("main", "ss://picture-activity", ());
            }
        }
        WM_MOUSEWHEEL => {
            let event = CLICKS.with_borrow_mut(|map| {
                let clicks = map.get_mut(&id)?;
                // The signed high word counts 120 units per wheel step.
                // Accumulate the smaller deltas from precision wheels.
                let [_, _, lo, hi, ..] = w.0.to_le_bytes();
                clicks.wheel -= i32::from(i16::from_le_bytes([lo, hi]));
                let steps = clicks.wheel / 120;
                clicks.wheel %= 120;
                (steps != 0).then(|| (clicks.app.clone(), clicks.label.clone(), steps))
            });
            if let Some((app, label, steps)) = event {
                let _ = app.emit_to("main", "ss://picture-scroll", (label, steps));
            }
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let event = CLICKS.with_borrow_mut(|map| {
                let clicks = map.get_mut(&id)?;
                let x = i32::try_from(l.0 & 0xffff).ok()?;
                let y = i32::try_from((l.0 >> 16) & 0xffff).ok()?;
                // SAFETY: the system metrics take no pointers and are safe to read here.
                let double = clicks.last.is_some_and(|(time, px, py)| unsafe {
                    time.elapsed().as_millis() <= u128::from(GetDoubleClickTime())
                        && (px - x).abs() * 2 <= GetSystemMetrics(SM_CXDOUBLECLK)
                        && (py - y).abs() * 2 <= GetSystemMetrics(SM_CYDOUBLECLK)
                });
                clicks.last = (!double).then(|| (Instant::now(), x, y));
                Some((clicks.app.clone(), clicks.label.clone(), double))
            });
            if let Some((app, label, double)) = event {
                let _ = app.emit_to("main", "ss://picture-click", (label, double));
            }
        }
        _ => {}
    }
    // SAFETY: forward the original parameters without retaining any handles.
    unsafe { DefSubclassProc(hwnd, msg, w, l) }
}

impl View {
    #[allow(
        unsafe_code,
        reason = "Win32 owns this child until teardown on the GUI thread"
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
                WS_CHILD | WS_CLIPSIBLINGS,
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
