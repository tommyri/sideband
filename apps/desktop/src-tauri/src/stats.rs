//! The member's own stats, recorded on this computer.
//!
//! Each local profile has a `stats` folder beside its profile file, with one
//! file per month, and the months of the member's other computers. They leave
//! this computer only encrypted: for the profile's sync servers and backups.
use crate::{
    commands::parse_server_id,
    profile::{StatsOwner, clear_stats, selection, stats_owner},
    safe_write,
    state::{AppState, lock},
    stream::Sharing,
    types::ApiError,
    viewer::Viewers,
};
use serde::{Deserialize, Serialize};
use ss_client_core::{
    State as ServerState,
    stats::{
        Entry, Month, MonthError, Names, PartId, Recorder, Sample, ShareSample, WatchSample, pack,
    },
};
use ss_core::Id;
use ss_net::pins::ServerId;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager, State};
use ts_rs::TS;

const SAMPLE_EVERY: Duration = Duration::from_secs(1);
/// What a crash can cost of a record that is still going on.
const SAVE_EVERY: Duration = Duration::from_secs(60);
const FOLDER: &str = "stats";
const SETTINGS: &str = "settings.json";
/// Holds a folder for each of the member's other computers.
const COMPUTERS: &str = "computers";

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    recording: bool,
    notice: Notice,
    /// Records from before this have been deleted, in Unix milliseconds.
    cleared: i64,
}

/// The one-time message that says that Sideband records stats.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Notice {
    /// Not on screen yet, so nothing may be recorded.
    New,
    Shown,
    /// Dismissed, or the member has seen the setting. Never shown again.
    Answered,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            recording: true,
            notice: Notice::New,
            cleared: 0,
        }
    }
}

impl Settings {
    /// Settings that cannot be read keep recording off: they may say so.
    fn read(profile: &Path) -> Self {
        let off = Self {
            recording: false,
            notice: Notice::Answered,
            cleared: 0,
        };
        match fs::read(folder(profile).join(SETTINGS)) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or(off),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Self::default(),
            Err(_) => off,
        }
    }

    fn records(self) -> bool {
        self.recording && self.notice != Notice::New
    }
}

/// What Settings and the first notice need to know about one profile.
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent facts for the frontend"
)]
pub struct StatsSettings {
    pub(crate) recording: bool,
    /// Show the first notice.
    pub(crate) notice: bool,
    /// Nothing has been recorded.
    pub(crate) empty: bool,
    /// The profile's sync servers keep an encrypted copy.
    synced: bool,
}

struct Live {
    recorder: Recorder,
    /// Ended records that are not on disk yet.
    unsaved: Vec<Entry>,
    /// Whether each profile records now, as last read from its settings.
    recording: BTreeMap<String, bool>,
    saved: Duration,
    failing: bool,
    closed: bool,
}

pub(crate) struct Stats {
    /// Holds `profile.json`, the first profile's file.
    primary: PathBuf,
    started: Instant,
    live: Mutex<Live>,
    /// Held for every change on disk. Take it before `live`.
    writer: Mutex<()>,
    exchanges: Mutex<sync::Exchanges>,
}

fn folder(profile: &Path) -> PathBuf {
    profile.with_file_name(FOLDER)
}

/// What is in a folder, which may not exist.
fn contents(folder: &Path) -> io::Result<Vec<PathBuf>> {
    match fs::read_dir(folder) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        files => files?.map(|file| Ok(file?.path())).collect(),
    }
}

/// Everything saved other than the settings.
fn records(profile: &Path) -> io::Result<Vec<PathBuf>> {
    let mut paths = contents(&folder(profile))?;
    paths.retain(|path| path.file_name() != Some(SETTINGS.as_ref()));
    Ok(paths)
}

/// The file of one part. This computer's own are directly in the folder.
fn month_file(profile: &Path, computer: &str, id: &PartId) -> PathBuf {
    let mut path = folder(profile);
    if id.computer() != computer {
        path.extend([COMPUTERS, id.computer()]);
    }
    path.join(format!("{}.json", id.month()))
}

