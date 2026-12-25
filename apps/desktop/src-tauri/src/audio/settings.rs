//! `audio.json` holds the audio preferences and the global shortcuts together,
//! so that one edit can change both in the same write.
//!
//! It is read once, at startup. Reads then copy from memory and never wait for
//! the disk; `writer` is held while the file is written.
use super::AudioPreferences;
use crate::{
    diagnostics::{SETTINGS_DAMAGED, SETTINGS_NOT_SET_ASIDE, SETTINGS_UNREADABLE},
    input, safe_write,
    state::lock,
};
use serde::Serialize;
use serde_json::Value;
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use ts_rs::TS;

pub(crate) const PREFERENCES: &str = "preferences";
pub(crate) const SHORTCUTS: &str = "shortcuts";

type Values = serde_json::Map<String, Value>;
/// A saved value by name; `None` removes it.
pub(crate) type Change = (&'static str, Option<Value>);

/// What starts from the defaults in this run because its file was damaged.
/// Settings that merely could not be read are not counted: nothing replaces
/// them, and they apply again once the file can be read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct SettingsReset {
    pub audio: bool,
    pub shortcuts: bool,
}

/// What a save has to respect about the file found at startup.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Original {
    Replaceable,
    /// Damaged and still in place. Set it aside before writing.
    Damaged,
    /// It may hold good settings, so nothing replaces it during this run.
    Unreadable,
}

struct Data {
    values: Values,
    /// From `shortcuts.json`, which versions before the shared file wrote.
    /// Used until the first shortcut edit, including an explicit clear.
    old_shortcuts: Option<Value>,
    original: Original,
}

pub(crate) struct Settings {
    path: PathBuf,
    data: Mutex<Data>,
    writer: Mutex<()>,
    reset: SettingsReset,
}

impl Settings {
    /// Never fails: the app starts with defaults for what cannot be read.
    /// `record` receives fixed text for the diagnostics.
    pub(crate) fn open(folder: &Path, mut record: impl FnMut(&'static str)) -> Self {
        let path = folder.join("audio.json");
        let mut reset = SettingsReset::default();
        let (values, mut original) = load(&path, &mut record, |saved| {
            let Some((name, value)) = saved else {
                reset = SettingsReset {
                    audio: true,
                    shortcuts: true,
                };
                return false;
            };
            match name {
                PREFERENCES => {
                    reset.audio = !is::<AudioPreferences>(value);
                    !reset.audio
                }
                SHORTCUTS => {
                    reset.shortcuts = !is::<input::Preferences>(value);
                    !reset.shortcuts
                }
                _ => true,
            }
        });
        let mut old_shortcuts = None;
        if original != Original::Unreadable && !values.contains_key(SHORTCUTS) {
            let old = folder.join("shortcuts.json");
            let (mut old, state) = load(&old, &mut record, |saved| {
                let keep = saved.is_some_and(|(name, value)| {
                    name != PREFERENCES || is::<input::Preferences>(value)
                });
                reset.shortcuts |= !keep;
                keep
            });
            old_shortcuts = old.remove(PREFERENCES);
            // A save would hide the shortcuts in that file for good.
            if state == Original::Unreadable {
                original = state;
            }
            // Those are not the defaults.
            reset.shortcuts &= old_shortcuts.is_none() && state != Original::Unreadable;
        }
        Self {
            path,
            data: Mutex::new(Data {
                values,
                old_shortcuts,
                original,
            }),
            writer: Mutex::new(()),
            reset,
        }
    }

    pub(crate) fn reset(&self) -> SettingsReset {
        self.reset
    }

    pub(crate) fn preferences(&self) -> Option<Value> {
        lock(&self.data).values.get(PREFERENCES).cloned()
    }

    /// Fails when the saved shortcuts exist but could not be read.
    pub(crate) fn shortcuts(&self) -> io::Result<Option<Value>> {
        let data = lock(&self.data);
        if data.original == Original::Unreadable {
            return Err(unreadable());
        }
        let saved = data.values.get(SHORTCUTS);
        Ok(saved.or(data.old_shortcuts.as_ref()).cloned())
    }

    /// Save `changes` in one write and return the values they replaced. After
    /// an error both the file and later reads keep the old values.
    pub(crate) async fn save(self: &Arc<Self>, changes: Vec<Change>) -> io::Result<Vec<Change>> {
        let settings = Arc::clone(self);
        tauri::async_runtime::spawn_blocking(move || settings.write(changes))
            .await
            .map_err(io::Error::other)?
    }

    fn write(&self, changes: Vec<Change>) -> io::Result<Vec<Change>> {
        let _writer = lock(&self.writer);
        let (mut next, original) = {
            let data = lock(&self.data);
            (data.values.clone(), data.original)
        };
        match original {
            Original::Replaceable => {}
            Original::Damaged => {
                safe_write::set_aside(&self.path)?;
                lock(&self.data).original = Original::Replaceable;
            }
            Original::Unreadable => return Err(unreadable()),
        }
        let previous = changes
            .into_iter()
            .map(|(name, value)| {
                let old = match value {
                    Some(value) => next.insert(name.into(), value),
                    None => next.remove(name),
                };
                (name, old)
            })
            .collect();
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder)?;
        }
        store(&self.path, &next)?;
        lock(&self.data).values = next;
        Ok(previous)
    }
}

