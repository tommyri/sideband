//! Tauri owns the GTK main loop. Keep the native dialog on that thread and
//! return only a local path to the existing bounded reader or no-clobber writer.
use super::{ApiError, PathBuf, file_error};
use gtk::{FileChooserAction, FileChooserNative, FileFilter, ResponseType, prelude::*};

pub(super) async fn pick(window: &tauri::Window, save: bool) -> Result<Option<PathBuf>, ApiError> {
    if window.label() != "main" {
        return Err(file_error("window"));
    }
    let (send, receive) = tokio::sync::oneshot::channel();
    let parent = window.clone();
    window
        .run_on_main_thread(move || {
            gtk::glib::MainContext::default().spawn_local(async move {
                let result = match parent.gtk_window() {
                    Ok(parent) => choose(&parent, save).await,
                    Err(error) => Err(file_error(error)),
                };
                let _ = send.send(result);
            });
        })
        .map_err(file_error)?;
    receive.await.map_err(file_error)?
}

async fn choose(parent: &impl IsA<gtk::Window>, save: bool) -> Result<Option<PathBuf>, ApiError> {
    let (title, action) = if save {
        ("Save profile backup", FileChooserAction::Save)
    } else {
        ("Choose a backup file", FileChooserAction::Open)
    };
    let dialog = FileChooserNative::new(Some(title), Some(parent), action, None, None);
    dialog.set_modal(true);
    dialog.set_local_only(true);
    let filter = FileFilter::new();
    filter.set_name(Some("Sideband profile backup"));
    filter.add_pattern("*.sideband-backup");
    dialog.add_filter(filter);
    if save {
        dialog.set_current_name("My profile.sideband-backup");
    }
    let result = match dialog.run_future().await {
        ResponseType::Accept => dialog
            .filename()
            .map(Some)
            .ok_or_else(|| file_error("path")),
        _ => Ok(None),
    };
    dialog.destroy();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires Xvfb and GTK_USE_PORTAL=0"]
    fn linux_backup_cancel_native_pickers() {
        gtk::init().unwrap();
        let parent = gtk::Window::new(gtk::WindowType::Toplevel);
        for save in [true, false] {
            gtk::glib::idle_add_local_once(move || {
                let dialog = gtk::Window::list_toplevels()
                    .into_iter()
                    .find_map(|window| window.downcast::<gtk::FileChooserDialog>().ok())
                    .expect("visible native backup picker");
                assert_eq!(dialog.action() == FileChooserAction::Save, save);
                dialog.response(ResponseType::Cancel);
            });
            let result = gtk::glib::MainContext::default().block_on(choose(&parent, save));
            assert!(result.unwrap().is_none());
        }
    }
}
