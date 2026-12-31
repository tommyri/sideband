//! Finds the game being played: a program with a window, in the folder of a
//! game that Steam or Epic installed, or Minecraft: Java Edition. Only the
//! game's name leaves this module. Other programs are never named.
#![cfg_attr(
    not(windows),
    allow(dead_code, reason = "only Windows looks for games so far")
)]

use ss_client_core::activity::tidy;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[cfg(windows)]
mod windows;

pub(crate) const SUPPORTED: bool = cfg!(windows);

/// How long a list of installed games is good for.
const FRESH: Duration = Duration::from_secs(120);

/// Things that Steam installs beside games: shared files, `SteamVR` and
/// Wallpaper Engine, which run without anyone playing.
const NOT_GAMES: [&str; 3] = ["228980", "250820", "431960"];

const MINECRAFT: &str = "Minecraft";

#[derive(Clone, Debug, PartialEq, Eq)]
struct Game {
    name: String,
    folder: String,
}

/// The programs that have a window.
#[derive(Default)]
struct Windows {
    programs: Vec<String>,
    /// The one in front.
    front: Option<String>,
}

/// The games installed on this computer.
#[derive(Default)]
pub(crate) struct Library {
    games: Vec<Game>,
    read: Option<Instant>,
}

impl Library {
    /// The game being played, except for `hidden` ones. `last` was played
    /// before.
    pub fn playing(&mut self, hidden: &BTreeSet<String>, last: Option<&str>) -> Option<String> {
        if self.read.is_none_or(|read| read.elapsed() > FRESH) {
            self.games = installed();
            self.read = Some(Instant::now());
        }
        playing(&self.games, &programs(), hidden, last)
    }
}

#[cfg(windows)]
fn programs() -> Windows {
    windows::programs()
}

#[cfg(not(windows))]
fn programs() -> Windows {
    Windows::default()
}

#[cfg(windows)]
fn installed() -> Vec<Game> {
    let mut games = windows::steam_folder().map_or_else(Vec::new, |folder| steam_games(&folder));
    if let Some(data) = std::env::var_os("ProgramData") {
        games.extend(epic_games(
            &Path::new(&data).join("Epic/EpicGamesLauncher/Data/Manifests"),
        ));
    }
    games
}

#[cfg(not(windows))]
fn installed() -> Vec<Game> {
    Vec::new()
}

/// With several games open, the one in front counts. While another program is
/// in front, the last one stays for as long as it is open.
fn playing(
    games: &[Game],
    windows: &Windows,
    hidden: &BTreeSet<String>,
    last: Option<&str>,
) -> Option<String> {
    let name = |program: &String| {
        let program = comparable(program);
        games
            .iter()
            .find(|game| {
                program
                    .strip_prefix(&game.folder)
                    .is_some_and(|rest| rest.starts_with('/'))
            })
            .map(|game| game.name.as_str())
            .or_else(|| is_minecraft(&program).then_some(MINECRAFT))
            .filter(|name| !hidden.contains(*name))
    };
    if let Some(front) = windows.front.as_ref().and_then(name) {
        return Some(front.to_owned());
    }
    let open: BTreeSet<_> = windows.programs.iter().filter_map(name).collect();
    last.filter(|last| open.contains(last))
        .or_else(|| open.first().copied())
        .map(str::to_owned)
}

/// Minecraft: Java Edition runs in the Java that its launcher downloads, in a
/// folder such as `runtime/java-runtime-delta/windows-x64`. The launcher and
/// other Java programs are elsewhere. `program` is `comparable`.
fn is_minecraft(program: &str) -> bool {
    program.ends_with("/bin/javaw.exe")
        && ["java-runtime-", "jre-legacy/"]
            .iter()
            .any(|java| program.contains(&format!("/runtime/{java}")))
}

/// Windows ignores case and takes both slashes.
fn comparable(path: &str) -> String {
    path.replace('\\', "/").trim_end_matches('/').to_lowercase()
}

fn game(name: &str, folder: &Path) -> Option<Game> {
    let name = tidy(name);
    let folder = comparable(folder.to_str()?);
    // A folder this short would claim every program on the drive.
    (!name.is_empty() && folder.matches('/').count() > 0).then_some(Game { name, folder })
}