fn unreadable() -> io::Error {
    io::Error::other(
        "Your saved audio and shortcut settings could not be read, so they were left unchanged. Restart Sideband to try again.",
    )
}

fn is<T: serde::de::DeserializeOwned>(value: &Value) -> bool {
    serde_json::from_value::<T>(value.clone()).is_ok()
}

fn store(path: &Path, values: &Values) -> io::Result<()> {
    safe_write::replace(path, &serde_json::to_vec_pretty(values)?)
}

/// Read the values in `path`. A file that is not a JSON object, or holds a
/// value that is not `usable`, is damaged: it is set aside and its other
/// values are kept. `usable` receives `None` when the file as a whole is not.
fn load(
    path: &Path,
    record: &mut impl FnMut(&'static str),
    mut usable: impl FnMut(Option<(&str, &Value)>) -> bool,
) -> (Values, Original) {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return (Values::new(), Original::Replaceable);
        }
        Err(_) => {
            record(SETTINGS_UNREADABLE);
            return (Values::new(), Original::Unreadable);
        }
    };
    let parsed = serde_json::from_slice::<Values>(&bytes);
    let mut damaged = parsed.is_err() && !usable(None);
    let mut values = parsed.unwrap_or_default();
    values.retain(|name, value| {
        let keep = usable(Some((name, value)));
        damaged |= !keep;
        keep
    });
    if !damaged {
        return (values, Original::Replaceable);
    }
    record(SETTINGS_DAMAGED);
    if safe_write::set_aside(path).is_err() {
        record(SETTINGS_NOT_SET_ASIDE);
        return (values, Original::Damaged);
    }
    if !values.is_empty() {
        // On failure they stay in memory, and in the file set aside.
        let _ = store(path, &values);
    }
    (values, Original::Replaceable)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// As written by `tauri-plugin-store`, with a value this version ignores.
    const SAVED: &str = r#"{
  "shortcuts": {
    "ptt": { "trigger": { "key": "KeyV" }, "modifiers": {} },
    "mute": null, "deafen": null, "sharing": null,
    "portal": false, "allowEvdev": true
  },
  "later": [1, 2],
  "preferences": { "version": 1, "input": "usb", "mode": "vad", "master": 85, "extra": true }
}"#;

    const NOTHING: [&str; 0] = [];

    struct Folder(tempfile::TempDir);

    impl Folder {
        fn new() -> Self {
            Self(tempfile::tempdir().unwrap())
        }
        fn path(&self, name: &str) -> PathBuf {
            self.0.path().join(name)
        }
        fn put(&self, name: &str, contents: &str) {
            fs::write(self.path(name), contents).unwrap();
        }
        fn text(&self, name: &str) -> String {
            fs::read_to_string(self.path(name)).unwrap()
        }
        fn open(&self) -> (Settings, Vec<&'static str>) {
            let mut log = Vec::new();
            let settings = Settings::open(self.0.path(), |message| log.push(message));
            (settings, log)
        }
    }

    fn master(settings: &Settings) -> Option<Value> {
        Some(settings.preferences()?["master"].clone())
    }

    fn reset(audio: bool, shortcuts: bool) -> SettingsReset {
        SettingsReset { audio, shortcuts }
    }

    fn louder(settings: &Settings) -> io::Result<Vec<Change>> {
        settings.write(vec![(PREFERENCES, Some(json!({ "master": 120 })))])
    }

    #[test]
    fn an_existing_file_loads_and_keeps_every_value_on_the_next_save() {
        let folder = Folder::new();
        folder.put("audio.json", SAVED);
        let (settings, log) = folder.open();
        assert_eq!(master(&settings), Some(json!(85)));
        let shortcuts = settings.shortcuts().unwrap().unwrap();
        assert_eq!(shortcuts["allowEvdev"], true);
        assert_eq!(log, NOTHING);
        assert_eq!(folder.text("audio.json"), SAVED, "loading writes nothing");

        louder(&settings).unwrap();
        let (settings, log) = folder.open();
        assert_eq!(master(&settings), Some(json!(120)));
        assert_eq!(settings.shortcuts().unwrap(), Some(shortcuts));
        let saved: Value = serde_json::from_str(&folder.text("audio.json")).unwrap();
        assert_eq!(saved["later"], json!([1, 2]));
        assert_eq!(log, NOTHING);
    }

    #[test]
    fn shortcuts_from_the_old_file_apply_until_the_first_edit() {
        let folder = Folder::new();
        let old = json!({ "allowEvdev": true });
        folder.put("shortcuts.json", &json!({ "preferences": old }).to_string());
        let (settings, _) = folder.open();
        assert_eq!(settings.shortcuts().unwrap(), Some(old.clone()));
        assert_eq!(settings.preferences(), None);
        let cleared = json!({ "ptt": null });
        let previous = settings
            .write(vec![(SHORTCUTS, Some(cleared.clone()))])
            .unwrap();
        assert_eq!(folder.open().0.shortcuts().unwrap(), Some(cleared));
        // Undoing that edit brings the old file back into use.
        settings.write(previous).unwrap();
        assert_eq!(folder.open().0.shortcuts().unwrap(), Some(old));
    }

    #[test]
    fn a_save_interrupted_before_the_rename_keeps_the_old_settings() {
        let folder = Folder::new();
        folder.put("audio.json", SAVED);
        // A crash runs no destructor, so the partial file stays behind.
        let half = &SAVED.as_bytes()[..SAVED.len() / 2];
        std::mem::forget(safe_write::prepare(&folder.path("audio.json"), half).unwrap());
        let (settings, log) = folder.open();
        assert_eq!(master(&settings), Some(json!(85)));
        assert!(settings.shortcuts().unwrap().is_some());
        assert_eq!(log, NOTHING);
    }

    #[test]
    fn a_failed_save_keeps_the_old_values_in_use() {
        let folder = Folder::new();
        folder.put("audio.json", SAVED);
        let (settings, _) = folder.open();
        // No platform replaces a folder with a file.
        fs::remove_file(folder.path("audio.json")).unwrap();
        fs::create_dir(folder.path("audio.json")).unwrap();
        assert!(louder(&settings).is_err());
        assert_eq!(master(&settings), Some(json!(85)));
        fs::remove_dir(folder.path("audio.json")).unwrap();
        louder(&settings).unwrap();
        assert_eq!(master(&folder.open().0), Some(json!(120)));
    }

    #[test]
    fn a_damaged_file_is_set_aside_and_survives_later_saves() {
        let folder = Folder::new();
        let half = &SAVED[..SAVED.len() / 2];
        // A full disk can also leave an empty file.
        for (contents, aside) in [
            (half, "audio.damaged.json"),
            ("", "audio.damaged-2.json"),
            ("[]", "audio.damaged-3.json"),
        ] {
            folder.put("audio.json", contents);
            let (settings, log) = folder.open();
            assert_eq!(log, [SETTINGS_DAMAGED]);
            assert_eq!(settings.preferences(), None);
            assert_eq!(settings.shortcuts().unwrap(), None);
            assert_eq!(settings.reset(), reset(true, true));
            louder(&settings).unwrap();
            assert_eq!(folder.text(aside), contents);
            let (settings, log) = folder.open();
            assert_eq!(settings.reset(), reset(false, false));
            assert_eq!(master(&settings), Some(json!(120)));
            assert_eq!(log, NOTHING);
        }
        assert_eq!(folder.text("audio.damaged.json"), half);
    }

    #[test]
    fn one_unusable_value_does_not_reset_the_others() {
        let folder = Folder::new();
        let contents = json!({ "preferences": { "master": 85 }, "shortcuts": 5 }).to_string();
        folder.put("audio.json", &contents);
        let (settings, log) = folder.open();
        assert_eq!(log, [SETTINGS_DAMAGED]);
        assert_eq!(settings.shortcuts().unwrap(), None);
        assert_eq!(folder.text("audio.damaged.json"), contents);
        assert_eq!(settings.reset(), reset(false, true));
        // Already on disk, without waiting for a save.
        let (settings, log) = folder.open();
        assert_eq!(master(&settings), Some(json!(85)));
        assert_eq!(log, NOTHING);
    }

    #[test]
    fn only_what_starts_from_the_defaults_counts_as_reset() {
        let good = json!({ "preferences": { "allowEvdev": true } }).to_string();
        let bad = json!({ "preferences": 5 }).to_string();
        let audio = json!({ "preferences": 5, "shortcuts": {} }).to_string();
        let only_audio = json!({ "preferences": { "master": 85 } }).to_string();
        for (file, old, expected) in [
            (SAVED, None, reset(false, false)),
            (SAVED, Some(bad.as_str()), reset(false, false)),
            (&audio, None, reset(true, false)),
            // The shortcuts of an earlier version are in use again.
            ("{", Some(&good), reset(true, false)),
            ("{", Some(&bad), reset(true, true)),
            (&only_audio, Some(&bad), reset(false, true)),
            (&only_audio, Some("{"), reset(false, true)),
        ] {
            let folder = Folder::new();
            folder.put("audio.json", file);
            if let Some(old) = old {
                folder.put("shortcuts.json", old);
            }
            assert_eq!(folder.open().0.reset(), expected, "{file} and {old:?}");
        }
        let folder = Folder::new();
        assert_eq!(folder.open().0.reset(), reset(false, false));
        folder.put("audio.json", "{");
        fs::create_dir(folder.path("shortcuts.json")).unwrap();
        assert_eq!(folder.open().0.reset(), reset(true, false));
    }

    #[test]
    fn an_unreadable_file_is_neither_moved_nor_replaced() {
        for name in ["audio.json", "shortcuts.json"] {
            let folder = Folder::new();
            // Reading a folder fails on every platform, as a denied file does.
            fs::create_dir(folder.path(name)).unwrap();
            let (settings, log) = folder.open();
            assert_eq!(log, [SETTINGS_UNREADABLE]);
            assert_eq!(settings.preferences(), None);
            assert!(settings.shortcuts().is_err());
            assert_eq!(settings.reset(), reset(false, false));
            assert!(louder(&settings).is_err());
            let left: Vec<_> = fs::read_dir(folder.0.path()).unwrap().collect();
            assert_eq!(left.len(), 1);
            assert!(folder.path(name).is_dir());
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_damaged_file_that_cannot_be_moved_is_set_aside_by_the_next_save() {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new();
        folder.put("audio.json", "{");
        let access = |mode| {
            fs::set_permissions(folder.0.path(), fs::Permissions::from_mode(mode)).unwrap();
        };
        access(0o500);
        // Root ignores the folder's access.
        if fs::write(folder.path("probe"), "").is_ok() {
            access(0o700);
            return;
        }
        let (settings, log) = folder.open();
        assert_eq!(log, [SETTINGS_DAMAGED, SETTINGS_NOT_SET_ASIDE]);
        assert!(louder(&settings).is_err());
        assert_eq!(folder.text("audio.json"), "{");
        access(0o700);
        louder(&settings).unwrap();
        assert_eq!(folder.text("audio.damaged.json"), "{");
        assert_eq!(master(&folder.open().0), Some(json!(120)));
    }
}
