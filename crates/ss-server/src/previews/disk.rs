//! Normalized pictures kept on disk, so a restart doesn't ask publishers again.
//!
//! Files live at `<root>/<policy>/<name>`. Both parts are SHA-256 hashes: the
//! name stands for a size and the addresses of a picture, the policy for the
//! host rules it was downloaded under. A redirect was checked against those
//! rules, so a picture is only ever read back under the same ones. Nothing in
//! a file or its name gives an address, a reader or a message.
//!
//! Everything here blocks. Problems are misses: the picture is downloaded
//! again and kept in memory.
use std::{
    collections::{BTreeSet, HashMap},
    fs::{self, File},
    io::{self, ErrorKind, Read, Write},
    ops::Bound,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, UNIX_EPOCH},
};

use parking_lot::Mutex;
use sha2::{Digest, Sha256};

use super::thumbnail::Still;

/// Part of the policy. Raise it when a change makes kept pictures wrong, such
/// as other bounds for a size, another file layout or stricter address checks.
const FORMAT: u32 = 1;
/// A SHA-256 of the name and all that follows, the time of the download in
/// milliseconds, and the type.
const HEADER: usize = 32 + 8 + 1;
const TYPES: [&str; 2] = ["image/jpeg", "image/webp"];
/// A file being written. Its name can't be that of a picture.
const PARTIAL: &str = ".partial-";
/// Count whole blocks, as most file systems do.
const BLOCK: u64 = 4096;

pub(super) struct Disk {
    folder: PathBuf,
    /// The most bytes in `folder`, a file being written included.
    budget: u64,
    ttl: Duration,
    kept: Mutex<Kept>,
    failing: AtomicBool,
}

/// What the folder holds. Reading a picture doesn't need it.
#[derive(Default)]
struct Kept {
    files: HashMap<String, (i64, u64)>,
    oldest: BTreeSet<(i64, String)>,
    used: u64,
}

impl Kept {
    fn add(&mut self, name: String, at: i64, size: u64) {
        self.forget(&name);
        self.used += size;
        self.oldest.insert((at, name.clone()));
        self.files.insert(name, (at, size));
    }

    fn forget(&mut self, name: &str) {
        if let Some((at, size)) = self.files.remove(name) {
            self.used -= size;
            self.oldest.remove(&(at, name.to_owned()));
        }
    }
}

/// The folder for pictures downloaded under these host rules.
pub(super) fn policy(allow: &[String], deny: &[String]) -> String {
    let sorted = |hosts: &[String]| hosts.iter().cloned().collect::<BTreeSet<_>>();
    let rules = serde_json::json!([FORMAT, sorted(allow), sorted(deny)]);
    hash(&[rules.to_string().as_bytes()])
}

/// The file for one size of a picture. `size` never contains a space.
pub(super) fn name(size: &str, addresses: &str) -> String {
    hash(&[size.as_bytes(), b" ", addresses.as_bytes()])
}

fn digest(parts: &[&[u8]]) -> [u8; 32] {
    let mut digest = Sha256::new();
    for part in parts {
        digest.update(part);
    }
    digest.finalize().into()
}

