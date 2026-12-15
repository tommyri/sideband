//! Size probes use file metadata only. They run off the sampler and never
//! invoke normal cache loading (which can prune files), read contents or recurse.
use super::{AppState, lock};
use crate::commands::parse_server_id;
use serde::Serialize;
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};

#[derive(Default, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(super) struct Sizes {
    ready: bool,
    data_bytes: Option<u64>,
    cache_bytes: Option<u64>,
    log_bytes: Option<u64>,
    server_bytes: Vec<Option<u64>>,
    // No desktop database or persistent attachment cache. Distinguish an
    // unsupported measurement from an empty folder.
    database_bytes: Option<u64>,
    attachment_bytes: Option<u64>,
}

#[derive(Default)]
pub(super) struct Cache {
    updated: Option<Instant>,
    refreshing: bool,
    revision: u64,
    sizes: Sizes,
    names: Vec<String>,
}

pub(super) fn snapshot(app: &AppHandle, state: &AppState) -> (Sizes, Vec<String>) {
    let revision = *state.directory.borrow();
    let mut cache = lock(&state.diagnostics.storage);
    if !cache.refreshing
        && (cache.revision != revision
            || cache
                .updated
                .is_none_or(|at| at.elapsed() >= Duration::from_secs(30)))
    {
        cache.refreshing = true;
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let state = app.state::<AppState>();
            let sample = measure(&app, &state, revision);
            *lock(&state.diagnostics.storage) = sample;
        });
    }
    if cache.revision == revision {
        (cache.sizes.clone(), cache.names.clone())
    } else {
        (Sizes::default(), Vec::new())
    }
}

pub(super) fn folders(app: &AppHandle) -> Folders {
    let data = app.path().app_data_dir().ok();
    Folders {
        cache: data.as_deref().map(|path| path.join("emoji")),
        data,
        logs: app.path().app_log_dir().ok(),
    }
}

pub(super) struct Folders {
    pub(super) data: Option<PathBuf>,
    pub(super) cache: Option<PathBuf>,
    pub(super) logs: Option<PathBuf>,
}

// Missing folders are normal before the first emoji is downloaded. A failure
// part-way through is unknown rather than a misleading partial sum.
fn directory_bytes(directory: &Path) -> io::Result<u64> {
    match fs::symlink_metadata(directory) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(error),
        Ok(meta) if !meta.is_dir() => return Err(io::ErrorKind::NotADirectory.into()),
        Ok(_) => {}
    }
    let mut total = 0_u64;
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            total = total.saturating_add(entry.metadata()?.len());
        }
    }
    Ok(total)
}

fn measure(app: &AppHandle, state: &AppState, revision: u64) -> Cache {
    let Folders { data, logs, .. } = folders(app);
    let data_bytes = data.and_then(|path| directory_bytes(&path).ok());
    let log_bytes = logs
        .and_then(|path| directory_bytes(&path).ok())
        .filter(|n| *n > 0);
    let servers = state.storage.servers();
    let (names, server_bytes): (Vec<_>, Vec<_>) = servers
        .into_iter()
        .map(|server| {
            let size = parse_server_id(&server.id).ok().and_then(|id| {
                let path = state.emoji.store.folder(&id);
                let catalog = directory_bytes(&path).ok()?;
                let images = directory_bytes(&path.join("images")).ok()?;
                Some(catalog.saturating_add(images))
            });
            (server.label, size)
        })
        .unzip();
    Cache {
        updated: Some(Instant::now()),
        refreshing: false,
        revision,
        sizes: Sizes {
            ready: true,
            data_bytes,
            cache_bytes: server_bytes.iter().copied().sum(),
            server_bytes,
            log_bytes,
            ..Sizes::default()
        },
        names,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn storage_is_metadata_only_and_excludes_nested_or_linked_data() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        fs::write(root.join("private"), b"token").unwrap();
        let directory = root.join("cache");
        assert_eq!(directory_bytes(&directory).unwrap(), 0);
        fs::create_dir(&directory).unwrap();
        fs::write(directory.join("file"), b"secret").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(root.join("private"), directory.join("link")).unwrap();
        assert_eq!(directory_bytes(root).unwrap(), 5);
        assert_eq!(directory_bytes(&directory).unwrap(), 6);
        assert!(directory_bytes(&root.join("private")).is_err());
        assert!(directory.join("file").exists());
    }
}
