//! A consistent database image plus its live attachment blobs, in one tar file.

use sqlx::Connection;
use std::{
    fs::{File, TryLockError},
    io::{Cursor, ErrorKind},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

use crate::db::{self, Pool};

// Online backups run in another process. Pin the blobs until the archive is
// finished without holding a SQLite writer or delaying access revocation.
fn lock_file(data_dir: &Path) -> std::io::Result<File> {
    File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(data_dir.join("backup.lock"))
}

pub(crate) fn pin_blobs(data_dir: &Path) -> std::io::Result<File> {
    let file = lock_file(data_dir)?;
    file.lock()?;
    Ok(file)
}

/// Defer to the next cleanup pass if a backup is reading the blobs.
pub(crate) fn try_cleanup(data_dir: &Path) -> std::io::Result<Option<File>> {
    let file = lock_file(data_dir)?;
    match file.try_lock_shared() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(err)) => Err(err),
    }
}

/// What a finished backup could not do. The file is in place either way.
#[derive(Debug)]
pub struct Report {
    /// Stored paths of attachments the database lists but the disk no longer has.
    pub missing: Vec<String>,
    /// Flushing the folder failed, so a power cut could still undo the rename.
    pub unflushed: Option<std::io::Error>,
}

/// Writes `socialspeak.db` and `attachments/` into `destination`, replacing
/// the previous file only once the new one is complete and on disk.
pub async fn write(pool: &Pool, data_dir: &Path, destination: &Path) -> Result<Report, Error> {
    std::fs::create_dir_all(folder(destination))?;
    let destination = resolve(destination)?;
    let data_dir = data_dir.to_path_buf();
    let lock_dir = data_dir.clone();
    let pin = tokio::task::spawn_blocking(move || pin_blobs(&lock_dir))
        .await
        .map_err(|_| Error::Join)??;
    let (bytes, paths) = snapshot(pool).await?;
    tokio::task::spawn_blocking(move || {
        let _pin = pin;
        pack(&destination, &bytes, &data_dir, &paths)
    })
    .await
    .map_err(|_| Error::Join)?
}

