//! Only local, downscaled images and display names cross the picker bridge.
use super::{ApiError, error};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Serialize;
use ss_video::{Source, SourceKind};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize)]
pub struct SourceView {
    pub(super) id: String,
    pub(super) sound: bool,
    pub(super) reselected: bool,
    #[serde(rename = "keepSound")]
    pub(super) keep_sound: bool,
    pub(super) quality: super::quality::Advice,
    kind: &'static str,
    label: String,
    detail: String,
    icon: Option<String>,
}

#[derive(Default)]
struct Desktop {
    own: BTreeSet<String>,
    icons: BTreeMap<String, String>,
    screens: BTreeMap<String, String>,
}

type Choices = (BTreeMap<String, Source>, Vec<SourceView>);

pub(super) async fn prepare(
    app: &tauri::AppHandle,
    items: Vec<Source>,
) -> Result<Choices, ApiError> {
    #[cfg(target_os = "macos")]
    {
        let (tx, rx) = tokio::sync::oneshot::channel();
        app.run_on_main_thread(move || {
            let metadata = macos::desktop(&items);
            let _ = tx.send(choices(items, &metadata));
        })
        .map_err(error)?;
        rx.await.map_err(error)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        // Window metadata can require blocking X11 requests or native icon reads.
        tokio::task::spawn_blocking(move || {
            let metadata = platform::desktop(&items);
            choices(items, &metadata)
        })
        .await
        .map_err(error)
    }
}

fn choices(items: Vec<Source>, desktop: &Desktop) -> Choices {
    let mut number = 0;
    let mut registry = BTreeMap::new();
    let mut views = Vec::new();
    for mut item in items {
        let (kind, label, detail, icon) = match item.kind {
            SourceKind::Display => {
                number += 1;
                let raw = item.label.trim();
                let name = desktop.screens.get(raw).map_or(raw, String::as_str);
                let mut label = format!("Screen {number}");
                if !name.is_empty()
                    && !name.starts_with(r"\\.\DISPLAY")
                    && name
                        .strip_prefix("Display ")
                        .is_none_or(|n| n.parse::<u32>().is_err())
                {
                    label.push_str(" · ");
                    label.push_str(name);
                }
                item.label.clone_from(&label);
                (
                    "display",
                    label,
                    format!("{} × {}", item.width, item.height),
                    None,
                )
            }
            SourceKind::Window => {
                let app = item.app.as_deref().unwrap_or("Window");
                if desktop.own.contains(&item.id)
                    || ["sideband", "socialspeak-desktop", "socialspeak"]
                        .iter()
                        .any(|name| app.eq_ignore_ascii_case(name))
                {
                    continue;
                }
                (
                    "window",
                    app.to_owned(),
                    item.label.clone(),
                    desktop.icons.get(app).cloned(),
                )
            }
            SourceKind::Portal => ("portal", item.label.clone(), String::new(), None),
        };
        // Refreshing invalidates old selections, even if the OS reuses an ID.
        let id = ss_core::Id::generate().to_string();
        registry.insert(id.clone(), item);
        views.push(SourceView {
            sound: false,
            reselected: false,
            keep_sound: false,
            quality: super::quality::Advice::default(),
            id,
            kind,
            label,
            detail,
            icon,
        });
    }
    (registry, views)
}

pub(super) fn preview_url(preview: ss_video::Thumbnail) -> Result<String, ApiError> {
    let image = image::RgbaImage::from_raw(preview.width, preview.height, preview.rgba)
        .ok_or_else(|| error("Invalid preview dimensions"))?;
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 80)
        .encode_image(&image)
        .map_err(error)?;
    Ok(format!("data:image/jpeg;base64,{}", STANDARD.encode(bytes)))
}

fn icon_url(bytes: &[u8]) -> String {
    format!("data:image/png;base64,{}", STANDARD.encode(bytes))
}

#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "windows")]
#[path = "sources/windows.rs"]
mod platform;
#[cfg(target_os = "linux")]
#[path = "sources/linux.rs"]
mod platform;

#[cfg(any(target_os = "windows", target_os = "linux"))]
fn rgba_icon(image: &image::RgbaImage) -> Option<String> {
    use image::ImageEncoder;
    let mut bytes = Vec::new();
    image::codecs::png::PngEncoder::new(&mut bytes)
        .write_image(
            image.as_raw(),
            image.width(),
            image.height(),
            image::ExtendedColorType::Rgba8,
        )
        .ok()?;
    Some(icon_url(&bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picker_excludes_own_windows_and_does_not_display_raw_ids() {
        let window = |id: &str, app: &str| Source {
            kind: SourceKind::Window,
            id: id.into(),
            app: Some(app.into()),
            label: "Mix".into(),
            width: 900,
            height: 450,
        };
        let mut desktop = Desktop::default();
        desktop.own.insert("7".into());
        desktop.icons.insert("Studio".into(), "icon".into());
        desktop
            .screens
            .insert("Display 53".into(), "Built-in display".into());
        let screen = Source {
            kind: SourceKind::Display,
            app: None,
            label: "Display 53".into(),
            ..window("4", "")
        };
        let (registry, views) = choices(
            vec![
                screen,
                window("7", "Debug"),
                window("9", "Sideband"),
                window("8", "Studio"),
            ],
            &desktop,
        );
        assert_eq!(registry.len(), 2);
        assert_eq!(views[0].label, "Screen 1 · Built-in display");
        assert_eq!(views[1].label, "Studio");
        assert_eq!(views[1].detail, "Mix");
        assert_eq!(views[1].icon.as_deref(), Some("icon"));
        assert_eq!(registry[&views[1].id].id, "8");
    }

    #[test]
    fn thumbnail_is_a_local_jpeg() {
        let url = preview_url(ss_video::Thumbnail {
            width: 2,
            height: 2,
            rgba: vec![255; 16],
        })
        .unwrap();
        let bytes = STANDARD
            .decode(url.strip_prefix("data:image/jpeg;base64,").unwrap())
            .unwrap();
        assert_eq!(image::load_from_memory(&bytes).unwrap().width(), 2);
    }
}
