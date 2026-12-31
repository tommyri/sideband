//! Which programs have a window, and what stores and Windows record about
//! installed games.
#![allow(unsafe_code, reason = "the system calls have no safe wrappers")]

use super::{Game, Program, stores};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};
use windows::{
    Win32::{
        Foundation::{CloseHandle, FILETIME, HWND, LPARAM},
        Storage::FileSystem::{
            GetDriveTypeW, GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
        },
        System::Threading::{
            GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
            QueryFullProcessImageNameW,
        },
        UI::WindowsAndMessaging::{
            EnumWindows, GetForegroundWindow, GetWindowThreadProcessId, IsWindowVisible,
        },
    },
    core::{BOOL, HSTRING, PWSTR},
};
use windows_registry::{CURRENT_USER, Key, LOCAL_MACHINE};

/// The longest path Windows gives, in UTF-16 units.
const LONGEST: usize = 32_768;

pub(super) fn programs() -> super::Windows {
    let mut open = BTreeSet::<u32>::new();
    // SAFETY: Windows calls `collect` only during this call, on this thread,
    // with the pointer to `open`.
    let _ = unsafe { EnumWindows(Some(collect), LPARAM(&raw mut open as isize)) };
    // SAFETY: takes no arguments. The window may be gone already, which
    // `owner` allows.
    let front = owner(unsafe { GetForegroundWindow() });
    super::Windows {
        programs: open.into_iter().filter_map(program).collect(),
        front: front.and_then(program).map(|program| program.path),
    }
}

unsafe extern "system" fn collect(window: HWND, open: LPARAM) -> BOOL {
    // SAFETY: `programs` passes a pointer to its own set, and nothing else
    // uses the set during the call.
    let open = unsafe { &mut *(open.0 as *mut BTreeSet<u32>) };
    // SAFETY: any window handle is allowed, also one that is gone.
    if unsafe { IsWindowVisible(window) }.as_bool() {
        open.extend(owner(window));
    }
    true.into()
}

fn owner(window: HWND) -> Option<u32> {
    let mut process = 0;
    // SAFETY: any window handle is allowed, and `process` outlives the call.
    unsafe { GetWindowThreadProcessId(window, Some(&raw mut process)) };
    (process != 0).then_some(process)
}

/// A running program, unless Windows keeps it from us.
fn program(process: u32) -> Option<Program> {
    let mut path = vec![0; LONGEST];
    let mut length = u32::try_from(path.len()).ok()?;
    let mut started = FILETIME::default();
    let [mut ended, mut kernel, mut user] = [FILETIME::default(); 3];
    // SAFETY: the handle is closed once, after its last use, `length` is the
    // size of `path`, and the times outlive the call.
    let read = unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let read = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &raw mut length,
        )
        .and_then(|()| {
            GetProcessTimes(
                handle,
                &raw mut started,
                &raw mut ended,
                &raw mut kernel,
                &raw mut user,
            )
        });
        let _ = CloseHandle(handle);
        read
    };
    read.ok()?;
    Some(Program {
        path: String::from_utf16(path.get(..length as usize)?).ok()?,
        started: unix_millis(started)?,
    })
}

/// Windows counts 100 ns since 1601.
fn unix_millis(time: FILETIME) -> Option<i64> {
    let ticks = u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
    Some(i64::try_from(ticks / 10_000).ok()? - 11_644_473_600_000)
}

/// What the makers of a program call it.
pub(super) fn describe(program: &str) -> Option<String> {
    let path = HSTRING::from(program);
    // SAFETY: `path` outlives the call.
    let size = unsafe { GetFileVersionInfoSizeW(&path, None) };
    if size == 0 {
        return None;
    }
    // Aligned for the numbers in it.
    let mut info = vec![0_u32; size.div_ceil(4) as usize];
    // SAFETY: `info` has room for `size` bytes.
    unsafe { GetFileVersionInfoW(&path, None, size, info.as_mut_ptr().cast()) }.ok()?;
    let value = |name: &str| {
        let mut value = std::ptr::null_mut();
        let mut length = 0;
        // SAFETY: `info` is what Windows wrote, and all pointers outlive the
        // call.
        let found = unsafe {
            VerQueryValueW(
                info.as_ptr().cast(),
                &HSTRING::from(name),
                &raw mut value,
                &raw mut length,
            )
        };
        (found.as_bool() && !value.is_null() && length > 0)
            .then_some((value.cast::<u16>().cast_const(), length as usize))
    };
    // The first language it is described in.
    let (language, bytes) = value(r"\VarFileInfo\Translation")?;
    if bytes < 4 {
        return None;
    }
    // SAFETY: Windows says that at least four bytes are here, inside `info`.
    let (language, page) = unsafe { (*language, *language.add(1)) };
    let (text, length) = value(&format!(
        r"\StringFileInfo\{language:04x}{page:04x}\FileDescription"
    ))?;
    // SAFETY: Windows gives the length of text in characters, inside `info`.
    let text = unsafe { std::slice::from_raw_parts(text, length) };
    let text = String::from_utf16_lossy(text);
    Some(text.trim_end_matches('\0').to_owned())
}

