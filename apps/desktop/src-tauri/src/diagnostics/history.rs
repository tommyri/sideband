//! The last hours of events and readings, so that a report can cover the time
//! before someone noticed a problem.
//!
//! Memory holds the history and one file in the log folder mirrors it across
//! restarts and crashes. New entries are appended. The file is rewritten
//! without expired entries at startup, once an hour and after a failed write.
//! Nothing here may stop the app: a damaged line is skipped, and without a
//! usable folder the history stays in memory.
use super::{Event, now_ms};
use crate::state::lock;
use serde::{Deserialize, Serialize};
use std::{
    borrow::Cow,
    collections::VecDeque,
    fs, io,
    io::{BufRead, Write},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};

const KEEP: Duration = Duration::from_hours(12);
pub(super) const READING_EVERY: Duration = Duration::from_secs(10);
/// [`KEEP`] at one reading every [`READING_EVERY`].
const READING_LIMIT: usize = 12 * 60 * 6;
const EVENT_LIMIT: usize = 2000;
const REWRITE_EVERY: Duration = Duration::from_hours(1);
/// Pause after a failed write, for example on a full disk.
const RETRY_AFTER: Duration = Duration::from_mins(1);
/// Several times a full history. A larger file is not ours to read.
const FILE_LIMIT: u64 = 8 * 1024 * 1024;
const FILE_NAME: &str = "diagnostics-history.jsonl";

