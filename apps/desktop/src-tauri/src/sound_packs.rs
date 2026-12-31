//! Installed sound packs. Each is one file with the sounds as they play, so
//! the file that someone chose is read once, when it is installed.
use crate::{
    state::{AppState, lock},
    types::ApiError,
};
use serde::{Deserialize, Serialize};
use ss_client_core::{
    sound_pack::{self, PackFile, SoundPack},
    voice::{Clip, Cue},
};
use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tauri::State;

const MAX_PACKS: usize = 20;
const EXTENSION: &str = "pack";
const DRAFT: &str = "draft";
/// Longest name of a sound's file, in characters.
const MAX_FILE_NAME: usize = 100;
/// The first line of the file, in bytes.
const MAX_HEADER: u64 = 32 * 1024;
/// Far more than every sound at its longest.
const MAX_SAVED: u64 = 32 * 1024 * 1024;

/// The first line of an installed pack. Its samples follow.
#[derive(Serialize, Deserialize)]
struct Header {
    name: String,
    author: String,
    /// Each sound and its length in bytes, in the order of the samples.
    sounds: Vec<(Cue, usize)>,
    /// Made on this computer, so it can be changed here.
    #[serde(default)]
    mine: bool,
    /// In a pack that was made here, the file that each sound is from.
    #[serde(default)]
    files: BTreeMap<Cue, String>,
}

/// A pack that is being made.
#[derive(Default)]
pub(crate) struct Draft {
    name: String,
    author: String,
    sounds: BTreeMap<Cue, (String, Clip)>,
    /// Something was changed since it was new or installed.
    started: bool,
}

/// A draft, as the page shows it.
#[derive(Debug, PartialEq, Serialize)]
pub(crate) struct DraftView {
    name: String,
    author: String,
    started: bool,
    sounds: BTreeMap<Cue, DraftSound>,
}

#[derive(Debug, PartialEq, Serialize)]
struct DraftSound {
    file: String,
    /// In seconds.
    length: f64,
}

impl Draft {
    fn files(&self) -> BTreeMap<Cue, String> {
        let files = self.sounds.iter();
        files.map(|(cue, (file, _))| (*cue, file.clone())).collect()
    }

    pub fn view(&self) -> DraftView {
        DraftView {
            name: self.name.clone(),
            author: self.author.clone(),
            started: self.started,
            sounds: self
                .sounds
                .iter()
                .map(|(cue, (file, clip))| {
                    let sound = DraftSound {
                        file: file.clone(),
                        length: clip.duration().as_secs_f64(),
                    };
                    (*cue, sound)
                })
                .collect(),
        }
    }

    pub fn rename(&mut self, name: &str, author: &str) {
        self.name = sound_pack::label(name);
        self.author = sound_pack::label(author);
    }

    pub fn set(&mut self, cue: Cue, file: &str, clip: Clip) {
        let file = file.chars().take(MAX_FILE_NAME).collect();
        self.sounds.insert(cue, (file, clip));
    }

    pub fn clear(&mut self, cue: Cue) {
        self.sounds.remove(&cue);
    }

    /// The sound for `cue`, or the Wood one.
    pub fn clip(&self, cue: Cue) -> Clip {
        self.sounds
            .get(&cue)
            .map_or_else(|| cue.clip(), |(_, clip)| clip.clone())
    }

    /// The pack, once it has a name and a sound.
    pub fn finished(self) -> Result<PackFile, ApiError> {
        if self.name.is_empty() {
            return Err(ApiError::new("sound_pack", "Give the sound pack a name."));
        }
        if self.sounds.is_empty() {
            return Err(ApiError::new("sound_pack", "Add at least one sound."));
        }
        Ok(PackFile {
            name: self.name,
            author: self.author,
            sounds: self
                .sounds
                .into_iter()
                .map(|(cue, (_, clip))| (cue, clip))
                .collect(),
        })
    }
}

/// A pack in the list on the settings page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Installed {
    id: String,
    name: String,
    author: String,
    sounds: Vec<Cue>,
    mine: bool,
}

impl Installed {
    pub fn id(&self) -> &str {
        &self.id
    }

    fn new(id: String, header: Header) -> Self {
        Self {
            id,
            name: header.name,
            author: header.author,
            mine: header.mine,
            sounds: header.sounds.into_iter().map(|(cue, _)| cue).collect(),
        }
    }
}

pub(crate) struct SoundPacks {
    folder: PathBuf,
    current: Mutex<SoundPack>,
    /// Held while a draft is read, changed and saved again.
    drafting: Mutex<()>,
}

