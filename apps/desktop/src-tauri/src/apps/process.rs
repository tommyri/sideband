//! The operating system's process behind the page with the apps. Measuring and
//! ending it doesn't wait for the page, which can be stuck.

use tauri::WebviewWindow;

#[cfg(target_os = "macos")]
pub use mac::Process;
#[cfg(target_os = "windows")]
pub use win::Process;

#[cfg(target_os = "linux")]
pub use linux::{Process, before};

/// Only Linux needs to know what ran before the page opened.
#[cfg(not(target_os = "linux"))]
pub fn before() -> std::future::Ready<()> {
    std::future::ready(())
}

#[cfg(target_os = "macos")]
#[allow(
    unsafe_code,
    reason = "WebKit has no public way to ask for its process, and the system calls have no safe wrapper"
)]
mod mac {
    use super::WebviewWindow;

    pub struct Process {
        id: libc::pid_t,
        /// Another process can get the same number later.
        started: u64,
    }

    impl Process {
        pub async fn find(window: &WebviewWindow, (): &()) -> Option<Self> {
            let (tell, told) = tokio::sync::oneshot::channel();
            window
                .with_webview(move |view| {
                    let _ = tell.send(page_process(&view));
                })
                .ok()?;
            Self::new(told.await.ok()??)
        }

        pub(super) fn new(id: u32) -> Option<Self> {
            let id = id.try_into().ok()?;
            let started = usage(id)?.ri_proc_start_abstime;
            Some(Self { id, started })
        }

        fn usage(&self) -> Option<libc::rusage_info_v0> {
            usage(self.id).filter(|usage| usage.ri_proc_start_abstime == self.started)
        }

        /// What is in memory, and what macOS charges the process for. Neither
        /// shows everything.
        pub fn memory(&self) -> Option<Vec<u64>> {
            let usage = self.usage()?;
            Some(vec![usage.ri_resident_size, usage.ri_phys_footprint])
        }

        pub fn end(&self) {
            if self.usage().is_some() {
                // SAFETY: the call takes no pointers, and this is WebKit's
                // process for our own page.
                unsafe { libc::kill(self.id, libc::SIGKILL) };
            }
        }
    }

    fn page_process(view: &tauri::webview::PlatformWebview) -> Option<u32> {
        use objc2::{msg_send, runtime::AnyObject, sel};

        let view = view.inner().cast::<AnyObject>();
        // SAFETY: Tauri hands over a live WKWebView on the main thread, and the
        // method is only called if this version of WebKit has it.
        let id: libc::pid_t = unsafe {
            let has: bool = msg_send![view, respondsToSelector: sel!(_webProcessIdentifier)];
            if !has {
                return None;
            }
            msg_send![view, _webProcessIdentifier]
        };
        id.try_into().ok()
    }

    fn usage(process: libc::pid_t) -> Option<libc::rusage_info_v0> {
        let mut usage = std::mem::MaybeUninit::<libc::rusage_info_v0>::zeroed();
        // SAFETY: the buffer has the size that this flavor fills, and zeroes
        // are valid for it.
        unsafe {
            let flavor = libc::RUSAGE_INFO_V0;
            let code = libc::proc_pid_rusage(process, flavor, usage.as_mut_ptr().cast());
            (process > 0 && code == 0).then(|| usage.assume_init())
        }
    }
}

#[cfg(target_os = "windows")]
#[allow(
    unsafe_code,
    reason = "WebView2 and the system calls have no safe wrapper"
)]
mod win {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

    use webview2_com::{
        GetProcessExtendedInfosCompletedHandler,
        Microsoft::Web::WebView2::Win32::{
            COREWEBVIEW2_PROCESS_KIND, COREWEBVIEW2_PROCESS_KIND_RENDERER,
            ICoreWebView2Environment13, ICoreWebView2ProcessExtendedInfo,
            ICoreWebView2ProcessExtendedInfoCollection,
        },
        take_pwstr,
    };
    use windows::{
        Win32::{
            Foundation::{HANDLE, WAIT_TIMEOUT},
            System::{
                ProcessStatus::{
                    K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
                },
                Threading::{
                    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
                    PROCESS_TERMINATE, TerminateProcess, WaitForSingleObject,
                },
            },
        },
        core::{BOOL, Interface, PWSTR},
    };

    use super::WebviewWindow;

    /// The handle keeps the number from being given to another process.
    pub struct Process(OwnedHandle);

