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
use summary::{
    Everything, Period, StatsSummary,
    review::{self, StatsReview},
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
    /// The notice on screen said that text is counted too. An earlier one did
    /// not, so it comes back once.
    text: bool,
    /// Records from before this have been deleted, in Unix milliseconds.
    cleared: i64,
    /// The member watched the half-year review or doesn't want it on Home.
    half_year_seen: bool,
    /// The same for the year in review: the latest year they know about.
    year_seen: i32,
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
            text: false,
            cleared: 0,
            half_year_seen: false,
            year_seen: 0,
        }
    }
}

impl Settings {
    /// Whether the member has seen the way to the review of `period`.
    fn knows(&self, period: Period) -> bool {
        match period.year() {
            Some(year) => self.year_seen >= year,
            None => self.half_year_seen,
        }
    }

    /// Settings that cannot be read keep recording off: they may say so.
    fn read(profile: &Path) -> Self {
        let off = Self {
            recording: false,
            notice: Notice::Answered,
            text: true,
            cleared: 0,
            half_year_seen: true,
            year_seen: i32::MAX,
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

    fn counts_text(self) -> bool {
        self.records() && self.text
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

/// One month or year, and which others there are.
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct StatsPage {
    pub(crate) recording: bool,
    /// Something in this period could not be read.
    pub(crate) missed: bool,
    /// Months with something in them, such as `2027-10`, oldest first.
    pub(crate) months: Vec<String>,
    /// The month or year in `summary`.
    pub(crate) period: Option<String>,
    pub(crate) summary: Option<StatsSummary>,
    /// The first day in voice, such as `2026-12-25`.
    voice_from: Option<String>,
    /// The first day with messages, after the member deleted their stats.
    text_from: Option<String>,
}

/// Every saved month of a profile.
struct Saved {
    months: Vec<(String, Month)>,
    /// Months with something that cannot be read.
    damaged: BTreeSet<String>,
    settings: Settings,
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
    checks: Mutex<text::Checks>,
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

/// Change this computer's file for one month.
fn edit(profile: &Path, month: &str, change: impl FnOnce(&mut Month)) -> io::Result<()> {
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
    change(&mut saved);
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
            checks: Mutex::default(),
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
                .and_then(|path| {
                    edit(&path, &month, |saved| {
                        for entry in entries {
                            saved.save(entry);
                        }
                    })
                });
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
        let mut empty = true;
        for (_, file) in files(&path, "").map_err(storage)? {
            // One that cannot be read holds something.
            let month = read_month(&file).map_err(storage)?;
            empty &= month.is_ok_and(|month| month.is_none_or(|month| month.is_idle()));
        }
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
            notice: saved.recording && (saved.notice != Notice::Answered || !saved.text),
            empty,
            synced: stats_owner(&path)?.is_some_and(|owner| owner.synced),
        })
    }

    fn everything(&self, profile: &str) -> Result<Saved, ApiError> {
        let _writer = lock(&self.writer);
        let path = selection::path_for(&self.primary, profile)?;
        let mut months = Vec::new();
        let mut damaged = BTreeSet::new();
        for (_, file) in files(&path, "").map_err(storage)? {
            let name = file.file_stem().and_then(|name| name.to_str());
            // One that was set aside still begins with its month.
            let Some(month) = name.and_then(|name| name.get(..7)) else {
                continue;
            };
            let read = if name == Some(month) {
                read_month(&file).map_err(storage)?
            } else {
                Err(MonthError::Damaged)
            };
            match read {
                Ok(read) => months.extend(read.map(|read| (month.to_owned(), read))),
                Err(_) if Period::parse(month).is_some() => {
                    damaged.insert(month.to_owned());
                }
                Err(_) => {}
            }
        }
        Ok(Saved {
            months,
            damaged,
            settings: Settings::read(&path),
        })
    }

    /// Work out one period from every saved month. Without `period`, or when
    /// there is nothing in it, that is the latest month with something.
    pub(crate) fn page(
        &self,
        profile: &str,
        period: Option<&str>,
        now: i64,
        offset: impl Fn(i64) -> i32,
    ) -> Result<StatsPage, ApiError> {
        let saved = self.everything(profile)?;
        let all = Everything::new(saved.months, &offset);
        let months = all.months();
        let period = period
            .filter(|period| {
                let wanted = Period::parse(period);
                wanted.is_some_and(|wanted| months.iter().any(|month| wanted.has_month(month)))
            })
            .or(months.last().map(String::as_str))
            .and_then(|period| Some((period.to_owned(), Period::parse(period)?)));
        Ok(StatsPage {
            recording: saved.settings.recording,
            missed: summary::missed(
                &saved.damaged,
                &months,
                period.as_ref().map(|period| period.1),
            ),
            voice_from: all.voice_from(),
            text_from: all.text_from(&offset),
            summary: period
                .as_ref()
                .map(|(_, period)| all.summary(*period, now, offset(now))),
            period: period.map(|period| period.0),
            months,
        })
    }

    /// `2027-H1` or a year such as `2027` as a story, once it is open. Without
    /// `period`, the one that Home offers now.
    pub(crate) fn review(
        &self,
        profile: &str,
        period: Option<&str>,
        now: i64,
        offset: impl Fn(i64) -> i32,
    ) -> Result<Option<StatsReview>, ApiError> {
        let here = offset(now);
        let wanted = match period {
            Some(period) => {
                Period::parse(period).filter(|period| review::is_open(*period, now, here))
            }
            None => review::offered(now, here),
        };
        let Some(wanted) = wanted else {
            return Ok(None);
        };
        let saved = self.everything(profile)?;
        if period.is_none() && saved.settings.knows(wanted) {
            return Ok(None);
        }
        let all = Everything::new(saved.months, &offset);
        let mut review = all.review(wanted, now, here);
        if let Some(review) = &mut review {
            review.missed = summary::missed(&saved.damaged, &all.months(), Some(wanted));
            if saved.damaged.iter().any(|month| wanted.follows(month)) {
                review.forget_before();
            }
        }
        Ok(review)
    }

    /// Home no longer offers the review of `period`.
    pub(crate) fn review_seen(&self, profile: &str, period: &str) -> Result<(), ApiError> {
        let period = Period::parse(period).ok_or_else(|| storage("There is no such review."))?;
        self.change(profile, |settings| match period.year() {
            Some(year) => settings.year_seen = settings.year_seen.max(year),
            None => settings.half_year_seen = true,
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
        self.count_text_soon(profile);
        Ok(())
    }

    /// The first notice is on screen, or the member has answered it.
    /// Recording starts here, unless they turned it off.
    pub(crate) fn notice(&self, profile: &str, answered: bool) -> Result<(), ApiError> {
        self.change(profile, |settings| {
            if answered {
                settings.notice = Notice::Answered;
            } else if settings.notice == Notice::New || !settings.text {
                settings.notice = Notice::Shown;
            }
            settings.text = true;
        })
    }

    /// Turn recording on or off. What was recorded stays.
    pub(crate) fn set_recording(&self, profile: &str, recording: bool) -> Result<(), ApiError> {
        self.change(profile, |settings| {
            settings.recording = recording;
            settings.notice = Notice::Answered;
            settings.text = true;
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
        self.count_text_soon(profile);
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
            if month.is_blank() {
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
        self.count_text_soon(profile);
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

/// The names of the server and of some rooms and members.
pub(crate) fn names(
    state: &ServerState,
    rooms: impl IntoIterator<Item = Id>,
    people: impl IntoIterator<Item = Id>,
) -> Names {
    Names {
        server: state
            .server
            .as_ref()
            .map(|server| server.name.clone())
            .unwrap_or_default(),
        rooms: rooms
            .into_iter()
            .filter_map(|id| Some((id, state.channels.get(&id)?.name.clone())))
            // A direct conversation has none.
            .filter(|(_, name)| !name.is_empty())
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
        names: names(&store.read(), [room], []),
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
                names: names(&store, [room], [person]),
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

/// Minutes ahead of UTC here at `at`, summer time included.
fn local_offset(at: i64) -> i32 {
    chrono::DateTime::from_timestamp_millis(at).map_or(0, |at| {
        at.with_timezone(&chrono::Local).offset().local_minus_utc() / 60
    })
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

/// One month or year of the member's stats, or the latest month.
#[tauri::command]
pub async fn stats_page(
    state: State<'_, AppState>,
    profile_id: String,
    period: Option<String>,
) -> Result<StatsPage, ApiError> {
    blocking(&state, move |stats| {
        let now = chrono::Utc::now().timestamp_millis();
        stats.page(&profile_id, period.as_deref(), now, local_offset)
    })
    .await
}

/// The review of a year such as `2027` or of `2027-H1`, or nothing before it
/// opens. Without `period`, the one that Home shows the way to now.
#[tauri::command]
pub async fn stats_review(
    state: State<'_, AppState>,
    profile_id: String,
    period: Option<String>,
) -> Result<Option<StatsReview>, ApiError> {
    blocking(&state, move |stats| {
        let now = chrono::Utc::now().timestamp_millis();
        stats.review(&profile_id, period.as_deref(), now, local_offset)
    })
    .await
}

/// The member watched the review, or doesn't want it on Home.
#[tauri::command]
pub async fn stats_review_seen(
    state: State<'_, AppState>,
    profile_id: String,
    period: String,
) -> Result<(), ApiError> {
    blocking(&state, move |stats| stats.review_seen(&profile_id, &period)).await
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

pub(crate) mod picture;
mod summary;
pub(crate) mod sync;
pub(crate) mod text;

#[cfg(test)]
mod tests;
