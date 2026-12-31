//! Tauri owns the GTK main loop. Keep the native dialog on that thread and
//! return only a local path to the existing bounded reader or no-clobber writer.
use super::{FileDialog, PathBuf};
use gtk::{FileChooserAction, FileChooserNative, FileFilter, ResponseType, prelude::*};

pub(super) async fn pick(
    window: &tauri::Window,
    options: FileDialog,
) -> Result<Option<PathBuf>, ()> {
    let (send, receive) = tokio::sync::oneshot::channel();
    let parent = window.clone();
    window
        .run_on_main_thread(move || {
            gtk::glib::MainContext::default().spawn_local(async move {
                let result = match parent.gtk_window() {
                    Ok(parent) => choose(&parent, options).await,
                    Err(_) => Err(()),
                };
                let _ = send.send(result);
            });
        })
        .map_err(|_| ())?;
    receive.await.map_err(|_| ())?
}

async fn choose(
    parent: &impl IsA<gtk::Window>,
    options: FileDialog,
) -> Result<Option<PathBuf>, ()> {
    let action = if options.save_as.is_some() {
        FileChooserAction::Save
    } else {
        FileChooserAction::Open
    };
    let dialog = FileChooserNative::new(Some(options.title), Some(parent), action, None, None);
    dialog.set_modal(true);
    dialog.set_local_only(true);
    let filter = FileFilter::new();
    filter.set_name(Some(options.filter));
    for extension in options.extensions {
        filter.add_pattern(&format!("*.{extension}"));
    }
    dialog.add_filter(filter);
    if let Some(name) = options.save_as {
        dialog.set_current_name(&name);
        dialog.set_do_overwrite_confirmation(true);
    }
    let result = match dialog.run_future().await {
        ResponseType::Accept => dialog.filename().map(Some).ok_or(()),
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
        for options in [
            FileDialog {
                title: "Backup",
                filter: "Backup",
                extensions: &["sideband-backup"],
                save_as: Some(std::borrow::Cow::Borrowed("My profile.sideband-backup")),
            },
            FileDialog {
                title: "Open",
                filter: "Backup",
                extensions: &["sideband-backup"],
                save_as: None,
            },
            crate::testing::REPORT_DIALOG,
        ] {
            let save = options.save_as.is_some();
            gtk::glib::idle_add_local_once(move || {
                let dialog = gtk::Window::list_toplevels()
                    .into_iter()
                    .find_map(|window| window.downcast::<gtk::FileChooserDialog>().ok())
                    .expect("visible native file picker");
                assert_eq!(dialog.action() == FileChooserAction::Save, save);
                dialog.response(ResponseType::Cancel);
            });
            let result = gtk::glib::MainContext::default().block_on(choose(&parent, options));
            assert!(result.unwrap().is_none());
        }
    }
}