    impl Process {
        pub async fn find(window: &WebviewWindow, (): &()) -> Option<Self> {
            let page = window.url().ok()?.path().to_owned();
            let (tell, told) = tokio::sync::oneshot::channel();
            window
                .with_webview(move |view| {
                    let handler =
                        GetProcessExtendedInfosCompletedHandler::create(Box::new(move |_, all| {
                            let _ = tell.send(all.and_then(|all| page_process(&all, &page)));
                            Ok(())
                        }));
                    // SAFETY: Tauri hands over a live environment on the thread
                    // that owns it.
                    unsafe {
                        if let Ok(environment) =
                            view.environment().cast::<ICoreWebView2Environment13>()
                        {
                            let _ = environment.GetProcessExtendedInfos(&handler);
                        }
                    }
                })
                .ok()?;
            Self::new(told.await.ok()??)
        }

        pub(super) fn new(id: u32) -> Option<Self> {
            let rights =
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE | PROCESS_TERMINATE;
            // SAFETY: the handle is new, and nothing else closes it.
            unsafe {
                let handle = OpenProcess(rights, false, id).ok()?;
                Some(Self(OwnedHandle::from_raw_handle(handle.0)))
            }
        }

        fn handle(&self) -> HANDLE {
            HANDLE(self.0.as_raw_handle())
        }

        /// What Windows has set aside for the process alone, in memory or on disk.
        pub fn memory(&self) -> Option<Vec<u64>> {
            let mut counters = PROCESS_MEMORY_COUNTERS_EX::default();
            let size = u32::try_from(size_of_val(&counters)).ok()?;
            // SAFETY: the handle is open, and the buffer has the size it is
            // said to have.
            unsafe {
                if WaitForSingleObject(self.handle(), 0) != WAIT_TIMEOUT {
                    return None;
                }
                let counters = (&raw mut counters).cast::<PROCESS_MEMORY_COUNTERS>();
                K32GetProcessMemoryInfo(self.handle(), counters, size)
                    .ok()
                    .ok()?;
            }
            Some(vec![counters.PrivateUsage as u64])
        }

        pub fn end(&self) {
            // SAFETY: the handle is open, and it is our own page's process.
            let _ = unsafe { TerminateProcess(self.handle(), 1) };
        }
    }

    /// Which of the web view's processes shows this page.
    fn page_process(all: &ICoreWebView2ProcessExtendedInfoCollection, page: &str) -> Option<u32> {
        // SAFETY: the objects are alive, and every pointer is valid for its call.
        unsafe {
            let mut count = 0;
            all.Count(&raw mut count).ok()?;
            for index in 0..count {
                let process = all.GetValueAtIndex(index).ok()?;
                let info = process.ProcessInfo().ok()?;
                let mut kind = COREWEBVIEW2_PROCESS_KIND::default();
                info.Kind(&raw mut kind).ok()?;
                if kind == COREWEBVIEW2_PROCESS_KIND_RENDERER && shows(&process, page) == Some(true)
                {
                    let mut id = 0;
                    info.ProcessId(&raw mut id).ok()?;
                    return Some(id.cast_unsigned());
                }
            }
        }
        None
    }

