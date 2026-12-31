//! Parented native pickers. A webview never supplies a filesystem path.
use crate::{state::lock, types::ApiError};
use ss_client_core::attachments::MAX_FILE_BYTES;
use std::{
    borrow::Cow,
    io::Read,
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::{State, ipc::Response};

#[cfg(target_os = "linux")]
mod linux;

pub(crate) struct FileDialog {
    pub title: &'static str,
    pub filter: &'static str,
    pub extensions: &'static [&'static str],
    pub save_as: Option<Cow<'static, str>>,
}

impl FileDialog {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub async fn pick(self, window: &tauri::Window) -> Result<Option<PathBuf>, ()> {
        let dialog = rfd::AsyncFileDialog::new()
            .set_parent(window)
            .set_title(self.title)
            .add_filter(self.filter, self.extensions);
        let file = if let Some(name) = self.save_as {
            dialog.set_file_name(name.into_owned()).save_file().await
        } else {
            dialog.pick_file().await
        };
        Ok(file.map(|f| f.path().to_owned()))
    }

    #[cfg(target_os = "linux")]
    pub async fn pick(self, window: &tauri::Window) -> Result<Option<PathBuf>, ()> {
        linux::pick(window, self).await
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    pub fn pick(self, _: &tauri::Window) -> std::future::Ready<Result<Option<PathBuf>, ()>> {
        std::future::ready(Err(()))
    }
}

/// What the member last chose for a file field of the page, which refers to a
/// file by its place in the list.
#[derive(Default)]
pub(crate) struct Chosen(Mutex<Vec<PathBuf>>);

/// Whether the page's file fields need `choose_files`. WebView2 never runs as
/// administrator, also when Sideband does. Since version 159 it then opens no
/// file dialog, without an error (`MicrosoftEdge/WebView2Feedback` 5848). A
/// dialog that Sideband opens itself works.
#[tauri::command]
pub(crate) fn needs_native_picker() -> bool {
    #[cfg(target_os = "windows")]
    {
        ss_input::windows::elevated()
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// Returns the names of the chosen files, none if the member changed their mind.
#[tauri::command]
pub(crate) async fn choose_files(
    window: tauri::Window,
    chosen: State<'_, Chosen>,
    extensions: Vec<String>,
    multiple: bool,
) -> Result<Vec<String>, ApiError> {
    main_only(&window)?;
    let files = open_files(&window, &extensions, multiple).await;
    let names = files.iter().map(|file| name(file)).collect();
    *lock(&chosen.0) = files;
    Ok(names)
}

/// The bytes of a chosen file. One over the limit stops just past it, so the
/// field still finds it too large.
#[tauri::command]
pub(crate) async fn read_chosen_file(
    window: tauri::Window,
    chosen: State<'_, Chosen>,
    index: usize,
) -> Result<Response, ApiError> {
    main_only(&window)?;
    let file = lock(&chosen.0).get(index).cloned();
    let file = file.ok_or_else(|| failed("No such file"))?;
    tauri::async_runtime::spawn_blocking(move || read(&file, MAX_FILE_BYTES))
        .await
        .map_err(failed)?
        .map(Response::new)
        .map_err(failed)
}

fn main_only(window: &tauri::Window) -> Result<(), ApiError> {
    if window.label() == "main" {
        Ok(())
    } else {
        Err(failed("window"))
    }
}

fn failed(error: impl std::fmt::Display) -> ApiError {
    ApiError::new("file", error.to_string())
}

fn name(file: &Path) -> String {
    file.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn read(file: &Path, limit: usize) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    std::fs::File::open(file)?
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

#[cfg(target_os = "windows")]
async fn open_files(window: &tauri::Window, extensions: &[String], multiple: bool) -> Vec<PathBuf> {
    let mut dialog = rfd::AsyncFileDialog::new().set_parent(window);
    if !extensions.is_empty() {
        dialog = dialog.add_filter("Supported files", extensions);
    }
    let files = if multiple {
        dialog.pick_files().await
    } else {
        dialog.pick_file().await.map(|file| vec![file])
    };
    files
        .unwrap_or_default()
        .iter()
        .map(|file| file.path().to_owned())
        .collect()
}

/// Only Windows needs it.
#[cfg(not(target_os = "windows"))]
fn open_files(_: &tauri::Window, _: &[String], _: bool) -> std::future::Ready<Vec<PathBuf>> {
    std::future::ready(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_over_the_limit_stays_too_large() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("Holiday in Bodø.png");
        std::fs::write(&file, b"12345678").unwrap();
        assert_eq!(name(&file), "Holiday in Bodø.png");
        assert_eq!(read(&file, 8).unwrap(), b"12345678");
        assert_eq!(read(&file, 5).unwrap(), b"123456");
        assert!(read(&folder.path().join("gone.png"), 8).is_err());
    }
}
