//! A consistent database image plus its live attachment blobs, in one tar file.

use sqlx::Connection;
use std::{
    fs::{File, TryLockError},
    io::{Cursor, ErrorKind},
    path::Path,
};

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

/// Writes `socialspeak.db` and `attachments/` into `destination`.
pub async fn write(pool: &Pool, data_dir: &Path, destination: &Path) -> Result<(), Error> {
    if let Some(parent) = destination.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    let data_dir = data_dir.to_path_buf();
    let lock_dir = data_dir.clone();
    let pin = tokio::task::spawn_blocking(move || pin_blobs(&lock_dir))
        .await
        .map_err(|_| Error::Join)??;
    let (bytes, paths) = snapshot(pool).await?;
    let destination = destination.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let _pin = pin;
        pack(&destination, &bytes, &data_dir, &paths)
    })
    .await
    .map_err(|_| Error::Join)??;
    Ok(())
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

fn pack(
    destination: &Path,
    database: &[u8],
    data_dir: &Path,
    paths: &[String],
) -> Result<(), Error> {
    let file = File::create(destination)?;
    let mut builder = tar::Builder::new(file);
    let mut header = tar::Header::new_gnu();
    header.set_size(u64::try_from(database.len()).unwrap_or(u64::MAX));
    header.set_mode(0o644);
    header.set_cksum();
    builder.append_data(&mut header, "socialspeak.db", Cursor::new(database))?;
    // A directory walk would include uploads in progress and files still
    // waiting to be unlinked after expiry or administrative removal.
    for path in paths {
        let file = db::retention::blob_path(data_dir, path)?;
        if !file.symlink_metadata()?.is_file() {
            return Err(std::io::Error::new(
                ErrorKind::InvalidData,
                "expected a regular attachment",
            )
            .into());
        }
        builder.append_path_with_name(file, path)?;
    }
    builder.finish()?;
    Ok(())
}

/// Backup failed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The tar or the destination could not be written.
    #[error(transparent)]
    Io(#[from] std::io::Error),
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