impl SoundPacks {
    pub fn open(folder: PathBuf, chosen: Option<&str>) -> Self {
        let packs = Self {
            folder,
            current: Mutex::default(),
            drafting: Mutex::default(),
        };
        packs.choose(chosen);
        packs
    }

    /// The sounds in use.
    pub fn current(&self) -> SoundPack {
        lock(&self.current).clone()
    }

    /// Use another pack. One that is gone or damaged plays Wood.
    pub fn choose(&self, chosen: Option<&str>) {
        let sounds = chosen.and_then(|id| self.load(id)).unwrap_or_default();
        *lock(&self.current) = sounds;
    }

    fn load(&self, id: &str) -> Option<SoundPack> {
        Some(open(&self.path(id)?)?.1.into_iter().collect())
    }

    fn list(&self) -> Vec<Installed> {
        let Ok(files) = fs::read_dir(&self.folder) else {
            return Vec::new();
        };
        let mut packs: Vec<_> = files
            .filter_map(|file| {
                let path = file.ok()?.path();
                let id = path.file_stem()?.to_str()?.to_owned();
                (self.path(&id)? == path).then_some(())?;
                let mut line = String::new();
                BufReader::new(fs::File::open(path).ok()?.take(MAX_HEADER))
                    .read_line(&mut line)
                    .ok()?;
                Some(Installed::new(id, serde_json::from_str(&line).ok()?))
            })
            .collect();
        packs.sort_by_key(|pack| (pack.name.to_lowercase(), pack.id.clone()));
        packs
    }

    /// The same name from the same author is a new version, which replaces
    /// the one before.
    fn install(&self, pack: PackFile) -> Result<Installed, ApiError> {
        let id = identify(&pack);
        let installed = self.list();
        if installed.len() >= MAX_PACKS && installed.iter().all(|other| other.id != id) {
            return Err(refused(&too_many()));
        }
        self.write(pack, None).map_err(|_| not_saved())
    }

    /// Save a pack among the installed ones, with `files` for one made here.
    fn write(
        &self,
        pack: PackFile,
        files: Option<BTreeMap<Cue, String>>,
    ) -> std::io::Result<Installed> {
        let id = identify(&pack);
        let header = Header {
            mine: files.is_some(),
            files: files.unwrap_or_default(),
            sounds: lengths(pack.sounds.iter()),
            name: pack.name,
            author: pack.author,
        };
        let path = self.path(&id).ok_or(std::io::ErrorKind::InvalidInput)?;
        save(&path, &header, pack.sounds.iter())?;
        Ok(Installed::new(id, header))
    }

    /// Where the draft is of a new pack, or of changes to an installed one.
    fn draft_path(&self, pack: Option<&str>) -> Result<PathBuf, ApiError> {
        match pack {
            None => Some(self.folder.join("new").with_extension(DRAFT)),
            Some(id) => self.path(id).map(|path| path.with_extension(DRAFT)),
        }
        .ok_or_else(gone)
    }

    /// The draft as it was left. Without one it starts from the installed
    /// pack, or empty.
    pub fn draft(&self, pack: Option<&str>) -> Result<Draft, ApiError> {
        let started = open(&self.draft_path(pack)?);
        let draft = |(mut header, sounds): (Header, Vec<(Cue, Clip)>), started| Draft {
            sounds: sounds
                .into_iter()
                .map(|(cue, clip)| (cue, (header.files.remove(&cue).unwrap_or_default(), clip)))
                .collect(),
            name: header.name,
            author: header.author,
            started,
        };
        match (started, pack) {
            (Some(file), _) => Ok(draft(file, true)),
            (None, None) => Ok(Draft::default()),
            (None, Some(id)) => {
                let path = self.path(id).ok_or_else(gone)?;
                let file = open(&path).filter(|(header, _)| header.mine);
                Ok(draft(file.ok_or_else(gone)?, false))
            }
        }
    }

    pub fn change_draft<T>(
        &self,
        pack: Option<&str>,
        work: impl FnOnce(&mut Draft) -> T,
    ) -> Result<T, ApiError> {
        let _turn = lock(&self.drafting);
        let mut draft = self.draft(pack)?;
        let result = work(&mut draft);
        let sounds = || draft.sounds.iter().map(|(cue, (_, clip))| (*cue, clip));
        let header = Header {
            name: draft.name.clone(),
            author: draft.author.clone(),
            sounds: lengths(sounds()),
            mine: true,
            files: draft.files(),
        };
        save(&self.draft_path(pack)?, &header, sounds()).map_err(|_| {
            ApiError::new("sound_pack", "The draft can’t be saved on this computer.")
        })?;
        Ok(result)
    }