/// Files with `extension` in `folder`.
fn files(folder: &Path, extension: &str) -> Vec<String> {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|found| found == extension))
        .filter_map(|path| std::fs::read_to_string(path).ok())
        .collect()
}

fn steam_games(steam: &Path) -> Vec<Game> {
    let list = std::fs::read_to_string(steam.join("steamapps/libraryfolders.vdf"));
    let mut libraries: BTreeSet<PathBuf> = values(&list.unwrap_or_default(), "path")
        .map(PathBuf::from)
        .collect();
    libraries.insert(steam.to_owned());
    libraries
        .iter()
        .map(|library| library.join("steamapps"))
        .flat_map(|apps| {
            files(&apps, "acf")
                .into_iter()
                .filter_map(move |manifest| steam_game(&apps, &manifest))
        })
        .collect()
}

fn steam_game(apps: &Path, manifest: &str) -> Option<Game> {
    let id = values(manifest, "appid").next()?;
    let folder = values(manifest, "installdir").next()?;
    if NOT_GAMES.contains(&id.as_str()) || folder.is_empty() {
        return None;
    }
    game(
        &values(manifest, "name").next()?,
        &apps.join("common").join(folder),
    )
}

/// The values of `key` in Valve's text format: `"key"  "value"` on a line.
fn values<'a>(text: &'a str, key: &'a str) -> impl Iterator<Item = String> + 'a {
    text.lines().filter_map(move |line| {
        let rest = line
            .trim()
            .strip_prefix('"')?
            .strip_prefix(key)?
            .strip_prefix('"')?;
        let value = rest.trim().strip_prefix('"')?.strip_suffix('"')?;
        Some(value.replace("\\\\", "\\").replace("\\\"", "\""))
    })
}

fn epic_games(manifests: &Path) -> Vec<Game> {
    files(manifests, "item")
        .iter()
        .filter_map(|manifest| epic_game(manifest))
        .collect()
}

