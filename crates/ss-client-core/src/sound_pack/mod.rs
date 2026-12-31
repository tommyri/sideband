//! Sound packs: other sounds than Wood, from a file that the user chose.
//! `docs/sound-packs.md` describes the file for people who make one.
//!
//! A pack is a zip file with WAV sounds. Sideband's own kind names each sound
//! after its event. TeamSpeak 3 packs list theirs in `settings.ini`. Nothing
//! in a pack runs, and nothing is written where the file says.

mod audio_file;
mod teamspeak;
mod wav;

pub use audio_file::{AudioFile, LONGEST_FILE, PEAKS_PER_SECOND, Unreadable};

use std::{
    collections::BTreeMap,
    io::{Cursor, Read, Write},
    sync::Arc,
    time::Duration,
};

use serde::{Deserialize, Serialize};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::voice::{Clip, Cue};

/// Largest file, in bytes.
pub const MAX_FILE: usize = 50 * 1024 * 1024;
/// Largest sound in it, unpacked. Five seconds of stereo at 192 kHz fit.
const MAX_SOUND: u64 = 12 * 1024 * 1024;
const MAX_TEXT: u64 = 256 * 1024;
const MAX_ENTRIES: usize = 2000;
/// Longest name and author, in characters.
const MAX_NAME: usize = 50;

/// The sounds of one pack. Clones share them. The default has none, so every
/// event plays Wood.
#[derive(Clone, Debug, Default)]
pub struct SoundPack(Arc<BTreeMap<Cue, Clip>>);

impl SoundPack {
    /// The sound for `cue`, or the Wood one when the pack has none.
    pub fn clip(&self, cue: Cue) -> Clip {
        self.0.get(&cue).cloned().unwrap_or_else(|| cue.clip())
    }

    /// The pack's own sounds.
    pub fn iter(&self) -> impl Iterator<Item = (Cue, &Clip)> {
        self.0.iter().map(|(cue, clip)| (*cue, clip))
    }
}

impl FromIterator<(Cue, Clip)> for SoundPack {
    fn from_iter<I: IntoIterator<Item = (Cue, Clip)>>(clips: I) -> Self {
        Self(Arc::new(clips.into_iter().collect()))
    }
}

/// A pack read from its file.
#[derive(Debug)]
pub struct PackFile {
    /// What its author calls it.
    pub name: String,
    /// Who made it, as they say. Can be empty.
    pub author: String,
    /// At least one sound.
    pub sounds: SoundPack,
}

/// Why a file can't be used as a pack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Problem {
    /// Larger than [`MAX_FILE`].
    #[error("It’s larger than 50 MB.")]
    TooLarge,
    /// Neither kind of pack.
    #[error("It isn’t a Sideband or TeamSpeak 3 sound pack.")]
    NotAPack,
    /// `pack.json` isn't valid, or names no pack.
    #[error("Its pack.json has a mistake. It needs at least a name.")]
    BadAbout,
    /// A pack, but no sound fits an event here and can be read.
    #[error("It has no sounds that Sideband can play.")]
    NoSounds,
}

#[derive(Serialize, Deserialize)]
struct About {
    name: String,
    #[serde(default)]
    author: String,
}

/// A TeamSpeak sound that is heard for less than this only takes the place of
/// one that its author didn't make.
const SHORTEST: Duration = Duration::from_millis(30);

/// Reads a pack. A sound that is missing or can't be read is left out.
/// Decodes audio, so call it off the async threads.
pub fn read(file: &[u8]) -> Result<PackFile, Problem> {
    if file.len() > MAX_FILE {
        return Err(Problem::TooLarge);
    }
    let mut files = Files::open(file)?;
    let made_here = files.find("pack.json");
    let teamspeak = made_here.is_none();
    let (folder, about, sources) = if let Some(path) = made_here {
        let text = files.read(&path, MAX_TEXT).ok_or(Problem::NotAPack)?;
        // Some Windows editors put this mark first.
        let text = text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&text);
        let about = serde_json::from_slice(text).map_err(|_| Problem::BadAbout)?;
        let sources = Cue::ALL.map(|cue| (cue, vec![format!("{}.wav", file_name(cue))]));
        (parent(&path), about, sources.to_vec())
    } else {
        let path = files.find("settings.ini").ok_or(Problem::NotAPack)?;
        let text = files.read(&path, MAX_TEXT).ok_or(Problem::NotAPack)?;
        let (about, sources) =
            teamspeak::read(&String::from_utf8_lossy(&text)).ok_or(Problem::NotAPack)?;
        (parent(&path), about, sources)
    };
    let name = label(&about.name);
    if name.is_empty() {
        return Err(Problem::BadAbout);
    }
    let sounds = sources
        .into_iter()
        .filter_map(|(cue, sources)| {
            let clip = sources.iter().find_map(|source| {
                let path = resolve(&folder, source)?;
                let clip = wav::read(&files.read(&path, MAX_SOUND)?)?;
                // Those fill events with a silent file or a click.
                (!teamspeak || wav::audible(&clip) >= SHORTEST).then_some(clip)
            })?;
            Some((cue, clip))
        })
        .collect::<SoundPack>();
    if sounds.0.is_empty() {
        return Err(Problem::NoSounds);
    }
    Ok(PackFile {
        name,
        author: label(&about.author),
        sounds,
    })
}

