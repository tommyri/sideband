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
    fs,
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tauri::State;

const MAX_PACKS: usize = 20;
const EXTENSION: &str = "pack";
/// The first line of the file, in bytes.
const MAX_HEADER: u64 = 16 * 1024;
/// Far more than every sound at its longest.
const MAX_SAVED: u64 = 32 * 1024 * 1024;

/// The first line of an installed pack. Its samples follow.
#[derive(Serialize, Deserialize)]
struct Header {
    name: String,
    author: String,
    /// Each sound and its length in bytes, in the order of the samples.
    sounds: Vec<(Cue, usize)>,
}

/// A pack in the list on the settings page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Installed {
    id: String,
    name: String,
    author: String,
    sounds: Vec<Cue>,
}

impl Installed {
    fn new(id: String, header: Header) -> Self {
        Self {
            id,
            name: header.name,
            author: header.author,
            sounds: header.sounds.into_iter().map(|(cue, _)| cue).collect(),
        }
    }
}

pub(crate) struct SoundPacks {
    folder: PathBuf,
    current: Mutex<SoundPack>,
}

impl SoundPacks {
    pub fn open(folder: PathBuf, chosen: Option<&str>) -> Self {
        let packs = Self {
            folder,
            current: Mutex::default(),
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
        let mut bytes = Vec::new();
        fs::File::open(self.path(id)?)
            .ok()?
            .take(MAX_SAVED)
            .read_to_end(&mut bytes)
            .ok()?;
        let end = bytes.iter().position(|byte| *byte == b'\n')?;
        let header: Header = serde_json::from_slice(&bytes[..end]).ok()?;
        let mut rest = &bytes[end + 1..];
        header
            .sounds
            .into_iter()
            .map(|(cue, length)| {
                let (pcm, after) = rest.split_at_checked(length)?;
                rest = after;
                Some((cue, Clip::from_pcm(pcm)))
            })
            .collect()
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
        let digest = ring::digest::digest(
            &ring::digest::SHA256,
            format!("{}\n{}", pack.name, pack.author).as_bytes(),
        );
        let id = data_encoding::HEXLOWER.encode(&digest.as_ref()[..16]);
        let installed = self.list();
        if installed.len() >= MAX_PACKS && installed.iter().all(|other| other.id != id) {
            return Err(refused(&format!(
                "You have {MAX_PACKS} sound packs. Remove one first."
            )));
        }
        let header = Header {
            name: pack.name,
            author: pack.author,
            sounds: pack
                .sounds
                .iter()
                .map(|(cue, clip)| (cue, clip.pcm().len()))
                .collect(),
        };
        let mut bytes = serde_json::to_vec(&header).map_err(|_| not_saved())?;
        bytes.push(b'\n');
        for (_, clip) in pack.sounds.iter() {
            bytes.extend(clip.pcm());
        }
        fs::create_dir_all(&self.folder).map_err(|_| not_saved())?;
        let path = self.path(&id).ok_or_else(not_saved)?;
        crate::safe_write::replace(&path, &bytes).map_err(|_| not_saved())?;
        Ok(Installed::new(id, header))
    }

    fn remove(&self, id: &str) -> Result<(), ApiError> {
        let failed = || ApiError::new("sound_pack", "Can’t remove this sound pack. Try again.");
        match fs::remove_file(self.path(id).ok_or_else(failed)?) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(failed()),
            _ => Ok(()),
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
async fn refresh(state: &AppState) {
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