/// One background reading. Counters are cumulative, as in the live window.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(super) struct Reading {
    pub(super) at_ms: u64,
    /// The connection phase: a fixed word, see `ConnectionDiagnostics::status`.
    pub(super) connection: Cow<'static, str>,
    pub(super) link: Option<ss_client_core::diagnostics::LinkCounters>,
    pub(super) voice: Option<Voice>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(super) struct Voice {
    /// `None` while the stream is not open.
    pub(super) input_rate_hz: Option<u64>,
    pub(super) output_rate_hz: Option<u64>,
    pub(super) encoder_bitrate: u32,
    pub(super) underruns: u64,
    pub(super) overruns: u64,
    pub(super) processing_over_budget: u64,
    pub(super) speakers: usize,
    /// The largest buffer among the speakers.
    pub(super) jitter_delay_ms: u64,
    /// Summed over the current speakers.
    pub(super) lost: u64,
    pub(super) plc: u64,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Entry {
    Event(Event),
    Reading(Reading),
}

impl Entry {
    fn at_ms(&self) -> u64 {
        match self {
            Self::Event(event) => event.at_ms,
            Self::Reading(reading) => reading.at_ms,
        }
    }
}

#[derive(Default)]
struct Log {
    events: VecDeque<Event>,
    readings: VecDeque<Reading>,
    /// Not in the file yet.
    pending: Vec<Entry>,
}

impl Log {
    fn insert(&mut self, entry: Entry) {
        match entry {
            Entry::Event(event) => push(&mut self.events, event, EVENT_LIMIT),
            Entry::Reading(reading) => push(&mut self.readings, reading, READING_LIMIT),
        }
    }

    fn expire(&mut self, now: u64) {
        self.events.retain(|event| is_kept(event.at_ms, now));
        self.readings.retain(|reading| is_kept(reading.at_ms, now));
    }
}

fn push<T>(entries: &mut VecDeque<T>, entry: T, limit: usize) {
    if entries.len() == limit {
        entries.pop_front();
    }
    entries.push_back(entry);
}

/// Also drops entries from the future, left by a clock that was set back.
fn is_kept(at_ms: u64, now: u64) -> bool {
    now.checked_sub(at_ms)
        .is_some_and(|age| u128::from(age) <= KEEP.as_millis())
}

struct Disk {
    path: PathBuf,
    /// When to replace the file with what memory holds.
    rewrite_at: Instant,
    /// Appending is pointless until a rewrite has succeeded.
    usable: bool,
    /// Lines in the file, so that a burst of events cannot grow it for an hour.
    lines: usize,
}

#[derive(Default)]
pub(super) struct History {
    log: Mutex<Log>,
    /// Held during file access. `log` is never held then, so recording an
    /// event does not wait for a disk.
    disk: Mutex<Option<Disk>>,
    pub(super) changed: tokio::sync::Notify,
}

impl History {
    /// Load what an earlier run left in `folder` and keep the file there.
    pub(super) fn restore(&self, folder: &Path) {
        let path = folder.join(FILE_NAME);
        let now = now_ms();
        let mut log = Log::default();
        for entry in read(&path) {
            if is_kept(entry.at_ms(), now) {
                log.insert(entry);
            }
        }
        *lock(&self.disk) = Some(Disk {
            path,
            rewrite_at: Instant::now(),
            usable: false,
            lines: 0,
        });
        let mut current = lock(&self.log);
        // Events of this run are newer than anything in the file.
        for event in std::mem::take(&mut current.events) {
            log.insert(Entry::Event(event));
        }
        *current = log;
    }

    pub(super) fn event(&self, event: Event) {
        self.add(Entry::Event(event));
        self.changed.notify_one();
    }

    pub(super) fn reading(&self, reading: Reading) {
        self.add(Entry::Reading(reading));
    }

    fn add(&self, entry: Entry) {
        let mut log = lock(&self.log);
        // Without a writer, memory already holds everything a rewrite needs.
        if log.pending.len() < EVENT_LIMIT {
            log.pending.push(entry.clone());
        }
        log.insert(entry);
    }

    /// The newest events since `start`, newest first.
    pub(super) fn latest_events(&self, start: u64, limit: usize) -> Vec<Event> {
        let log = lock(&self.log);
        let events = log.events.iter().rev();
        events
            .take_while(|event| event.at_ms >= start)
            .take(limit)
            .cloned()
            .collect()
    }

    /// Everything kept from the last `period`, oldest first.
    pub(super) fn recent(&self, period: Duration) -> (Vec<Event>, Vec<Reading>) {
        let period = u64::try_from(period.min(KEEP).as_millis()).unwrap_or(u64::MAX);
        let now = now_ms();
        let recent = |at: u64| now.checked_sub(at).is_some_and(|age| age <= period);
        let log = lock(&self.log);
        (
            log.events
                .iter()
                .filter(|event| recent(event.at_ms))
                .cloned()
                .collect(),
            log.readings
                .iter()
                .filter(|reading| recent(reading.at_ms))
                .cloned()
                .collect(),
        )
    }

    /// Bring the file up to date. Blocks on the disk.
    pub(super) fn save(&self) {
        let mut disk = lock(&self.disk);
        let Some(disk) = disk.as_mut() else {
            return;
        };
        let now = Instant::now();
        let full = disk.lines > 2 * (EVENT_LIMIT + READING_LIMIT);
        if now >= disk.rewrite_at || (disk.usable && full) {
            let entries = {
                let mut log = lock(&self.log);
                log.expire(now_ms());
                log.pending.clear();
                let events = log.events.iter().cloned().map(Entry::Event);
                let readings = log.readings.iter().cloned().map(Entry::Reading);
                events.chain(readings).collect::<Vec<_>>()
            };
            disk.usable = rewrite(&disk.path, &entries).is_ok();
            disk.lines = entries.len();
            disk.rewrite_at = now
                + if disk.usable {
                    REWRITE_EVERY
                } else {
                    RETRY_AFTER
                };
        } else if disk.usable {
            let pending = std::mem::take(&mut lock(&self.log).pending);
            disk.lines += pending.len();
            if append(&disk.path, &pending).is_err() {
                // The next rewrite also replaces a half-written line.
                disk.usable = false;
                disk.rewrite_at = now + RETRY_AFTER;
            }
        }
    }
}

fn read(path: &Path) -> Vec<Entry> {
    let Ok(file) = fs::File::open(path) else {
        return Vec::new();
    };
    if file.metadata().map_or(true, |meta| meta.len() > FILE_LIMIT) {
        return Vec::new();
    }
    io::BufReader::new(file)
        .split(b'\n')
        .map_while(Result::ok)
        .filter_map(|line| serde_json::from_slice(&line).ok())
        .collect()
}

fn lines(entries: &[Entry]) -> io::Result<Vec<u8>> {
    let mut text = Vec::new();
    for entry in entries {
        serde_json::to_writer(&mut text, entry)?;
        text.push(b'\n');
    }
    Ok(text)
}

fn append(path: &Path, entries: &[Entry]) -> io::Result<()> {
    if entries.is_empty() {
        return Ok(());
    }
    // Only a rewrite creates the file, with owner-only access on Unix.
    let mut file = fs::OpenOptions::new().append(true).open(path)?;
    file.write_all(&lines(entries)?)
}

fn rewrite(path: &Path, entries: &[Entry]) -> io::Result<()> {
    let folder = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(folder)?;
    // NamedTempFile is owner-only on Unix. Windows inherits the user's folder.
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    file.write_all(&lines(entries)?)?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|error| error.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: u64 = 60 * 60 * 1000;

    fn event(at_ms: u64, message: &'static str) -> Event {
        Event {
            at_ms,
            at_seconds: 0,
            message: message.into(),
        }
    }

    fn reading(at_ms: u64) -> Reading {
        Reading {
            at_ms,
            connection: "Connected".into(),
            link: None,
            voice: None,
        }
    }

    fn opened(folder: &Path) -> History {
        let history = History::default();
        history.restore(folder);
        history.save();
        history
    }

    fn messages(history: &History, period: Duration) -> Vec<String> {
        let events = history.recent(period).0;
        events.into_iter().map(|e| e.message.into_owned()).collect()
    }

    #[test]
    fn history_survives_a_crash_and_expires_on_the_next_start() {
        let folder = tempfile::tempdir().unwrap();
        let now = now_ms();
        let first = opened(folder.path());
        first.event(event(now - 13 * HOUR, "yesterday"));
        first.event(event(now - 2 * HOUR, "failed"));
        first.reading(reading(now - 2 * HOUR));
        first.save();
        // Dropped without a final save, as after a crash.
        first.event(event(now, "not written"));
        drop(first);

        let second = History::default();
        second.event(event(now, "started"));
        second.restore(folder.path());
        assert_eq!(messages(&second, KEEP), ["failed", "started"]);
        assert_eq!(messages(&second, Duration::from_hours(1)), ["started"]);
        assert_eq!(second.recent(KEEP).1, [reading(now - 2 * HOUR)]);
        // The live log lists this run alone.
        assert_eq!(second.latest_events(now, 64).len(), 1);
        second.save();
        let file = fs::read_to_string(folder.path().join(FILE_NAME)).unwrap();
        assert!(!file.contains("yesterday"));
        assert_eq!(file.lines().count(), 3);
    }

    #[test]
    fn a_damaged_file_costs_only_its_damaged_lines() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join(FILE_NAME);
        let now = now_ms();
        let good = lines(&[Entry::Event(event(now, "kept"))]).unwrap();
        let future = lines(&[Entry::Event(event(now + 5 * HOUR, "future"))]).unwrap();
        let damaged = [
            b"\xff\xfe\n{\"kind\":\"eve\n",
            &*good,
            &*future,
            b"{\"kind\"",
        ]
        .concat();
        fs::write(&path, damaged).unwrap();
        let history = opened(folder.path());
        assert_eq!(messages(&history, KEEP), ["kept"]);
        history.event(event(now, "next"));
        history.save();
        assert_eq!(messages(&opened(folder.path()), KEEP), ["kept", "next"]);
    }

    #[test]
    fn an_unusable_folder_keeps_the_history_in_memory() {
        let folder = tempfile::tempdir().unwrap();
        let blocked = folder.path().join("file");
        fs::write(&blocked, b"").unwrap();
        let history = opened(&blocked);
        history.event(event(now_ms(), "recorded"));
        history.save();
        assert_eq!(messages(&history, KEEP), ["recorded"]);
    }

    #[test]
    fn a_deleted_file_comes_back_after_the_pause() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join(FILE_NAME);
        let history = opened(folder.path());
        fs::remove_file(&path).unwrap();
        history.event(event(now_ms(), "recorded"));
        history.save();
        history.save();
        assert!(!path.exists(), "waits before trying again");
        lock(&history.disk).as_mut().unwrap().rewrite_at = Instant::now();
        history.save();
        assert_eq!(messages(&opened(folder.path()), KEEP), ["recorded"]);
    }

    #[test]
    fn memory_and_file_are_bounded() {
        let folder = tempfile::tempdir().unwrap();
        let now = now_ms();
        let history = opened(folder.path());
        for round in 0..8 {
            for _ in 0..EVENT_LIMIT {
                history.event(event(now, "repeated"));
            }
            for _ in 0..READING_LIMIT / 8 {
                history.reading(reading(now));
            }
            history.save();
            assert!(lock(&history.log).pending.is_empty(), "round {round}");
        }
        let (events, readings) = history.recent(KEEP);
        assert_eq!(events.len(), EVENT_LIMIT);
        assert!(readings.len() <= READING_LIMIT);
        let bytes = fs::metadata(folder.path().join(FILE_NAME)).unwrap().len();
        assert!(bytes < FILE_LIMIT / 2, "{bytes} bytes");
    }

    #[cfg(unix)]
    #[test]
    fn only_the_owner_can_read_the_file() {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().unwrap();
        opened(folder.path());
        let meta = fs::metadata(folder.path().join(FILE_NAME)).unwrap();
        assert_eq!(meta.permissions().mode() & 0o777, 0o600);
    }
}
