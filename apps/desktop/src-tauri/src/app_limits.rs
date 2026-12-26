//! What Sideband has to measure to keep apps within limits (#239).
//!
//! Apps run in workers inside the main window's web page. The limits are in
//! `src/features/apps/runner.ts`. The clock and the numbers come from here: a
//! covered page's timers can stand still on macOS, a page can't see its memory,
//! and `WebKit` tells it the wrong number of cores.

use std::{num::NonZero, thread, time::Duration};

use serde::Serialize;
use tauri::WebviewWindow;
use ts_rs::TS;

#[derive(Serialize, TS)]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct AppWatch {
    /// How many apps may work at once.
    working: usize,
    /// Bytes that the web page uses. Two figures on macOS, where neither shows
    /// everything.
    #[ts(type = "number[]")]
    memory: Vec<u64>,
}

/// Wait this many milliseconds, then say how much memory the web page uses.
#[tauri::command]
pub async fn watch_apps(window: WebviewWindow, wait: u32) -> Result<AppWatch, String> {
    tokio::time::sleep(Duration::from_millis(wait.into())).await;
    let memory = memory(&window)
        .await
        .ok_or("the web page's memory can't be measured")?;
    let cores = thread::available_parallelism().map_or(1, NonZero::get);
    Ok(AppWatch {
        working: most_working(cores),
        memory,
    })
}

/// Leave at least half of the cores to voice and everything else. An app needs
/// about a millisecond, so more than four at once only helps those that are
/// stuck. The measurements are in `experiments/app-isolation/README.md`.
fn most_working(cores: usize) -> usize {
    (cores / 2).clamp(1, 4)
}

/// Ask the web view for the process that runs the page, and measure that.
#[cfg(any(target_os = "macos", target_os = "windows"))]
async fn memory(window: &WebviewWindow) -> Option<Vec<u64>> {
    let (tell, told) = tokio::sync::oneshot::channel();
    window
        .with_webview(move |view| {
            let _ = tell.send(page_memory(&view));
        })
        .ok()?;
    told.await.ok()?
}

#[cfg(target_os = "macos")]
#[allow(
    unsafe_code,
    reason = "WebKit has no public way to ask for its process"
)]
fn page_memory(view: &tauri::webview::PlatformWebview) -> Option<Vec<u64>> {
    use objc2::{msg_send, runtime::AnyObject, sel};

    let view = view.inner().cast::<AnyObject>();
    // SAFETY: Tauri hands over a live WKWebView on the main thread, and the
    // method is only called if this version of WebKit has it.
    let process: libc::pid_t = unsafe {
        let has: bool = msg_send![view, respondsToSelector: sel!(_webProcessIdentifier)];
        if !has {
            return None;
        }
        msg_send![view, _webProcessIdentifier]
    };
    process_memory(process)
}

/// What is in memory, and what macOS charges the process for. The first stays
/// high after an app has ended. The second misses some memory that is reused.
#[cfg(target_os = "macos")]
#[allow(unsafe_code, reason = "the system call has no safe wrapper")]
fn process_memory(process: libc::pid_t) -> Option<Vec<u64>> {
    let mut usage = std::mem::MaybeUninit::<libc::rusage_info_v0>::zeroed();
    // SAFETY: the buffer has the size that this flavor fills, and zeroes are
    // valid for it.
    let usage = unsafe {
        let code = libc::proc_pid_rusage(process, libc::RUSAGE_INFO_V0, usage.as_mut_ptr().cast());
        (process > 0 && code == 0).then(|| usage.assume_init())?
    };
    Some(vec![usage.ri_resident_size, usage.ri_phys_footprint])
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code, reason = "WebView2 has no safe wrapper")]
fn page_memory(view: &tauri::webview::PlatformWebview) -> Option<Vec<u64>> {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_PROCESS_KIND, COREWEBVIEW2_PROCESS_KIND_RENDERER, ICoreWebView2Environment8,
    };
    use windows::core::Interface;

    let mut total = 0;
    // SAFETY: Tauri hands over a live environment on the thread that owns it,
    // and every pointer is valid for its call.
    unsafe {
        let environment = view
            .environment()
            .cast::<ICoreWebView2Environment8>()
            .ok()?;
        let processes = environment.GetProcessInfos().ok()?;
        let mut count = 0;
        processes.Count(&raw mut count).ok()?;
        for index in 0..count {
            let process = processes.GetValueAtIndex(index).ok()?;
            let mut kind = COREWEBVIEW2_PROCESS_KIND::default();
            process.Kind(&raw mut kind).ok()?;
            if kind == COREWEBVIEW2_PROCESS_KIND_RENDERER {
                let mut id = 0;
                process.ProcessId(&raw mut id).ok()?;
                // One that has just closed has no memory to count.
                total += process_memory(id.cast_unsigned()).unwrap_or(0);
            }
        }
    }
    (total > 0).then(|| vec![total])
}