// Not base64: names must differ on file systems that ignore case.
fn hash(parts: &[&[u8]]) -> String {
    use std::fmt::Write;
    digest(parts).iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

fn is_hash(name: &str) -> bool {
    name.len() == 64 && name.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Removes every picture, or all but those kept under `policy`. Leaves alone
/// what this cache didn't create.
pub(super) fn clear(root: &Path, policy: Option<&str>) {
    for (name, entry) in entries(root) {
        if is_hash(&name)
            && Some(name.as_str()) != policy
            && let Err(error) = fs::remove_dir_all(entry.path())
        {
            tracing::warn!(kind = %error.kind(), "old preview images could not be removed");
        }
    }
}

fn entries(folder: &Path) -> impl Iterator<Item = (String, fs::DirEntry)> {
    let found = fs::read_dir(folder).into_iter().flatten().flatten();
    found.filter_map(|entry| Some((entry.file_name().into_string().ok()?, entry)))
}

impl Disk {
    /// Finds what an earlier run kept, and removes what it left half written,
    /// what has expired and what no longer fits. `now` is in milliseconds.
    pub(super) fn open(root: &Path, policy: &str, budget: u64, ttl: Duration, now: i64) -> Self {
        clear(root, Some(policy));
        let folder = root.join(policy);
        let mut kept = Kept::default();
        for (name, entry) in entries(&folder) {
            if name.starts_with(PARTIAL) {
                let _ = fs::remove_file(entry.path());
            } else if is_hash(&name)
                && let Ok(found) = entry.metadata()
                && found.is_file()
            {
                // Only orders the files. A read checks the time in the file.
                let at = found.modified().ok();
                let at = at.and_then(|at| at.duration_since(UNIX_EPOCH).ok());
                let at = at.and_then(|at| i64::try_from(at.as_millis()).ok());
                let at = at.filter(|at| *at <= now).unwrap_or(0);
                kept.add(name, at, blocks(found.len()));
            }
        }
        let disk = Self {
            folder,
            budget,
            ttl,
            kept: Mutex::new(kept),
            failing: AtomicBool::new(false),
        };
        disk.sweep(now);
        disk
    }

    /// The picture and how long it stays fresh.
    pub(super) fn read(&self, name: &str, max_bytes: usize, now: i64) -> Option<(Still, Duration)> {
        match self.load(name, max_bytes) {
            Ok((still, at)) => {
                if let Some(left) = self.left(at, now) {
                    return Some((still, left));
                }
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => {
                tracing::debug!(kind = %error.kind(), "a kept preview image was unusable");
            }
        }
        let mut kept = self.kept.lock();
        if self.delete(name) {
            kept.forget(name);
        }
        None
    }

    fn load(&self, name: &str, max_bytes: usize) -> io::Result<(Still, i64)> {
        let bad = || io::Error::from(ErrorKind::InvalidData);
        let path = self.folder.join(name);
        // Opening a pipe would wait for its other end.
        if !path.symlink_metadata()?.is_file() {
            return Err(bad());
        }
        let most = HEADER + max_bytes;
        let mut data = Vec::new();
        File::open(path)?
            .take(most as u64 + 1)
            .read_to_end(&mut data)?;
        if data.len() > most {
            return Err(bad());
        }
        let (sum, rest) = data.split_first_chunk::<32>().ok_or_else(bad)?;
        let (at, rest) = rest.split_first_chunk::<8>().ok_or_else(bad)?;
        let (kind, _) = rest.split_first().ok_or_else(bad)?;
        if *sum != digest(&[name.as_bytes(), &data[32..]]) {
            return Err(bad());
        }
        let mime = TYPES.get(usize::from(*kind)).ok_or_else(bad)?;
        let at = i64::from_be_bytes(*at);
        let bytes = bytes::Bytes::from(data).slice(HEADER..);
        Ok((Still { mime, bytes }, at))
    }

    /// Keeps a picture downloaded at `now`, making room by removing the
    /// oldest. It can be read only once it is complete.
    pub(super) fn write(&self, name: &str, still: &Still, now: i64) {
        let result = self.save(name, still, now);
        let failing = result.is_err();
        let failed = self.failing.swap(failing, Ordering::Relaxed);
        if let Err(error) = result
            && !failed
        {
            // Once, not for every picture. The path isn't needed to act on it.
            tracing::warn!(kind = %error.kind(), "preview images can't be kept on disk; using memory only");
        }
    }

    fn save(&self, name: &str, still: &Still, now: i64) -> io::Result<()> {
        let kind = TYPES.iter().position(|mime| *mime == still.mime);
        let kind = kind.and_then(|kind| u8::try_from(kind).ok());
        let kind = kind.ok_or(ErrorKind::InvalidInput)?;
        let at = now.to_be_bytes();
        let sum = digest(&[name.as_bytes(), &at, &[kind], &still.bytes]);
        let size = blocks((HEADER + still.bytes.len()) as u64);
        if size > self.budget {
            return Ok(());
        }
        let mut kept = self.kept.lock();
        self.make_room(&mut kept, size, now);
        if kept.used + size > self.budget {
            return Err(ErrorKind::StorageFull.into());
        }
        // Every time, so clearing the folder doesn't need a restart to heal.
        create_private(&self.folder)?;
        // Removed again on any error. Only the owner can read it on Unix.
        let mut file = tempfile::Builder::new()
            .prefix(PARTIAL)
            .tempfile_in(&self.folder)?;
        for part in [&sum[..], &at, &[kind], &still.bytes] {
            file.write_all(part)?;
        }
        // Not flushed to disk: after a power cut, the sum finds what is missing.
        file.persist(self.folder.join(name))
            .map_err(|error| error.error)?;
        kept.add(name.to_owned(), now, size);
        Ok(())
    }

    /// Removes expired pictures.
    pub(super) fn sweep(&self, now: i64) {
        self.make_room(&mut self.kept.lock(), 0, now);
    }

    fn make_room(&self, kept: &mut Kept, size: u64, now: i64) {
        let mut after = Bound::Unbounded;
        while let Some(oldest) = kept.oldest.range((after, Bound::Unbounded)).next().cloned() {
            if kept.used + size <= self.budget && self.left(oldest.0, now).is_some() {
                break;
            }
            // One that can't be removed still takes up room. Try the next.
            if self.delete(&oldest.1) {
                kept.forget(&oldest.1);
            }
            after = Bound::Excluded(oldest);
        }
    }

    /// Whether the file is gone.
    fn delete(&self, name: &str) -> bool {
        match fs::remove_file(self.folder.join(name)) {
            Ok(()) => true,
            Err(error) => error.kind() == ErrorKind::NotFound,
        }
    }

    /// How long a picture from `at` stays fresh. One from the future is not:
    /// the clock was changed, so its age is unknown.
    fn left(&self, at: i64, now: i64) -> Option<Duration> {
        let age = Duration::from_millis(u64::try_from(now.checked_sub(at)?).ok()?);
        self.ttl.checked_sub(age).filter(|left| !left.is_zero())
    }
}

fn blocks(bytes: u64) -> u64 {
    bytes.div_ceil(BLOCK).saturating_mul(BLOCK)
}

fn create_private(folder: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(folder)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000_000;
    const TTL: Duration = Duration::from_hours(24);
    const DAY: i64 = 24 * 60 * 60 * 1000;
    const MAX: usize = 32 * 1024;

    fn still(fill: u8, len: usize) -> Still {
        Still {
            mime: "image/jpeg",
            bytes: vec![fill; len].into(),
        }
    }

    fn open(root: &Path, budget: u64, now: i64) -> Disk {
        Disk::open(root, &policy(&[], &[]), budget, TTL, now)
    }

    /// The bytes and file names under the cache's folder.
    fn stored(disk: &Disk) -> (u64, Vec<String>) {
        let mut names = Vec::new();
        let mut size = 0;
        for (name, entry) in entries(&disk.folder) {
            size += blocks(entry.metadata().unwrap().len());
            names.push(name);
        }
        names.sort();
        (size, names)
    }

    fn set_time(disk: &Disk, name: &str, at: i64) {
        let at = UNIX_EPOCH + Duration::from_millis(at.try_into().unwrap());
        let file = File::options().write(true).open(disk.folder.join(name));
        file.unwrap().set_modified(at).unwrap();
    }

    #[test]
    fn a_picture_survives_a_restart_until_it_expires() {
        let root = tempfile::tempdir().unwrap();
        let disk = open(root.path(), 1 << 20, NOW);
        let jpeg = name("Small", "https://a.example/1");
        let webp = name("Large", "https://a.example/1");
        assert_ne!(jpeg, webp, "each size is a file of its own");
        disk.write(&jpeg, &still(1, 100), NOW);
        let clear = Still {
            mime: "image/webp",
            ..still(2, 200)
        };
        disk.write(&webp, &clear, NOW);
        for name in [&jpeg, &webp] {
            set_time(&disk, name, NOW);
        }

        let disk = open(root.path(), 1 << 20, NOW + 1000);
        let left = TTL.checked_sub(Duration::from_secs(1)).unwrap();
        let read = |name: &str, now| disk.read(name, MAX, now);
        assert_eq!(read(&jpeg, NOW + 1000), Some((still(1, 100), left)));
        assert_eq!(read(&webp, NOW + 1000), Some((clear, left)));
        assert_eq!(read(&jpeg, NOW + DAY), None);
        assert_eq!(
            stored(&disk).1,
            std::slice::from_ref(&webp),
            "an expired file is removed"
        );
        // The clock was set back, so nobody knows how old it is.
        assert_eq!(read(&webp, NOW - 1), None);
        assert_eq!(stored(&disk).0, 0);
        assert_eq!(disk.kept.lock().used, 0);
    }

    #[test]
    fn expired_pictures_are_removed_without_being_asked_for() {
        let root = tempfile::tempdir().unwrap();
        let disk = open(root.path(), 1 << 20, NOW);
        let (old, new) = (name("Small", "old"), name("Small", "new"));
        disk.write(&old, &still(1, 10), NOW);
        disk.write(&new, &still(1, 10), NOW + DAY / 2);
        disk.sweep(NOW + DAY);
        assert_eq!(stored(&disk).1, std::slice::from_ref(&new));
        // Also at the next start.
        set_time(&disk, &new, NOW);
        let disk = open(root.path(), 1 << 20, NOW + DAY);
        assert_eq!(stored(&disk).0, 0);
    }

    #[test]
    fn the_oldest_make_room_within_the_budget() {
        let root = tempfile::tempdir().unwrap();
        let budget = 4 * BLOCK;
        let disk = open(root.path(), budget, NOW);
        let names: Vec<_> = (0..6).map(|i| name("Small", &i.to_string())).collect();
        for (i, name) in (0..).zip(&names) {
            disk.write(name, &still(1, 3000), NOW + i);
            set_time(&disk, name, NOW + i);
            assert!(stored(&disk).0 <= budget);
        }
        let shown = |disk: &Disk| -> Vec<_> {
            let read = |name: &String| disk.read(name, MAX, NOW + 10).is_some();
            names.iter().map(read).collect()
        };
        assert_eq!(shown(&disk), [false, false, true, true, true, true]);
        // One larger picture takes the room of several.
        let large = name("Viewer", "large");
        disk.write(&large, &still(2, 6000), NOW + 9);
        set_time(&disk, &large, NOW + 9);
        assert_eq!(shown(&disk), [false, false, false, false, true, true]);
        // One that can never fit removes nothing.
        disk.write(&name("Viewer", "huge"), &still(3, 20_000), NOW + 9);
        assert_eq!(shown(&disk), [false, false, false, false, true, true]);
        // Replacing a picture doesn't count it twice.
        disk.write(&large, &still(4, 6000), NOW + 9);
        set_time(&disk, &large, NOW + 9);
        assert_eq!(disk.kept.lock().used, stored(&disk).0);
        // A smaller budget applies from the next start.
        let disk = open(root.path(), 2 * BLOCK, NOW + 10);
        assert_eq!(stored(&disk).0, 2 * BLOCK);
        assert!(disk.read(&large, MAX, NOW + 10).is_some());
    }

    #[test]
    fn a_damaged_file_is_a_miss_and_can_be_replaced() {
        let root = tempfile::tempdir().unwrap();
        let disk = open(root.path(), 1 << 20, NOW);
        let (one, two) = (name("Small", "1"), name("Small", "2"));
        let path = disk.folder.join(&one);
        disk.write(&one, &still(7, 500), NOW);
        let whole = fs::read(&path).unwrap();
        let changed = |at: usize| {
            let mut data = whole.clone();
            data[at] ^= 1;
            data
        };
        for (case, data) in [
            ("empty", Vec::new()),
            ("header only", whole[..HEADER - 1].to_vec()),
            ("cut short", whole[..300].to_vec()),
            ("longer", [&whole[..], b"x"].concat()),
            ("another time", changed(39)),
            ("another type", changed(40)),
            ("another pixel", changed(400)),
            ("oversized", vec![0; HEADER + MAX + 1]),
        ] {
            fs::write(&path, data).unwrap();
            assert_eq!(disk.read(&one, MAX, NOW), None, "{case}");
            assert!(!path.exists(), "{case}");
            disk.write(&one, &still(7, 500), NOW);
            assert!(disk.read(&one, MAX, NOW).is_some(), "{case}");
        }
        // More than the size allows, although the file is intact.
        assert_eq!(disk.read(&one, 499, NOW), None);
        // A file under another picture's name.
        fs::write(disk.folder.join(&two), whole).unwrap();
        assert_eq!(disk.read(&two, MAX, NOW), None);
        assert_eq!(disk.kept.lock().used, 0);
    }

    #[test]
    fn an_interrupted_write_is_never_read_and_is_cleaned_up() {
        let root = tempfile::tempdir().unwrap();
        let disk = open(root.path(), 1 << 20, NOW);
        let kept = name("Small", "kept");
        disk.write(&kept, &still(1, 10), NOW);
        set_time(&disk, &kept, NOW);
        let half = disk.folder.join(format!("{PARTIAL}a1b2c3"));
        fs::write(&half, b"half").unwrap();
        // Not ours, so left alone.
        let other = root.path().join("notes.txt");
        fs::write(&other, b"mine").unwrap();
        let disk = open(root.path(), 1 << 20, NOW);
        assert_eq!(stored(&disk).1, [kept]);
        assert!(!half.exists() && other.exists());
    }

    #[test]
    fn storage_that_comes_back_is_used_again() {
        let root = tempfile::tempdir().unwrap();
        // A file where the folder should be, on every system.
        let blocked = root.path().join("thumbnails");
        fs::write(&blocked, b"").unwrap();
        let disk = open(&blocked, 1 << 20, NOW);
        let name = name("Small", "1");
        disk.write(&name, &still(1, 10), NOW);
        assert!(disk.failing.load(Ordering::Relaxed));
        assert_eq!(disk.read(&name, MAX, NOW), None);
        fs::remove_file(&blocked).unwrap();
        disk.write(&name, &still(1, 10), NOW);
        assert!(!disk.failing.load(Ordering::Relaxed));
        assert!(disk.read(&name, MAX, NOW).is_some());
        // Cleared by the operator while running.
        fs::remove_dir_all(&blocked).unwrap();
        assert_eq!(disk.read(&name, MAX, NOW), None);
        assert_eq!(disk.kept.lock().used, 0);
        disk.write(&name, &still(1, 10), NOW);
        assert!(disk.read(&name, MAX, NOW).is_some());
        clear(&blocked, None);
        assert_eq!(entries(&blocked).count(), 0);
    }

    #[test]
    fn other_host_rules_never_see_the_same_pictures() {
        let hosts = |hosts: &[&str]| hosts.iter().map(|h| (*h).to_owned()).collect::<Vec<_>>();
        let open_rules = policy(&[], &[]);
        assert_eq!(
            policy(&hosts(&["a", "b"]), &[]),
            policy(&hosts(&["b", "a"]), &[])
        );
        for other in [
            policy(&hosts(&["a"]), &[]),
            policy(&[], &hosts(&["a"])),
            policy(&hosts(&["a", "b"]), &[]),
        ] {
            assert_ne!(open_rules, other);
        }
        let root = tempfile::tempdir().unwrap();
        let disk = open(root.path(), 1 << 20, NOW);
        let name = name("Small", "1");
        disk.write(&name, &still(1, 10), NOW);
        let strict = policy(&[], &hosts(&["a"]));
        let denied = Disk::open(root.path(), &strict, 1 << 20, TTL, NOW);
        assert_eq!(denied.read(&name, MAX, NOW), None);
        assert!(!disk.folder.exists(), "the old pictures are removed");
    }

    #[cfg(unix)]
    #[test]
    fn only_the_server_can_read_the_pictures() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let disk = open(&root.path().join("thumbnails"), 1 << 20, NOW);
        let name = name("Small", "1");
        disk.write(&name, &still(1, 10), NOW);
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&disk.folder), 0o700);
        assert_eq!(mode(&disk.folder.join(name)), 0o600);
    }
}
