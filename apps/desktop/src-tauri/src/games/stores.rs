//! The games that stores installed on this computer, as each store records
//! them: their names and folders.

use super::{Game, game};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

/// Things that Steam installs beside games: shared files, `SteamVR` and
/// Wallpaper Engine, which run without anyone playing.
const NOT_GAMES: [&str; 3] = ["228980", "250820", "431960"];

/// A program in the list of installed ones that Windows keeps.
#[derive(Default)]
pub(super) struct Installed {
    pub key: String,
    pub name: String,
    pub publisher: String,
    pub folder: String,
    pub uninstall: String,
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

pub(super) fn steam(steam: &Path) -> Vec<Game> {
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

pub(super) fn epic(manifests: &Path) -> Vec<Game> {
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

/// Games from GOG are in the list by number. So are their extras, in the same
/// folder, where a file for each says to which game it belongs.
pub(super) fn gog(programs: &[Installed]) -> Vec<Game> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Info {
        root_game_id: String,
    }
    programs
        .iter()
        .filter(|program| program.publisher == "GOG.com")
        .filter_map(|program| {
            let id = program.key.strip_suffix("_is1")?;
            let folder = Path::new(&program.folder);
            let info = std::fs::read(folder.join(format!("goggame-{id}.info"))).ok()?;
            let info: Info = serde_json::from_slice(&info).ok()?;
            (info.root_game_id == id).then(|| game(&program.name, folder))?
        })
        .collect()
}

/// The list says how Battle.net removes each of its games. Battle.net itself
/// is in the list too.
pub(super) fn battle_net(programs: &[Installed]) -> Vec<Game> {
    programs
        .iter()
        .filter(|program| {
            let uninstall = program.uninstall.to_lowercase();
            uninstall.contains("battle.net")
                && uninstall
                    .split_once("--uid=")
                    .is_some_and(|(_, id)| !id.starts_with("battle.net"))
        })
        .filter_map(|program| game(&program.name, Path::new(&program.folder)))
        .collect()
}

/// `folders` has the number and folder of each game. The list has their
/// names. Without one, the folder is named after the game.
pub(super) fn ubisoft(folders: &[(String, String)], programs: &[Installed]) -> Vec<Game> {
    folders
        .iter()
        .filter_map(|(id, folder)| {
            let key = format!("Uplay Install {id}");
            let name = programs
                .iter()
                .find(|program| program.key == key && !program.name.is_empty())
                .map_or_else(|| last(folder), |program| program.name.as_str());
            game(name, Path::new(folder))
        })
        .collect()
}

/// The last part of a path with either slash.
fn last(folder: &str) -> &str {
    let folder = folder.trim_end_matches(['\\', '/']);
    folder.rsplit(['\\', '/']).next().unwrap_or_default()
}

/// Xbox games on a drive. A file at its top says in which folder they are.
pub(super) fn xbox(drive: &Path) -> Vec<Game> {
    let Some(folder) = std::fs::read(drive.join(".GamingRoot"))
        .ok()
        .and_then(|root| gaming_root(&root))
    else {
        return Vec::new();
    };
    std::fs::read_dir(drive.join(folder))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let folder = entry.path();
            let config = std::fs::read_to_string(folder.join("Content/MicrosoftGame.config"));
            let name = display_name(&config.ok()?)
                .or_else(|| entry.file_name().to_str().map(str::to_owned))?;
            game(&name, &folder)
        })
        .collect()
}

/// `RGBX`, a number, then a folder on the same drive in UTF-16.
fn gaming_root(file: &[u8]) -> Option<String> {
    let units: Vec<u16> = file
        .strip_prefix(b"RGBX")?
        .get(4..)?
        .as_chunks()
        .0
        .iter()
        .map(|&unit| u16::from_le_bytes(unit))
        .take_while(|&unit| unit != 0)
        .collect();
    let folder = String::from_utf16(&units).ok()?;
    let folder = folder.trim_matches(['\\', '/']);
    // Nothing outside the drive, and not the whole of it.
    (!folder.is_empty() && !folder.contains(':') && !folder.contains("..")).then(|| folder.into())
}

