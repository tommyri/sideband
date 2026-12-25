use super::{Child, Viewer, Viewers, error, lock};
use crate::{types::ApiError, viewer_host::Rect};
use serde::Deserialize;
use std::sync::{Arc, atomic::Ordering};
use tauri::{
    Emitter, Manager, Window, WindowEvent,
    menu::{CheckMenuItem, Menu, Submenu},
};

/// Fractions of the webview viewport. Browser zoom and monitor scale are
/// already accounted for when mapped to the native content dimensions.
#[derive(Deserialize, Clone, Copy)]
pub struct Bounds {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}
impl Bounds {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Normalized edges times a u32 extent stay in range"
    )]
    fn physical(self, size: tauri::PhysicalSize<u32>) -> Option<Rect> {
        let Self {
            left,
            top,
            right,
            bottom,
        } = self;
        if ![left, top, right, bottom]
            .iter()
            .all(|v| (0.0..=1.0).contains(v))
        {
            return None;
        }
        // Round inward so a native surface never covers neighbouring controls.
        let x = (left * f64::from(size.width)).ceil() as u32;
        let y = (top * f64::from(size.height)).ceil() as u32;
        let width = (right * f64::from(size.width)) as u32;
        let height = (bottom * f64::from(size.height)) as u32;
        (x < width && y < height).then(|| Rect {
            x,
            y,
            width: width - x,
            height: height - y,
        })
    }
}

impl Viewer {
    fn place(&self, window: &Window, rect: Option<Rect>, pause: bool) -> Result<(), String> {
        let old = self.output.borrow().clone();
        if old.closed {
            return Ok(());
        }
        if pause {
            if let Some(target) = old.target {
                target.place(None)?;
            }
            if !old.paused {
                self.output.send_modify(|out| {
                    out.target = None;
                    out.paused = true;
                });
            }
        } else if let Some(target) = old.target {
            target.place(rect)?;
            // Unmapping a Wayland GDK window can invalidate its wl_surface.
            // Retire it only after GPU release and remap with a fresh surface.
            #[cfg(target_os = "linux")]
            if rect.is_none() && target.is_subsurface() {
                self.output.send_modify(|out| out.target = None);
            }
        } else if rect.is_some() {
            let child = Child::attach(window.clone())?;
            #[cfg(target_os = "windows")]
            if window.label() == "main" {
                child.route_clicks(&lock(&self.stats).label)?;
            }
            child.place(rect)?;
            // The worker may have closed while the UI thread created the child.
            if !self.output.send_if_modified(|out| {
                if out.closed {
                    return false;
                }
                out.target = Some(child.clone());
                out.paused = false;
                true
            }) {
                child.place(None)?;
            }
        } else if old.paused {
            self.output.send_modify(|out| out.paused = false);
        }
        Ok(())
    }

    fn detach(&self, returning: bool) -> bool {
        let mut retired = None;
        self.output.send_modify(|out| {
            retired = out.target.take();
            out.paused = false;
        });
        if let Some(target) = retired {
            if returning {
                target.retire_popup();
            }
            let _ = target.place(None);
            true
        } else {
            false
        }
    }
}

#[tauri::command]
#[allow(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command arguments by value"
)]
pub fn position_viewer(
    window: Window,
    label: String,
    bounds: Option<Bounds>,
    pause: bool,
    tile: bool,
) -> Result<(), ApiError> {
    // Some webview backends deliver IPC outside the GUI thread. Queue it
    // here in IPC order and check ownership again when applying the bounds.
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let app = window.app_handle().clone();
    app.run_on_main_thread(move || {
        let _ = tx.send(place_on_main(&window, &label, bounds, pause, tile));
    })
    .map_err(error)?;
    rx.recv_timeout(std::time::Duration::from_secs(2))
        .map_err(error)?
}

fn place_on_main(
    window: &Window,
    label: &str,
    bounds: Option<Bounds>,
    pause: bool,
    tile: bool,
) -> Result<(), ApiError> {
    if let Some(id) = label.strip_prefix("preview-") {
        let size = window.inner_size().map_err(error)?;
        let rect = bounds.and_then(|r| r.physical(size)).filter(|_| !pause);
        return crate::stream::preview::place(window, id, rect).map_err(error);
    }
    let Ok(viewer) = window.state::<Viewers>().get(label) else {
        // A delayed layout after Stop is harmless.
        return Ok(());
    };
    let popped = viewer.popped.load(Ordering::Acquire);
    if window.label() != if popped { label } else { "main" } {
        return Ok(());
    }
    let size = window.inner_size().map_err(error)?;
    let rect = bounds.and_then(|r| r.physical(size));
    // Menus hide the native surface temporarily. Leave the size hint alone.
    if popped || (!pause && (!tile || rect.is_some())) {
        let hint = rect
            .filter(|_| tile && !popped)
            .map(|r| (r.width, r.height));
        viewer.tile.send_if_modified(|current| {
            if *current == hint {
                return false;
            }
            *current = hint;
            true
        });
    }
    viewer.place(window, rect, pause && !popped).map_err(error)
}

