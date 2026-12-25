//! Replace a file so that a crash, power loss or full disk leaves either the
//! old contents or the new ones, never a part.
//!
//! The parent folder must exist. Callers create it themselves, because a
//! write must not bring back the folder of a removed profile.
use std::{
    fs, io,
    io::Write,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

/// Write `bytes` to a synced temporary file next to `path`. Nothing changes at
/// `path` until the caller persists it. The file is owner-only on Unix;
/// Windows inherits the folder's access.
pub(crate) fn prepare(path: &Path, bytes: &[u8]) -> io::Result<NamedTempFile> {
    let mut file = NamedTempFile::new_in(parent(path)?)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    Ok(file)
}

/// Write `path`, replacing an existing file.
pub(crate) fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    prepare(path, bytes)?.persist(path)?;
    Ok(())
}

/// Write `path`, or fail with `AlreadyExists` and leave the existing file.
pub(crate) fn create_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    prepare(path, bytes)?.persist_noclobber(path)?;
    Ok(())
}

/// Rename a damaged file to `<name>.damaged.<ext>`, or `<name>.damaged-2.<ext>`
/// and so on when earlier ones exist. Returns the new path.
pub(crate) fn set_aside(path: &Path) -> io::Result<PathBuf> {
    let stem = path.file_stem().ok_or(io::ErrorKind::InvalidInput)?;
    let mut number = 1_u32;
    loop {
        let mut name = stem.to_owned();
        name.push(".damaged");
        if number > 1 {
            name.push(format!("-{number}"));
        }
        if let Some(extension) = path.extension() {
            name.push(".");
            name.push(extension);
        }
        let aside = path.with_file_name(name);
        // Claim the name first: a plain rename would replace an earlier file.
        match fs::File::create_new(&aside) {
            Ok(_) => {
                return match fs::rename(path, &aside) {
                    Ok(()) => Ok(aside),
                    Err(error) => {
                        let _ = fs::remove_file(&aside);
                        Err(error)
                    }
                };
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => number += 1,
            Err(error) => return Err(error),
        }
    }
}

fn parent(path: &Path) -> io::Result<&Path> {
    path.parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "the path has no folder"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_failed_replace_leaves_the_target_and_no_temporary_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("settings.json");
        replace(&path, b"old").unwrap();
        replace(&path, b"new").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");
        drop(prepare(&path, b"abandoned").unwrap());
        assert_eq!(fs::read(&path).unwrap(), b"new");
        // No platform replaces a folder with a file.
        let blocked = folder.path().join("folder");
        fs::create_dir(&blocked).unwrap();
        assert!(replace(&blocked, b"new").is_err());
        assert_eq!(names(folder.path()), ["folder", "settings.json"]);
    }

    #[test]
    fn create_new_keeps_an_existing_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("backup");
        create_new(&path, b"first").unwrap();
        let error = create_new(&path, b"second").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&path).unwrap(), b"first");
        assert_eq!(names(folder.path()), ["backup"]);
    }

    #[cfg(unix)]
    #[test]
    fn written_files_are_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("settings.json");
        fs::write(&path, b"old").unwrap();
        replace(&path, b"new").unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn files_set_aside_never_replace_each_other() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("audio.json");
        for (contents, expected) in [
            ("one", "audio.damaged.json"),
            ("two", "audio.damaged-2.json"),
            ("three", "audio.damaged-3.json"),
        ] {
            fs::write(&path, contents).unwrap();
            let aside = set_aside(&path).unwrap();
            assert_eq!(aside.file_name().unwrap(), expected);
            assert_eq!(fs::read_to_string(aside).unwrap(), contents);
            assert!(!path.exists());
        }
        assert!(set_aside(&path).is_err(), "nothing to set aside");
        assert_eq!(names(folder.path()).len(), 3, "no empty claim stays");
    }
}
