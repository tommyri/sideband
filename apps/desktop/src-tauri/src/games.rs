//! Finds the game being played: a program with a window that the user added,
//! that is in the folder of a game from a [store](stores), or that is
//! Minecraft: Java Edition. Only the game's name is ever sent. Other programs
//! are named to the user alone, to pick one from.
#![cfg_attr(
    not(windows),
    allow(dead_code, reason = "only Windows looks for games so far")
)]

use serde::{Deserialize, Serialize};
use ss_client_core::activity::{Added, tidy};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    time::{Duration, Instant},
};

mod stores;
#[cfg(windows)]
mod windows;

pub(crate) const SUPPORTED: bool = cfg!(windows);

/// How long a list of installed games is good for.
const FRESH: Duration = Duration::from_secs(120);

const MINECRAFT: &str = "Minecraft";

#[derive(Clone, Debug, PartialEq, Eq)]
struct Game {
    name: String,
    folder: String,
}

/// A game that is open.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Found {
    pub name: String,
    /// When it started, Unix milliseconds.
    pub since: i64,
}

/// A program for the user to pick as a game.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Open {
    program: String,
    name: String,
    file: String,
}

struct Program {
    path: String,
    /// Unix milliseconds.
    started: i64,
}

/// The programs that have a window.
#[derive(Default)]
struct Windows {
    programs: Vec<Program>,
    /// The path of the one in front.
    front: Option<String>,
}

/// What the user said about games.
pub(crate) struct Choices {
    pub added: Vec<Added>,
    pub hidden: BTreeSet<String>,
}

/// The games installed on this computer.
#[derive(Default)]
pub(crate) struct Library {
    games: Vec<Game>,
    read: Option<Instant>,
}

impl Library {
    /// The game being played, except for hidden ones. `last` was played
    /// before.
    pub fn playing(&mut self, choices: &Choices, last: Option<&str>) -> Option<Found> {
        if self.read.is_none_or(|read| read.elapsed() > FRESH) {
            self.games = installed();
            self.read = Some(Instant::now());
        }
        playing(&self.games, &programs(), choices, last)
    }
}

/// The open programs that could be a game, by name.
pub(crate) fn open() -> Vec<Open> {
    let own = std::env::current_exe().unwrap_or_default();
    let system = std::env::var("SystemRoot").unwrap_or_default();
    candidates(programs(), &own.to_string_lossy(), &system, describe)
}

#[cfg(windows)]
use self::windows::{describe, installed, programs};

#[cfg(not(windows))]
fn describe(_: &str) -> Option<String> {
    None
}

#[cfg(not(windows))]
fn programs() -> Windows {
    Windows::default()
}

#[cfg(not(windows))]
fn installed() -> Vec<Game> {
    Vec::new()
}

/// Leaves out `own` and what belongs to the `system`.
fn candidates(
    windows: Windows,
    own: &str,
    system: &str,
    describe: impl Fn(&str) -> Option<String>,
) -> Vec<Open> {
    let mut open: Vec<_> = windows
        .programs
        .into_iter()
        .map(|program| program.path)
        .filter(|path| comparable(path) != comparable(own) && !is_in(&comparable(path), system))
        .map(|path| (comparable(&path), path))
        .collect::<BTreeMap<_, _>>()
        .into_values()
        .map(|program| {
            let file = program.rsplit(['\\', '/']).next().unwrap_or_default();
            let short = file.rsplit_once('.').map_or(file, |(name, _)| name);
            let name = describe(&program).map(|name| tidy(&name));
            Open {
                name: name
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| short.to_owned()),
                file: file.to_owned(),
                program,
            }
        })
        .collect();
    open.sort_by_cached_key(|open| open.name.to_lowercase());
    open
}