/// Every game that a store on this computer installed.
pub(super) fn installed() -> Vec<Game> {
    let programs = programs_list();
    let mut games = steam_folder().map_or_else(Vec::new, |folder| stores::steam(&folder));
    if let Some(data) = std::env::var_os("ProgramData") {
        games.extend(stores::epic(
            &Path::new(&data).join("Epic/EpicGamesLauncher/Data/Manifests"),
        ));
    }
    games.extend(stores::gog(&programs));
    games.extend(stores::battle_net(&programs));
    games.extend(stores::ubisoft(&ubisoft_folders(), &programs));
    games.extend(drives().iter().flat_map(|drive| stores::xbox(drive)));
    games
}

fn steam_folder() -> Option<PathBuf> {
    text(
        &CURRENT_USER.open(r"Software\Valve\Steam").ok()?,
        "SteamPath",
    )
    .map(PathBuf::from)
}

fn text(key: &Key, name: &str) -> Option<String> {
    key.get_string(name).ok()
}

/// The keys inside `path`, by name.
fn keys(root: &Key, path: &str) -> Vec<(String, Key)> {
    let Ok(parent) = root.open(path) else {
        return Vec::new();
    };
    let Ok(names) = parent.keys() else {
        return Vec::new();
    };
    names
        .filter_map(|name| parent.open(&name).ok().map(|key| (name, key)))
        .collect()
}

/// The installed programs that Windows lists in Settings.
fn programs_list() -> Vec<stores::Installed> {
    const LIST: &str = r"Microsoft\Windows\CurrentVersion\Uninstall";
    [
        (LOCAL_MACHINE, r"SOFTWARE\WOW6432Node"),
        (LOCAL_MACHINE, "SOFTWARE"),
        (CURRENT_USER, "SOFTWARE"),
    ]
    .into_iter()
    .flat_map(|(root, software)| keys(root, &format!(r"{software}\{LIST}")))
    .map(|(name, key)| {
        let value = |name| text(&key, name).unwrap_or_default();
        stores::Installed {
            name: value("DisplayName"),
            publisher: value("Publisher"),
            folder: value("InstallLocation"),
            uninstall: value("UninstallString"),
            key: name,
        }
    })
    .collect()
}

/// The number and folder of each game.
fn ubisoft_folders() -> Vec<(String, String)> {
    keys(
        LOCAL_MACHINE,
        r"SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs",
    )
    .into_iter()
    .filter_map(|(id, key)| Some((id, text(&key, "InstallDir")?)))
    .collect()
}

/// Drives in this computer. Others can take long to answer.
fn drives() -> Vec<PathBuf> {
    const FIXED: u32 = 3;
    ('C'..='Z')
        .map(|letter| format!(r"{letter}:\"))
        // SAFETY: the path outlives the call.
        .filter(|drive| unsafe { GetDriveTypeW(&HSTRING::from(drive.as_str())) } == FIXED)
        .map(PathBuf::from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{super::comparable, *};

    #[test]
    fn a_running_program_has_a_path_and_a_start() {
        let own = program(std::process::id()).unwrap();
        assert_eq!(
            comparable(&own.path),
            comparable(std::env::current_exe().unwrap().to_str().unwrap())
        );
        let ago = chrono::Utc::now().timestamp_millis() - own.started;
        assert!((0..3_600_000).contains(&ago), "{ago} ms ago");
        let _ = programs();
    }

    #[test]
    fn windows_describes_its_programs_and_lists_what_is_installed() {
        let explorer = std::env::var("SystemRoot").unwrap() + r"\explorer.exe";
        assert_eq!(describe(&explorer).as_deref(), Some("Windows Explorer"));
        assert_eq!(describe(r"C:\missing.exe"), None);
        assert!(
            programs_list()
                .iter()
                .any(|program| !program.name.is_empty())
        );
        assert_ne!(drives(), Vec::<PathBuf>::new());
        let _ = installed();
    }
}
