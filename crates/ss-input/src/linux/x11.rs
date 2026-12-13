use super::{SourceEvent, keys, unavailable};
use crate::{Code, Error, InputEvent, MouseButton, Trigger};
use std::{
    collections::{HashMap, hash_map::Entry},
    time::{Duration, Instant},
};
use x11rb::{
    connection::Connection,
    protocol::{
        Event,
        xinput::{self, ConnectionExt as _, XIEventMask},
        xkb::{self, ConnectionExt as _},
        xproto::ConnectionExt as _,
    },
    rust_connection::RustConnection,
};

pub(super) struct Source {
    connection: RustConnection,
    keys: HashMap<u32, Code>,
    held: Held,
    last_check: Instant,
}

const GUARD_INTERVAL: Duration = Duration::from_millis(250);

fn require_raw_grab_events(major: u16, minor: u16) -> Result<(), Error> {
    // XI 2.0 can drop raw releases while a game or menu owns a grab.
    if (major, minor) < (2, 1) {
        return Err(unavailable("XInput 2.1 or later is required"));
    }
    Ok(())
}

fn connect() -> Result<RustConnection, Error> {
    let (connection, _) = x11rb::connect(None).map_err(unavailable)?;
    let version = connection
        .xinput_xi_query_version(2, 2)
        .map_err(unavailable)?
        .reply()
        .map_err(unavailable)?;
    require_raw_grab_events(version.major_version, version.minor_version)?;
    Ok(connection)
}

pub(super) fn available() -> bool {
    connect().is_ok()
}

/// Only check keys and buttons whose raw press we saw. Physical-state reads
/// can repair a release but must never open the gate themselves.
#[derive(Default)]
struct Held {
    keys: HashMap<Code, u32>,
    buttons: HashMap<MouseButton, (xinput::DeviceId, u32)>,
}

impl Held {
    fn missing(
        &self,
        keymap: impl FnOnce() -> Result<[u8; 32], Error>,
        pointer: impl Fn(xinput::DeviceId) -> Result<Vec<u32>, Error>,
    ) -> Result<Vec<Trigger>, Error> {
        let mut missing = Vec::new();
        if !self.keys.is_empty() {
            let keys = keymap()?;
            for (&code, &detail) in &self.keys {
                if !key_down(&keys, detail) {
                    missing.push(Trigger::Key(code));
                }
            }
        }
        // A core QueryPointer mask stops at button 5. XIQueryPointer on
        // the event's master pointer includes side buttons 8 and 9.
        let mut masks = HashMap::new();
        for (&button, &(device, detail)) in &self.buttons {
            let mask = match masks.entry(device) {
                Entry::Occupied(entry) => entry.into_mut(),
                Entry::Vacant(entry) => entry.insert(pointer(device)?),
            };
            if !button_down(mask, detail) {
                missing.push(Trigger::Mouse(button));
            }
        }
        Ok(missing)
    }

    fn press(&mut self, trigger: Trigger, device: xinput::DeviceId, detail: u32) -> InputEvent {
        match trigger {
            Trigger::Key(code) => {
                self.keys.insert(code, detail);
                InputEvent::key_down(code)
            }
            Trigger::Mouse(button) => {
                self.buttons.insert(button, (device, detail));
                InputEvent::mouse_down(button)
            }
        }
    }

    fn release(&mut self, trigger: Trigger) -> InputEvent {
        match trigger {
            Trigger::Key(code) => {
                self.keys.remove(&code);
                InputEvent::key_up(code)
            }
            Trigger::Mouse(button) => {
                self.buttons.remove(&button);
                InputEvent::mouse_up(button)
            }
        }
    }
}

fn key_down(keys: &[u8], detail: u32) -> bool {
    keys.get((detail / 8) as usize)
        .is_some_and(|byte| byte & (1 << (detail % 8)) != 0)
}

fn button_down(buttons: &[u32], detail: u32) -> bool {
    buttons
        .get((detail / 32) as usize)
        .is_some_and(|word| word & (1 << (detail % 32)) != 0)
}

