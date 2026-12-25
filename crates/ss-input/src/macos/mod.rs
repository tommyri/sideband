//! Listen-only macOS push-to-talk. Input Monitoring is requested only by
//! start/capture; capability queries never prompt. Recheck on app focus.
//! The shared worker's thread owns the event tap. Secure input pauses a
//! running listener; losing the permission stops it.
mod keys;
mod native;

use crate::{
    Binding, Code, Error, InputEvent, Permission, Trigger,
    listener::{Caps, Handle, Handler, Listener},
    worker::{self, Slot, SourceEvent},
};
use objc2_core_graphics::CGEventType;
use std::{collections::HashSet, time::Duration};

/// Native macOS input listener. Clones share one running/capture reservation.
#[derive(Clone, Default)]
pub struct MacListener {
    slot: Slot,
}
impl MacListener {
    /// Construct without opening a tap or prompting for permission.
    pub fn new() -> Self {
        Self::default()
    }
}
impl Listener for MacListener {
    fn backend_name(&self) -> &'static str {
        "macOS CGEventTap"
    }

    fn capabilities(&self) -> Caps {
        let mut caps = Caps { mouse_buttons: true, passthrough: true,
            needs_permission: (!native::permitted()).then_some(Permission::InputMonitoring),
            binding_set_by_system: false,
            limitations: vec!["Secure input suspends global push-to-talk. Fn and media keys are not bindable; Caps Lock follows its locked state.".into()] };
        if native::secure_input() {
            caps.limitations.push("Secure input is currently active. Leave the secure field before starting push-to-talk.".into());
        }
        caps
    }
    fn start(&self, handler: Handler) -> Result<Handle, Error> {
        self.slot.start(handler, open)
    }
    fn capture_gesture(&self, timeout: Duration) -> Result<Binding, Error> {
        self.slot.capture(timeout, open)
    }
    fn cancel_capture(&self) -> Result<(), Error> {
        self.slot.cancel_capture();
        Ok(())
    }
}

/// What the source reads from macOS, so tests can script it.
trait Tap {
    fn permitted(&self) -> bool;
    fn secure_input(&self) -> bool;
    /// Wait briefly for input, then queue what arrived.
    fn poll(&mut self);
    fn next(&mut self) -> Option<native::Raw>;
    /// Whether the queue dropped input since the last check.
    fn overflowed(&mut self) -> bool;
    fn enable(&self);
    fn key_down(&self, code: u16) -> bool;
    fn mouse_down(&self, button: u8) -> bool;
}

struct Source<T> {
    tap: T,
    /// The next event is the first since a pause or a loss.
    resumed: bool,
}
impl<T> Source<T> {
    fn new(tap: T) -> Self {
        Self {
            tap,
            resumed: false,
        }
    }
}
fn open() -> Result<Source<native::Tap>, Error> {
    native::Tap::open().map(Source::new)
}

impl<T: Tap> worker::Source for Source<T> {
    fn authorize() -> Result<(), Error> {
        native::require_permission()
    }
    fn poll(&mut self) -> Result<Vec<SourceEvent>, Error> {
        self.tap.poll();
        let mut events = Vec::new();
        let mut lost = self.tap.overflowed();
        while !lost && let Some(raw) = self.tap.next() {
            if matches!(
                raw.kind,
                CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput
            ) {
                lost = true;
            } else {
                decode(raw, std::mem::take(&mut self.resumed), &mut events);
            }
        }
        if lost {
            while self.tap.next().is_some() {}
            events.push(SourceEvent::Reset);
        }
        Ok(events)
    }
    fn released(&mut self, held: &HashSet<Trigger>) -> Result<Vec<Trigger>, Error> {
        Ok(held
            .iter()
            .copied()
            .filter(|&trigger| !match trigger {
                Trigger::Key(code) => {
                    keys::position(code).is_some_and(|code| self.tap.key_down(code))
                }
                Trigger::Mouse(button) => self.tap.mouse_down(keys::button_number(button)),
            })
            .collect())
    }
    fn health(&self) -> Result<(), Error> {
        if self.tap.permitted() {
            Ok(())
        } else {
            Err(native::permission_error())
        }
    }
    fn paused(&self) -> bool {
        self.tap.secure_input()
    }
    fn resume(&mut self) {
        self.resumed = true;
        // macOS may have disabled the tap, and a pause discards that notice.
        self.tap.enable();
    }
}

/// Every event lists the modifiers that are down, including those pressed
/// before the tap could see them. On the first event after a pause or a loss,
/// only the modifier it reports can be a fresh press.
fn decode(raw: native::Raw, resumed: bool, events: &mut Vec<SourceEvent>) {
    let key = u16::try_from(raw.code).ok().and_then(keys::key);
    let changed = key.filter(|_| raw.kind == CGEventType::FlagsChanged);
    for (code, down) in keys::modifiers(raw.flags) {
        events.push(if down && resumed && changed != Some(code) {
            SourceEvent::AlreadyDown(Trigger::Key(code))
        } else {
            SourceEvent::Input(InputEvent::key(code, down), raw.at)
        });
    }
    let event = match raw.kind {
        CGEventType::KeyDown if !raw.repeat => key.map(InputEvent::key_down),
        CGEventType::KeyUp => key.map(InputEvent::key_up),
        CGEventType::FlagsChanged if key == Some(Code::CapsLock) => {
            Some(InputEvent::key(Code::CapsLock, raw.flags & (1 << 16) != 0))
        }
        CGEventType::LeftMouseDown | CGEventType::RightMouseDown | CGEventType::OtherMouseDown => {
            keys::mouse(raw.code).map(InputEvent::mouse_down)
        }
        CGEventType::LeftMouseUp | CGEventType::RightMouseUp | CGEventType::OtherMouseUp => {
            keys::mouse(raw.code).map(InputEvent::mouse_up)
        }
        _ => None,
    };
    events.extend(event.map(|event| SourceEvent::Input(event, raw.at)));
}

#[cfg(test)]
mod tests;