/// Every file with records, of this computer and the member's others. One
/// without an ID was set aside as damaged.
fn files(profile: &Path, computer: &str) -> io::Result<Vec<(Option<PartId>, PathBuf)>> {
    let own = folder(profile);
    let mut computers: Vec<_> = contents(&own.join(COMPUTERS))?
        .into_iter()
        .filter_map(|folder| Some((folder.file_name()?.to_str()?.to_owned(), folder)))
        .collect();
    computers.push((computer.to_owned(), own));
    let mut files = Vec::new();
    for (computer, folder) in computers {
        for path in contents(&folder)? {
            let name = path.file_name().and_then(|name| name.to_str());
            if path.is_dir() || matches!(name, Some(SETTINGS | sync::VERSIONS)) {
                continue;
            }
            let month = name.and_then(|name| name.strip_suffix(".json"));
            let id = month.and_then(|month| PartId::new(&computer, month));
            files.push((id, path));
        }
    }
    Ok(files)
}

/// Every saved month.
fn parts(
    profile: &Path,
    computer: &str,
) -> io::Result<impl Iterator<Item = (PartId, PathBuf)> + use<>> {
    let files = files(profile, computer)?.into_iter();
    Ok(files.filter_map(|(id, path)| Some((id?, path))))
}

/// `Ok(Ok(None))` when there is no such month.
fn read_month(path: &Path) -> io::Result<Result<Option<Month>, MonthError>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Month::parse(&bytes).map(Some)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Ok(None)),
        Err(error) => Err(error),
    }
}

fn storage(error: impl std::fmt::Display) -> ApiError {
    ApiError::new("stats", error.to_string())
}

/// Add `entries` to one month's file.
fn write(profile: &Path, month: &str, entries: Vec<Entry>) -> io::Result<()> {
    // Never bring back the folder of a removed profile.
    if !profile.try_exists()? {
        return Ok(());
    }
    let folder = folder(profile);
    fs::create_dir_all(&folder)?;
    let path = folder.join(format!("{month}.json"));
    let mut saved = match read_month(&path)? {
        Ok(month) => month.unwrap_or_default(),
        Err(MonthError::Damaged) => {
            safe_write::set_aside(&path)?;
            Month::default()
        }
        Err(error @ MonthError::Newer) => return Err(io::Error::other(error)),
    };
    for entry in entries {
        saved.save(entry);
    }
    safe_write::replace(&path, &saved.to_bytes()?)
}

impl Stats {
    pub(crate) fn new(primary: PathBuf) -> Self {
        Self {
            primary,
            started: Instant::now(),
            live: Mutex::new(Live {
                recorder: Recorder::default(),
                unsaved: Vec::new(),
                recording: BTreeMap::new(),
                saved: Duration::ZERO,
                failing: false,
                closed: false,
            }),
            writer: Mutex::new(()),
            exchanges: Mutex::default(),
        }
    }

    fn records(&self, live: &mut Live, profile: &str) -> bool {
        if let Some(&on) = live.recording.get(profile) {
            return on;
        }
        let Ok(path) = selection::path_for(&self.primary, profile) else {
            return false;
        };
        let on = Settings::read(&path).records();
        live.recording.insert(profile.into(), on);
        on
    }

    /// Take in one sample, and save when something ended or a minute passed.
    /// Blocks on the disk. Returns false when saving starts to fail.
    fn sample(&self, mut sample: Sample) -> bool {
        let due = {
            let mut live = lock(&self.live);
            if live.closed {
                return true;
            }
            let clock = sample.clock;
            if sample
                .voice
                .as_ref()
                .is_some_and(|voice| !self.records(&mut live, &voice.profile))
            {
                // Sharing and watching happen in a voice room too.
                live.recorder.stop(false);
            } else {
                sample
                    .watching
                    .retain(|watch| self.records(&mut live, &watch.profile));
                sample.share = sample
                    .share
                    .filter(|share| self.records(&mut live, &share.profile));
                live.recorder.sample(sample);
            }
            let ended = live.recorder.take_finished();
            let due = !ended.is_empty() || clock.saturating_sub(live.saved) >= SAVE_EVERY;
            live.unsaved.extend(ended);
            if due {
                live.saved = clock;
            }
            due
        };
        !due || self.save()
    }