impl Source {
    pub fn open() -> Result<Self, Error> {
        let connection = connect()?;
        let xkb = connection
            .xkb_use_extension(1, 0)
            .map_err(unavailable)?
            .reply()
            .map_err(unavailable)?;
        if !xkb.supported {
            return Err(unavailable("XKB is unavailable"));
        }
        let mut source = Self {
            connection,
            keys: HashMap::new(),
            held: Held::default(),
            last_check: Instant::now(),
        };
        source.refresh_keys()?;
        for screen in &source.connection.setup().roots {
            source
                .connection
                .xinput_xi_select_events(
                    screen.root,
                    &[
                        xinput::EventMask {
                            deviceid: xinput::Device::ALL_MASTER.into(),
                            mask: vec![
                                XIEventMask::RAW_KEY_PRESS
                                    | XIEventMask::RAW_KEY_RELEASE
                                    | XIEventMask::RAW_BUTTON_PRESS
                                    | XIEventMask::RAW_BUTTON_RELEASE,
                            ],
                        },
                        xinput::EventMask {
                            deviceid: xinput::Device::ALL.into(),
                            mask: vec![XIEventMask::HIERARCHY],
                        },
                    ],
                )
                .map_err(unavailable)?
                .check()
                .map_err(unavailable)?;
        }
        source.connection.flush().map_err(unavailable)?;
        Ok(source)
    }

    fn refresh_keys(&mut self) -> Result<(), Error> {
        let names = self
            .connection
            .xkb_get_names(xkb::ID::USE_CORE_KBD.into(), xkb::NameDetail::KEY_NAMES)
            .map_err(unavailable)?
            .reply()
            .map_err(unavailable)?;
        self.keys.clear();
        for (offset, name) in names
            .value_list
            .key_names
            .unwrap_or_default()
            .iter()
            .enumerate()
        {
            if let Some(code) = keys::xkb_name(name.name) {
                self.keys.insert(
                    u32::from(names.first_key) + u32::try_from(offset).map_err(unavailable)?,
                    code,
                );
            }
        }
        Ok(())
    }

    pub fn poll(&mut self) -> Result<Vec<SourceEvent>, Error> {
        let mut events = Vec::new();
        // Read state before draining pending edges. A matching raw release
        // queued during the round trip takes the normal release-delay path.
        let mut missing = if self.last_check.elapsed() >= GUARD_INTERVAL {
            self.last_check = Instant::now();
            self.held.missing(
                || {
                    Ok(self
                        .connection
                        .query_keymap()
                        .map_err(unavailable)?
                        .reply()
                        .map_err(unavailable)?
                        .keys)
                },
                |device| {
                    Ok(self
                        .connection
                        .xinput_xi_query_pointer(self.connection.setup().roots[0].root, device)
                        .map_err(unavailable)?
                        .reply()
                        .map_err(unavailable)?
                        .buttons)
                },
            )?
        } else {
            Vec::new()
        };
        // Bound each batch so input floods cannot starve stop or release timers.
        for _ in 0..256 {
            let Some(event) = self.connection.poll_for_event().map_err(unavailable)? else {
                break;
            };
            let (trigger, device, detail, pressed) = match event {
                Event::XinputRawKeyPress(e) | Event::XinputRawKeyRelease(e) => {
                    let pressed = e.event_type == xinput::RAW_KEY_PRESS_EVENT;
                    if pressed && e.flags.contains(xinput::KeyEventFlags::KEY_REPEAT) {
                        continue;
                    }
                    let Some(&code) = self.keys.get(&e.detail) else {
                        continue;
                    };
                    (Trigger::Key(code), e.deviceid, e.detail, pressed)
                }
                Event::XinputRawButtonPress(e) | Event::XinputRawButtonRelease(e) => {
                    let pressed = e.event_type == xinput::RAW_BUTTON_PRESS_EVENT;
                    let Some(button) = mouse(e.detail) else {
                        continue;
                    };
                    (Trigger::Mouse(button), e.deviceid, e.detail, pressed)
                }
                Event::MappingNotify(_) | Event::XinputHierarchy(_) => {
                    self.held = Held::default();
                    missing.clear();
                    events.clear();
                    self.refresh_keys()?;
                    events.push(SourceEvent::Reset);
                    continue;
                }
                _ => continue,
            };
            missing.retain(|&t| t != trigger);
            let input = if pressed {
                self.held.press(trigger, device, detail)
            } else {
                self.held.release(trigger)
            };
            events.push(SourceEvent::Input(input));
        }
        // Repair lost modifiers before any fresh press can complete a
        // chord using one. An observed edge for that trigger won above.
        if !missing.is_empty() {
            let repairs = missing
                .into_iter()
                .map(|trigger| SourceEvent::Repair(self.held.release(trigger)));
            events.splice(..0, repairs);
        }
        Ok(events)
    }
}

