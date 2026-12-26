//! Threads for Sideband's own network work, voice packets included.
//!
//! With ordinary priority they wait when code in the web view keeps every
//! core busy, and voice arrives late. The threads that play and record
//! sound already go first; the ones that carry it have to as well. The
//! measurements are in `experiments/app-isolation/README.md`.

use std::{cell::Cell, io, sync::mpsc, thread};

use tokio::runtime::{Builder, Runtime};

/// Give Tauri, and so every connection, a runtime whose network threads go
/// first. Call it once, before anything uses `tauri::async_runtime`.
pub fn install() -> io::Result<()> {
    let workers = thread::available_parallelism().map_or(1, usize::from);
    let runtime = runtime(workers)?;
    tauri::async_runtime::set(runtime.handle().clone());
    // Tauri keeps only a handle, and the runtime must outlive it.
    std::mem::forget(runtime);
    Ok(())
}

/// A runtime with `workers` threads that go first. Its threads for blocking
/// work, such as saving files, keep ordinary priority.
///
/// Tokio calls the start hook for both kinds of thread, and any new thread may
/// take over the work of a network thread that has yet to begin it. Only a
/// network thread parks, and each one does so before its first task.
fn runtime(workers: usize) -> io::Result<Runtime> {
    thread_local! {
        static STARTED: Cell<bool> = const { Cell::new(false) };
    }
    let (started, workers_started) = mpsc::channel();
    let runtime = Builder::new_multi_thread()
        .worker_threads(workers)
        .enable_all()
        .on_thread_park(move || {
            if !STARTED.replace(true) {
                let _ = started.send(go_first());
            }
        })
        .build()?;
    for result in workers_started.iter().take(workers) {
        if let Err(error) = result {
            eprintln!("a network thread keeps ordinary priority: {error}");
        }
    }
    Ok(runtime)
}

/// Put the calling thread ahead of ordinary programs, for as long as it lives.
#[cfg(target_os = "macos")]
#[allow(unsafe_code, reason = "the system call has no safe wrapper")]
fn go_first() -> io::Result<()> {
    // SAFETY: changes only the calling thread, and takes no pointers.
    let code = unsafe {
        libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE, 0)
    };
    if code == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(code))
    }
}

/// Put the calling thread ahead of ordinary programs, for as long as it lives.
/// `THREAD_PRIORITY_HIGHEST` isn't enough: packets still waited for seconds.
#[cfg(target_os = "windows")]
#[allow(unsafe_code, reason = "the system call has no safe wrapper")]
fn go_first() -> io::Result<()> {
    use windows::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL,
    };
    // SAFETY: the handle always means the calling thread and needs no closing.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) }
        .map_err(io::Error::from)
}

/// Linux shares time so that waiting threads run soon, and needs nothing.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[allow(clippy::unnecessary_wraps, reason = "the other systems can refuse")]
fn go_first() -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether the calling thread goes ahead of ordinary programs.
    #[cfg(target_os = "macos")]
    #[allow(unsafe_code, reason = "the system call has no safe wrapper")]
    fn goes_first() -> bool {
        let mut class = libc::qos_class_t::QOS_CLASS_UNSPECIFIED;
        let mut relative = 0;
        // SAFETY: both pointers are valid for the call.
        let code = unsafe {
            libc::pthread_get_qos_class_np(libc::pthread_self(), &raw mut class, &raw mut relative)
        };
        assert_eq!(code, 0);
        class as u32 == libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE as u32
    }

    #[cfg(target_os = "windows")]
    #[allow(unsafe_code, reason = "the system call has no safe wrapper")]
    fn goes_first() -> bool {
        use windows::Win32::System::Threading::{
            GetCurrentThread, GetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL,
        };
        // SAFETY: the handle always means the calling thread.
        unsafe { GetThreadPriority(GetCurrentThread()) == THREAD_PRIORITY_TIME_CRITICAL.0 }
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    fn goes_first() -> bool {
        false
    }

    const EXPECTED: bool = cfg!(any(target_os = "macos", target_os = "windows"));

    #[test]
    fn every_network_thread_goes_first_and_blocking_work_does_not() {
        // Whether a thread for blocking work can take a network thread's place
        // depends on timing, so start more than once.
        for _ in 0..50 {
            let runtime = runtime(3).unwrap();
            let blocking: Vec<_> = (0..4).map(|_| runtime.spawn_blocking(goes_first)).collect();
            // Enough tasks, each running many times, to reach every network
            // thread. They must not block one: it can hold the next task.
            let network: Vec<_> = (0..12)
                .map(|_| {
                    runtime.spawn(async {
                        for _ in 0..50 {
                            assert_eq!(goes_first(), EXPECTED);
                            tokio::task::yield_now().await;
                        }
                    })
                })
                .collect();
            runtime.block_on(async {
                for task in network {
                    task.await.unwrap();
                }
                for task in blocking {
                    assert!(!task.await.unwrap());
                }
            });
        }
    }
}