pub(super) fn focus(app: &tauri::AppHandle, label: &str) -> Result<(), ApiError> {
    let window = app
        .get_window(label)
        .ok_or_else(|| error("The viewer is closing."))?;
    if window.is_minimized().map_err(error)? {
        window.unminimize().map_err(error)?;
    }
    window.show().map_err(error)?;
    window.set_focus().map_err(error)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Stop,
    PopOut,
    Return,
    Fullscreen,
    ExitFullscreen,
    Select,
    Title,
}

fn owned_viewer(window: &Window, label: &str) -> Result<Arc<Viewer>, ApiError> {
    let viewer = window.state::<Viewers>().get(label)?;
    if window.label() != "main"
        && (window.label() != label || !viewer.popped.load(Ordering::Acquire))
    {
        return Err(error("Wrong viewer."));
    }
    Ok(viewer)
}

/// A separate window can only inspect its own picture and mix.
#[tauri::command]
pub async fn popup_playback(window: Window, label: String) -> Result<serde_json::Value, ApiError> {
    let viewer = owned_viewer(&window, &label)?;
    let sub = viewer
        .subscription
        .upgrade()
        .ok_or_else(|| error("The share has ended."))?;
    let paused = sub.media_id() == 0;
    let sound = if !paused && sub.current_track().is_some_and(|t| t.app_audio) {
        super::sound(&sub)
    } else {
        None
    };
    let stats = lock(&viewer.stats);
    Ok(serde_json::json!({
        "state": if paused { "private" } else { stats.state.as_str() },
        "pictureReady": stats.height > 0,
        "sound": sound
    }))
}

/// Both presentations edit the same subscription. A pop-out can only
/// read or change its own local playback controls.
#[tauri::command]
pub async fn viewer_sound(
    window: Window,
    label: String,
    mix: Option<super::ShareMix>,
) -> Result<Option<super::ShareSound>, ApiError> {
    let viewer = owned_viewer(&window, &label)?;
    let sub = viewer
        .subscription
        .upgrade()
        .ok_or_else(|| error("The share has ended."))?;
    if let Some(mix) = mix {
        sub.set_share_mix(mix).map_err(error)?;
    }
    Ok(super::sound(&sub))
}

#[tauri::command]
pub async fn viewer_action(
    window: Window,
    label: String,
    action: Action,
    name: Option<String>,
) -> Result<String, ApiError> {
    // A share can end while fullscreen. Escape and cleanup must still work
    // after the media worker has removed the session.
    if matches!(action, Action::ExitFullscreen) {
        window.set_fullscreen(false).map_err(error)?;
        return Ok(String::new());
    }
    let viewer = owned_viewer(&window, &label)?;
    let app = window.app_handle();
    match action {
        Action::Title => return window.title().map_err(error),
        Action::Stop => viewer.close(),
        Action::Select if window.label() == "main" => {
            let viewers = app.state::<Viewers>();
            let all = lock(&viewers.0);
            if viewer.popped.load(Ordering::Acquire) || viewer.output.borrow().closed {
                return Ok(String::new());
            }
            let server = lock(&viewer.stats).server.clone();
            // Silence the previous automatic mix before enabling the next.
            for (other, player) in all.iter() {
                if other != &label
                    && !player.popped.load(Ordering::Acquire)
                    && lock(&player.stats).server == server
                    && let Some(sub) = player.subscription.upgrade()
                {
                    sub.focus_share_sound(false);
                }
            }
            if let Some(sub) = viewer.subscription.upgrade() {
                sub.focus_share_sound(true);
            }
        }
        Action::Fullscreen => window.set_fullscreen(true).map_err(error)?,
        Action::PopOut if window.label() == "main" => {
            if viewer.popped.swap(true, Ordering::AcqRel) {
                return focus(app, &label).map(|()| String::new());
            }
            let title = format!("{}’s screen", name.as_deref().unwrap_or("Member"));
            let session = viewer.clone();
            let (tx, rx) = tokio::sync::oneshot::channel();
            app.run_on_main_thread(move || {
                session.tile.send_replace(None);
                let _ = tx.send(session.detach(false));
            })
            .map_err(error)?;
            rx.await.map_err(error)?;
            if let Err(e) = open_popup(app, &label, &title, &viewer) {
                viewer.popped.store(false, Ordering::Release);
                if let Some(popup) = app.get_window(&label) {
                    let _ = popup.destroy();
                }
                return Err(e);
            }
        }
        Action::Return if viewer.popped.load(Ordering::Acquire) => {
            let session = viewer.clone();
            let popup = app
                .get_window(&label)
                .ok_or_else(|| error("The viewer is closing."))?;
            popup.hide().map_err(error)?;
            let (tx, rx) = tokio::sync::oneshot::channel();
            app.run_on_main_thread(move || {
                let had_target = session.detach(true);
                session.popped.store(false, Ordering::Release);
                session.overlay.store(false, Ordering::Release);
                if !had_target {
                    let _ = popup.destroy();
                }
                let _ = tx.send(());
            })
            .map_err(error)?;
            rx.await.map_err(error)?;
            let stats = lock(&viewer.stats).clone();
            app.emit_to("main", "ss://viewer-return", (stats.server, stats.track))
                .map_err(error)?;
            focus(app, "main")?;
        }
        _ => return Err(error("The viewer has moved.")),
    }
    Ok(String::new())
}

