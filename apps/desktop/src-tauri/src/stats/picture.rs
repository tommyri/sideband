//! Saves the picture of a year. The app draws it, and this only writes it
//! where the member wants it.
use crate::{file_dialog::FileDialog, safe_write, types::ApiError};
use base64::Engine;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
/// A picture of 1080 by 1080 is never larger.
const MOST_BYTES: usize = 8 * 1024 * 1024;

fn failed(error: impl std::fmt::Display) -> ApiError {
    ApiError::new("stats_picture", error.to_string())
}

fn picture(data: &str) -> Result<Vec<u8>, ApiError> {
    if data.len() > MOST_BYTES {
        return Err(failed("The picture is too large."));
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(failed)?;
    if bytes.starts_with(PNG) {
        Ok(bytes)
    } else {
        Err(failed("This is not a picture."))
    }
}

/// Ask where to save a PNG in base64. `false` if the member changed their
/// mind.
#[tauri::command]
pub async fn save_stats_picture(window: tauri::Window, data: String) -> Result<bool, ApiError> {
    if window.label() != "main" {
        return Err(failed("window"));
    }
    let bytes = picture(&data)?;
    let dialog = FileDialog {
        title: "Save picture",
        filter: "PNG picture",
        extensions: &["png"],
        save_as: Some(std::borrow::Cow::Borrowed("My year on Sideband.png")),
    };
    let file = dialog.pick(&window).await.map_err(|()| failed("picker"))?;
    let Some(file) = file else {
        return Ok(false);
    };
    // The dialog has asked about a file that is already there.
    tauri::async_runtime::spawn_blocking(move || safe_write::replace(&file, &bytes))
        .await
        .map_err(failed)?
        .map_err(failed)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_png_is_saved() {
        let encode = |bytes: &[u8]| base64::engine::general_purpose::STANDARD.encode(bytes);
        let png = [PNG, b"rest"].concat();
        assert_eq!(picture(&encode(&png)).unwrap(), png);
        assert!(picture(&encode(b"#!/bin/sh")).is_err());
        assert!(picture("not base64").is_err());
        assert!(picture(&"A".repeat(MOST_BYTES + 4)).is_err());
    }
}