/// The file of a Sideband pack, for others to install.
pub fn write(pack: &PackFile) -> std::io::Result<Vec<u8>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let about = About {
        name: pack.name.clone(),
        author: pack.author.clone(),
    };
    zip.start_file("pack.json", SimpleFileOptions::default())?;
    zip.write_all(&serde_json::to_vec_pretty(&about)?)?;
    for (cue, clip) in pack.sounds.iter() {
        zip.start_file(
            format!("{}.wav", file_name(cue)),
            SimpleFileOptions::default(),
        )?;
        zip.write_all(&wav::write(clip))?;
    }
    Ok(zip.finish()?.into_inner())
}

/// The name of an event's sound in a Sideband pack, without `.wav`.
const fn file_name(cue: Cue) -> &'static str {
    match cue {
        Cue::DirectMessage => "direct-message",
        Cue::Mention => "mention",
        Cue::ChannelMessage => "channel-message",
        Cue::Join => "join",
        Cue::Leave => "leave",
        Cue::Mute => "mute",
        Cue::Unmute => "unmute",
        Cue::Deafen => "deafen",
        Cue::Moved => "moved",
        Cue::Lost => "lost",
        Cue::Restored => "restored",
        Cue::Kicked => "kicked",
        Cue::Banned => "banned",
    }
}

/// A name as it is shown: one line, without invisible characters.
pub fn label(text: &str) -> String {
    // Direction marks and other invisible characters could disguise a name.
    let hidden = |c: char| {
        c.is_control()
            || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
    };
    let shown: String = text.chars().filter(|c| !hidden(*c)).collect();
    shown
        .trim()
        .chars()
        .take(MAX_NAME)
        .collect::<String>()
        .trim_end()
        .to_owned()
}

/// The files of a zip, by lower-case path with forward slashes. Both kinds of
/// pack come from people on Windows, where neither makes a difference.
struct Files<'a> {
    archive: ZipArchive<Cursor<&'a [u8]>>,
    paths: BTreeMap<String, usize>,
}

impl<'a> Files<'a> {
    fn open(file: &'a [u8]) -> Result<Self, Problem> {
        let archive = ZipArchive::new(Cursor::new(file)).map_err(|_| Problem::NotAPack)?;
        if archive.len() > MAX_ENTRIES {
            return Err(Problem::NotAPack);
        }
        let paths = (0..archive.len())
            .filter_map(|index| Some((plain(&archive.name_for_index(index)?.ok()?), index)))
            // What macOS adds to a zip beside each file.
            .filter(|(path, _)| !path.starts_with("__macosx/"))
            .collect();
        Ok(Self { archive, paths })
    }

    /// The file with this name that is the least deep.
    fn find(&self, name: &str) -> Option<String> {
        self.paths
            .keys()
            .filter(|path| path.rsplit('/').next() == Some(name))
            .min_by_key(|path| path.matches('/').count())
            .cloned()
    }

    fn read(&mut self, path: &str, limit: u64) -> Option<Vec<u8>> {
        let file = self.archive.by_index(*self.paths.get(path)?).ok()?;
        let mut bytes = Vec::new();
        // The size in the zip can be wrong.
        file.take(limit + 1).read_to_end(&mut bytes).ok()?;
        (bytes.len() as u64 <= limit).then_some(bytes)
    }
}

fn plain(path: &str) -> String {
    path.replace('\\', "/").to_lowercase()
}

fn parent(path: &str) -> String {
    path.rsplit_once('/')
        .map_or("", |(folder, _)| folder)
        .into()
}

/// `source` seen from `folder`. `None` when it leads out of the zip.
fn resolve(folder: &str, source: &str) -> Option<String> {
    let source = plain(source);
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for part in source.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

#[cfg(test)]
mod tests;