    /// Returns false when saving starts to fail. Records that ended are kept
    /// and tried again.
    fn save(&self) -> bool {
        let _writer = lock(&self.writer);
        let mut months = BTreeMap::<(String, String), Vec<Entry>>::new();
        {
            let live = lock(&self.live);
            for entry in live.unsaved.iter().cloned().chain(live.recorder.running()) {
                let key = (entry.profile.clone(), entry.month());
                months.entry(key).or_default().push(entry);
            }
        }
        let mut saved = BTreeSet::new();
        let mut failed = false;
        for ((profile, month), entries) in months {
            let ids: Vec<_> = entries.iter().map(|e| e.record.span().id).collect();
            let result = selection::path_for(&self.primary, &profile)
                .map_err(|error| io::Error::other(error.message))
                .and_then(|path| write(&path, &month, entries));
            match result {
                Ok(()) => saved.extend(ids),
                Err(_) => failed = true,
            }
        }
        let mut live = lock(&self.live);
        live.unsaved
            .retain(|entry| !saved.contains(&entry.record.span().id));
        let known = std::mem::replace(&mut live.failing, failed);
        known || !failed
    }

    /// End and save what is going on, before the app closes. Blocks.
    pub(crate) fn close(&self) {
        {
            let mut live = lock(&self.live);
            live.closed = true;
            live.recorder.stop(true);
            let ended = live.recorder.take_finished();
            live.unsaved.extend(ended);
        }
        self.save();
    }

    fn discard(&self, profile: &str) {
        let mut live = lock(&self.live);
        live.recorder.discard(profile);
        live.unsaved.retain(|entry| entry.profile != profile);
    }

    /// What this profile has chosen, and whether anything is recorded.
    pub(crate) fn settings(&self, profile: &str) -> Result<StatsSettings, ApiError> {
        let _writer = lock(&self.writer);
        let path = selection::path_for(&self.primary, profile)?;
        let saved = Settings::read(&path);
        let mut empty = records(&path)
            .map_err(storage)?
            .iter()
            .all(|path| path.file_name() == Some(sync::VERSIONS.as_ref()));
        if empty {
            let live = lock(&self.live);
            let running = live.recorder.running();
            empty = !live
                .unsaved
                .iter()
                .chain(&running)
                .any(|entry| entry.profile == profile);
        }
        Ok(StatsSettings {
            recording: saved.recording,
            notice: saved.recording && saved.notice != Notice::Answered,
            empty,
            synced: stats_owner(&path)?.is_some_and(|owner| owner.synced),
        })
    }

    fn change(&self, profile: &str, change: impl FnOnce(&mut Settings)) -> Result<(), ApiError> {
        let _writer = lock(&self.writer);
        let path = selection::path_for(&self.primary, profile)?;
        if !path.try_exists().map_err(storage)? {
            return Err(storage("Create a local profile first."));
        }
        let mut settings = Settings::read(&path);
        change(&mut settings);
        let folder = folder(&path);
        fs::create_dir_all(&folder).map_err(storage)?;
        let bytes = serde_json::to_vec(&settings).map_err(storage)?;
        safe_write::replace(&folder.join(SETTINGS), &bytes).map_err(storage)?;
        lock(&self.live)
            .recording
            .insert(profile.into(), settings.records());
        Ok(())
    }

    /// The first notice is on screen, or the member has answered it.
    /// Recording starts here, unless they turned it off.
    pub(crate) fn notice(&self, profile: &str, answered: bool) -> Result<(), ApiError> {
        self.change(profile, |settings| {
            if answered {
                settings.notice = Notice::Answered;
            } else if settings.notice == Notice::New {
                settings.notice = Notice::Shown;
            }
        })
    }

    /// Turn recording on or off. What was recorded stays.
    pub(crate) fn set_recording(&self, profile: &str, recording: bool) -> Result<(), ApiError> {
        self.change(profile, |settings| {
            settings.recording = recording;
            settings.notice = Notice::Answered;
        })
    }

    /// Delete everything recorded for this profile on this computer, also
    /// what is still going on. Keeps the choice to record or not.
    pub(crate) fn delete(&self, profile: &str) -> Result<(), ApiError> {
        let _writer = lock(&self.writer);
        let path = selection::path_for(&self.primary, profile)?;
        self.discard(profile);
        for path in records(&path).map_err(storage)? {
            if path.is_dir() {
                fs::remove_dir_all(path).map_err(storage)?;
            } else {
                fs::remove_file(path).map_err(storage)?;
            }
        }
        self.exchange_soon(&path);
        Ok(())
    }

