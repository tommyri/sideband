//! Passive Windows push-to-talk through Raw Input. The shared worker's thread
//! owns a message-only window; no hotkey is registered and every event keeps
//! flowing to the focused application.
//!
//! Raw Input only sends edges, so held inputs are compared with
//! `GetAsyncKeyState`. That call reads up when it fails: on a lock or
//! elevation screen, and while a window running as administrator has focus.
//! Raw Input stops in the same places, so up means release there.
//!
//! Up means nothing right after a press. Windows runs low-level hooks before
//! it updates the state, and a hook that swallows the input keeps it up for
//! good. So an up reading ends a hold only after a down reading, or once the
//! input sent no down event for [`STATE_LAG`].

mod keys;
mod native;

use std::{
    collections::{HashMap, HashSet},
    thread,
    time::{Duration, Instant},
};

use crate::{
    Binding, Error, InputEvent, Trigger,
    listener::{Caps, Handle, Handler, Listener},
    worker::{self, Slot, SourceEvent},
};

/// Longer than a low-level hook may take (1 second), and than the slowest
/// delay before a held key repeats (about 1 second).
const STATE_LAG: Duration = Duration::from_millis(1200);

/// Whether this process runs as administrator.
#[must_use]
pub fn elevated() -> bool {
    native::elevated()
}

/// Native Windows Raw Input listener. Clones share one running/capture lease.
#[derive(Clone, Default)]
pub struct WinListener {
    slot: Slot,
}

impl WinListener {
    /// Construct without creating a window or registering a device.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl Listener for WinListener {
    fn backend_name(&self) -> &'static str {
        "Windows Raw Input"
    }

    fn capabilities(&self) -> Caps {
        let mut caps = Caps {
            mouse_buttons: true,
            passthrough: true,
            needs_permission: None,
            binding_set_by_system: false,
            limitations: Vec::new(),
        };
        if let Some(application) = native::elevated_foreground() {
            caps.limitations.push(format!(
                "Push-to-talk cannot see input while {application} runs as administrator unless Sideband also runs as administrator."
            ));
        }
        caps
    }

    fn start(&self, handler: Handler) -> Result<Handle, Error> {
        self.slot.start(handler, Source::open)
    }

    fn capture_gesture(&self, timeout: Duration) -> Result<Binding, Error> {
        self.slot.capture(timeout, Source::open)
    }

    fn cancel_capture(&self) -> Result<(), Error> {
        self.slot.cancel_capture();
        Ok(())
    }
}

struct Source {
    window: native::RawWindow,
    pressed: VirtualKeys,
}

impl Source {
    fn open() -> Result<Self, Error> {
        Ok(Self {
            window: native::RawWindow::open()?,
            pressed: VirtualKeys::default(),
        })
    }
}

impl worker::Source for Source {
    const STATE_LAG: Duration = STATE_LAG;

    fn poll(&mut self) -> Result<Vec<SourceEvent>, Error> {
        thread::sleep(Duration::from_millis(5));
        let mut raw = Vec::new();
        self.window.poll(&mut raw)?;
        let mut events = Vec::new();
        let now = Instant::now();
        for input in raw {
            for (event, virtual_key) in decode(input) {
                self.pressed.observe(event, virtual_key);
                events.push(SourceEvent::Input(event, now));
            }
        }
        Ok(events)
    }

    fn released(&mut self, held: &HashSet<Trigger>) -> Result<Vec<Trigger>, Error> {
        Ok(self.pressed.released(held, native::key_down))
    }
}

fn decode(input: native::Raw) -> Vec<(InputEvent, i32)> {
    match input {
        native::Raw::Keyboard(keyboard) => {
            keys::keyboard(keyboard.MakeCode, keyboard.Flags, keyboard.VKey)
                .into_iter()
                .collect()
        }
        native::Raw::Mouse(mouse) => {
            // SAFETY: RAWMOUSE's active anonymous member is always the
            // documented button flags/data pair for mouse input.
            let flags = unsafe { mouse.Anonymous.Anonymous.usButtonFlags };
            keys::mouse(flags).collect()
        }
    }
}

/// The virtual key that each input reported when it was last pressed.
#[derive(Default)]
struct VirtualKeys(HashMap<Trigger, i32>);

impl VirtualKeys {
    fn observe(&mut self, event: InputEvent, virtual_key: i32) {
        match event {
            InputEvent::Key {
                code,
                pressed: true,
            } => {
                self.0.insert(Trigger::Key(code), virtual_key);
            }
            InputEvent::Mouse {
                button,
                pressed: true,
            } => {
                self.0.insert(Trigger::Mouse(button), virtual_key);
            }
            _ => {}
        }
    }

