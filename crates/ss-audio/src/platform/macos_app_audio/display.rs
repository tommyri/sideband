//! Select external Core Audio clients, never a global "everything else"
//! tap. A helper starting between two snapshots is silent by construction.
use super::{Error, eligible, tap};
use objc2_foundation::NSBundle;
use std::{mem::MaybeUninit, ptr};

pub(super) struct Selection {
    own: String,
    known: Vec<u32>,
    included: Vec<u32>,
}

impl Selection {
    pub fn current() -> Result<Self, Error> {
        let own = NSBundle::mainBundle()
            .bundleIdentifier()
            .ok_or(Error::Unavailable)?
            .to_string();
        let known = tap::process_list()?;
        let included = external(&known, &own, tap::identity, parent)?;
        Ok(Self {
            own,
            known,
            included,
        })
    }

    pub fn included(&self) -> &[u32] {
        &self.included
    }

    pub fn refresh(&mut self, stream: &tap::Stream) -> Result<(), Error> {
        let known = tap::process_list()?;
        if self.known != known {
            let next = external(&known, &self.own, tap::identity, parent)?;
            if next != self.included {
                stream.update(&next)?;
                self.included = next;
            }
            self.known = known;
        }
        Ok(())
    }
}

fn external(
    objects: &[u32],
    own: &str,
    identity: impl Fn(u32) -> Option<(i32, String)>,
    parent_of: impl Fn(u32) -> Option<u32>,
) -> Result<Vec<u32>, Error> {
    if own.is_empty() {
        return Err(Error::Unavailable);
    }
    let mut included = Vec::new();
    for &object in objects {
        let Some((pid, bundle)) = identity(object) else {
            continue;
        };
        // WebKit playback can run in a service launched by launchd, outside
        // the process tree. Omit ambiguous shared services too.
        if object != 0
            && eligible(pid, &bundle, Some(own))
            && bundle != "com.apple.WebKit"
            && !bundle.starts_with("com.apple.WebKit.")
            && independent(pid.cast_unsigned(), &parent_of)
        {
            included.push(object);
        }
    }
    if included.is_empty() {
        return Err(Error::SourceLost);
    }
    Ok(included)
}

fn independent(mut pid: u32, parent_of: &impl Fn(u32) -> Option<u32>) -> bool {
    for _ in 0..32 {
        if pid == 1 {
            return true;
        }
        if pid == 0 || pid == std::process::id() {
            return false;
        }
        let Some(next) = parent_of(pid) else {
            return false;
        };
        pid = next;
    }
    false
}

fn parent(pid: u32) -> Option<u32> {
    let mut info = MaybeUninit::<libc::proc_bsdshortinfo>::uninit();
    let bytes = i32::try_from(size_of_val(&info)).ok()?;
    // SAFETY: the flavor requires one proc_bsdshortinfo. Only inspect a
    // complete response for the requested PID. No process paths are read.
    unsafe {
        let written = libc::proc_pidinfo(
            i32::try_from(pid).ok()?,
            libc::PROC_PIDT_SHORTBSDINFO,
            0,
            ptr::from_mut(&mut info).cast(),
            bytes,
        );
        if written != bytes {
            return None;
        }
        let info = info.assume_init();
        (info.pbsi_pid == pid).then_some(info.pbsi_ppid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_excludes_sideband_helpers_and_unidentified_clients_as_apps_change() {
        let own = "com.test.Sideband";
        let myself = i32::try_from(std::process::id()).unwrap();
        let identity = |id| {
            let (pid, bundle) = match id {
                2 => (myself, "com.unexpected"),
                3 => (myself + 3, "org.game"),
                4 => (myself + 4, "org.music"),
                5 => (myself + 5, "com.test.Sideband.helper"),
                6 => (myself + 6, "com.apple.WebKit.GPU"),
                7 => (myself + 7, "org.child"),
                8 => (myself + 8, "org.unreadable"),
                9 => (myself + 9, ""),
                10 => (myself + 10, own),
                _ => return None,
            };
            Some((pid, bundle.to_owned()))
        };
        let parent_of = |pid: u32| match pid.checked_sub(std::process::id())? {
            7 => Some(std::process::id() + 12),
            12 => Some(std::process::id()),
            8 => None,
            _ => Some(1),
        };
        let mix = |ids: &[u32]| external(ids, own, identity, parent_of);
        assert_eq!(mix(&[2, 3, 5]), Ok(vec![3]));
        assert_eq!(mix(&[2, 3, 4, 5, 6, 7, 8, 9, 10, 11]), Ok(vec![3, 4]));
        assert_eq!(mix(&[2, 4, 6, 8]), Ok(vec![4]));
        assert_eq!(mix(&[2, 5, 6, 7, 8, 9, 10, 11]), Err(Error::SourceLost));
        assert_eq!(
            external(&[3, 4], "", identity, parent_of),
            Err(Error::Unavailable)
        );
    }
}
