use super::{Desktop, Source, SourceKind, rgba_icon};
use windows::Win32::{
    Foundation::HWND,
    Graphics::Gdi::{
        BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
        DeleteDC, DeleteObject, GdiFlush, SelectObject,
    },
    UI::WindowsAndMessaging::{
        DI_NORMAL, DrawIconEx, GCLP_HICON, GCLP_HICONSM, GetClassLongPtrW,
        GetWindowThreadProcessId, HICON,
    },
};

#[allow(
    unsafe_code,
    reason = "Query the process and shared class icon of an enumerated HWND"
)]
pub(super) fn desktop(items: &[Source]) -> Desktop {
    let mut info = Desktop::default();
    for item in items {
        if item.kind != SourceKind::Window {
            continue;
        }
        let Some(id) = item
            .id
            .strip_prefix("window:")
            .and_then(|id| id.parse::<usize>().ok())
        else {
            continue;
        };
        let hwnd = HWND(id as *mut _);
        let mut pid = 0;
        // SAFETY: the handle comes from native window enumeration. These APIs
        // fail on closed windows. The class retains ownership of the icon.
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&raw mut pid));
            if pid == std::process::id() {
                info.own.insert(item.id.clone());
                continue;
            }
            if let Some(name) = &item.app
                && !info.icons.contains_key(name)
                && let Some(icon) = [GCLP_HICON, GCLP_HICONSM]
                    .into_iter()
                    .map(|key| GetClassLongPtrW(hwnd, key))
                    .find(|&id| id != 0)
                && let Some(png) = draw_icon(HICON(icon as *mut _))
            {
                info.icons.insert(name.clone(), png);
            }
        }
    }
    info
}

#[allow(
    unsafe_code,
    reason = "Draw a shared Win32 icon into a private, fixed-size BGRA bitmap"
)]
fn draw_icon(icon: HICON) -> Option<String> {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: u32::try_from(size_of::<BITMAPINFOHEADER>()).ok()?,
            biWidth: 32,
            biHeight: -32,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut ptr = std::ptr::null_mut();
    // SAFETY: the top-down DIB provides 32 aligned rows of 32 BGRA pixels.
    // Flush before copying, restore the previous object and release both
    // resources before the copy is passed to the PNG encoder.
    let mut pixels = unsafe {
        let bitmap =
            CreateDIBSection(None, &raw const info, DIB_RGB_COLORS, &raw mut ptr, None, 0).ok()?;
        let dc = CreateCompatibleDC(None);
        let previous = SelectObject(dc, bitmap.into());
        ptr.cast::<u8>().write_bytes(0, 32 * 32 * 4);
        let drawn =
            DrawIconEx(dc, 0, 0, icon, 32, 32, 0, None, DI_NORMAL).is_ok() && GdiFlush().as_bool();
        let bytes =
            drawn.then(|| std::slice::from_raw_parts(ptr.cast::<u8>(), 32 * 32 * 4).to_vec());
        SelectObject(dc, previous);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bitmap.into());
        bytes?
    };
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    rgba_icon(&image::RgbaImage::from_raw(32, 32, pixels)?)
}
