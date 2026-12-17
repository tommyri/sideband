//! The window ID comes from Windows Graphics Capture. The title and the
//! foreground window are deliberately absent from the capture identity.
use std::collections::HashMap;

pub(super) fn handle(id: &str) -> Option<usize> {
    let value = id.strip_prefix("window:")?;
    let hwnd = value.parse::<usize>().ok()?;
    (hwnd != 0 && hwnd != usize::MAX && hwnd.to_string() == value).then_some(hwnd)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Identity {
    pub hwnd: usize,
    pub pid: u32,
    pub thread: u32,
    pub created: u64,
}

impl Identity {
    pub fn matches(self, current: Option<Self>) -> bool {
        current == Some(self)
    }
}

// Reject shell brokers whose process tree can include unrelated applications.
pub(super) fn eligible_name(name: &str) -> bool {
    !name.trim().is_empty()
        && ![
            "Sideband",
            "socialspeak-desktop",
            "socialspeak",
            "explorer",
            "ApplicationFrameHost",
            "ShellExperienceHost",
            "RuntimeBroker",
            "msedgewebview2",
        ]
        .iter()
        .any(|host| name.eq_ignore_ascii_case(host))
}

/// Inclusion would also capture Sideband if the selected process launched
/// us. Reject the reverse direction too, including our own helper windows.
pub(super) fn separate_trees(parents: &HashMap<u32, u32>, own: u32, target: u32) -> bool {
    fn outside(parents: &HashMap<u32, u32>, mut pid: u32, excluded: u32) -> bool {
        if pid == 0 || !parents.contains_key(&pid) {
            return false;
        }
        // Windows retains the original parent ID even after a launcher
        // exits. Stop at the end of the live chain. Reject cycles.
        for _ in 0..=parents.len() {
            if pid == excluded {
                return false;
            }
            match parents.get(&pid) {
                None | Some(0) => return true,
                Some(&next) => pid = next,
            }
        }
        false
    }
    outside(parents, own, target) && outside(parents, target, own)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_app_audio_only_accepts_native_window_handles() {
        assert_eq!(handle("window:849"), Some(849));
        for id in [
            "",
            "0",
            "41",
            "display:3",
            "window:",
            "window:0",
            "window:+1",
            "window:00041",
            "window:-7",
            "window:18446744073709551616",
        ] {
            assert_eq!(handle(id), None);
        }
        assert!(eligible_name("Studio"));
        for name in [
            "",
            " ",
            "Sideband",
            "EXPLORER",
            "ApplicationFrameHost",
            "msedgewebview2",
        ] {
            assert!(!eligible_name(name));
        }
    }

    #[test]
    fn windows_app_audio_never_inherits_a_reused_process_or_window() {
        let original = Identity {
            hwnd: 33,
            pid: 55,
            thread: 11,
            created: 73,
        };
        assert!(original.matches(Some(original)));
        assert!(!original.matches(None));
        for changed in [
            Identity {
                hwnd: 34,
                ..original
            },
            Identity {
                pid: 56,
                ..original
            },
            Identity {
                thread: 12,
                ..original
            },
            Identity {
                created: 74,
                ..original
            },
        ] {
            assert!(!original.matches(Some(changed)));
        }
    }

    #[test]
    fn windows_app_audio_rejects_our_tree_and_its_ancestors_but_accepts_sibling_games() {
        let parents = HashMap::from([
            (1, 99),
            (2, 1),
            (3, 2),
            (4, 3),
            (5, 4),
            (6, 1),
            (7, 6),
            (8, 7),
            (9, 10),
            (10, 9),
        ]);
        for pid in [0, 1, 2, 3, 4, 5, 9, 10, 56] {
            assert!(!separate_trees(&parents, 3, pid));
        }
        for pid in [6, 7, 8] {
            assert!(separate_trees(&parents, 3, pid));
        }
        assert!(!separate_trees(&parents, 42, 7));
    }
}
