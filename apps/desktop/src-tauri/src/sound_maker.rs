//! Making a sound pack. The page has the audio files that someone chose, and
//! never gives a path. It hands over the pieces that are asked for, so a file
//! can be hours long. The cut sounds are saved at once, in a draft.
use crate::{
    sound_packs::{Draft, DraftView, Installed},
    state::{AppState, lock},
    types::ApiError,
};
use serde::Serialize;
use ss_client_core::{
    sound_pack::{AudioFile, PackFile, Unreadable},
    voice::{Clip, Cue},
};
use std::{
    collections::HashMap,
    io::{Read, Seek, SeekFrom},
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};
use tauri::{
    AppHandle, State,
    ipc::{Channel, InvokeBody, Request},
};

/// How much of a file to ask for at a time.
const PIECE: u64 = 1024 * 1024;
/// A page that was closed or reloaded never answers.
const PATIENCE: Duration = Duration::from_secs(30);
const JOB_HEADER: &str = "x-sound-job";

/// Files being read, by the name that the page gave the job.
#[derive(Clone, Default)]
pub(crate) struct Jobs(Arc<Mutex<HashMap<String, mpsc::Sender<Vec<u8>>>>>);

impl Jobs {
    fn start(&self, name: String, size: u64, want: Channel<Want>) -> (PageFile, Job) {
        let (pieces, answers) = mpsc::channel();
        lock(&self.0).insert(name.clone(), pieces);
        let file = PageFile {
            link: Mutex::new((want, answers)),
            size,
            at: 0,
            piece: (0, Vec::new()),
        };
        (file, Job(self.clone(), name))
    }
}

/// Ends with its command.
struct Job(Jobs, String);

impl Job {
    /// An ended file looks like one that was cut off, so ask here.
    fn stopped(&self) -> bool {
        !lock(&self.0.0).contains_key(&self.1)
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        lock(&self.0.0).remove(&self.1);
    }
}

/// A piece of the file that the page should send.
#[derive(Clone, Serialize)]
pub(crate) struct Want {
    at: u64,
    length: u64,
}

/// A file that only the page can read.
struct PageFile {
    link: Mutex<(Channel<Want>, mpsc::Receiver<Vec<u8>>)>,
    size: u64,
    at: u64,
    /// The last piece and where it starts.
    piece: (u64, Vec<u8>),
}

impl Read for PageFile {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        if self.at >= self.size || buffer.is_empty() {
            return Ok(0);
        }
        let (start, piece) = &self.piece;
        if !(*start..start + piece.len() as u64).contains(&self.at) {
            let length = PIECE.min(self.size - self.at);
            let link = lock(&self.link);
            link.0
                .send(Want {
                    at: self.at,
                    length,
                })
                .map_err(std::io::Error::other)?;
            let piece = link
                .1
                .recv_timeout(PATIENCE)
                .map_err(std::io::Error::other)?;
            drop(link);
            // The file changed or is gone.
            if piece.len() as u64 != length {
                return Err(std::io::ErrorKind::UnexpectedEof.into());
            }
            self.piece = (self.at, piece);
        }
        let (start, piece) = &self.piece;
        let from = usize::try_from(self.at - start).map_err(std::io::Error::other)?;
        let count = buffer.len().min(piece.len() - from);
        buffer[..count].copy_from_slice(&piece[from..from + count]);
        self.at += count as u64;
        Ok(count)
    }
}

impl Seek for PageFile {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        let at = match to {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::End(by) => self.size.checked_add_signed(by),
            SeekFrom::Current(by) => self.at.checked_add_signed(by),
        };
        self.at = at.ok_or(std::io::ErrorKind::InvalidInput)?;
        Ok(self.at)
    }
}

/// More of the waveform.
#[derive(Clone, Serialize)]
pub(crate) struct Progress {
    /// Length in seconds, as the file has it.
    length: Option<f64>,
    /// 100 heights for each second, from 0 to 255.
    peaks: Vec<u8>,
}

