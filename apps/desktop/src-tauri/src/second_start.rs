//! Starting Sideband, or opening a link, while it already runs as
//! administrator. The new copy then runs without those rights, and Windows
//! drops the message in which it passes on its arguments. Once the running
//! copy accepts that message, the single-instance plugin handles the start as
//! usual.
#![allow(unsafe_code, reason = "the system calls have no safe wrappers")]

use windows::{
    Win32::UI::WindowsAndMessaging::{
        ChangeWindowMessageFilterEx, FindWindowW, MSGFLT_ALLOW, WM_COPYDATA,
    },
    core::{HSTRING, Result},
};

/// Let a start without administrator rights reach this copy, if this copy has
/// them. Call once the single-instance plugin has started.
pub(crate) fn accept(identifier: &str) {
    if ss_input::windows::elevated()
        && let Err(error) = accept_arguments(identifier)
    {
        eprintln!("A normal start can't reach this copy of Sideband: {error}");
    }
}

/// The arguments need no trust: any program can start Sideband with any, and
/// any page can open a link.
fn accept_arguments(identifier: &str) -> Result<()> {
    let class = HSTRING::from(format!("{identifier}-sic"));
    let name = HSTRING::from(format!("{identifier}-siw"));
    // SAFETY: both strings outlive the call. Windows refuses to change the
    // filter of another program's window.
    unsafe {
        let window = FindWindowW(&class, &name)?;
        ChangeWindowMessageFilterEx(window, WM_COPYDATA, MSGFLT_ALLOW, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::test::{mock_builder, mock_context, noop_assets};

    /// The plugin doesn't document its window's name, so an update may change it.
    #[test]
    fn finds_the_window_of_the_single_instance_plugin() {
        let identifier = format!("sideband.second-start.{}", std::process::id());
        assert!(accept_arguments(&identifier).is_err());
        let mut context = mock_context(noop_assets());
        context.config_mut().identifier.clone_from(&identifier);
        let _app = mock_builder()
            .plugin(tauri_plugin_single_instance::init(|_, _, _| {}))
            .build(context)
            .unwrap();
        accept_arguments(&identifier).unwrap();
    }
}
