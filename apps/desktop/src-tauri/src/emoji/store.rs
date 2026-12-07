//! Emoji on disk, one folder per server under `<app data>/emoji/`:
//! `set.json` (the set, limits, ceilings and marker) and `images/`, the
//! image cache keyed by attachment id, with a still variant per animated
//! emoji. The folder name is the server id in hex, so no host or port
//! character reaches a path; file names come from parsed ids only.
//!
//! Every method blocks on the disk. Async callers use `spawn_blocking`.
use crate::state::lock;
use ss_client_core::emoji::EmojiSet;
use ss_core::Id;
use ss_net::pins::ServerId;
use std::{
    collections::{HashMap, HashSet},
    fmt::Write as _,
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

/// Sets and cached images of every server.
pub struct Store {
    root: PathBuf,
    cap: u64,
    sets: Mutex<HashMap<String, Option<Arc<EmojiSet>>>>,
    indexes: Mutex<HashMap<String, Index>>,
}

impl Store {
    pub fn new(root: PathBuf, cap: u64) -> Self {
        Self {
            root,
            cap,
            sets: Mutex::default(),
            indexes: Mutex::default(),
        }
    }

    /// The folder of one server.
    pub fn folder(&self, server: &ServerId) -> PathBuf {
        let mut name = String::with_capacity(server.as_str().len() * 2);
        for byte in server.as_str().bytes() {
            let _ = write!(name, "{byte:02x}");
        }
        self.root.join(name)
    }

    /// The saved set, from memory or `set.json`. A file that cannot be read
    /// counts as none: the next fetch replaces it.
    pub fn set(&self, server: &ServerId) -> Option<Arc<EmojiSet>> {
        if let Some(held) = lock(&self.sets).get(server.as_str()) {
            return held.clone();
        }
        let loaded = std::fs::read(self.folder(server).join(SET_FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<EmojiSet>(&bytes).ok())
            .map(Arc::new);
        lock(&self.sets)
            .entry(server.as_str().to_owned())
            .or_insert(loaded)
            .clone()
    }

    /// Save `set` whole (written aside, then renamed over the old file) and
    /// serve from it at once.
    pub fn save_set(&self, server: &ServerId, set: Arc<EmojiSet>) -> std::io::Result<()> {
        let folder = self.folder(server);
        std::fs::create_dir_all(&folder)?;
        let mut file = tempfile::NamedTempFile::new_in(&folder)?;
        serde_json::to_writer(file.as_file_mut(), &*set)?;
        file.as_file().sync_all()?;
        file.persist(folder.join(SET_FILE))
            .map_err(|error| error.error)?;
        lock(&self.sets).insert(server.as_str().to_owned(), Some(set));
        Ok(())
    }

    /// Forget a server: its set and every cached image.
    pub fn forget(&self, server: &ServerId) -> std::io::Result<()> {
        lock(&self.sets).insert(server.as_str().to_owned(), None);
        lock(&self.indexes).remove(server.as_str());
        match std::fs::remove_dir_all(self.folder(server)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    fn images(&self, server: &ServerId) -> PathBuf {
        self.folder(server).join(IMAGES)
    }

    /// Runs `work` on the server's index, reading the folder first when this
    /// run has not yet. Unknown files there (an interrupted write) go.
    fn with_index<T>(&self, server: &ServerId, work: impl FnOnce(&mut Index, &Path) -> T) -> T {
        let folder = self.images(server);
        let mut indexes = lock(&self.indexes);
        let index = indexes
            .entry(server.as_str().to_owned())
            .or_insert_with(|| scan(&folder));
        work(index, &folder)
    }

    /// A cached image, marked as just used.
    pub fn image(&self, server: &ServerId, key: Key) -> Option<Vec<u8>> {
        self.with_index(server, |index, folder| {
            index.entries.get(&key)?;
            let path = folder.join(key.file());
            let Ok(bytes) = std::fs::read(&path) else {
                index.remove(key);
                return None;
            };
            let used = index.tick();
            index.insert(key, bytes.len() as u64, used);
            // The order survives a restart through the file time.
            let _ = std::fs::File::options()
                .write(true)
                .open(&path)
                .and_then(|file| file.set_modified(SystemTime::now()));
            Some(bytes)
        })
    }

    /// Cache an image, then evict the least recently used ones until the
    /// server's images fit the cap. An image larger than the cap is not kept.
    pub fn put_image(&self, server: &ServerId, key: Key, bytes: &[u8]) -> std::io::Result<()> {
        let size = bytes.len() as u64;
        if size > self.cap {
            return Ok(());
        }
        self.with_index(server, |index, folder| {
            std::fs::create_dir_all(folder)?;
            let mut file = tempfile::NamedTempFile::new_in(folder)?;
            std::io::Write::write_all(file.as_file_mut(), bytes)?;
            file.persist(folder.join(key.file()))
                .map_err(|error| error.error)?;
            let used = index.tick();
            index.insert(key, size, used);
            while index.total > self.cap {
                let Some(oldest) = index.oldest(key) else {
                    break;
                };
                let _ = std::fs::remove_file(folder.join(oldest.file()));
                index.remove(oldest);
            }
            Ok(())
        })
    }

    /// Drop an emoji's cached files, still variant included.
    pub fn drop_images(&self, server: &ServerId, attachment: Id) {
        self.with_index(server, |index, folder| {
            for still in [false, true] {
                let key = Key { attachment, still };
                index.remove(key);
                let _ = std::fs::remove_file(folder.join(key.file()));
            }
        });
    }

    /// Drop every cached file whose emoji is not in `set`.
    pub fn retain_images(&self, server: &ServerId, set: &EmojiSet) {
        let keep: HashSet<Id> = set.emoji.iter().map(|e| e.attachment_id).collect();
        self.with_index(server, |index, folder| {
            let gone: Vec<Key> = index
                .entries
                .keys()
                .filter(|key| !keep.contains(&key.attachment))
                .copied()
                .collect();
            for key in gone {
                index.remove(key);
                let _ = std::fs::remove_file(folder.join(key.file()));
            }
        });
    }

    /// Bytes cached for a server.
    #[cfg(test)]
    pub fn cached_bytes(&self, server: &ServerId) -> u64 {
        self.with_index(server, |index, _| index.total)
    }

    /// Whether a file is cached, without marking it used.
    #[cfg(test)]
    pub fn has_image(&self, server: &ServerId, key: Key) -> bool {
        self.images(server).join(key.file()).exists()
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