fn unreadable(problem: Unreadable) -> ApiError {
    ApiError::new("sound_file", problem.to_string())
}

fn failed() -> ApiError {
    unreadable(Unreadable::Format)
}

fn stopped() -> ApiError {
    ApiError::new("sound_stopped", "Stopped.")
}

/// Runs `work` with the page's file, away from the async threads.
async fn with_file<T: Send + 'static>(
    jobs: &Jobs,
    job: String,
    size: u64,
    want: Channel<Want>,
    work: impl FnOnce(PageFile) -> Result<T, Unreadable> + Send + 'static,
) -> Result<T, ApiError> {
    let (file, job) = jobs.start(job, size, want);
    tauri::async_runtime::spawn_blocking(move || {
        let result = work(file);
        if job.stopped() {
            return Err(stopped());
        }
        result.map_err(unreadable)
    })
    .await
    // A damaged file can make a decoder give up.
    .map_err(|_| failed())?
}

/// The page's answer to a [`Want`]. The body is that piece of the file.
#[tauri::command]
#[allow(clippy::needless_pass_by_value, reason = "Tauri passes these by value")]
pub(crate) fn sound_file_piece(jobs: State<'_, Jobs>, request: Request<'_>) {
    let job = request.headers().get(JOB_HEADER);
    if let Some(job) = job.and_then(|job| job.to_str().ok())
        && let InvokeBody::Raw(piece) = request.body()
        && let Some(pieces) = lock(&jobs.0).get(job)
    {
        let _ = pieces.send(piece.clone());
    }
}

/// Stop reading. The command that started it then fails.
#[tauri::command]
#[allow(clippy::needless_pass_by_value, reason = "Tauri passes these by value")]
pub(crate) fn stop_sound_file(jobs: State<'_, Jobs>, job: String) {
    lock(&jobs.0).remove(&job);
}

/// Read a whole file for its waveform. Returns its length in seconds.
#[tauri::command]
pub(crate) async fn read_sound_file(
    jobs: State<'_, Jobs>,
    job: String,
    name: String,
    size: u64,
    want: Channel<Want>,
    progress: Channel<Progress>,
) -> Result<f64, ApiError> {
    with_file(&jobs, job, size, want, move |file| {
        let audio = AudioFile::open(file, size, &name)?;
        let length = audio.length();
        let (mut peaks, mut sent) = (Vec::new(), Instant::now());
        let report = |peaks: &mut Vec<u8>| {
            let peaks = std::mem::take(peaks);
            let _ = progress.send(Progress { length, peaks });
        };
        let real = audio.peaks(|more| {
            peaks.extend(more);
            if sent.elapsed() > Duration::from_millis(100) {
                report(&mut peaks);
                sent = Instant::now();
            }
        })?;
        report(&mut peaks);
        Ok(real)
    })
    .await
}

/// A part of the page's file.
#[derive(serde::Deserialize)]
pub(crate) struct Part {
    job: String,
    name: String,
    size: u64,
    start: f64,
    end: f64,
}

async fn cut(jobs: &Jobs, part: Part, want: Channel<Want>) -> Result<Clip, ApiError> {
    let Part {
        job,
        name,
        size,
        start,
        end,
    } = part;
    with_file(jobs, job, size, want, move |file| {
        AudioFile::open(file, size, &name)?.part(start, end)
    })
    .await
}

/// Play a part of a file that has no place in the pack yet.
#[tauri::command]
pub(crate) async fn play_sound_file(
    app: AppHandle,
    state: State<'_, AppState>,
    jobs: State<'_, Jobs>,
    part: Part,
    want: Channel<Want>,
) -> Result<(), ApiError> {
    let stop = crate::notifications::begin_preview(&app);
    let clip = cut(&jobs, part, want).await?;
    crate::notifications::play_preview(&app, &state, Cue::Join, clip, stop).await
}

