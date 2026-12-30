//! Moves the data of versions up to 0.1.4-alpha.10, whose app ID was another
//! one, to the folders of this app ID. The keys in the system's password store
//! never carried the app ID, so they stay where they are.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const NEW: &str = "com.sideband.desktop";
const OLD: &str = "com.socialspeak.desktop";
/// After an update on Windows, helper processes of the old version can hold
/// the web view's files for a moment.
const PATIENCE: Duration = Duration::from_secs(15);

/// Call before anything creates a folder for the app. Exits when the data
/// can't be moved: starting without it would look like a new installation, and
/// its new folders would keep the old ones from being moved later.
pub(crate) fn move_data(identifier: &str) {
    // Test apps with an ID of their own have nothing to do with this data.
    if identifier != NEW {
        return;
    }
    if let Err((folder, error)) = move_all(&parents(), PATIENCE) {
        let text = format!(
            "Your Sideband data is safe, but it couldn’t be moved to its new folder. \
             Quit other copies of Sideband or restart the computer, then open Sideband again.\n\n\
             {}\n{error}",
            folder.display()
        );
        eprintln!("{text}");
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("Sideband can’t start")
            .set_description(text)
            .show();
        std::process::exit(1);
    }
}

/// The folders in which Tauri and the web view keep one folder per app ID.
fn parents() -> Vec<PathBuf> {
    // Several are the same folder on some systems. The second move finds nothing.
    let mut all = vec![
        dirs::data_dir(),
        dirs::config_dir(),
        dirs::data_local_dir(),
        dirs::cache_dir(),
    ];
    if cfg!(target_os = "macos") {
        all.extend(
            ["Logs", "WebKit", "HTTPStorages"]
                .map(|name| dirs::home_dir().map(|home| home.join("Library").join(name))),
        );
    }
    all.into_iter().flatten().collect()
}

/// Each folder moves in one step, so an interrupted start continues next time.
fn move_all(parents: &[PathBuf], patience: Duration) -> Result<(), (PathBuf, io::Error)> {
    let give_up = Instant::now() + patience;
    for parent in parents {
        while let Err(error) = move_one(parent) {
            if Instant::now() >= give_up {
                return Err((parent.join(OLD), error));
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    Ok(())
}

fn move_one(parent: &Path) -> io::Result<()> {
    let (old, new) = (parent.join(OLD), parent.join(NEW));
    if !old.try_exists()? {
        return Ok(());
    }
    // An empty folder holds nothing to keep. A used one belongs to this
    // version already, for example after going back to the old one for a while.
    match fs::remove_dir(&new) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) if error.kind() == io::ErrorKind::DirectoryNotEmpty => return Ok(()),
        Err(error) => return Err(error),
    }
    fs::rename(old, new)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(parent: &Path, id: &str, text: &str) {
        fs::create_dir_all(parent.join(id).join("nested")).unwrap();
        fs::write(parent.join(id).join("nested/file"), text).unwrap();
    }

    fn read(parent: &Path, id: &str) -> Option<String> {
        fs::read_to_string(parent.join(id).join("nested/file")).ok()
    }

    #[test]
    fn data_moves_once_from_every_folder() {
        let dir = tempfile::tempdir().unwrap();
        let (roaming, local) = (dir.path().join("roaming"), dir.path().join("local"));
        write(&roaming, OLD, "profile");
        write(&local, OLD, "pages");
        // Left by a start that was interrupted.
        fs::create_dir(local.join(NEW)).unwrap();
        let parents = [
            roaming.clone(),
            local.clone(),
            roaming.clone(),
            dir.path().join("none"),
        ];
        for _ in 0..2 {
            move_all(&parents, Duration::ZERO).unwrap();
            assert_eq!(read(&roaming, NEW).as_deref(), Some("profile"));
            assert_eq!(read(&local, NEW).as_deref(), Some("pages"));
            assert!(!roaming.join(OLD).exists() && !local.join(OLD).exists());
        }
    }

    #[test]
    fn data_of_this_version_is_never_replaced() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), OLD, "old");
        write(dir.path(), NEW, "new");
        move_all(&[dir.path().to_path_buf()], Duration::ZERO).unwrap();
        assert_eq!(read(dir.path(), NEW).as_deref(), Some("new"));
        assert_eq!(read(dir.path(), OLD).as_deref(), Some("old"));
    }

    #[test]
    fn a_folder_that_cannot_move_is_reported_and_stays() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), OLD, "profile");
        fs::write(dir.path().join(NEW), "a file is in the way").unwrap();
        let (folder, _) = move_all(&[dir.path().to_path_buf()], Duration::ZERO).unwrap_err();
        assert_eq!(folder, dir.path().join(OLD));
        assert_eq!(read(dir.path(), OLD).as_deref(), Some("profile"));
    }

    #[test]
    fn the_app_has_the_id_the_data_moves_to() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(config["identifier"], NEW);
    }
}
