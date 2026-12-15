//! Saved attachments stay in Sideband downloads. File actions take only an
//! opaque handle. Verify the original bytes again before handing a file
//! to the OS, even when its name and length have not changed.
use super::error;
use crate::{state::lock, types::ApiError};
use ring::digest::{self, SHA256};
use serde::{Deserialize, Serialize};
use ss_core::Id;
use std::{
    collections::VecDeque,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};
use tempfile::NamedTempFile;

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Open,
    Reveal,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Receipt {
    id: Id,
    filename: String,
    can_open: bool,
}

#[derive(Clone)]
pub(super) struct Download {
    receipt: Receipt,
    path: PathBuf,
    hash: digest::Digest,
    size: u64,
}

#[derive(Default)]
pub struct Downloads(Mutex<VecDeque<Download>>);

impl Downloads {
    pub(super) fn remember(&self, download: Download) -> Receipt {
        let receipt = download.receipt.clone();
        let mut entries = lock(&self.0);
        entries.push_front(download);
        entries.truncate(256);
        receipt
    }

    pub(super) fn lookup(&self, id: Id) -> Result<Download, ApiError> {
        lock(&self.0)
            .iter()
            .find(|item| item.receipt.id == id)
            .cloned()
            .ok_or_else(missing)
    }
}

fn missing() -> ApiError {
    ApiError::new(
        "attachment_missing",
        "The saved file has changed or is no longer available. Download it again.",
    )
}

impl Download {
    fn verify(&self, action: Action) -> Result<(), ApiError> {
        if matches!(action, Action::Open) && !self.receipt.can_open {
            return Err(ApiError::new(
                "attachment_unsafe",
                "Use Show in folder to inspect this file.",
            ));
        }
        let folder = self.path.parent().ok_or_else(missing)?;
        let dir = folder.symlink_metadata().map_err(|_| missing())?;
        let file = self.path.symlink_metadata().map_err(|_| missing())?;
        if !dir.is_dir() || !file.is_file() || file.len() != self.size {
            return Err(missing());
        }
        let mut reader = fs::File::open(&self.path)
            .map_err(|_| missing())?
            .take(self.size + 1);
        let mut hash = digest::Context::new(&SHA256);
        let mut buffer = [0; 16 * 1024];
        loop {
            let n = reader.read(&mut buffer).map_err(|_| missing())?;
            if n == 0 {
                break;
            }
            hash.update(&buffer[..n]);
        }
        if hash.finish().as_ref() != self.hash.as_ref() {
            return Err(missing());
        }
        Ok(())
    }

    pub(super) fn perform(&self, action: Action) -> Result<(), ApiError> {
        self.verify(action)?;
        match action {
            Action::Open => tauri_plugin_opener::open_path(&self.path, None::<&str>),
            Action::Reveal => tauri_plugin_opener::reveal_item_in_dir(&self.path),
        }
        .map_err(|_| error("Could not open the file or its folder."))
    }
}

// The displayed MIME type comes from a remote server. Decide locally whether
// to offer Open, requiring both an allowed extension and corresponding bytes.
fn can_open(path: &Path, bytes: &[u8]) -> bool {
    let Some(ext) = path.extension().and_then(|s| s.to_str()) else {
        return false;
    };
    let ext = ext.to_ascii_lowercase();
    // Bound type detection on untrusted archives and compound documents.
    let mime = infer::get(&bytes[..bytes.len().min(8192)]).map(|kind| kind.mime_type());
    matches!(
        (ext.as_str(), mime),
        ("pdf", Some("application/pdf"))
            | ("jpg" | "jpeg", Some("image/jpeg"))
            | ("png", Some("image/png"))
            | ("gif", Some("image/gif"))
            | ("webp", Some("image/webp"))
            | ("webm", Some("video/webm" | "audio/webm"))
            | ("mp4", Some("video/mp4"))
            | ("mp3", Some("audio/mpeg"))
            | ("wav", Some("audio/wav" | "audio/x-wav"))
            | ("ogg", Some("audio/ogg"))
            | ("m4a", Some("audio/mp4" | "audio/x-m4a"))
    ) || (ext == "txt"
        && mime.is_none()
        && !bytes.contains(&0)
        && std::str::from_utf8(bytes).is_ok())
}

// A cancelled transfer drops this temporary file, including when a blocking
// worker is still finishing a write. Only a completed transfer publishes it.
pub(super) struct Pending {
    file: NamedTempFile,
    download: Download,
}

