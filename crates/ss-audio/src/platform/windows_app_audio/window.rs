//! Bind to the picker’s actual HWND owner. The registry only holds
//! metadata. A live share holds a process handle until capture ends.
use super::{
    Capture, Error, Scope,
    identity::{Identity, eligible_name, handle, separate_trees},
};
use crate::app_audio::Input;
use std::{
    collections::HashMap,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    path::Path,
};
use windows::{
    Win32::{
        Foundation::{ERROR_NO_MORE_FILES, FILETIME, HANDLE, HWND, WAIT_TIMEOUT},
        System::{
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
                TH32CS_SNAPPROCESS,
            },
            Threading::{
                GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32,
                PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, QueryFullProcessImageNameW,
                WaitForSingleObject,
            },
        },
        UI::WindowsAndMessaging::GetWindowThreadProcessId,
    },
    core::{HRESULT, Owned, PWSTR},
};

fn owner(hwnd: usize) -> Option<(u32, u32)> {
    let mut pid = 0;
    // SAFETY: USER32 validates the borrowed HWND and writes to a local PID.
    let thread = unsafe { GetWindowThreadProcessId(HWND(hwnd as *mut _), Some(&raw mut pid)) };
    (thread != 0 && pid != 0 && pid != std::process::id()).then_some((pid, thread))
}

fn inspect(hwnd: usize) -> Option<(Identity, OwnedHandle)> {
    let (pid, thread) = owner(hwnd)?;
    // SAFETY: OpenProcess yields one owned, non-inheritable handle. Keep
    // only query and wait permissions, with no access to process memory.
    let process = unsafe {
        let raw = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            false,
            pid,
        )
        .ok()?;
        OwnedHandle::from_raw_handle(raw.0)
    };
    let mut created = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: process stays open and the FILETIME outputs are distinct.
    unsafe {
        GetProcessTimes(
            HANDLE(process.as_raw_handle()),
            &raw mut created,
            &raw mut exit,
            &raw mut kernel,
            &raw mut user,
        )
        .ok()?;
    }
    let created = (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime);
    let identity = Identity {
        hwnd,
        pid,
        thread,
        created,
    };
    (created != 0 && live(identity, &process)).then_some((identity, process))
}

fn live(id: Identity, process: &OwnedHandle) -> bool {
    // SAFETY: a zero-timeout wait only checks whether the original process
    // has terminated. Even a reused PID cannot revive its signaled handle.
    owner(id.hwnd) == Some((id.pid, id.thread))
        && unsafe { WaitForSingleObject(HANDLE(process.as_raw_handle()), 0) == WAIT_TIMEOUT }
}

fn named(process: &OwnedHandle, expected: &str) -> Option<()> {
    // Match the executable stem used by the video picker. Do not keep or
    // report the path, and never find a different instance by its name.
    let mut path = vec![0_u16; 32768];
    let mut len = u32::try_from(path.len()).ok()?;
    // SAFETY: the buffer has len UTF-16 units and the process is live.
    unsafe {
        QueryFullProcessImageNameW(
            HANDLE(process.as_raw_handle()),
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &raw mut len,
        )
        .ok()?;
    }
    let path = String::from_utf16(path.get(..len as usize)?).ok()?;
    (Path::new(&path).file_stem()?.to_str()? == expected).then_some(())
}

fn independent(target: u32) -> Result<bool, Error> {
    // One snapshot after Share. Do not enumerate processes for every
    // window preview or on the real-time capture path.
    let mut entry = PROCESSENTRY32W {
        dwSize: u32::try_from(size_of::<PROCESSENTRY32W>()).map_err(|_| Error::Unavailable)?,
        ..PROCESSENTRY32W::default()
    };
    let mut parents = HashMap::new();
    // SAFETY: the snapshot is owned through the final lookup, and each
    // iteration writes to the same size-initialized entry.
    unsafe {
        let snapshot = Owned::new(
            CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map_err(|_| Error::Unavailable)?,
        );
        Process32FirstW(*snapshot, &raw mut entry).map_err(|_| Error::Unavailable)?;
        loop {
            parents.insert(entry.th32ProcessID, entry.th32ParentProcessID);
            match Process32NextW(*snapshot, &raw mut entry) {
                Ok(()) => (),
                Err(e) if e.code() == HRESULT::from_win32(ERROR_NO_MORE_FILES.0) => break,
                Err(_) => return Err(Error::Unavailable),
            }
        }
    }
    Ok(separate_trees(&parents, std::process::id(), target))
}

#[derive(Clone, PartialEq, Eq)]
pub struct Window(Identity);

impl Window {
    /// Resolve the native video selector without opening a WASAPI client.
    pub fn resolve(id: &str, name: &str) -> Option<Self> {
        if !super::display_available() || !eligible_name(name) {
            return None;
        }
        let (id, process) = inspect(handle(id)?)?;
        named(&process, name)?;
        Some(Self(id))
    }

    /// Capture identity independent of audio support, including video-only windows.
    pub fn identity(id: &str) -> Option<(Self, bool)> {
        use windows::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindowVisible};
        let (identity, _process) = inspect(handle(id)?)?;
        let hwnd = HWND(identity.hwnd as *mut _);
        // SAFETY: USER32 validates the borrowed picker window.
        let visible = unsafe { IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() };
        Some((Self(identity), visible))
    }

    pub fn same_app(&self, other: &Self) -> bool {
        self.0.pid == other.0.pid && self.0.created == other.0.created
    }

    pub fn matches(&self, id: &str, name: &str) -> bool {
        self.0
            .matches(Self::resolve(id, name).map(|window| window.0))
    }

    pub fn prepare(self, input: Input, clock: impl FnOnce() -> u32) -> Result<Capture, Error> {
        let (id, process) = inspect(self.0.hwnd).ok_or(Error::SourceLost)?;
        if id != self.0 || !independent(id.pid)? {
            return Err(Error::SourceLost);
        }
        Capture::open(Scope::Window(Guard { id, process }), input, clock)
    }
}

pub(super) struct Guard {
    id: Identity,
    process: OwnedHandle,
}

impl Guard {
    pub fn pid(&self) -> Result<u32, Error> {
        live(self.id, &self.process)
            .then_some(self.id.pid)
            .ok_or(Error::SourceLost)
    }
}