/// Work on a draft, one change at a time.
async fn change<T: Send + 'static>(
    state: &AppState,
    pack: Option<String>,
    work: impl FnOnce(&mut Draft) -> T + Send + 'static,
) -> Result<T, ApiError> {
    let packs = Arc::clone(&state.sound_packs);
    tauri::async_runtime::spawn_blocking(move || packs.change_draft(pack.as_deref(), work))
        .await
        .map_err(|_| failed())?
}

/// The draft of a new pack, or of changes to the installed one named `pack`.
#[tauri::command]
pub(crate) async fn sound_draft(
    state: State<'_, AppState>,
    pack: Option<String>,
) -> Result<DraftView, ApiError> {
    let packs = Arc::clone(&state.sound_packs);
    tauri::async_runtime::spawn_blocking(move || {
        packs.draft(pack.as_deref()).map(|draft| draft.view())
    })
    .await
    .map_err(|_| failed())?
}

#[tauri::command]
pub(crate) async fn name_sound_draft(
    state: State<'_, AppState>,
    pack: Option<String>,
    name: String,
    author: String,
) -> Result<(), ApiError> {
    change(&state, pack, move |draft| draft.rename(&name, &author)).await
}

/// Give an event the part of a file. Returns the length of the sound in seconds.
#[tauri::command]
pub(crate) async fn cut_sound(
    state: State<'_, AppState>,
    jobs: State<'_, Jobs>,
    pack: Option<String>,
    cue: Cue,
    part: Part,
    want: Channel<Want>,
) -> Result<f64, ApiError> {
    let file = part.name.clone();
    let clip = cut(&jobs, part, want).await?;
    let length = clip.duration().as_secs_f64();
    change(&state, pack, move |draft| draft.set(cue, &file, clip)).await?;
    Ok(length)
}

#[tauri::command]
pub(crate) async fn clear_sound(
    state: State<'_, AppState>,
    pack: Option<String>,
    cue: Cue,
) -> Result<(), ApiError> {
    change(&state, pack, move |draft| draft.clear(cue)).await
}

#[tauri::command]
pub(crate) async fn play_draft_sound(
    app: AppHandle,
    state: State<'_, AppState>,
    pack: Option<String>,
    cue: Cue,
) -> Result<(), ApiError> {
    let stop = crate::notifications::begin_preview(&app);
    let packs = Arc::clone(&state.sound_packs);
    let clip = tauri::async_runtime::spawn_blocking(move || {
        packs.draft(pack.as_deref()).map(|draft| draft.clip(cue))
    })
    .await
    .map_err(|_| failed())??;
    crate::notifications::play_preview(&app, &state, cue, clip, stop).await
}

/// Forget the draft. The installed pack stays as it is.
#[tauri::command]
pub(crate) async fn discard_sound_draft(
    state: State<'_, AppState>,
    pack: Option<String>,
) -> Result<(), ApiError> {
    let packs = Arc::clone(&state.sound_packs);
    tauri::async_runtime::spawn_blocking(move || packs.discard_draft(pack.as_deref()))
        .await
        .map_err(|_| failed())?
}

/// Install the draft and use it from now on.
#[tauri::command]
pub(crate) async fn save_sound_draft(
    state: State<'_, AppState>,
    pack: Option<String>,
) -> Result<Installed, ApiError> {
    let _operation = state.operations.lock().await;
    let packs = Arc::clone(&state.sound_packs);
    let installed = state
        .storage
        .write(move |storage| {
            let installed = match packs.install_draft(pack.as_deref()) {
                Ok(installed) => installed,
                Err(error) => return Ok(Err(error)),
            };
            let mut preferences = storage.notifications();
            preferences.sound_pack = Some(installed.id().to_owned());
            storage.save_notifications(preferences)?;
            // Only now, so that a failure keeps the pack in use and the draft.
            packs.finish_draft(pack.as_deref(), &installed);
            Ok(Ok(installed))
        })
        .await
        .map_err(crate::commands::api_error)??;
    crate::sound_packs::refresh(&state).await;
    Ok(installed)
}

