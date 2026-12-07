//! Emoji on disk, one folder per server under `<app data>/emoji/`:
//! `set.json` (the set, limits, ceilings and marker) and `images/`, the
//! image cache keyed by attachment id, with a still variant per animated
//! emoji. The folder name encodes the server id, hashing long ids to fit one
//! path component. File names come from parsed attachment ids.
//!
//! Every method blocks on the disk. Async callers use `spawn_blocking`.
use crate::state::lock;
use ss_client_core::emoji::EmojiSet;
use ss_core::Id;
use ss_net::pins::ServerId;
use std::{
    cell::OnceCell,
    collections::{BTreeMap, HashMap, HashSet},
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

/// Largest image cache per server.
pub const CAP: u64 = 256 * 1024 * 1024;
const SET_FILE: &str = "set.json";
const IMAGES: &str = "images";
const STILL: &str = ".still";

/// One cached image: an emoji's file as served, or the first frame of an
/// animated one as a PNG.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key {
    pub attachment: Id,
    pub still: bool,
}

impl Key {
    fn file(self) -> String {
        if self.still {
            format!("{}{STILL}", self.attachment)
        } else {
            self.attachment.to_string()
        }
    }
    fn parse(name: &str) -> Option<Self> {
        let (id, still) = name
            .strip_suffix(STILL)
            .map_or((name, false), |id| (id, true));
        let attachment: Id = id.parse().ok()?;
        // Only the canonical spelling: no alias names a second file.
        (attachment.to_string() == id).then_some(Self { attachment, still })
    }
}

#[derive(Default)]
struct Index {
    entries: HashMap<Key, Entry>,
    total: u64,
    /// Last use handed out, so uses in one millisecond still order.
    clock: u128,
}

#[derive(Clone, Copy)]
struct Entry {
    size: u64,
    used: u128,
}

impl Index {
    fn tick(&mut self) -> u128 {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_millis());
        self.clock = now.max(self.clock + 1);
        self.clock
    }
    fn insert(&mut self, key: Key, size: u64, used: u128) {
        if let Some(old) = self.entries.insert(key, Entry { size, used }) {
            self.total -= old.size;
        }
        self.total += size;
        self.clock = self.clock.max(used);
    }
    fn remove(&mut self, key: Key) -> bool {
        match self.entries.remove(&key) {
            Some(old) => {
                self.total -= old.size;
                true
            }
            None => false,
        }
    }
    /// The least recently used key other than `keep`.
    fn oldest(&self, keep: Key) -> Option<Key> {
        self.entries
            .iter()
            .filter(|(key, _)| **key != keep)
            .min_by_key(|(_, entry)| entry.used)
            .map(|(key, _)| *key)
    }
}

/// One lock per server orders membership, disk writes and cache invalidation.
#[derive(Default)]
struct Cache {
    set: OnceCell<Option<Arc<EmojiSet>>>,
    dirty: bool,
    index: Option<Index>,
}

impl Cache {
    fn set(&mut self, folder: &Path) -> Option<Arc<EmojiSet>> {
        self.set
            .get_or_init(|| {
                let bytes = std::fs::read(folder.join(SET_FILE)).ok()?;
                serde_json::from_slice(&bytes).ok().map(Arc::new)
            })
            .clone()
    }

    fn index(&mut self, folder: &Path) -> &mut Index {
        self.index.get_or_insert_with(|| scan(folder))
    }

    /// Leave the current set dirty on any failure, including rename.
    fn persist(&mut self, folder: &Path) -> io::Result<()> {
        if let Some(Some(set)) = self.set.get().filter(|_| self.dirty) {
            std::fs::create_dir_all(folder)?;
            let mut file = tempfile::NamedTempFile::new_in(folder)?;
            serde_json::to_writer(file.as_file_mut(), &**set)?;
            file.as_file().sync_all()?;
            file.persist(folder.join(SET_FILE)).map_err(|e| e.error)?;
            self.dirty = false;
        }
        Ok(())
    }
}

#[derive(Default)]
struct ServerCache {
    data: Mutex<Cache>,
    /// Orders watcher commits and notifications with session replacement and removal.
    publication: Arc<tokio::sync::Mutex<()>>,
}

/// Sets and cached images of every server.
pub struct Store {
    root: PathBuf,
    cap: u64,
    servers: Mutex<BTreeMap<ServerId, Arc<ServerCache>>>,
}

impl Store {
    pub fn new(root: PathBuf, cap: u64) -> Self {
        Self {
            root,
            cap,
            servers: Mutex::default(),
        }
    }

    fn cache(&self, server: &ServerId) -> Arc<ServerCache> {
        lock(&self.servers)
            .entry(server.clone())
            .or_default()
            .clone()
    }

    /// Serialize ownership changes and publication for one server.
    pub async fn publication(&self, server: &ServerId) -> tokio::sync::OwnedMutexGuard<()> {
        self.cache(server).publication.clone().lock_owned().await
    }