    /// Delete what the member deleted on another computer, or before a
    /// failure here.
    pub(crate) fn catch_up(&self, profile: &str) -> Result<(), ApiError> {
        let writer = lock(&self.writer);
        let path = selection::path_for(&self.primary, profile)?;
        let Some(StatsOwner {
            computer,
            cleared: Some(cleared),
            ..
        }) = stats_owner(&path)?
        else {
            return Ok(());
        };
        if Settings::read(&path).cleared >= cleared {
            return Ok(());
        }
        {
            let mut live = lock(&self.live);
            let old =
                |entry: &Entry| entry.profile == profile && entry.record.span().start < cleared;
            if live.recorder.running().iter().any(old) {
                live.recorder.discard(profile);
            }
            live.unsaved.retain(|entry| !old(entry));
        }
        for (id, file) in files(&path, &computer).map_err(storage)? {
            let month = read_month(&file).map_err(storage)?.ok().flatten();
            let Some(mut month) = month.filter(|_| id.is_some()) else {
                // Its age is unknown, and the member wanted everything gone.
                fs::remove_file(&file).map_err(storage)?;
                continue;
            };
            if !month.clear(cleared) {
                continue;
            }
            if month.records.is_empty() {
                fs::remove_file(&file).map_err(storage)?;
            } else {
                let bytes = month.to_bytes().map_err(storage)?;
                safe_write::replace(&file, &bytes).map_err(storage)?;
            }
        }
        for folder in contents(&folder(&path).join(COMPUTERS)).map_err(storage)? {
            // Only succeeds when nothing is left in it.
            let _ = fs::remove_dir(folder);
        }
        let _ = fs::remove_dir(folder(&path).join(COMPUTERS));
        drop(writer);
        self.change(profile, |settings| settings.cleared = cleared)?;
        self.exchange_soon(&path);
        Ok(())
    }