/// Save the draft as a file for others. False when nothing was chosen.
#[tauri::command]
pub(crate) async fn share_sound_draft(
    window: tauri::Window,
    state: State<'_, AppState>,
    pack: Option<String>,
) -> Result<bool, ApiError> {
    let refused = |reason: &str| ApiError::new("sound_pack", reason);
    if window.label() != "main" {
        return Err(refused("The file window didn’t open."));
    }
    let packs = Arc::clone(&state.sound_packs);
    let made: PackFile =
        tauri::async_runtime::spawn_blocking(move || packs.draft(pack.as_deref())?.finished())
            .await
            .map_err(|_| failed())??;
    let picked = crate::file_dialog::FileDialog {
        title: "Share a sound pack",
        filter: "Sideband sound packs",
        extensions: &["sideband-sounds"],
        save_as: Some(format!("{}.sideband-sounds", file_name(&made.name)).into()),
    }
    .pick(&window)
    .await
    .map_err(|()| refused("The file window didn’t open."))?;
    let Some(path) = picked else {
        return Ok(false);
    };
    tauri::async_runtime::spawn_blocking(move || {
        let file = ss_client_core::sound_pack::write(&made)?;
        crate::safe_write::replace(&path, &file)
    })
    .await
    .map_err(|_| failed())?
    .map_err(|_| refused("The file can’t be saved there. Choose another folder."))?;
    Ok(true)
}

/// A pack's name without what a file name can't have on some system.
fn file_name(name: &str) -> String {
    let name: String = name
        .chars()
        .map(|c| if r#"<>:"/\|?*"#.contains(c) { '-' } else { c })
        .collect();
    let name = name.trim_matches(['.', ' ']);
    if name.is_empty() { "Sounds" } else { name }.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page that answers with pieces of `file`.
    fn page(jobs: &Jobs, job: &'static str, file: &'static [u8]) -> Channel<Want> {
        let jobs = jobs.clone();
        Channel::new(move |body| {
            let want: serde_json::Value = body.deserialize()?;
            let part = |key: &str| usize::try_from(want[key].as_u64().unwrap()).unwrap();
            let piece = file[part("at")..part("at") + part("length")].to_vec();
            if let Some(pieces) = lock(&jobs.0).get(job) {
                pieces.send(piece).unwrap();
            }
            Ok(())
        })
    }

    #[test]
    fn a_file_is_read_in_pieces_from_the_page() {
        let file: &'static [u8] = Box::leak(
            (0..3_000_000_u32)
                .map(|n| n.to_le_bytes()[0] ^ n.to_le_bytes()[1])
                .collect(),
        );
        let jobs = Jobs::default();
        let size = file.len() as u64;
        let (mut source, job) = jobs.start("a".into(), size, page(&jobs, "a", file));
        let mut all = Vec::new();
        source.read_to_end(&mut all).unwrap();
        assert!(all == file && !job.stopped());
        source.seek(SeekFrom::End(-5)).unwrap();
        let mut end = [0; 5];
        source.read_exact(&mut end).unwrap();
        assert_eq!(end, file[file.len() - 5..]);
        assert_eq!(source.read(&mut end).unwrap(), 0);
        assert!(source.seek(SeekFrom::Current(-9_000_000)).is_err());

        lock(&jobs.0).remove("a");
        source.seek(SeekFrom::Start(0)).unwrap();
        assert!(source.read(&mut end).is_err() && job.stopped());
    }

    #[test]
    fn a_pack_name_becomes_a_file_name() {
        assert_eq!(file_name("Night Shift"), "Night Shift");
        assert_eq!(file_name("../AC/DC?"), "-AC-DC-");
        assert_eq!(file_name("..."), "Sounds");
    }
}