fn epic_game(manifest: &str) -> Option<Game> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Item {
        display_name: String,
        install_location: String,
        #[serde(default)]
        app_categories: Vec<String>,
    }
    let item: Item = serde_json::from_str(manifest).ok()?;
    // Engines, plug-ins and other applications are in the same folder.
    item.app_categories
        .iter()
        .any(|category| category == "games")
        .then(|| game(&item.display_name, Path::new(&item.install_location)))?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library() -> Vec<Game> {
        [
            ("Hades II", r"D:\SteamLibrary\steamapps\common\Hades II"),
            ("Celeste", r"C:\Games\Celeste"),
        ]
        .map(|(name, folder)| game(name, Path::new(folder)).unwrap())
        .into()
    }

    fn open(programs: &[&str], front: Option<&str>) -> Windows {
        Windows {
            programs: programs.iter().map(|&p| p.to_owned()).collect(),
            front: front.map(str::to_owned),
        }
    }

    const HADES: &str = r"d:\steamlibrary\SteamApps\common\hades ii\Ship\Hades2.exe";
    const CELESTE: &str = r"C:\Games\Celeste\Celeste.exe";
    const OTHER: &str = r"C:\Games\Celeste Mods\Editor.exe";

    #[test]
    fn only_programs_in_a_games_folder_are_named() {
        let none = BTreeSet::new();
        let name = |windows| playing(&library(), &windows, &none, None);
        assert_eq!(name(open(&[HADES], None)).as_deref(), Some("Hades II"));
        assert_eq!(name(open(&[OTHER], Some(OTHER))), None);
        assert_eq!(name(open(&[], None)), None);
    }

    #[test]
    fn minecraft_is_known_by_the_java_of_its_launcher() {
        let hidden = BTreeSet::from([MINECRAFT.to_owned()]);
        let name = |program: &str, hidden: &BTreeSet<String>| {
            playing(&library(), &open(&[program], None), hidden, None)
        };
        for program in [
            r"C:\Program Files (x86)\Minecraft Launcher\runtime\java-runtime-delta\windows-x64\java-runtime-delta\bin\javaw.exe",
            r"C:\Users\Mina\AppData\Local\Packages\Microsoft.4297127D64EC6_8wekyb3d8bbwe\LocalCache\Local\runtime\jre-legacy\windows-x64\jre-legacy\bin\javaw.exe",
        ] {
            assert_eq!(name(program, &BTreeSet::new()).as_deref(), Some(MINECRAFT));
            assert_eq!(name(program, &hidden), None);
        }
        for other in [
            r"C:\Program Files (x86)\Minecraft Launcher\MinecraftLauncher.exe",
            r"C:\Program Files\Java\jdk-25\bin\javaw.exe",
            r"C:\Tools\runtime\bin\javaw.exe",
        ] {
            assert_eq!(name(other, &BTreeSet::new()), None, "{other}");
        }
    }

    #[test]
    fn the_game_in_front_counts_and_stays_until_it_closes() {
        let none = BTreeSet::new();
        let name = |windows, last| playing(&library(), &windows, &none, last);
        let both = [HADES, CELESTE, OTHER];
        let front = name(open(&both, Some(HADES)), Some("Celeste"));
        assert_eq!(front.as_deref(), Some("Hades II"));
        let chatting = name(open(&both, Some(OTHER)), Some("Hades II"));
        assert_eq!(chatting.as_deref(), Some("Hades II"));
        let closed = name(open(&[CELESTE], Some(OTHER)), Some("Hades II"));
        assert_eq!(closed.as_deref(), Some("Celeste"));
    }

    #[test]
    fn a_hidden_game_lets_another_one_show() {
        let hidden = BTreeSet::from(["Hades II".to_owned()]);
        let name = |programs: &[&str]| {
            let windows = open(programs, Some(HADES));
            playing(&library(), &windows, &hidden, Some("Hades II"))
        };
        assert_eq!(name(&[HADES]), None);
        assert_eq!(name(&[HADES, CELESTE]).as_deref(), Some("Celeste"));
    }

    #[test]
    fn steam_games_come_from_every_library() {
        let root = tempfile::tempdir().unwrap();
        let [steam, second] = ["steam", "second"].map(|name| root.path().join(name));
        for library in [&steam, &second] {
            std::fs::create_dir_all(library.join("steamapps")).unwrap();
        }
        let escaped = second.to_str().unwrap().replace('\\', "\\\\");
        std::fs::write(
            steam.join("steamapps/libraryfolders.vdf"),
            format!(
                "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{escaped}\"\n\t}}\n}}"
            ),
        )
        .unwrap();
        let manifest = |id: &str, name: &str, folder: &str| {
            format!(
                "\"AppState\"\n{{\n\t\"appid\"\t\t\"{id}\"\n\t\"name\"\t\t\"{name}\"\n\t\"installdir\"\t\t\"{folder}\"\n}}"
            )
        };
        for (library, id, name, folder) in [
            (
                &steam,
                "228980",
                "Steamworks Common Redistributables",
                "Steamworks Shared",
            ),
            (&steam, "504230", "Celeste", "Celeste"),
            (&second, "1145350", "Hades II", "Hades II"),
            (&second, "1", "Broken", ""),
        ] {
            std::fs::write(
                library.join(format!("steamapps/appmanifest_{id}.acf")),
                manifest(id, name, folder),
            )
            .unwrap();
        }
        let mut found = steam_games(&steam);
        found.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(
            found,
            [
                game("Celeste", &steam.join("steamapps/common/Celeste")).unwrap(),
                game("Hades II", &second.join("steamapps/common/Hades II")).unwrap(),
            ]
        );
        assert_eq!(steam_games(&root.path().join("missing")), []);
    }

    #[test]
    fn epic_names_games_and_no_other_applications() {
        let item = |category: &str, folder: &str| {
            serde_json::json!({
                "DisplayName": "Alan Wake 2",
                "InstallLocation": folder,
                "AppCategories": ["public", category, "applications"],
            })
            .to_string()
        };
        let folder = r"D:\Epic\AlanWake2";
        assert_eq!(
            epic_game(&item("games", folder)),
            game("Alan Wake 2", Path::new(folder))
        );
        assert_eq!(epic_game(&item("engines", folder)), None);
        assert_eq!(epic_game(&item("games", r"D:\")), None, "a whole drive");
        assert_eq!(epic_game("{"), None);
    }
}
