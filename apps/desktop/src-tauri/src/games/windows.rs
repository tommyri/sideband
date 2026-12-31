//! Which programs have a window, and where Steam is.
#![allow(unsafe_code, reason = "the system calls have no safe wrappers")]

use std::{collections::BTreeSet, path::PathBuf};
use windows::{
    Win32::{
        Foundation::{CloseHandle, HWND, LPARAM},
        System::{
            Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW},
            Threading::{
                OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
                QueryFullProcessImageNameW,
            },
        },
        UI::WindowsAndMessaging::{
            EnumWindows, GetForegroundWindow, GetWindowThreadProcessId, IsWindowVisible,
        },
    },
    core::{BOOL, PWSTR, w},
};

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
        front: front.and_then(program),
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

/// The path of a running program, unless Windows keeps it from us.
fn program(process: u32) -> Option<String> {
    let mut path = vec![0; LONGEST];
    let mut length = u32::try_from(path.len()).ok()?;
    // SAFETY: the handle is closed once, after its last use, and `length` is
    // the size of `path`.
    let read = unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let read = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &raw mut length,
        );
        let _ = CloseHandle(handle);
        read
    };
    read.ok()?;
    String::from_utf16(path.get(..length as usize)?).ok()
}

pub(super) fn steam_folder() -> Option<PathBuf> {
    let mut path = vec![0_u16; LONGEST];
    let mut bytes = u32::try_from(path.len() * 2).ok()?;
    // SAFETY: `bytes` is the size of `path` in bytes.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Valve\\Steam"),
            w!("SteamPath"),
            RRF_RT_REG_SZ,
            None,
            Some(path.as_mut_ptr().cast()),
            Some(&raw mut bytes),
        )
    }
    .ok()
    .ok()?;
    let end = path.iter().position(|&unit| unit == 0)?;
    String::from_utf16(&path[..end]).ok().map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_running_program_has_a_path() {
        let own = super::program(std::process::id()).unwrap();
        assert_eq!(
            own.to_lowercase(),
            std::env::current_exe()
                .unwrap()
                .to_str()
                .unwrap()
                .to_lowercase()
        );
        let _ = super::programs();
        let _ = super::steam_folder();
    }
}
