//! Linux input listeners with explicit evdev opt-in.

mod evdev;
mod keys;
pub mod portal;
mod x11;

use std::{collections::HashSet, thread, time::Duration};

use crate::{
    Binding, Error, Trigger,
    listener::{Caps, Handle, Handler, Listener},
    worker::{self, Slot, SourceEvent},
};

/// Linux listener. Clones share one running/capture lease.
#[derive(Clone)]
pub struct LinuxListener {
    slot: Slot,
    selected: Selected,
    options: Options,
}

impl LinuxListener {
    /// Detect the current session without opening input devices or requesting consent.
    #[must_use]
    pub fn new(options: Options) -> Self {
        let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
        let selected = select(
            wayland,
            !wayland && std::env::var_os("DISPLAY").is_some() && x11::available(),
            options.allow_evdev,
            portal::available,
        );
        Self {
            slot: Slot::default(),
            selected,
            options,
        }
    }

    fn open(&self) -> impl FnOnce() -> Result<Source, Error> + Send + 'static {
        let (selected, options) = (self.selected, self.options.clone());
        move || Source::open(selected, options)
    }
}

impl Listener for LinuxListener {
    fn backend_name(&self) -> &'static str {
        match self.selected {
            Selected::X11 => "X11 XI2",
            Selected::Evdev => "Linux evdev",
            Selected::Portal => "Wayland GlobalShortcuts portal",
            Selected::Unavailable => "Unavailable",
        }
    }

    fn capabilities(&self) -> Caps {
        match self.selected {
            Selected::X11 => passive_caps(),
            Selected::Evdev => {
                let mut caps = passive_caps();
                caps.needs_permission = Some(crate::Permission::InputGroup);
                caps.limitations.push("Opt-in evdev access can read every key in every application. Grant input-group access only if you accept this.".to_owned());
                caps
            }
            Selected::Portal => Caps {
                mouse_buttons: false, passthrough: false, needs_permission: None,
                binding_set_by_system: true,
                limitations: vec!["The compositor owns these shortcuts. KDE/GNOME may consume them; Hyprland requires a pass-through bindn configuration.".to_owned()],
            },
            Selected::Unavailable => Caps::none(),
        }
    }

    fn start(&self, handler: Handler) -> Result<Handle, Error> {
        self.slot.start(handler, self.open())
    }

    fn capture_gesture(&self, timeout: Duration) -> Result<Binding, Error> {
        self.slot.capture(timeout, self.open())
    }

    fn cancel_capture(&self) -> Result<(), Error> {
        self.slot.cancel_capture();
        Ok(())
    }
}

#[derive(Clone, Default)]
/// Linux input preferences. evdev is never enabled implicitly.
pub struct Options {
    /// Allow reading all system input devices when the Wayland portal is missing.
    pub allow_evdev: bool,
    /// Portal shortcut preferences and action callbacks.
    pub portal: portal::Options,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Selected {
    X11,
    Portal,
    Evdev,
    Unavailable,
}

fn select(wayland: bool, x11: bool, evdev: bool, portal: impl FnOnce() -> bool) -> Selected {
    if wayland {
        if portal() {
            Selected::Portal
        } else if evdev {
            Selected::Evdev
        } else {
            Selected::Unavailable
        }
    } else if x11 {
        Selected::X11
    } else {
        Selected::Unavailable
    }
}

fn passive_caps() -> Caps {
    Caps {
        mouse_buttons: true,
        passthrough: true,
        needs_permission: None,
        binding_set_by_system: false,
        limitations: Vec::new(),
    }
}

enum Source {
    X11(Box<x11::Source>),
    Evdev(evdev::Source),
    Portal(portal::Source),
}
impl Source {
    fn open(selected: Selected, options: Options) -> Result<Self, Error> {
        match selected {
            Selected::X11 => x11::Source::open().map(Box::new).map(Self::X11),
            Selected::Evdev => evdev::Source::open().map(Self::Evdev),
            Selected::Portal => portal::Source::open(options.portal).map(Self::Portal),
            Selected::Unavailable => {
                Err(Error::Unavailable(Caps::UNAVAILABLE_LIMITATION.to_owned()))
            }
        }
    }
}
impl worker::Source for Source {
    fn poll(&mut self) -> Result<Vec<SourceEvent>, Error> {
        thread::sleep(Duration::from_millis(5));
        match self {
            Self::X11(source) => source.poll(),
            Self::Evdev(source) => source.poll(),
            Self::Portal(source) => source.poll(),
        }
    }
    fn released(&mut self, held: &HashSet<Trigger>) -> Result<Vec<Trigger>, Error> {
        match self {
            Self::X11(source) => source.released(held),
            Self::Evdev(source) => Ok(source.released(held)),
            Self::Portal(source) => Ok(source.released(held)),
        }
    }
    fn system_binding(&self) -> Option<Binding> {
        matches!(self, Self::Portal(_)).then(|| Binding::key(portal::STAND_IN))
    }
}
fn unavailable(error: impl std::fmt::Display) -> Error {
    Error::Unavailable(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wayland_never_falls_back_to_xwayland_or_implicit_evdev() {
        assert!(select(true, true, false, || false) == Selected::Unavailable);
        assert!(select(true, true, true, || false) == Selected::Evdev);
        assert!(select(true, true, true, || true) == Selected::Portal);
        assert!(
            select(false, true, false, || panic!("portal must not be probed")) == Selected::X11
        );
        assert!(select(false, false, true, || false) == Selected::Unavailable);
    }
}
