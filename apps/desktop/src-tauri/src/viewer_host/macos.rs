use super::{Child, Rect};
use dispatch2::MainThreadBound;
use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained};
use objc2_app_kit::NSView;
use objc2_foundation::{NSPoint, NSRect, NSSize};
use std::ptr::NonNull;
use wgpu::rwh::{
    AppKitWindowHandle, DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};

struct Attached(Retained<NSView>);
impl Drop for Attached {
    fn drop(&mut self) {
        self.0.removeFromSuperview();
    }
}
pub(super) struct View(MainThreadBound<Attached>);

impl View {
    #[allow(
        unsafe_code,
        reason = "Tauri exposes the content view as a raw pointer"
    )]
    pub(super) fn attach(window: &tauri::Window) -> Result<Self, String> {
        let main = MainThreadMarker::new().ok_or("AppKit requires the main thread")?;
        let ptr = window.ns_view().map_err(|e| e.to_string())?;
        // SAFETY: Tauri's content view lives for the duration of this
        // main-thread call. Only the owned subview leaves the method.
        let parent = unsafe { &*ptr.cast::<NSView>() };
        let view = NSView::initWithFrame(NSView::alloc(main), NSRect::ZERO);
        view.setHidden(true);
        parent.addSubview(&view);
        Ok(Self(MainThreadBound::new(Attached(view), main)))
    }

    #[allow(
        unsafe_code,
        reason = "Inspect the immediate superview while on the main thread"
    )]
    pub(super) fn place(&self, rect: Option<Rect>) -> Result<(), String> {
        let main = MainThreadMarker::new().ok_or("AppKit requires the main thread")?;
        let view = &self.0.get(main).0;
        if let Some(r) = rect {
            // SAFETY: AppKit cannot detach or destroy the parent concurrently
            // on this thread. Keep the returned strong reference local.
            let parent = unsafe { view.superview() }.ok_or("The video view was detached")?;
            let physical = NSRect::new(
                NSPoint::new(r.x.into(), r.y.into()),
                NSSize::new(r.width.into(), r.height.into()),
            );
            let mut frame = parent.convertRectFromBacking(physical);
            if !parent.isFlipped() {
                frame.origin.y = parent.bounds().size.height - frame.origin.y - frame.size.height;
            }
            view.setFrame(frame);
        }
        view.setHidden(rect.is_none());
        Ok(())
    }
}

impl HasWindowHandle for Child {
    #[allow(
        unsafe_code,
        reason = "wgpu borrows the AppKit handle of the retained child view"
    )]
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let main = MainThreadMarker::new().ok_or(HandleError::Unavailable)?;
        let view = &self.view.0.get(main).0;
        let handle = AppKitWindowHandle::new(NonNull::from(&**view).cast());
        // SAFETY: the view is retained by self throughout the borrow.
        Ok(unsafe { WindowHandle::borrow_raw(handle.into()) })
    }
}

impl HasDisplayHandle for Child {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::appkit())
    }
}