/// Whether `program`, which is `comparable`, is somewhere in `folder`.
fn is_in(program: &str, folder: &str) -> bool {
    let folder = comparable(folder);
    !folder.is_empty()
        && program
            .strip_prefix(&folder)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// With several games open, the one in front counts. While another program is
/// in front, the last one stays for as long as it is open.
fn playing(
    games: &[Game],
    windows: &Windows,
    choices: &Choices,
    last: Option<&str>,
) -> Option<Found> {
    let name = |path: &str| {
        let program = comparable(path);
        // The user's own names go first. Of two folders, the inner one counts.
        let added = choices
            .added
            .iter()
            .find(|added| comparable(&added.program) == program)
            .map(|added| added.name.as_str());
        added
            .or_else(|| {
                games
                    .iter()
                    .filter(|game| is_in(&program, &game.folder))
                    .max_by_key(|game| game.folder.len())
                    .map(|game| game.name.as_str())
            })
            .or_else(|| is_minecraft(&program).then_some(MINECRAFT))
            .filter(|name| !choices.hidden.contains(*name))
    };
    // A game can be several programs. It started with the first.
    let mut open = BTreeMap::<&str, i64>::new();
    for program in &windows.programs {
        if let Some(name) = name(&program.path) {
            let since = open.entry(name).or_insert(program.started);
            *since = program.started.min(*since);
        }
    }
    let front = windows.front.as_deref().and_then(name);
    [front, last]
        .into_iter()
        .flatten()
        .find_map(|name| open.get_key_value(name))
        .or_else(|| open.first_key_value())
        .map(|(name, since)| Found {
            name: (*name).to_owned(),
            since: *since,
        })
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
pub(crate) fn comparable(path: &str) -> String {
    path.replace('\\', "/").trim_end_matches('/').to_lowercase()
}

fn game(name: &str, folder: &Path) -> Option<Game> {
    let name = tidy(name);
    let folder = comparable(folder.to_str()?);
    // A folder this short would claim every program on the drive.
    (!name.is_empty() && folder.matches('/').count() > 0).then_some(Game { name, folder })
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

    /// Each program started a millisecond after the one before it.
    fn open(programs: &[&str], front: Option<&str>) -> Windows {
        Windows {
            programs: (1..)
                .zip(programs)
                .map(|(started, &path)| Program {
                    path: path.to_owned(),
                    started,
                })
                .collect(),
            front: front.map(str::to_owned),
        }
    }

    /// The name of the game being played.
    fn name(
        windows: &Windows,
        added: &[(&str, &str)],
        hidden: &[&str],
        last: Option<&str>,
    ) -> Option<String> {
        let choices = Choices {
            added: added
                .iter()
                .map(|&(name, program)| Added {
                    name: name.into(),
                    program: program.into(),
                })
                .collect(),
            hidden: hidden.iter().map(|&name| name.to_owned()).collect(),
        };
        playing(&library(), windows, &choices, last).map(|found| found.name)
    }

    const HADES: &str = r"d:\steamlibrary\SteamApps\common\hades ii\Ship\Hades2.exe";
    const CELESTE: &str = r"C:\Games\Celeste\Celeste.exe";
    const OTHER: &str = r"C:\Games\Celeste Mods\Editor.exe";

    #[test]
    fn only_programs_in_a_games_folder_are_named() {
        let name = |windows| name(&windows, &[], &[], None);
        assert_eq!(name(open(&[HADES], None)).as_deref(), Some("Hades II"));
        assert_eq!(name(open(&[OTHER], Some(OTHER))), None);
        assert_eq!(name(open(&[], None)), None);
    }

    #[test]
    fn minecraft_is_known_by_the_java_of_its_launcher() {
        for program in [
            r"C:\Program Files (x86)\Minecraft Launcher\runtime\java-runtime-delta\windows-x64\java-runtime-delta\bin\javaw.exe",
            r"C:\Users\Mina\AppData\Local\Packages\Microsoft.4297127D64EC6_8wekyb3d8bbwe\LocalCache\Local\runtime\jre-legacy\windows-x64\jre-legacy\bin\javaw.exe",
        ] {
            let windows = open(&[program], None);
            assert_eq!(name(&windows, &[], &[], None).as_deref(), Some(MINECRAFT));
            assert_eq!(name(&windows, &[], &[MINECRAFT], None), None);
            // A modded one can have a name of its own.
            let modded = name(&windows, &[("Skyblock", program)], &[], None);
            assert_eq!(modded.as_deref(), Some("Skyblock"));
        }
        for other in [
            r"C:\Program Files (x86)\Minecraft Launcher\MinecraftLauncher.exe",
            r"C:\Program Files\Java\jdk-25\bin\javaw.exe",
            r"C:\Tools\runtime\bin\javaw.exe",
        ] {
            let windows = open(&[other], None);
            assert_eq!(name(&windows, &[], &[], None), None, "{other}");
        }
    }

    #[test]
    fn the_game_in_front_counts_and_stays_until_it_closes() {
        let name = |windows, last| name(&windows, &[], &[], last);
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
        let name = |programs: &[&str]| {
            let windows = open(programs, Some(HADES));
            name(&windows, &[], &["Hades II"], Some("Hades II"))
        };
        assert_eq!(name(&[HADES]), None);
        assert_eq!(name(&[HADES, CELESTE]).as_deref(), Some("Celeste"));
    }

    #[test]
    fn a_program_the_user_added_has_the_users_name() {
        let windows = open(&[OTHER], Some(OTHER));
        // Windows ignores case.
        let added = [("Celeste, modded", r"c:\games\celeste mods\editor.EXE")];
        let found = name(&windows, &added, &[], None);
        assert_eq!(found.as_deref(), Some("Celeste, modded"));
        assert_eq!(name(&windows, &added, &["Celeste, modded"], None), None);
        let own = [("My Hades", HADES)];
        let found = name(&open(&[HADES], None), &own, &[], None);
        assert_eq!(found.as_deref(), Some("My Hades"));
    }

    #[test]
    fn a_game_started_with_its_first_program() {
        let second = HADES.replace("Hades2", "Overlay");
        let windows = open(&[OTHER, HADES, &second], Some(&second));
        let choices = Choices {
            added: Vec::new(),
            hidden: BTreeSet::new(),
        };
        let found = playing(&library(), &windows, &choices, None).unwrap();
        assert_eq!((found.name.as_str(), found.since), ("Hades II", 2));
    }

    #[test]
    fn a_game_inside_another_folder_has_its_own_name() {
        let games = [
            game("World of Warcraft", Path::new(r"C:\Games\WoW")),
            game("Classic", Path::new(r"C:\Games\WoW\_classic_")),
        ]
        .map(Option::unwrap);
        let windows = open(&[r"C:\Games\WoW\_classic_\Wow.exe"], None);
        let choices = Choices {
            added: Vec::new(),
            hidden: BTreeSet::new(),
        };
        let found = playing(&games, &windows, &choices, None).unwrap();
        assert_eq!(found.name, "Classic");
    }

    #[test]
    fn the_user_picks_from_programs_that_are_not_ours_or_the_systems() {
        const OWN: &str = r"C:\Sideband\sideband-desktop.exe";
        let windows = open(
            &[
                r"C:\Windows\explorer.exe",
                OWN,
                HADES,
                OTHER,
                r"D:\Zed\zed.exe",
                &OTHER.to_lowercase(),
            ],
            None,
        );
        let found = candidates(windows, OWN, r"C:\WINDOWS", |program| {
            Some(if program == HADES { "a game" } else { " " }.to_owned())
        });
        let names: Vec<_> = found.iter().map(|open| open.name.as_str()).collect();
        assert_eq!(names, ["a game", "editor", "zed"]);
        assert_eq!(found[0].file, "Hades2.exe");
        assert_eq!(found[0].program, HADES);
    }
}