/// What Windows has set aside for the process alone, in memory or on disk.
#[cfg(target_os = "windows")]
#[allow(unsafe_code, reason = "the system calls have no safe wrapper")]
fn process_memory(process: u32) -> Option<u64> {
    use windows::Win32::{
        Foundation::CloseHandle,
        System::{
            ProcessStatus::{
                K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
            },
            Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
        },
    };

    let mut counters = PROCESS_MEMORY_COUNTERS_EX::default();
    let size = u32::try_from(size_of_val(&counters)).ok()?;
    // SAFETY: the buffer has the size it is said to have, and the handle is
    // closed once.
    let read = unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let counters = (&raw mut counters).cast::<PROCESS_MEMORY_COUNTERS>();
        let read = K32GetProcessMemoryInfo(handle, counters, size);
        let _ = CloseHandle(handle);
        read
    };
    read.as_bool().then_some(counters.PrivateUsage as u64)
}

/// `WebKitGTK` doesn't say which process runs the page, but Sideband started it.
#[cfg(target_os = "linux")]
async fn memory(_: &WebviewWindow) -> Option<Vec<u64>> {
    tokio::task::spawn_blocking(|| pages_memory(std::process::id()))
        .await
        .ok()?
}

#[cfg(target_os = "linux")]
fn pages_memory(own: u32) -> Option<Vec<u64>> {
    use std::{collections::HashMap, fs};

    let mut processes = HashMap::new();
    for entry in fs::read_dir("/proc").ok()?.flatten() {
        let id = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse().ok());
        let Some(id) = id else { continue };
        // Any process can end while this reads the list.
        let status = fs::read_to_string(entry.path().join("status")).unwrap_or_default();
        if let Some(process) = parse_status(&status) {
            processes.insert(id, process);
        }
    }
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
    let total = processes
        .iter()
        .filter(|(id, process)| process.runs_pages && ours(**id))
        .map(|(_, process)| process.memory)
        .sum();
    (total > 0).then(|| vec![total])
}

#[cfg(any(target_os = "linux", test))]
#[derive(Debug, PartialEq)]
struct Process {
    parent: u32,
    runs_pages: bool,
    memory: u64,
}

/// Read `/proc/<id>/status`. Linux cuts the name off after 15 characters.
#[cfg(any(target_os = "linux", test))]
fn parse_status(status: &str) -> Option<Process> {
    let field = |name| {
        status
            .lines()
            .find_map(|line| line.strip_prefix(name))
            .map(str::trim)
    };
    let kilobytes = field("VmRSS:").and_then(|size| size.strip_suffix("kB"));
    Some(Process {
        parent: field("PPid:")?.parse().ok()?,
        runs_pages: field("Name:")?.starts_with("WebKitWebProces"),
        memory: kilobytes
            .and_then(|size| size.trim().parse::<u64>().ok())
            .unwrap_or(0)
            * 1024,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn at_least_half_of_the_cores_stay_free() {
        let most: Vec<_> = [1, 2, 3, 4, 6, 8, 14, 24].map(most_working).into();
        assert_eq!(most, [1, 1, 1, 2, 3, 4, 4, 4]);
    }

    #[test]
    fn linux_process_details_are_read() {
        let page =
            "Name:\tWebKitWebProces\nUmask:\t0022\nPPid:\t41\nVmHWM:\t  900 kB\nVmRSS:\t  512 kB\n";
        assert_eq!(
            parse_status(page),
            Some(Process {
                parent: 41,
                runs_pages: true,
                memory: 512 * 1024
            })
        );
        // Kernel threads have no memory of their own.
        let kernel = parse_status("Name:\tkthreadd\nPPid:\t0\n").unwrap();
        assert!(!kernel.runs_pages);
        assert_eq!(kernel.memory, 0);
        assert_eq!(parse_status(""), None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_process_is_measured_and_a_missing_one_is_not() {
        let own = i32::try_from(std::process::id()).unwrap();
        assert!(
            process_memory(own)
                .unwrap()
                .iter()
                .all(|bytes| *bytes > 1 << 20)
        );
        assert_eq!(process_memory(0), None);
        assert_eq!(process_memory(i32::MAX), None);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn a_process_is_measured_and_a_missing_one_is_not() {
        assert!(process_memory(std::process::id()).unwrap() > 1 << 20);
        assert_eq!(process_memory(0), None);
    }
}