    /// # Safety
    /// The process info must be alive, on the thread that owns it.
    unsafe fn shows(process: &ICoreWebView2ProcessExtendedInfo, page: &str) -> Option<bool> {
        // SAFETY: every pointer is valid for its call. The iterator doesn't keep
        // the list alive, so the list needs a name of its own here.
        unsafe {
            let list = process.AssociatedFrameInfos().ok()?;
            let frames = list.GetIterator().ok()?;
            let mut more = BOOL(0);
            frames.HasCurrent(&raw mut more).ok()?;
            while more.as_bool() {
                let mut address = PWSTR::null();
                frames.GetCurrent().ok()?.Source(&raw mut address).ok()?;
                let address = tauri::Url::parse(&take_pwstr(address)).ok();
                if address.is_some_and(|address| address.path() == page) {
                    return Some(true);
                }
                frames.MoveNext(&raw mut more).ok()?;
            }
        }
        Some(false)
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::{collections::HashMap, fs};

    use super::{Status, WebviewWindow, parse_status, started};

    pub struct Process {
        id: u32,
        /// Another process can get the same number later.
        started: u64,
    }

    /// The pages that Sideband has open.
    pub async fn before() -> Vec<u32> {
        tokio::task::spawn_blocking(|| pages(std::process::id()))
            .await
            .unwrap_or_default()
    }

    impl Process {
        /// `WebKitGTK` doesn't say which process runs a page, so this is the one
        /// that is new. If there are more, another window opened just now, and
        /// the caller tries again.
        pub async fn find(_: &WebviewWindow, before: &[u32]) -> Option<Self> {
            let mut new = self::before().await;
            new.retain(|id| !before.contains(id));
            match new[..] {
                [id] => Self::new(id),
                _ => None,
            }
        }

        pub(super) fn new(id: u32) -> Option<Self> {
            let started = started(&fs::read_to_string(format!("/proc/{id}/stat")).ok()?)?;
            Some(Self { id, started })
        }

        pub fn memory(&self) -> Option<Vec<u64>> {
            if Self::new(self.id)?.started != self.started {
                return None;
            }
            // One that has ended has no memory, even if it is still listed.
            Some(vec![status(self.id)?.memory?])
        }

        #[allow(unsafe_code, reason = "the system call has no safe wrapper")]
        pub fn end(&self) {
            if let (Some(_), Ok(id)) = (self.memory(), self.id.try_into()) {
                // SAFETY: the call takes no pointers, and this is WebKit's
                // process for our own page.
                unsafe { libc::kill(id, libc::SIGKILL) };
            }
        }
    }

    fn status(id: u32) -> Option<Status> {
        parse_status(&fs::read_to_string(format!("/proc/{id}/status")).ok()?)
    }

    fn pages(own: u32) -> Vec<u32> {
        let Ok(entries) = fs::read_dir("/proc") else {
            return Vec::new();
        };
        let processes: HashMap<u32, Status> = entries
            .flatten()
            .filter_map(|entry| {
                let id = entry.file_name().to_str()?.parse().ok()?;
                // Any process can end while this reads the list.
                Some((id, status(id)?))
            })
            .collect();
        let ours = |mut id: u32| {
            // A sandbox can add a process or two in between.
            for _ in 0..8 {
                match processes.get(&id) {
                    Some(process) if process.parent == own => return true,
                    Some(process) => id = process.parent,
                    None => return false,
                }
            }
            false
        };
        let shows_page = |(id, process): (&u32, &Status)| {
            (process.runs_pages && process.memory.is_some() && ours(*id)).then_some(*id)
        };
        processes.iter().filter_map(shows_page).collect()
    }
}

#[cfg(any(target_os = "linux", test))]
#[derive(Debug, PartialEq)]
struct Status {
    parent: u32,
    runs_pages: bool,
    memory: Option<u64>,
}

/// Read `/proc/<id>/status`. Linux cuts the name off after 15 characters.
#[cfg(any(target_os = "linux", test))]
fn parse_status(status: &str) -> Option<Status> {
    let field = |name| {
        status
            .lines()
            .find_map(|line| line.strip_prefix(name))
            .map(str::trim)
    };
    let kilobytes = field("VmRSS:").and_then(|size| size.strip_suffix("kB"));
    Some(Status {
        parent: field("PPid:")?.parse().ok()?,
        runs_pages: field("Name:")?.starts_with("WebKitWebProces"),
        memory: kilobytes
            .and_then(|size| size.trim().parse::<u64>().ok())
            .map(|size| size * 1024),
    })
}

/// Read when it started from `/proc/<id>/stat`. The name comes second and can
/// have spaces and brackets in it.
#[cfg(any(target_os = "linux", test))]
fn started(stat: &str) -> Option<u64> {
    let (_, rest) = stat.rsplit_once(')')?;
    rest.split_whitespace().nth(19)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_process_details_are_read() {
        let page =
            "Name:\tWebKitWebProces\nUmask:\t0022\nPPid:\t41\nVmHWM:\t  900 kB\nVmRSS:\t  512 kB\n";
        assert_eq!(
            parse_status(page),
            Some(Status {
                parent: 41,
                runs_pages: true,
                memory: Some(512 * 1024)
            })
        );
        // Kernel threads and processes that have ended have no memory.
        let ended = parse_status("Name:\tkthreadd\nPPid:\t0\n").unwrap();
        assert!(!ended.runs_pages);
        assert_eq!(ended.memory, None);
        assert_eq!(parse_status(""), None);

        let stat = "12 (a) b) S 1 12 12 0 -1 4194560 1 0 0 0 0 0 0 0 20 0 1 0 98765 1 2 3";
        assert_eq!(started(stat), Some(98765));
        assert_eq!(started(""), None);
    }

    #[test]
    fn a_process_is_measured_until_it_ends() {
        let mut child = if cfg!(windows) {
            std::process::Command::new("ping")
                .args(["-n", "60", "127.0.0.1"])
                .stdout(std::process::Stdio::null())
                .spawn()
                .unwrap()
        } else {
            std::process::Command::new("sleep")
                .arg("60")
                .spawn()
                .unwrap()
        };
        let process = Process::new(child.id()).unwrap();
        assert!(process.memory().unwrap().iter().all(|bytes| *bytes > 0));
        process.end();
        child.wait().unwrap();
        assert_eq!(process.memory(), None);
        process.end();
    }
}