    pub fn discard_draft(&self, pack: Option<&str>) -> Result<(), ApiError> {
        let _turn = lock(&self.drafting);
        match fs::remove_file(self.draft_path(pack)?) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(ApiError::new(
                "sound_pack",
                "Can’t discard the draft. Try again.",
            )),
            _ => Ok(()),
        }
    }

    /// Install the draft next to the pack that it changes. The two are the
    /// same one unless the name is new.
    pub fn install_draft(&self, pack: Option<&str>) -> Result<Installed, ApiError> {
        let _turn = lock(&self.drafting);
        let refused = |reason: &str| ApiError::new("sound_pack", reason);
        let draft = self.draft(pack)?;
        let files = draft.files();
        let made = draft.finished()?;
        let id = identify(&made);
        let installed = self.list();
        if pack != Some(&id) && installed.iter().any(|other| other.id == id) {
            return Err(refused(
                "You already have a sound pack with this name. Choose another name.",
            ));
        }
        if pack.is_none() && installed.len() >= MAX_PACKS {
            return Err(refused(&too_many()));
        }
        self.write(made, Some(files))
            .map_err(|_| refused("The sound pack can’t be saved on this computer."))
    }

    /// Once the installed draft is in use: forget the draft, and the pack that
    /// it replaces under another name.
    pub fn finish_draft(&self, pack: Option<&str>, installed: &Installed) {
        let _ = self.discard_draft(pack);
        if let Some(old) = pack.filter(|old| *old != installed.id) {
            let _ = self.remove(old);
        }
    }

    fn remove(&self, id: &str) -> Result<(), ApiError> {
        let failed = || ApiError::new("sound_pack", "Can’t remove this sound pack. Try again.");
        match fs::remove_file(self.path(id).ok_or_else(failed)?) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(failed()),
            _ => {
                let _ = self.discard_draft(Some(id));
                Ok(())
            }
        }
    }

    /// The webview names a pack, never a path.
    fn path(&self, id: &str) -> Option<PathBuf> {
        let ours = id.len() == 32 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        ours.then(|| self.folder.join(id).with_extension(EXTENSION))
    }

    /// The sound for `cue` in a pack, which may not be the one in use.
    pub async fn preview(self: &Arc<Self>, pack: Option<String>, cue: Cue) -> Clip {
        let Some(id) = pack else {
            return cue.clip();
        };
        let packs = Arc::clone(self);
        let sounds = tauri::async_runtime::spawn_blocking(move || packs.load(&id)).await;
        sounds.ok().flatten().unwrap_or_default().clip(cue)
    }
}

/// The same name from the same author is the same pack.
fn identify(pack: &PackFile) -> String {
    let digest = ring::digest::digest(
        &ring::digest::SHA256,
        format!("{}\n{}", pack.name, pack.author).as_bytes(),
    );
    data_encoding::HEXLOWER.encode(&digest.as_ref()[..16])
}

fn lengths<'a>(sounds: impl Iterator<Item = (Cue, &'a Clip)>) -> Vec<(Cue, usize)> {
    sounds.map(|(cue, clip)| (cue, clip.pcm().len())).collect()
}

/// Read a saved pack or draft. `None` when it is gone or damaged.
fn open(path: &Path) -> Option<(Header, Vec<(Cue, Clip)>)> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(MAX_SAVED)
        .read_to_end(&mut bytes)
        .ok()?;
    let end = bytes.iter().position(|byte| *byte == b'\n')?;
    let header: Header = serde_json::from_slice(&bytes[..end]).ok()?;
    let mut rest = &bytes[end + 1..];
    let sounds = header
        .sounds
        .iter()
        .map(|(cue, length)| {
            let (pcm, after) = rest.split_at_checked(*length)?;
            rest = after;
            Some((*cue, Clip::from_pcm(pcm)))
        })
        .collect::<Option<_>>()?;
    Some((header, sounds))
}

fn save<'a>(
    path: &Path,
    header: &Header,
    sounds: impl Iterator<Item = (Cue, &'a Clip)>,
) -> std::io::Result<()> {
    let mut bytes = serde_json::to_vec(header)?;
    bytes.push(b'\n');
    for (_, clip) in sounds {
        bytes.extend(clip.pcm());
    }
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    crate::safe_write::replace(path, &bytes)
}