    fn released(&self, held: &HashSet<Trigger>, down: impl Fn(i32) -> bool) -> Vec<Trigger> {
        held.iter()
            .copied()
            .filter(|trigger| {
                let reported = self.0.get(trigger).copied();
                let numpad = match trigger {
                    Trigger::Key(code) => keys::numpad(*code),
                    Trigger::Mouse(_) => None,
                };
                !reported
                    .into_iter()
                    .chain(numpad.into_iter().flatten())
                    .any(&down)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Code, MouseButton, PttEvent};
    use std::sync::mpsc;
    use windows::Win32::UI::{
        Input::KeyboardAndMouse::{
            INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE,
            SendInput, VIRTUAL_KEY,
        },
        WindowsAndMessaging::GetForegroundWindow,
    };

    #[test]
    fn a_cancelled_or_empty_capture_opens_no_window() {
        let listener = WinListener::new();
        listener.cancel_capture().unwrap();
        assert_eq!(
            listener.capture_gesture(Duration::from_secs(1)),
            Err(Error::CaptureCancelled)
        );
        assert_eq!(
            listener.capture_gesture(Duration::ZERO),
            Err(Error::CaptureTimeout)
        );
    }

    #[test]
    fn held_inputs_are_checked_with_the_virtual_key_of_their_press() {
        let key = Trigger::Key(Code::ControlRight);
        let button = Trigger::Mouse(MouseButton::Mouse5);
        let mut pressed = VirtualKeys::default();
        for (event, virtual_key) in keys::keyboard(0x1d, 0x02, 0x11)
            .into_iter()
            .chain(keys::mouse(0x0100))
        {
            pressed.observe(event, virtual_key);
        }
        let held = HashSet::from([key, button]);
        assert_eq!(pressed.released(&held, |_| true), []);
        assert_eq!(pressed.released(&held, |vk| vk == 0xa3), [button]);
        assert_eq!(pressed.released(&held, |vk| vk == 0x06), [key]);
        assert_eq!(pressed.released(&held, |_| false).len(), 2);
        assert_eq!(pressed.released(&HashSet::new(), |_| false), []);
        // Raw Input can name a numpad key by its other NumLock state.
        let numpad = Trigger::Key(Code::Numpad1);
        if let Some((event, virtual_key)) = keys::keyboard(0x4f, 0, 0x23) {
            pressed.observe(event, virtual_key);
        }
        let held = HashSet::from([numpad]);
        assert_eq!(pressed.released(&held, |vk| vk == 0x61), []);
        assert_eq!(pressed.released(&held, |vk| vk == 0x23), []);
        assert_eq!(pressed.released(&held, |vk| vk == 0x62), [numpad]);
        // An input without a known virtual key cannot be confirmed as held.
        let unknown = Trigger::Key(Code::KeyV);
        assert_eq!(
            pressed.released(&HashSet::from([unknown]), |_| true),
            [unknown]
        );
    }

    #[test]
    fn send_input_reaches_raw_input_on_interactive_ci() {
        if std::env::var_os("CI").is_none() {
            return;
        }
        // SAFETY: read-only desktop query. A null foreground HWND means the
        // runner has no interactive window station, which the task permits us
        // to skip.
        if unsafe { GetForegroundWindow() }.0.is_null() {
            eprintln!("skipping SendInput check: no interactive window station");
            return;
        }
        let listener = WinListener::new();
        let (sent, received) = mpsc::channel();
        let handle = listener
            .start(Box::new(move |event| sent.send(event).unwrap()))
            .unwrap();
        handle.update_bindings(&[Binding::key(Code::KeyV)]).unwrap();
        let input = |flags| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0),
                    wScan: 0x2f,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let events = [
            input(KEYEVENTF_SCANCODE),
            input(KEYEVENTF_SCANCODE | KEYEVENTF_KEYUP),
        ];
        // SAFETY: `events` is a live, correctly sized INPUT array.
        let sent = unsafe {
            SendInput(
                &events,
                i32::try_from(std::mem::size_of::<INPUT>()).unwrap(),
            )
        };
        if sent == 0 {
            eprintln!("skipping SendInput check: injection unavailable in this session");
            return;
        }
        assert_eq!(sent, 2);
        assert_eq!(
            received.recv_timeout(Duration::from_secs(1)).unwrap(),
            PttEvent::Pressed
        );
        assert_eq!(
            received.recv_timeout(Duration::from_secs(1)).unwrap(),
            PttEvent::Released
        );
        handle.stop().unwrap();
    }
}
