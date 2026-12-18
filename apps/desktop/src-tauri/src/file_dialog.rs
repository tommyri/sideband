//! Parented native pickers. A webview never supplies a filesystem path.
use std::path::PathBuf;

#[cfg(target_os = "linux")]
mod linux;

#[derive(Clone, Copy)]
pub(crate) struct FileDialog {
    pub title: &'static str,
    pub filter: &'static str,
    pub extension: &'static str,
    pub save_as: Option<&'static str>,
}

impl FileDialog {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub async fn pick(self, window: &tauri::Window) -> Result<Option<PathBuf>, ()> {
        let dialog = rfd::AsyncFileDialog::new()
            .set_parent(window)
            .set_title(self.title)
            .add_filter(self.filter, &[self.extension]);
        let file = if let Some(name) = self.save_as {
            dialog.set_file_name(name).save_file().await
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
