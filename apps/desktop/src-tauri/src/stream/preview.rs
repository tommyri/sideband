//! A silent local view of the existing capture. The webview supplies bounds
//! only. Never open a second source or subscribe to our own outgoing track.
use super::{ShareView, Sharing, lock};
use crate::{
    viewer::renderer,
    viewer_gpu::{Gpu, Target as _},
    viewer_host::{Child, Rect},
};
use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tauri::{Manager, Window};
use tokio::sync::watch;

pub(super) type Target = watch::Sender<Option<Arc<Child>>>;

fn matches(status: &ShareView, id: &str) -> bool {
    status.id == id
        && status.state == "sharing"
        && status.transition.is_none()
        && status.preview_error.is_none()
}

/// Main thread. Delayed layout commands from an earlier source must neither
/// unhide an old picture nor close a newer preview.
pub(crate) fn place(window: &Window, id: &str, rect: Option<Rect>) -> Result<(), String> {
    if window.label() != "main" {
        return Err("Only the main window can show your preview.".into());
    }
    let sharing = window.state::<Sharing>();
    let active = lock(&sharing.active);
    let Some(active) = active.as_ref() else {
        return Ok(());
    };
    let status = lock(&active.status);
    if !matches(&status, id) {
        return Ok(());
    }
    let Some(target) = &status.preview else {
        return Ok(());
    };
    let current = target.borrow().clone();
    if let Some(child) = current {
        child.place(rect)?;
        if rect.is_none() {
            target.send_replace(None);
        }
    } else if let Some(rect) = rect {
        let child = Child::attach(window.clone())?;
        #[cfg(target_os = "windows")]
        child.route_clicks(&format!("preview-{id}"))?;
        child.place(Some(rect))?;
        target.send_replace(Some(child));
    }
    Ok(())
}

type Setup = Pin<Box<dyn Future<Output = Result<Gpu, String>>>>;

// Lives exactly as long as one live generation. Capture and GPU presentation
// stay on the same thread, and GPU setup can yield to privacy commands.
pub(super) struct Preview<'a> {
    status: &'a Mutex<ShareView>,
    target: watch::Receiver<Option<Arc<Child>>>,
    setup: Option<Setup>,
    gpu: Option<Gpu>,
    next: Instant,
}

impl<'a> Preview<'a> {
    pub fn new(status: &'a Mutex<ShareView>) -> Self {
        let (tx, target) = watch::channel(None);
        {
            let mut status = lock(status);
            status.preview = Some(tx);
            status.preview_error = None;
        }
        Self {
            status,
            target,
            setup: None,
            gpu: None,
            next: Instant::now(),
        }
    }

    pub async fn changed(&mut self) {
        tokio::select! {
            biased;
            _ = self.target.changed() => {
                self.gpu = None;
                self.setup = self.target.borrow_and_update().clone().map(|child| {
                    Box::pin(renderer(child)) as Setup
                });
            }
            result = async { self.setup.as_mut().expect("setup pending").await }, if self.setup.is_some() => {
                self.setup = None;
                match result {
                    Ok(gpu) => self.gpu = Some(gpu),
                    Err(_) => self.failed(),
                }
            }
        }
    }

    pub fn draw(&mut self, picture: &ss_video::Frame) {
        let Some(gpu) = &mut self.gpu else { return };
        if Instant::now() < self.next {
            return;
        }
        // No frame queue. A local confidence check should not try to match
        // the game's refresh rate or duplicate the full encoder workload.
        self.next = Instant::now() + Duration::from_millis(125);
        if gpu.draw(Some(picture), None).is_err() {
            self.failed();
        }
    }

    fn failed(&mut self) {
        self.gpu = None;
        let mut status = lock(self.status);
        status.preview_error = Some("Preview unavailable");
        self.hide();
        if let Some(target) = &status.preview {
            target.send_replace(None);
        }
    }

    fn hide(&self) {
        let child = self.target.borrow().clone();
        if let Some(child) = child {
            let _ = child.parent().run_on_main_thread({
                let child = child.clone();
                move || {
                    let _ = child.place(None);
                }
            });
        }
    }
}

impl Drop for Preview<'_> {
    fn drop(&mut self) {
        lock(self.status).preview = None;
        self.hide();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_layout_cannot_follow_a_source_change_or_resume() {
        let mut status = ShareView {
            id: "first".into(),
            state: "sharing".into(),
            ..Default::default()
        };
        assert!(matches(&status, "first"));
        status.preview_error = Some("Preview unavailable");
        assert!(!matches(&status, "first"));
        status.preview_error = None;
        status.transition = Some(watch::channel(false).0);
        assert!(!matches(&status, "first"));
        status.transition = None;
        status.state = "paused".into();
        assert!(!matches(&status, "first"));
        status.state = "sharing".into();
        status.id = "replacement".into();
        assert!(!matches(&status, "first"));
        let view = Mutex::new(status);
        let preview = Preview::new(&view);
        assert!(lock(&view).preview.as_ref().unwrap().borrow().is_none());
        drop(preview);
        assert!(lock(&view).preview.is_none());
    }
}
