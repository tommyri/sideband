//! A native video rectangle in the content coordinates of a Tauri window.
//! Platform operations live on the UI thread. Decode reads only the cached size.
use crate::viewer_gpu::Target;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use tauri::PhysicalSize;

#[cfg(target_os = "windows")]
#[path = "viewer_host/windows.rs"]
mod platform;
#[cfg(target_os = "linux")]
#[path = "viewer_host/linux.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "viewer_host/macos.rs"]
mod platform;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    fn fits(self, parent: PhysicalSize<u32>) -> bool {
        self.width > 0
            && self.height > 0
            && self.width <= parent.width.saturating_sub(self.x)
            && self.height <= parent.height.saturating_sub(self.y)
    }
}

pub struct Child {
    view: platform::View,
    window: tauri::Window,
    extent: AtomicU64,
    returning: AtomicBool,
}

impl Child {
    pub fn attach(window: tauri::Window) -> Result<Arc<Self>, String> {
        Ok(Arc::new(Self {
            view: platform::View::attach(&window)?,
            window,
            extent: AtomicU64::new(0),
            returning: AtomicBool::new(false),
        }))
    }

    pub fn retire_popup(&self) {
        self.returning.store(true, Ordering::Release);
    }

    /// Remove the picture on the UI thread even if the GPU still owns the surface.
    pub fn hide(self: &Arc<Self>) {
        let child = self.clone();
        let _ = self.window.run_on_main_thread(move || {
            let _ = child.place(None);
        });
    }

    #[cfg(target_os = "linux")]
    pub fn is_subsurface(&self) -> bool {
        self.view.wayland
    }

    /// Fail closed during resize. A subsequent layout supplies the new bounds.
    pub fn place(&self, rect: Option<Rect>) -> Result<(), String> {
        // Hiding must work even if the parent can no longer report its size.
        let rect = match rect {
            Some(r) if r.fits(self.window.inner_size().map_err(|e| e.to_string())?) => Some(r),
            _ => None,
        };
        self.view.place(rect)?;
        let size = rect.map_or(0, |r| (u64::from(r.width) << 32) | u64::from(r.height));
        self.extent.store(size, Ordering::Release);
        Ok(())
    }
}

impl Drop for Child {
    fn drop(&mut self) {
        // Pop-outs stay hidden during a return until wgpu releases its last
        // reference to the drawable. Never destroy the main application window.
        if self.returning.load(Ordering::Acquire) && self.window.label().starts_with("viewer-") {
            let _ = self.window.destroy();
        }
    }
}

impl Target for Child {
    fn parent(&self) -> &tauri::Window {
        &self.window
    }
    fn size(&self) -> Result<PhysicalSize<u32>, String> {
        let size = self.extent.load(Ordering::Acquire);
        Ok(PhysicalSize::new(
            u32::try_from(size >> 32).unwrap(),
            u32::try_from(size & 0xffff_ffff).unwrap(),
        ))
    }
    fn surface(
        self: Arc<Self>,
        instance: &wgpu::Instance,
    ) -> Result<wgpu::Surface<'static>, String> {
        // The surface owns an Arc, keeping the view alive through GPU teardown.
        instance.create_surface(self).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stale_or_zero_area_rectangles_are_hidden() {
        let size = PhysicalSize::new(760, 600);
        let r = Rect {
            x: 380,
            y: 100,
            width: 380,
            height: 200,
        };
        assert!(r.fits(size));
        assert!(!r.fits(PhysicalSize::new(759, 600)));
        assert!(!Rect { height: 0, ..r }.fits(size));
        assert!(!Rect { x: u32::MAX, ..r }.fits(size));
        assert!(
            !Rect {
                height: u32::MAX,
                ..r
            }
            .fits(size)
        );
    }
}