    /// Remove the folder of a profile that is being removed. `path` is the
    /// profile's file, which may be gone already.
    pub(crate) fn forget(&self, profile: &str, path: &Path) -> io::Result<()> {
        let _writer = lock(&self.writer);
        self.discard(profile);
        lock(&self.live).recording.remove(profile);
        self.exchange_soon(path);
        match fs::remove_dir_all(folder(path)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}

/// How much a backup holds before it is encrypted. Years of heavy use.
const MAX_BACKUP: usize = 8 * 1024 * 1024;

/// Every saved month, compressed for a backup, newest first. The oldest are
/// left out if they do not all fit.
pub(crate) fn packed(path: &Path) -> io::Result<Vec<Vec<u8>>> {
    let owner = stats_owner(path).map_err(|error| io::Error::other(error.message))?;
    let Some(owner) = owner else {
        return Ok(Vec::new());
    };
    let mut parts: Vec<_> = parts(path, &owner.computer)?.collect();
    parts.sort_by(|(a, _), (b, _)| b.month().cmp(a.month()));
    let mut packed = Vec::new();
    let mut size = 0;
    for (id, file) in parts {
        let Ok(Some(month)) = read_month(&file)? else {
            continue;
        };
        let part = pack(&id, &month)?;
        size += part.len();
        if size > MAX_BACKUP {
            break;
        }
        packed.push(part);
    }
    Ok(packed)
}

/// Put the stats from a backup in the folder of the profile it became. This
/// installation is a new computer, so they all belong to other ones.
pub(crate) fn restore(path: &Path, parts: Vec<(PartId, Month)>) -> io::Result<()> {
    for (id, month) in parts {
        let file = month_file(path, "", &id);
        fs::create_dir_all(file.parent().unwrap_or(path))?;
        safe_write::replace(&file, &month.to_bytes()?)?;
    }
    Ok(())
}

/// The names of the server, a room and some of its members.
pub(crate) fn names(state: &ServerState, room: Id, people: impl IntoIterator<Item = Id>) -> Names {
    Names {
        server: state
            .server
            .as_ref()
            .map(|server| server.name.clone())
            .unwrap_or_default(),
        rooms: state
            .channels
            .get(&room)
            .map(|channel| (room, channel.name.clone()))
            .into_iter()
            .collect(),
        people: people
            .into_iter()
            .filter_map(|id| {
                let user = state.members.get(&id)?.user.as_ref()?;
                Some((id, user.display_name.clone()))
            })
            .collect(),
    }
}

/// The signed-in profile and live state of one server. `None` for a session
/// without a local profile, which has nowhere to keep stats.
fn owner(state: &AppState, server: &ServerId) -> Option<(String, ss_client_core::StateStore)> {
    let clients = state.clients();
    let session = clients.session(server)?;
    Some((session.profile_id.clone()?, session.client.state()))
}

fn share(state: &AppState, sharing: &Sharing) -> Option<ShareSample> {
    let share = sharing.recorded()?;
    let server = parse_server_id(&share.server).ok()?;
    let room = share.room.parse().ok()?;
    let (profile, store) = owner(state, &server)?;
    Some(ShareSample {
        session: share.session,
        profile,
        server: server.as_str().into(),
        room,
        names: names(&store.read(), room, []),
        live: share.live,
        source: share.source,
        viewers: share.viewers,
    })
}

fn watching(state: &AppState, viewers: &Viewers) -> Vec<WatchSample> {
    viewers
        .recorded()
        .into_iter()
        .filter_map(|(session, server, track, playing)| {
            let server = parse_server_id(&server).ok()?;
            let (profile, store) = owner(state, &server)?;
            let store = store.read();
            let track = store.tracks.get(&track)?;
            let person = Id::try_from(track.user_id.as_ref()).ok()?;
            let room = Id::try_from(track.channel_id.as_ref()).ok()?;
            Some(WatchSample {
                session,
                profile,
                server: server.as_str().into(),
                room,
                names: names(&store, room, [person]),
                // A paused share keeps its last state but has no media.
                playing: playing && track.media_id != 0,
                person,
            })
        })
        .collect()
}

/// What is going on now. Never waits for `operations`, so a slow join or
/// connect does not cost any time.
async fn collect(state: &AppState, sharing: &Sharing, viewers: &Viewers) -> Sample {
    let voice = {
        let active = state.voice.lock().await;
        active.as_ref().and_then(|active| {
            let (profile, _) = owner(state, &active.server)?;
            Some(active.recorded(profile))
        })
    };
    let now = chrono::Local::now();
    Sample {
        clock: state.stats.started.elapsed(),
        now: now.timestamp_millis(),
        offset: now.offset().local_minus_utc() / 60,
        voice,
        share: share(state, sharing),
        watching: watching(state, viewers),
    }
}

/// Record for as long as the app runs.
pub(crate) async fn watch(app: AppHandle) {
    let mut tick = tokio::time::interval(SAMPLE_EVERY);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tick.tick().await;
        let state = app.state::<AppState>();
        let sample = collect(&state, &app.state(), &app.state()).await;
        let recorder = Arc::clone(&state.stats);
        let saved = tauri::async_runtime::spawn_blocking(move || recorder.sample(sample)).await;
        if matches!(saved, Ok(false)) {
            state.diagnostics.record("Couldn’t save stats");
        }
    }
}

async fn blocking<T: Send + 'static>(
    state: &AppState,
    work: impl FnOnce(&Stats) -> Result<T, ApiError> + Send + 'static,
) -> Result<T, ApiError> {
    let recorder = Arc::clone(&state.stats);
    tauri::async_runtime::spawn_blocking(move || work(&recorder))
        .await
        .map_err(storage)?
}

#[tauri::command]
pub async fn stats_settings(
    state: State<'_, AppState>,
    profile_id: String,
) -> Result<StatsSettings, ApiError> {
    blocking(&state, move |stats| stats.settings(&profile_id)).await
}

/// The first notice is on screen or, with `answered`, gone for good.
#[tauri::command]
pub async fn stats_notice(
    state: State<'_, AppState>,
    profile_id: String,
    answered: bool,
) -> Result<(), ApiError> {
    blocking(&state, move |stats| stats.notice(&profile_id, answered)).await
}

#[tauri::command]
pub async fn set_stats_recording(
    state: State<'_, AppState>,
    profile_id: String,
    recording: bool,
) -> Result<(), ApiError> {
    blocking(&state, move |stats| {
        stats.set_recording(&profile_id, recording)
    })
    .await
}

#[tauri::command]
pub async fn delete_stats(state: State<'_, AppState>, profile_id: String) -> Result<(), ApiError> {
    {
        let _write = state.profile_writes.lock().await;
        let path = selection::path_for(&state.profile_path, &profile_id)?;
        // First, so that a failure below is finished by `catch_up`.
        clear_stats(&path, chrono::Utc::now().timestamp_millis())?;
    }
    blocking(&state, move |stats| stats.delete(&profile_id)).await?;
    state.profile_sync.nudge();
    Ok(())
}

pub(crate) mod sync;

#[cfg(test)]
mod tests;