fn too_many() -> String {
    format!("You have {MAX_PACKS} sound packs. Remove one first.")
}

fn gone() -> ApiError {
    ApiError::new("sound_pack", "This sound pack is gone.")
}

fn refused(reason: &str) -> ApiError {
    ApiError::new("sound_pack", format!("Can’t install this file. {reason}"))
}

fn not_saved() -> ApiError {
    refused("It can’t be saved on this computer.")
}

fn read(path: &Path) -> Result<PackFile, ApiError> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|file| {
            file.take(sound_pack::MAX_FILE as u64 + 1)
                .read_to_end(&mut bytes)
        })
        .map_err(|_| refused("It can’t be read."))?;
    sound_pack::read(&bytes).map_err(|problem| refused(&problem.to_string()))
}

/// Apply the saved choice again, also to voice in progress.
pub(crate) async fn refresh(state: &AppState) {
    let preferences = state.storage.notifications();
    let packs = Arc::clone(&state.sound_packs);
    let chosen = preferences.sound_pack.clone();
    let _ = tauri::async_runtime::spawn_blocking(move || packs.choose(chosen.as_deref())).await;
    if let Some(active) = state.voice.lock().await.as_ref() {
        active
            .session
            .set_sounds(&preferences, state.sound_packs.current());
    }
}

#[tauri::command]
pub(crate) async fn sound_packs(state: State<'_, AppState>) -> Result<Vec<Installed>, ApiError> {
    let packs = Arc::clone(&state.sound_packs);
    tauri::async_runtime::spawn_blocking(move || packs.list())
        .await
        .map_err(|error| ApiError::new("sound_pack", error.to_string()))
}