fn folder(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

/// The file to replace. A link stays and the file it points at is replaced.
/// Anything else that is not a regular file is refused: a rename would put
/// the backup in its place.
fn resolve(destination: &Path) -> std::io::Result<PathBuf> {
    let mut path = destination.to_path_buf();
    // Linux gives up after 40 links too.
    for _ in 0..40 {
        let kind = match path.symlink_metadata() {
            Ok(found) => found.file_type(),
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(path),
            Err(error) => return Err(error),
        };
        if kind.is_file() {
            return Ok(path);
        }
        let folder = folder(&path).canonicalize()?;
        // `/dev/stdout` leads to whatever the shell opened, such as a job's log.
        if !kind.is_symlink() || folder.starts_with("/dev") || folder.starts_with("/proc") {
            break;
        }
        path = folder.join(path.read_link()?);
    }
    Err(std::io::Error::new(
        ErrorKind::InvalidInput,
        "the backup target must be a regular file or a new name, not a folder, a device or standard output",
    ))
}

async fn snapshot(pool: &Pool) -> Result<(Vec<u8>, Vec<String>), Error> {
    let mut conn = pool.write().await;
    // The CLI and the running server use different SQLite connections. Take
    // the manifest and DB image in one snapshot, then release it before I/O.
    let mut tx = conn.begin().await?;
    let paths =
        sqlx::query_scalar("SELECT DISTINCT storage_path FROM attachments ORDER BY storage_path")
            .fetch_all(&mut *tx)
            .await?;
    let buffer = tx.serialize(None).await?;
    tx.commit().await?;
    Ok((buffer.to_vec(), paths))
}

const TEMP_PREFIX: &str = ".ss-backup-";
const TEMP_SUFFIX: &str = ".partial";
const TEMP_RANDOM: usize = 6;

/// A new file in `folder` that only the owner can read. It stays locked while
/// this run uses it, so another run can tell it from a leftover.
fn temporary(folder: &Path) -> std::io::Result<NamedTempFile> {
    loop {
        // Created with mode 0600 on Unix. Windows applies the folder's permissions.
        let temp = tempfile::Builder::new()
            .prefix(TEMP_PREFIX)
            .suffix(TEMP_SUFFIX)
            .rand_bytes(TEMP_RANDOM)
            .tempfile_in(folder)?;
        // Without lock support, `remove_leftovers` removes nothing either.
        let _ = temp.as_file().lock();
        // Another run can take it for a leftover just before the lock.
        if temp.path().exists() {
            return Ok(temp);
        }
    }
}

/// Removes files of runs that were killed. They hold private messages and can
/// fill the disk. A file that cannot be removed does not stop the backup.
fn remove_leftovers(folder: &Path) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let ours = name
            .to_str()
            .and_then(|name| name.strip_prefix(TEMP_PREFIX)?.strip_suffix(TEMP_SUFFIX))
            .is_some_and(|random| {
                random.len() == TEMP_RANDOM && random.bytes().all(|b| b.is_ascii_alphanumeric())
            });
        if ours
            && entry.file_type().is_ok_and(|kind| kind.is_file())
            && let Ok(file) = File::options().write(true).open(entry.path())
            && file.try_lock().is_ok()
        {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn pack(
    destination: &Path,
    database: &[u8],
    data_dir: &Path,
    paths: &[String],
) -> Result<Report, Error> {
    let folder = folder(destination);
    remove_leftovers(folder);
    // Dropping it on any error below removes the file.
    let mut temp = temporary(folder)?;
    let mut builder = tar::Builder::new(temp.as_file_mut());
    let mut header = tar::Header::new_gnu();
    header.set_size(u64::try_from(database.len()).unwrap_or(u64::MAX));
    header.set_mode(0o644);
    header.set_cksum();
    builder.append_data(&mut header, "socialspeak.db", Cursor::new(database))?;
    // A directory walk would include uploads in progress and files still
    // waiting to be unlinked after expiry or administrative removal.
    let mut missing = Vec::new();
    for path in paths {
        let added = match open_blob(data_dir, path) {
            Ok(mut file) => builder.append_file(path, &mut file),
            Err(error) if error.kind() == ErrorKind::NotFound => {
                missing.push(path.clone());
                Ok(())
            }
            Err(error) => Err(error),
        };
        added.map_err(|source| Error::Attachment {
            path: path.clone(),
            source,
        })?;
    }
    // An unmounted disk can leave an empty folder or old subfolders behind, so
    // only a listed file proves that it is there. Losing every file must not
    // replace a backup that may still have them.
    if !paths.is_empty() && missing.len() == paths.len() {
        return Err(Error::NoAttachments(data_dir.join("attachments")));
    }
    builder.into_inner()?.sync_all()?;
    replace(temp, destination)?;
    Ok(Report {
        missing,
        unflushed: flush_folder(folder).err(),
    })
}

/// Renames the finished file over the target.
#[cfg(not(windows))]
fn replace(temp: NamedTempFile, destination: &Path) -> std::io::Result<()> {
    temp.persist(destination).map_err(|error| error.error)?;
    Ok(())
}

/// Renames the finished file over the target. Windows refuses that while
/// another run replaces the same target, or while a program such as a virus
/// scanner has it open, so try again for a short time.
#[cfg(windows)]
fn replace(mut temp: NamedTempFile, destination: &Path) -> std::io::Result<()> {
    use std::time::{Duration, Instant};

    const ACCESS_DENIED: i32 = 5;
    const SHARING_VIOLATION: i32 = 32;
    let give_up = Instant::now() + Duration::from_secs(5);
    loop {
        let Err(refused) = temp.persist(destination) else {
            return Ok(());
        };
        let busy = matches!(
            refused.error.raw_os_error(),
            Some(ACCESS_DENIED | SHARING_VIOLATION)
        );
        if !busy || Instant::now() >= give_up {
            return Err(refused.error);
        }
        temp = refused.file;
        std::thread::sleep(Duration::from_millis(25));
    }
}

fn open_blob(data_dir: &Path, path: &str) -> std::io::Result<File> {
    let file = db::retention::blob_path(data_dir, path)?;
    if !file.symlink_metadata()?.is_file() {
        return Err(std::io::Error::new(
            ErrorKind::InvalidData,
            "expected a regular attachment",
        ));
    }
    File::open(file)
}

/// Makes the rename itself survive a power cut.
#[cfg(unix)]
fn flush_folder(folder: &Path) -> std::io::Result<()> {
    match File::open(folder)?.sync_all() {
        // Some network file systems cannot flush a folder.
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::InvalidInput | ErrorKind::Unsupported
            ) =>
        {
            Ok(())
        }
        flushed => flushed,
    }
}

/// Windows has no documented way to flush a folder.
#[cfg(not(unix))]
#[allow(clippy::unnecessary_wraps)]
fn flush_folder(_folder: &Path) -> std::io::Result<()> {
    Ok(())
}

/// Backup failed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The tar or the destination could not be written.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// An attachment exists but could not be copied.
    #[error("could not add {path} to the backup")]
    Attachment {
        /// Its stored path, which has no filename or other private content.
        path: String,
        /// The read or write error.
        source: std::io::Error,
    },
    /// The database lists attachments and none of them is on the disk.
    #[error(
        "none of the attachment files in the database exist in {}. Check that the disk or volume with this folder is mounted and that --data-dir is right. No backup was saved",
        .0.display()
    )]
    NoAttachments(PathBuf),
    /// SQLite could not serialize the database.
    #[error(transparent)]
    Database(#[from] db::Error),
    /// The blocking pack task did not finish.
    #[error("backup task was cancelled")]
    Join,
}

impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(db::Error::from(error))
    }
}
