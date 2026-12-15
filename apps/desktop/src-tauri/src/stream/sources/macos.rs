use super::{Desktop, Source, icon_url};
use objc2::{AnyThread, MainThreadMarker};
use objc2_app_kit::{
    NSApplication, NSBitmapImageFileType, NSBitmapImageRep, NSImage, NSScreen, NSWorkspace,
};
use objc2_foundation::{NSDictionary, NSNumber, ns_string};

pub(super) fn desktop(sources: &[Source]) -> Desktop {
    let main = MainThreadMarker::new().expect("main thread");
    let mut data = Desktop::default();
    for window in &NSApplication::sharedApplication(main).windows() {
        data.own.insert(window.windowNumber().to_string());
    }
    for screen in &NSScreen::screens(main) {
        let Some(number) = screen
            .deviceDescription()
            .objectForKey(ns_string!("NSScreenNumber"))
        else {
            continue;
        };
        let Some(number) = number.downcast_ref::<NSNumber>() else {
            continue;
        };
        let id = number.unsignedIntValue();
        let name = if objc2_core_graphics::CGDisplayIsBuiltin(id) {
            "Built-in display".to_owned()
        } else {
            screen.localizedName().to_string()
        };
        data.screens.insert(format!("Display {id}"), name);
    }
    for app in &NSWorkspace::sharedWorkspace().runningApplications() {
        let Some(name) = app.localizedName().map(|s| s.to_string()) else {
            continue;
        };
        if sources.iter().any(|s| s.app.as_ref() == Some(&name))
            && let Some(bytes) = app.icon().and_then(|image| png(&image))
        {
            data.icons.insert(name, icon_url(&bytes));
        }
    }
    data
}

#[allow(
    unsafe_code,
    reason = "AppKit checks image encode properties dynamically"
)]
fn png(image: &NSImage) -> Option<Vec<u8>> {
    let rep = image
        .representations()
        .iter()
        .filter(|rep| {
            (1..=128).contains(&rep.pixelsWide()) && (1..=128).contains(&rep.pixelsHigh())
        })
        .min_by_key(|rep| rep.pixelsWide().abs_diff(52))?;
    // AppKit can return a vector or system icon representation. Ask it
    // for just the small raster we need instead of exporting the full icon.
    // SAFETY: No proposed rect, graphics context or hints. An empty
    // properties dictionary uses the default PNG encoder.
    unsafe {
        let cg = rep.CGImageForProposedRect_context_hints(std::ptr::null_mut(), None, None)?;
        let bitmap = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &cg);
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }
    .map(|data| data.to_vec())
}
