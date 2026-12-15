use super::{Desktop, Source, SourceKind, rgba_icon};
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};

pub(super) fn desktop(items: &[Source]) -> Desktop {
    let mut info = Desktop::default();
    // Do not contact XWayland when the portal owns selection.
    if !items.iter().any(|s| s.kind == SourceKind::Window) {
        return info;
    }
    let Ok((conn, _)) = x11rb::connect(None) else {
        return info;
    };
    let atom = |name: &[u8]| {
        conn.intern_atom(true, name)
            .ok()?
            .reply()
            .ok()
            .map(|r| r.atom)
            .filter(|&id| id != 0)
    };
    let pid = atom(b"_NET_WM_PID");
    let icon = atom(b"_NET_WM_ICON");
    for item in items {
        if item.kind != SourceKind::Window {
            continue;
        }
        let Some(window) = item
            .id
            .strip_prefix("x11:")
            .and_then(|id| id.parse::<u32>().ok())
        else {
            continue;
        };
        let property = |key, limit| {
            conn.get_property(false, window, key, AtomEnum::CARDINAL, 0, limit)
                .ok()?
                .reply()
                .ok()
        };
        if pid
            .and_then(|key| property(key, 1))
            .and_then(|p| p.value32()?.next())
            == Some(std::process::id())
        {
            info.own.insert(item.id.clone());
            continue;
        }
        if let Some(name) = &item.app
            && !info.icons.contains_key(name)
            && let Some(reply) = icon.and_then(|key| property(key, 256 * 1024))
            && let Some(values) = reply.value32()
            && let Some(png) = best_icon(&values.collect::<Vec<_>>())
        {
            info.icons.insert(name.clone(), png);
        }
    }
    info
}

// EWMH stores a sequence of width, height and ARGB pixels. Window properties
// are supplied by other applications, so check all dimensions before slicing.
fn best_icon(mut words: &[u32]) -> Option<String> {
    let mut best = None;
    let mut distance = u32::MAX;
    while let [width, height, rest @ ..] = words {
        let Some((pixels, tail)) = width
            .checked_mul(*height)
            .and_then(|n| rest.split_at_checked(n as usize))
        else {
            break;
        };
        words = tail;
        if width == height && (1..=512).contains(width) && width.abs_diff(52) < distance {
            best = Some((*width, pixels));
            distance = width.abs_diff(52);
        }
    }
    let (size, pixels) = best?;
    let mut image = image::RgbaImage::new(size, size);
    for (pixel, word) in image.pixels_mut().zip(pixels) {
        let [a, r, g, b] = word.to_be_bytes();
        *pixel = image::Rgba([r, g, b, a]);
    }
    if size > 64 {
        image = image::imageops::thumbnail(&image, 64, 64);
    }
    rgba_icon(&image)
}