fn open_popup(
    app: &tauri::AppHandle,
    label: &str,
    title: &str,
    viewer: &Arc<Viewer>,
) -> Result<(), ApiError> {
    let popup =
        tauri::WebviewWindowBuilder::new(app, label, tauri::WebviewUrl::App("viewer.html".into()))
            .title(title)
            .inner_size(960., 600.)
            .min_inner_size(350., 200.)
            .visible(false)
            .build()
            .map_err(error)?;
    let window = popup.as_ref().window();
    install_menu(app, &window, label, viewer)?;
    let weak = Arc::downgrade(viewer);
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event
            && let Some(session) = weak.upgrade()
            && session.popped.load(Ordering::Acquire)
        {
            api.prevent_close();
            session.close();
        }
    });
    if viewer.output.borrow().closed {
        return Err(error("The share has ended."));
    }
    window.show().map_err(error)
}
/// The viewer window's View menu: fullscreen, always on top, statistics.
fn install_menu(
    app: &tauri::AppHandle,
    window: &tauri::Window,
    label: &str,
    controls: &Arc<Viewer>,
) -> Result<(), ApiError> {
    let fullscreen = CheckMenuItem::with_id(
        app,
        format!("{label}-fullscreen"),
        "Fullscreen",
        true,
        false,
        Some("F11"),
    )
    .map_err(error)?;
    let top = CheckMenuItem::with_id(
        app,
        format!("{label}-top"),
        "Always on top",
        true,
        false,
        None::<&str>,
    )
    .map_err(error)?;
    let overlay = CheckMenuItem::with_id(
        app,
        format!("{label}-stats"),
        "Show stream statistics",
        true,
        false,
        Some("CmdOrCtrl+I"),
    )
    .map_err(error)?;
    let menu = Menu::with_items(
        app,
        &[
            &Submenu::with_items(app, "View", true, &[&fullscreen, &top, &overlay])
                .map_err(error)?,
        ],
    )
    .map_err(error)?;
    window.set_menu(menu).map_err(error)?;
    let fullscreen_id = fullscreen.id().as_ref().to_owned();
    let top_id = top.id().as_ref().to_owned();
    let stats_id = overlay.id().as_ref().to_owned();
    let weak = Arc::downgrade(controls);
    window.on_menu_event(move |w, event| {
        if let Some(flags) = weak.upgrade() {
            match event.id.as_ref() {
                id if id == fullscreen_id => {
                    let next = !w.is_fullscreen().unwrap_or(false);
                    let _ = w.set_fullscreen(next);
                    let _ = fullscreen.set_checked(next);
                }
                id if id == top_id => {
                    let next = !top.is_checked().unwrap_or(false);
                    let _ = w.set_always_on_top(next);
                    let _ = top.set_checked(next);
                }
                id if id == stats_id => {
                    let next = !flags.overlay.load(Ordering::Relaxed);
                    flags.overlay.store(next, Ordering::Relaxed);
                    let _ = overlay.set_checked(next);
                }
                _ => {}
            }
        }
    });
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scale_inside_video_edges_and_hide_invalid_layouts() {
        let size = tauri::PhysicalSize::new(1520, 1200);
        let b = Bounds {
            left: 0.1,
            top: 0.2,
            right: 0.5,
            bottom: 0.7,
        };
        assert_eq!(
            b.physical(size),
            Some(Rect {
                x: 152,
                y: 240,
                width: 608,
                height: 600
            })
        );
        assert!(Bounds { right: 1.01, ..b }.physical(size).is_none());
        assert!(Bounds { top: f64::NAN, ..b }.physical(size).is_none());
        assert!(Bounds { bottom: 0.1, ..b }.physical(size).is_none());
        assert!(Bounds { left: 0.4999, ..b }.physical(size).is_none());
    }
}