/// Ask for a file and install it. `None` when nothing was chosen.
#[tauri::command]
pub(crate) async fn install_sound_pack(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<Option<Installed>, ApiError> {
    if window.label() != "main" {
        return Err(refused("It can’t be read."));
    }
    let picked = crate::file_dialog::FileDialog {
        title: "Install a sound pack",
        filter: "Sound packs",
        extensions: &["sideband-sounds", "ts3_soundpack", "zip"],
        save_as: None,
    }
    .pick(&window)
    .await
    .map_err(|()| refused("The file window didn’t open."))?;
    let Some(path) = picked else {
        return Ok(None);
    };
    let packs = Arc::clone(&state.sound_packs);
    let installed = tauri::async_runtime::spawn_blocking(move || packs.install(read(&path)?))
        .await
        .map_err(|_| refused("It can’t be read."))??;
    let _operation = state.operations.lock().await;
    refresh(&state).await;
    Ok(Some(installed))
}

/// Removing the pack in use goes back to Wood at once.
#[tauri::command]
pub(crate) async fn remove_sound_pack(
    state: State<'_, AppState>,
    pack: String,
) -> Result<(), ApiError> {
    let _operation = state.operations.lock().await;
    let packs = Arc::clone(&state.sound_packs);
    state
        .storage
        .write(move |storage| {
            let mut preferences = storage.notifications();
            if preferences.sound_pack.as_deref() == Some(&pack) {
                preferences.sound_pack = None;
                storage.save_notifications(preferences)?;
            }
            Ok(packs.remove(&pack))
        })
        .await
        .map_err(crate::commands::api_error)??;
    refresh(&state).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(name: &str, cues: &[(Cue, u8)]) -> PackFile {
        PackFile {
            name: name.into(),
            author: "Mina".into(),
            sounds: cues
                .iter()
                .map(|(cue, byte)| (*cue, Clip::from_pcm(&[*byte; 1920])))
                .collect(),
        }
    }

    #[test]
    fn a_pack_plays_after_a_restart_until_it_is_removed() {
        let dir = tempfile::tempdir().unwrap();
        let open = |chosen| SoundPacks::open(dir.path().join("sound-packs"), chosen);
        let packs = open(None);
        assert_eq!(packs.list(), []);
        let radio = packs
            .install(pack("Radio", &[(Cue::Join, 1), (Cue::Banned, 2)]))
            .unwrap();
        let lobby = packs.install(pack("Lobby", &[(Cue::Leave, 3)])).unwrap();
        assert_eq!(packs.list(), [lobby, radio.clone()]);
        assert_eq!(
            packs.current().clip(Cue::Join).pcm(),
            Cue::Join.clip().pcm()
        );

        let again = open(Some(&radio.id)).current();
        assert_eq!(again.clip(Cue::Join).pcm(), [1; 1920]);
        assert_eq!(again.clip(Cue::Banned).pcm(), [2; 1920]);
        assert_eq!(again.clip(Cue::Leave).pcm(), Cue::Leave.clip().pcm());

        // A new version takes the place of the old one.
        let newer = packs.install(pack("Radio", &[(Cue::Join, 4)])).unwrap();
        assert_eq!(newer.id, radio.id);
        assert_eq!(packs.list().len(), 2);
        packs.remove(&radio.id).unwrap();
        packs.remove(&radio.id).unwrap();
        assert_eq!(open(Some(&radio.id)).current().iter().count(), 0);
    }

    #[test]
    fn a_draft_survives_until_it_is_installed_or_discarded() {
        let dir = tempfile::tempdir().unwrap();
        let packs = SoundPacks::open(dir.path().join("sound-packs"), None);
        let clip = |byte: u8| Clip::from_pcm(&[byte; 1920]);
        assert!(!packs.draft(None).unwrap().view().started);
        assert!(packs.install_draft(None).is_err());
        packs
            .change_draft(None, |draft| {
                draft.rename("Radio", "Mina");
                draft.set(Cue::Join, "bell.mp3", clip(1));
            })
            .unwrap();
        let again = SoundPacks::open(dir.path().join("sound-packs"), None);
        let view = again.draft(None).unwrap().view();
        assert!(view.started && view.sounds[&Cue::Join].file == "bell.mp3");
        assert_eq!(packs.list(), []);

        let made = packs.install_draft(None).unwrap();
        packs.finish_draft(None, &made);
        assert!(made.mine && !packs.draft(None).unwrap().view().started);

        // Changes under a new name take the place of the old pack.
        let id = Some(made.id());
        let edit = |name: &'static str| {
            packs
                .change_draft(id, move |draft| {
                    draft.rename(name, "Mina");
                    draft.set(Cue::Leave, "door.wav", clip(2));
                })
                .unwrap();
        };
        edit("Night Radio");
        packs.discard_draft(id).unwrap();
        assert_eq!(packs.draft(id).unwrap().view().name, "Radio");
        edit("Night Radio");
        let renamed = packs.install_draft(id).unwrap();
        packs.finish_draft(id, &renamed);
        assert_eq!(packs.list().len(), 1);
        assert_eq!(packs.list()[0].id, renamed.id);
        assert_eq!(renamed.sounds, [Cue::Join, Cue::Leave]);

        // Another pack with this name isn't replaced, and only own packs open.
        packs
            .change_draft(None, |draft| {
                draft.rename("Night Radio", "Mina");
                draft.set(Cue::Join, "bell.mp3", clip(1));
            })
            .unwrap();
        assert!(packs.install_draft(None).is_err());
        let theirs = packs.install(pack("Lobby", &[(Cue::Join, 1)])).unwrap();
        assert!(packs.draft(Some(theirs.id())).is_err());
        assert!(packs.draft(Some("../sessions")).is_err());
    }

    #[test]
    fn damaged_packs_play_wood_and_names_never_become_paths() {
        let dir = tempfile::tempdir().unwrap();
        let packs = SoundPacks::open(dir.path().join("sound-packs"), None);
        let id = packs.install(pack("Radio", &[(Cue::Join, 1)])).unwrap().id;
        let path = packs.path(&id).unwrap();
        let bytes = fs::read(&path).unwrap();
        fs::write(&path, &bytes[..bytes.len() - 1]).unwrap();
        packs.choose(Some(&id));
        assert_eq!(packs.current().iter().count(), 0);
        fs::write(&path, "junk").unwrap();
        assert_eq!(packs.list(), []);
        assert!(packs.load(&id).is_none());
        for id in ["../sessions", "", "/etc/passwd", &"A".repeat(32)] {
            assert!(packs.path(id).is_none() && packs.remove(id).is_err());
        }
    }

    #[test]
    fn there_is_a_limit_but_updates_still_install() {
        let dir = tempfile::tempdir().unwrap();
        let packs = SoundPacks::open(dir.path().into(), None);
        for number in 0..MAX_PACKS {
            let name = format!("Pack {number}");
            packs.install(pack(&name, &[(Cue::Join, 1)])).unwrap();
        }
        assert!(packs.install(pack("More", &[(Cue::Join, 1)])).is_err());
        packs.install(pack("Pack 3", &[(Cue::Join, 2)])).unwrap();
    }
}