impl Pending {
    pub(super) fn write(folder: &Path, filename: &str, bytes: &[u8]) -> Result<Self, ApiError> {
        fs::create_dir_all(folder).map_err(error)?;
        if !folder.symlink_metadata().map_err(error)?.is_dir() {
            return Err(error("The downloads folder must be a directory."));
        }
        let mut file = NamedTempFile::new_in(folder).map_err(error)?;
        mark_downloaded(file.path(), file.as_file())
            .map_err(|e| error(format!("Could not mark the file as downloaded: {e}")))?;
        file.write_all(bytes).map_err(error)?;

        // The prefix also avoids reserved Windows names.
        let filename = format!("{}-{}", Id::generate(), safe_filename(filename));
        let path = folder.join(&filename);
        let receipt = Receipt {
            id: Id::generate(),
            filename,
            can_open: can_open(&path, bytes),
        };
        let download = Download {
            receipt,
            path,
            hash: digest::digest(&SHA256, bytes),
            size: bytes.len() as u64,
        };
        Ok(Self { file, download })
    }

    pub(super) fn publish(self) -> Result<Download, ApiError> {
        self.file
            .persist_noclobber(&self.download.path)
            .map_err(error)?;
        Ok(self.download)
    }
}
fn safe_filename(value: &str) -> String {
    let name: String = value
        .chars()
        .map(|c| {
            if c.is_control()
                || "/\\:<>\"|?*".contains(c)
                || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
            {
                '_'
            } else {
                c
            }
        })
        .take(256)
        .collect();
    let name = name.trim_matches([' ', '.']);
    if name.is_empty() {
        "file".into()
    } else if name.len() > 200 {
        // Stay under the per-component byte limit including the unique prefix.
        let suffix = name.rfind('.').map_or("", |dot| &name[dot..]);
        let suffix = if suffix.len() <= 16 { suffix } else { "" };
        let end = name.floor_char_boundary(200 - suffix.len());
        format!("{}{suffix}", &name[..end])
    } else {
        name.to_owned()
    }
}
/// Sets `com.apple.quarantine` in the format Apple's downloaders use, so
/// Gatekeeper checks the file when it is opened. Per file rather than
/// `LSFileQuarantineEnabled`, which would also quarantine the app's own
/// storage and the updater's files, and does not apply to unbundled builds.
#[cfg(target_os = "macos")]
fn mark_downloaded(_path: &Path, file: &std::fs::File) -> std::io::Result<()> {
    use std::fmt::Write as _;
    use xattr::FileExt;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(std::io::Error::other)?
        .as_secs();
    // Flags 0x83, as on browser downloads. The event id is a
    // fresh ULID in UUID form; no Launch Services event record is written.
    let mut value = format!("0083;{now:08x};Sideband;");
    for (i, byte) in Id::generate().as_bytes().iter().enumerate() {
        if matches!(i, 4 | 6 | 8 | 10) {
            value.push('-');
        }
        let _ = write!(value, "{byte:02X}");
    }
    file.set_xattr("com.apple.quarantine", value.as_bytes())
}
/// Writes the Mark of the Web (Internet zone), which SmartScreen and the
/// "downloaded from the internet" prompt read. First written on a Mac
/// without a Windows target, so it was not compiled there (T-104).
#[cfg(windows)]
fn mark_downloaded(path: &Path, _file: &std::fs::File) -> std::io::Result<()> {
    let mut stream = path.as_os_str().to_owned();
    stream.push(":Zone.Identifier");
    std::fs::write(stream, b"[ZoneTransfer]\r\nZoneId=3\r\n")
}
/// Linux has no download mark that the desktop checks before running a file.
#[cfg(not(any(target_os = "macos", windows)))]
#[allow(clippy::unnecessary_wraps)] // Same signature as the macOS and Windows marks.
fn mark_downloaded(_path: &Path, _file: &std::fs::File) -> std::io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_matching_file_types_allow_opening() {
        let pdf = b"%PDF-1.4\n";
        assert!(can_open(Path::new("notes.PDF"), pdf));
        assert!(can_open(Path::new("notes.txt"), b"Notes"));
        assert!(!can_open(Path::new("notes.txt"), b"MZ\0"));
        assert!(!can_open(Path::new("notes.png"), pdf));
        assert!(!can_open(Path::new("notes.pdf"), b"not a document"));
        assert!(!can_open(Path::new("notes.pdf.command"), pdf));
        assert!(!can_open(Path::new("notes.desktop"), b"[Desktop Entry]"));
    }

    #[test]
    fn only_completed_unchanged_files_are_actionable() {
        let dir = tempfile::tempdir().unwrap();
        let downloads = Downloads::default();
        assert!(downloads.lookup(Id::generate()).is_err());
        let pending = Pending::write(dir.path(), "notes.txt", b"hello").unwrap();
        let receipt = downloads.remember(pending.publish().unwrap());
        let reply = serde_json::to_value(&receipt).unwrap();
        assert_eq!(reply["canOpen"], true);
        assert_eq!(reply["id"], receipt.id.to_string());
        assert_eq!(reply["filename"], receipt.filename);
        assert!(!reply.to_string().contains(dir.path().to_str().unwrap()));
        let item = downloads.lookup(receipt.id).unwrap();
        item.verify(Action::Reveal).unwrap();
        item.verify(Action::Open).unwrap();
        fs::write(&item.path, b"other").unwrap();
        assert_eq!(
            item.verify(Action::Open).unwrap_err().code,
            "attachment_missing"
        );
        fs::remove_file(&item.path).unwrap();
        assert_eq!(
            item.verify(Action::Reveal).unwrap_err().code,
            "attachment_missing"
        );
    }

    #[test]
    fn other_files_can_only_be_revealed() {
        let dir = tempfile::tempdir().unwrap();
        let pending = Pending::write(dir.path(), "run.command", b"#!/bin/sh\n").unwrap();
        let item = pending.publish().unwrap();
        item.verify(Action::Reveal).unwrap();
        assert!(!item.receipt.can_open);
        assert_eq!(
            item.verify(Action::Open).unwrap_err().code,
            "attachment_unsafe"
        );
    }

    #[test]
    fn cancelled_and_failed_saves_leave_no_partial_file() {
        let dir = tempfile::tempdir().unwrap();
        let pending = Pending::write(dir.path(), "line.txt", b"first").unwrap();
        assert!(!pending.download.path.exists());
        drop(pending);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
        let failed = Pending::write(dir.path(), "line.txt", b"second").unwrap();
        let existing = failed.download.path.clone();
        fs::write(&existing, b"keep me").unwrap();
        assert!(failed.publish().is_err());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        assert_eq!(fs::read(existing).unwrap(), b"keep me");
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_cannot_redirect_saves_or_actions() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("link");
        symlink(dir.path(), &link).unwrap();
        assert!(Pending::write(&link, "notes.txt", b"hello").is_err());
        let item = Pending::write(dir.path(), "notes.txt", b"hello")
            .unwrap()
            .publish()
            .unwrap();
        let moved = dir.path().join("moved");
        fs::rename(&item.path, &moved).unwrap();
        symlink(&moved, &item.path).unwrap();
        assert!(item.verify(Action::Open).is_err());
        assert!(item.verify(Action::Reveal).is_err());
    }
    fn save_file(folder: &Path, filename: &str, bytes: &[u8]) -> Result<String, ApiError> {
        let file = Pending::write(folder, filename, bytes)?.publish()?;
        Ok(file.path.to_string_lossy().into_owned())
    }
    #[test]
    fn downloads_cannot_escape_the_folder_or_overwrite_files() {
        let dir = tempfile::tempdir().unwrap();
        let first = save_file(dir.path(), "../../CON:<bad>\\name", b"first").unwrap();
        let second = save_file(dir.path(), "../../CON:<bad>\\name", b"second").unwrap();
        assert_ne!(first, second);
        assert_eq!(Path::new(&first).parent(), Some(dir.path()));
        assert_eq!(std::fs::read(first).unwrap(), b"first");
        assert_eq!(safe_filename("..."), "file");
        assert_eq!(safe_filename("abc\u{202e}fdp.exe"), "abc_fdp.exe");
        let long = safe_filename(&format!("{}.png", "🙂".repeat(160)));
        assert!(long.len() <= 200);
        assert_eq!(Path::new(&long).extension().unwrap(), "png");
    }
    #[cfg(target_os = "macos")]
    #[test]
    fn saved_downloads_carry_the_quarantine_mark() {
        let dir = tempfile::tempdir().unwrap();
        let path = save_file(dir.path(), "run me.command", b"#!/bin/sh\n").unwrap();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let value = xattr::get(&path, "com.apple.quarantine")
            .unwrap()
            .expect("a saved download has com.apple.quarantine");
        let value = String::from_utf8(value).unwrap();
        let fields: Vec<&str> = value.split(';').collect();
        assert_eq!(fields.len(), 4, "{value}");
        assert_eq!(fields[0], "0083", "{value}");
        let at = u64::from_str_radix(fields[1], 16).unwrap();
        assert!(at <= now && now - at < 60, "{value}");
        assert_eq!(fields[1], format!("{at:08x}"), "{value}");
        assert_eq!(fields[2], "Sideband", "{value}");
        let groups: Vec<usize> = fields[3].split('-').map(str::len).collect();
        assert_eq!(groups, [8, 4, 4, 4, 12], "{value}");
        assert!(
            fields[3]
                .chars()
                .all(|c| c == '-' || c.is_ascii_digit() || c.is_ascii_uppercase()),
            "{value}"
        );
        assert_eq!(std::fs::read(&path).unwrap(), b"#!/bin/sh\n");
    }
    #[cfg(windows)]
    #[test]
    fn saved_downloads_carry_the_mark_of_the_web() {
        let dir = tempfile::tempdir().unwrap();
        let path = save_file(dir.path(), "setup.exe", b"MZ").unwrap();
        let stream = std::fs::read(format!("{path}:Zone.Identifier")).unwrap();
        assert_eq!(stream, b"[ZoneTransfer]\r\nZoneId=3\r\n");
        assert_eq!(std::fs::read(&path).unwrap(), b"MZ");
    }
}