/// The name in a game's configuration, unless it is only a reference to one.
fn display_name(config: &str) -> Option<String> {
    let (_, rest) = config.split_once("DefaultDisplayName=\"")?;
    let (name, _) = rest.split_once('"')?;
    let name = name
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&quot;", "\"")
        .replace("&amp;", "&");
    (!name.trim().is_empty() && !name.starts_with("ms-resource:")).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let mut found = super::steam(&steam);
        found.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(
            found,
            [
                game("Celeste", &steam.join("steamapps/common/Celeste")).unwrap(),
                game("Hades II", &second.join("steamapps/common/Hades II")).unwrap(),
            ]
        );
        assert_eq!(super::steam(&root.path().join("missing")), []);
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

    fn installed(key: &str, name: &str, folder: &Path) -> Installed {
        Installed {
            key: key.into(),
            name: name.into(),
            folder: folder.to_str().unwrap().into(),
            ..Installed::default()
        }
    }

    #[test]
    fn gog_names_the_game_and_not_its_extras() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("The Witcher 3");
        std::fs::create_dir(&folder).unwrap();
        for id in ["1207664663", "1432649500"] {
            std::fs::write(
                folder.join(format!("goggame-{id}.info")),
                format!(r#"{{"gameId":"{id}","rootGameId":"1207664663"}}"#),
            )
            .unwrap();
        }
        let programs = [
            ("1432649500_is1", "Blood and Wine", "GOG.com"),
            ("1207664663_is1", "The Witcher 3", "GOG.com"),
            ("1_is1", "No information", "GOG.com"),
            ("1207664663_is1", "Someone else", "Other"),
        ]
        .map(|(key, name, publisher)| Installed {
            publisher: publisher.into(),
            ..installed(key, name, &folder)
        });
        assert_eq!(gog(&programs), [game("The Witcher 3", &folder).unwrap()]);
    }

    #[test]
    fn battle_net_names_games_and_not_itself() {
        let folder = Path::new(r"C:\Games\Overwatch");
        let remove =
            r#""C:\ProgramData\Battle.net\Agent\Blizzard Uninstaller.exe" --lang=enUS --uid="#;
        let programs = [
            ("Overwatch", format!("{remove}prometheus --displayname=x")),
            ("Battle.net", format!("{remove}battle.net")),
            ("Other", r"C:\Other\uninstall.exe".to_owned()),
        ]
        .map(|(name, uninstall)| Installed {
            uninstall,
            ..installed(name, name, folder)
        });
        assert_eq!(battle_net(&programs), [game("Overwatch", folder).unwrap()]);
    }

    #[test]
    fn ubisoft_games_have_a_name_or_that_of_their_folder() {
        let folder = |name: &str| format!("C:/Ubisoft/games/{name}/");
        let folders = [
            ("635".to_owned(), folder("Siege")),
            ("4".to_owned(), folder("Rayman")),
        ];
        let programs = [installed("Uplay Install 635", "Rainbow Six", Path::new(""))];
        let found = ubisoft(&folders, &programs);
        let names: Vec<_> = found.iter().map(|game| game.name.as_str()).collect();
        assert_eq!(names, ["Rainbow Six", "Rayman"]);
        assert_eq!(found[1].folder, "c:/ubisoft/games/rayman");
    }

    #[test]
    fn xbox_games_are_where_the_drive_says() {
        let root = |folder: &str| {
            let mut file = b"RGBX\x01\0\0\0".to_vec();
            file.extend(
                format!("{folder}\0")
                    .encode_utf16()
                    .flat_map(u16::to_le_bytes),
            );
            file
        };
        let drive = tempfile::tempdir().unwrap();
        std::fs::write(drive.path().join(".GamingRoot"), root("Games")).unwrap();
        for (folder, name) in [
            ("Forza", "Forza &amp; Friends"),
            ("Halo", "ms-resource:Name"),
        ] {
            let content = drive.path().join("Games").join(folder).join("Content");
            std::fs::create_dir_all(&content).unwrap();
            std::fs::write(
                content.join("MicrosoftGame.config"),
                format!(r#"<Game><ShellVisuals DefaultDisplayName="{name}"/></Game>"#),
            )
            .unwrap();
        }
        std::fs::create_dir(drive.path().join("Games/Not a game")).unwrap();
        let mut names: Vec<_> = xbox(drive.path()).into_iter().map(|g| g.name).collect();
        names.sort();
        assert_eq!(names, ["Forza & Friends", "Halo"]);
        for bad in ["", "..", r"C:\"] {
            assert_eq!(gaming_root(&root(bad)), None);
        }
        assert_eq!(gaming_root(b"RGBX"), None);
    }
}