fn mouse(detail: u32) -> Option<MouseButton> {
    let button = match detail {
        1 => MouseButton::Left,
        2 => MouseButton::Middle,
        3 => MouseButton::Right,
        8 => MouseButton::Mouse4,
        9 => MouseButton::Mouse5,
        _ => return None,
    };
    Some(button)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_raw_events_during_grabs() {
        assert!(matches!(
            require_raw_grab_events(2, 0),
            Err(Error::Unavailable(_))
        ));
        assert!(require_raw_grab_events(2, 1).is_ok());
        assert!(require_raw_grab_events(2, 2).is_ok());
    }

    #[test]
    fn keymap_and_pointer_masks_use_the_x11_detail() {
        // Key code 24 (Q) and the right-hand modifier at code 105.
        let mut keys = [0_u8; 32];
        keys[3] = 1;
        keys[13] = 2;
        assert!(key_down(&keys, 24));
        assert!(key_down(&keys, 105));
        assert!(!key_down(&keys, 25));
        assert!(!key_down(&keys, 255));
        assert!(button_down(&[1 << 9], 9));
        assert!(!button_down(&[1 << 9], 8));
        assert!(!button_down(&[], 9));
    }

    #[test]
    fn lost_ups_are_repaired_once_without_synthesizing_presses() {
        let mut held = Held::default();
        let key = Trigger::Key(Code::KeyQ);
        let button = Trigger::Mouse(MouseButton::Mouse5);
        held.press(key, 3, 24);
        held.press(button, 2, 9);
        let pointer = |device| {
            assert_eq!(device, 2);
            Ok(vec![1 << 9])
        };
        // Q is up, while an unrelated physical key and Mouse5 are held.
        let mut keys = [0; 32];
        keys[3] = 2;
        assert_eq!(held.missing(|| Ok(keys), pointer).unwrap(), [key]);
        assert_eq!(held.release(key), InputEvent::key_up(Code::KeyQ));
        assert_eq!(
            held.missing(|| panic!("no held keys"), pointer).unwrap(),
            []
        );
        assert_eq!(
            held.missing(|| panic!(), |_| Ok(vec![1 << 8])).unwrap(),
            [button]
        );
        assert_eq!(
            held.release(button),
            InputEvent::mouse_up(MouseButton::Mouse5)
        );
        assert_eq!(held.missing(|| panic!(), |_| panic!()).unwrap(), []);
    }

    #[test]
    fn wheel_events_are_not_side_buttons() {
        for code in 4..=7 {
            assert_eq!(mouse(code), None);
        }
        assert_eq!(mouse(9), Some(MouseButton::Mouse5));
    }

    // A separate client owns the keyboard grab. ButtonPress selection on
    // the mapped window under the pointer also creates an implicit grab
    // from mouse down to mouse up. Keep its connection alive during the test.
    fn game_window() -> RustConnection {
        use x11rb::protocol::xproto::{
            CreateWindowAux, EventMask, GrabMode, GrabStatus, WindowClass,
        };
        let (game, screen) = x11rb::connect(None).unwrap();
        let root = game.setup().roots[screen].root;
        let window = game.generate_id().unwrap();
        game.create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            window,
            root,
            0,
            0,
            100,
            100,
            0,
            WindowClass::INPUT_OUTPUT,
            x11rb::COPY_FROM_PARENT,
            &CreateWindowAux::new().event_mask(EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE),
        )
        .unwrap()
        .check()
        .unwrap();
        game.map_window(window).unwrap().check().unwrap();
        game.warp_pointer(x11rb::NONE, window, 0, 0, 0, 0, 30, 30)
            .unwrap()
            .check()
            .unwrap();
        assert_eq!(
            game.query_pointer(root).unwrap().reply().unwrap().child,
            window
        );
        let grab = game
            .grab_keyboard(
                false,
                window,
                x11rb::CURRENT_TIME,
                GrabMode::ASYNC,
                GrabMode::ASYNC,
            )
            .unwrap()
            .reply()
            .unwrap();
        assert_eq!(grab.status, GrabStatus::SUCCESS);
        game
    }

    fn poll_guard(raw: &mut Source) -> Vec<SourceEvent> {
        raw.last_check = Instant::now().checked_sub(GUARD_INTERVAL).unwrap();
        raw.poll().unwrap()
    }

    // Check the raw edges separately from the listener's PTT output. Then
    // replay the held state as though the raw up never reached the decoder.
    fn check_grabbed_press(raw: &mut Source, down: InputEvent) {
        assert!(
            raw.poll()
                .unwrap()
                .iter()
                .any(|event| matches!(event, SourceEvent::Input(input) if *input == down))
        );
        assert!(poll_guard(raw).is_empty());
    }

    fn check_grabbed_release(raw: &mut Source, up: InputEvent) {
        let held = std::mem::take(&mut raw.held);
        assert!(
            raw.poll()
                .unwrap()
                .iter()
                .any(|event| matches!(event, SourceEvent::Input(input) if *input == up))
        );
        raw.held = held;
        assert!(matches!(
            poll_guard(raw).as_slice(),
            [SourceEvent::Repair(input)] if *input == up
        ));
        assert!(poll_guard(raw).is_empty());
    }

    #[test]
    #[ignore = "requires an isolated Xvfb display and xdotool"]
    fn x11_native_key_mouse_capture_and_stop() {
        use super::super::{LinuxListener, Options, Selected, Shared};
        use crate::{Binding, Listener, PttEvent};
        use std::sync::mpsc;
        let _game = game_window();
        let mut raw = Source::open().unwrap();
        let listener = LinuxListener {
            shared: std::sync::Arc::new(Shared::default()),
            selected: Selected::X11,
            options: Options::default(),
        };
        let (sender, receiver) = mpsc::channel();
        let handle = listener
            .start(Box::new(move |event| {
                sender.send(event).unwrap();
            }))
            .unwrap();
        handle.update_bindings(&[Binding::key(Code::KeyQ)]).unwrap();
        handle.set_release_delay(Duration::ZERO).unwrap();
        let send = |args: &[&str]| {
            assert!(
                std::process::Command::new("xdotool")
                    .args(args)
                    .status()
                    .unwrap()
                    .success()
            );
        };
        send(&["keydown", "q"]);
        assert_eq!(
            receiver.recv_timeout(Duration::from_secs(3)).unwrap(),
            PttEvent::Pressed
        );
        check_grabbed_press(&mut raw, InputEvent::key_down(Code::KeyQ));
        send(&["keyup", "q"]);
        assert_eq!(
            receiver.recv_timeout(Duration::from_secs(3)).unwrap(),
            PttEvent::Released
        );
        check_grabbed_release(&mut raw, InputEvent::key_up(Code::KeyQ));
        handle
            .update_bindings(&[Binding::mouse(MouseButton::Mouse5)])
            .unwrap();
        send(&["mousedown", "9"]);
        assert_eq!(
            receiver.recv_timeout(Duration::from_secs(3)).unwrap(),
            PttEvent::Pressed
        );
        check_grabbed_press(&mut raw, InputEvent::mouse_down(MouseButton::Mouse5));
        send(&["mouseup", "9"]);
        assert_eq!(
            receiver.recv_timeout(Duration::from_secs(3)).unwrap(),
            PttEvent::Released
        );
        check_grabbed_release(&mut raw, InputEvent::mouse_up(MouseButton::Mouse5));
        send(&["mousedown", "9"]);
        assert_eq!(
            receiver.recv_timeout(Duration::from_secs(3)).unwrap(),
            PttEvent::Pressed
        );
        handle.stop().unwrap();
        assert_eq!(
            receiver.recv_timeout(Duration::from_secs(3)).unwrap(),
            PttEvent::Released
        );
        send(&["mouseup", "9"]);
        listener.cancel_capture().unwrap();
        assert_eq!(
            listener.capture_gesture(Duration::from_secs(1)),
            Err(Error::CaptureCancelled)
        );
        let capture = std::thread::spawn(move || listener.capture_gesture(Duration::from_secs(3)));
        std::thread::sleep(Duration::from_millis(200));
        send(&["key", "q"]);
        assert_eq!(capture.join().unwrap().unwrap(), Binding::key(Code::KeyQ));
    }
}