    /// Preserve existing cache folders where their hex name fits the
    /// 255-byte component limit. Longer identities use a separate namespace.
    pub fn folder(&self, server: &ServerId) -> PathBuf {
        use data_encoding::HEXLOWER;
        let id = server.as_str().as_bytes();
        let name = if id.len() <= 127 {
            HEXLOWER.encode(id)
        } else {
            let hash = ring::digest::digest(&ring::digest::SHA256, id);
            format!("sha256-{}", HEXLOWER.encode(hash.as_ref()))
        };
        self.root.join(name)
    }

    /// Current membership, loaded from disk on first use.
    pub fn set(&self, server: &ServerId) -> Option<Arc<EmojiSet>> {
        lock(&self.cache(server).data).set(&self.folder(server))
    }

    /// Apply membership and prune removed images even when persistence fails.
    pub fn save_set(&self, server: &ServerId, set: Arc<EmojiSet>) -> io::Result<()> {
        let server_cache = self.cache(server);
        let mut cache = lock(&server_cache.data);
        let folder = self.folder(server);
        if cache.set(&folder).as_ref() != Some(&set) {
            let keep: HashSet<_> = set.emoji.iter().map(|e| e.attachment_id).collect();
            cache.set = OnceCell::from(Some(set));
            cache.dirty = true;
            let images = folder.join(IMAGES);
            let index = cache.index(&images);
            let gone: Vec<_> = index
                .entries
                .keys()
                .filter(|key| !keep.contains(&key.attachment))
                .copied()
                .collect();
            for key in gone {
                index.remove(key);
                let _ = std::fs::remove_file(images.join(key.file()));
            }
        }
        cache.persist(&folder)
    }

    /// Retry the latest dirty set. Forgetting a server clears pending writes.
    pub fn flush(&self, server: &ServerId) -> io::Result<()> {
        lock(&self.cache(server).data).persist(&self.folder(server))
    }

    /// Forget a server under the same lock as image installation.
    pub fn forget(&self, server: &ServerId) -> io::Result<()> {
        let server_cache = self.cache(server);
        let mut cache = lock(&server_cache.data);
        *cache = Cache {
            set: OnceCell::from(None),
            ..Default::default()
        };
        match std::fs::remove_dir_all(self.folder(server)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    /// A cached image of the current set, marked as just used.
    pub fn image(&self, server: &ServerId, key: Key) -> Option<Vec<u8>> {
        let server_cache = self.cache(server);
        let mut cache = lock(&server_cache.data);
        let folder = self.folder(server);
        cache.set(&folder)?.by_attachment(key.attachment)?;
        let images = folder.join(IMAGES);
        let index = cache.index(&images);
        index.entries.get(&key)?;
        let path = images.join(key.file());
        let Ok(bytes) = std::fs::read(&path) else {
            index.remove(key);
            return None;
        };
        let used = index.tick();
        index.insert(key, bytes.len() as u64, used);
        let _ = std::fs::File::options()
            .write(true)
            .open(&path)
            .and_then(|file| file.set_modified(SystemTime::now()));
        Some(bytes)
    }

    /// Commit an image only while its attachment belongs to this server.
    /// False means the request must be refused. An I/O error only prevents caching.
    pub fn put_image(&self, server: &ServerId, key: Key, bytes: &[u8]) -> io::Result<bool> {
        let server_cache = self.cache(server);
        let mut cache = lock(&server_cache.data);
        let folder = self.folder(server);
        if cache
            .set(&folder)
            .is_none_or(|set| set.by_attachment(key.attachment).is_none())
        {
            return Ok(false);
        }
        let size = bytes.len() as u64;
        if size > self.cap {
            return Ok(true);
        }
        let images = folder.join(IMAGES);
        let index = cache.index(&images);
        std::fs::create_dir_all(&images)?;
        let mut file = tempfile::NamedTempFile::new_in(&images)?;
        std::io::Write::write_all(file.as_file_mut(), bytes)?;
        file.persist(images.join(key.file()))
            .map_err(|error| error.error)?;
        let used = index.tick();
        index.insert(key, size, used);
        while index.total > self.cap {
            let Some(oldest) = index.oldest(key) else {
                break;
            };
            let _ = std::fs::remove_file(images.join(oldest.file()));
            index.remove(oldest);
        }
        Ok(true)
    }

    #[cfg(test)]
    pub fn cached_bytes(&self, server: &ServerId) -> u64 {
        lock(&self.cache(server).data)
            .index(&self.folder(server).join(IMAGES))
            .total
    }

    #[cfg(test)]
    pub fn has_image(&self, server: &ServerId, key: Key) -> bool {
        self.folder(server).join(IMAGES).join(key.file()).exists()
    }
}

/// Reads a server's image folder into an index, oldest use from file times.
fn scan(folder: &Path) -> Index {
    let mut index = Index::default();
    let Ok(entries) = std::fs::read_dir(folder) else {
        return index;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let key = name.to_str().and_then(Key::parse);
        let meta = entry.metadata().ok().filter(std::fs::Metadata::is_file);
        match (key, meta) {
            (Some(key), Some(meta)) => {
                let used = meta
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                    .map_or(0, |since| since.as_millis());
                index.insert(key, meta.len(), used);
            }
            _ => {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    index
}
