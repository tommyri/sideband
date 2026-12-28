//! Apps only run where hostile ones have been tried and stopped.
//!
//! These are the oldest versions that passed. Newer ones may run apps too, or
//! every update of the web engine would turn them off. The checks that hold
//! everywhere still apply there: without the policy, a clean worker and a
//! process that can be measured, no app runs. Lower a number only after every
//! test in `experiments/app-isolation/README.md` has passed on that version.

/// Windows 11 24H2 and Windows Server 2025.
#[cfg(any(target_os = "windows", test))]
const WINDOWS: u32 = 26100;
#[cfg(any(target_os = "windows", test))]
const WEBVIEW2: [u32; 1] = [158];
#[cfg(any(target_os = "linux", test))]
const WEBKITGTK: [u32; 2] = [2, 52];

/// Why no app may run on this computer, or nothing if they may.
#[cfg(target_os = "windows")]
pub fn refusal() -> Option<&'static str> {
    let engine = tauri::webview_version().ok();
    on_windows(
        windows_version::OsVersion::current().build,
        engine.as_deref(),
    )
}

/// Why no app may run on this computer, or nothing if they may.
#[cfg(target_os = "linux")]
pub fn refusal() -> Option<&'static str> {
    on_linux(tauri::webview_version().ok().as_deref())
}

/// Why no app may run on this computer, or nothing if they may. The oldest
/// macOS that passed is also the oldest that Sideband opens on.
#[cfg(target_os = "macos")]
pub fn refusal() -> Option<&'static str> {
    on_mac(cfg!(target_arch = "aarch64"))
}

#[cfg(any(target_os = "windows", test))]
fn on_windows(build: u32, engine: Option<&str>) -> Option<&'static str> {
    if build < WINDOWS {
        return Some("Apps can’t run here: they need Windows 11 version 24H2 or later.");
    }
    (!at_least(engine, &WEBVIEW2))
        .then_some("Apps can’t run here. Update Microsoft Edge WebView2, then restart Sideband.")
}

#[cfg(any(target_os = "linux", test))]
fn on_linux(engine: Option<&str>) -> Option<&'static str> {
    (!at_least(engine, &WEBKITGTK)).then_some(
        "Apps can’t run here: they need WebKitGTK 2.52 or later. Update it, then restart Sideband.",
    )
}

#[cfg(any(target_os = "macos", test))]
fn on_mac(apple_silicon: bool) -> Option<&'static str> {
    (!apple_silicon)
        .then_some("Apps can’t run here: they haven’t been tested on Macs with an Intel processor.")
}

/// A version that can't be read is not one that passed.
#[cfg(any(not(target_os = "macos"), test))]
fn at_least(version: Option<&str>, oldest: &[u32]) -> bool {
    let numbers: Option<Vec<u32>> = version
        .unwrap_or_default()
        .split('.')
        .take(oldest.len())
        .map(|number| number.parse().ok())
        .collect();
    numbers.is_some_and(|numbers| numbers.as_slice() >= oldest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apps_run_on_the_systems_that_passed_and_on_newer_ones() {
        for (build, engine) in [
            (26100, "158.0.3999.10"),
            (26300, "159.0.4031.5"),
            (28000, "201.0.1.1 beta"),
        ] {
            assert_eq!(on_windows(build, Some(engine)), None, "{build} {engine}");
        }
        for engine in ["2.52.0", "2.52.6", "2.54.1", "3.0.0"] {
            assert_eq!(on_linux(Some(engine)), None, "{engine}");
        }
        assert_eq!(on_mac(true), None);
    }

    #[test]
    fn no_app_runs_on_an_older_or_unknown_system() {
        // Windows 10, and Windows 11 23H2.
        for build in [19045, 22631] {
            let why = on_windows(build, Some("159.0.1.1")).unwrap();
            assert!(why.contains("24H2"), "{why}");
        }
        for engine in [None, Some(""), Some("new"), Some("157.9.9.9"), Some("99.0")] {
            assert!(on_windows(26100, engine).is_some(), "{engine:?}");
        }
        for engine in [None, Some("2"), Some("2.x"), Some("2.50.4"), Some("1.99.0")] {
            assert!(on_linux(engine).is_some(), "{engine:?}");
        }
        assert!(on_mac(false).is_some());
    }

    /// CI has the systems that passed, and builds releases on Intel Macs too.
    /// Other computers may be older, and can still test the rest of Sideband.
    #[test]
    fn apps_run_on_the_computers_that_passed() {
        let intel_mac = cfg!(all(target_os = "macos", target_arch = "x86_64"));
        if std::env::var_os("CI").is_some() || intel_mac {
            assert_eq!(refusal().is_some(), intel_mac, "{:?}", refusal());
        }
    }
}
