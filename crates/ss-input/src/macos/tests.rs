use super::*;
use crate::{
    DEBOUNCE, ModifierSet, MouseButton, PttEvent,
    worker::testing::{CHECK, Edges, Player, Script},
};
use std::{cell::Cell, collections::VecDeque, thread, time::Instant};

type Step = crate::worker::testing::Step<Mac>;

/// A Mac behind the real source and the real worker loop. Each poll runs the
/// next step.
struct ScriptedTap {
    script: Script<Mac>,
    mac: Mac,
}
struct Mac {
    permitted: bool,
    secure: bool,
    overflow: bool,
    enabled: Cell<bool>,
    queue: VecDeque<native::Raw>,
    keys: HashSet<u16>,
    buttons: HashSet<u8>,
}
impl Mac {
    fn send(&mut self, kind: CGEventType, code: i64, flags: u64) {
        self.queue.push_back(native::Raw {
            kind,
            code,
            flags,
            repeat: false,
            at: Instant::now(),
        });
    }
    fn repeat(&mut self, code: i64) {
        self.send(CGEventType::KeyDown, code, 0);
        self.queue.back_mut().unwrap().repeat = true;
    }
}
impl Tap for ScriptedTap {
    fn permitted(&self) -> bool {
        self.mac.permitted
    }
    fn secure_input(&self) -> bool {
        self.mac.secure
    }
    fn poll(&mut self) {
        self.script.advance(&mut self.mac);
    }
    fn next(&mut self) -> Option<native::Raw> {
        self.mac.queue.pop_front()
    }
    fn overflowed(&mut self) -> bool {
        std::mem::take(&mut self.mac.overflow)
    }
    fn enable(&self) {
        self.mac.enabled.set(true);
    }
    fn key_down(&self, code: u16) -> bool {
        self.mac.keys.contains(&code)
    }
    fn mouse_down(&self, button: u8) -> bool {
        self.mac.buttons.contains(&button)
    }
}

fn running(binding: Binding) -> (Player, Edges) {
    Player::listening(&[binding], Duration::ZERO)
}
/// Run the real loop over `steps`, on a Mac with secure input off.
fn play(session: &mut Player, steps: Vec<Step>) -> Result<(), Error> {
    play_from(session, false, steps)
}
fn play_from(session: &mut Player, secure: bool, steps: Vec<Step>) -> Result<(), Error> {
    session.play(steps, |script| {
        Source::new(ScriptedTap {
            script,
            mac: Mac {
                permitted: true,
                secure,
                overflow: false,
                enabled: Cell::new(true),
                queue: VecDeque::new(),
                keys: HashSet::new(),
                buttons: HashSet::new(),
            },
        })
    })
}
fn drain(events: &Edges) -> Vec<PttEvent> {
    events.take()
}

#[test]
fn f13_and_mouse4_follow_the_shared_debounce_and_release_contract() {
    for (binding, down, up, code) in [
        (
            Binding::key(Code::F13),
            CGEventType::KeyDown,
            CGEventType::KeyUp,
            105,
        ),
        (
            Binding::mouse(MouseButton::Mouse4),
            CGEventType::OtherMouseDown,
            CGEventType::OtherMouseUp,
            3,
        ),
    ] {
        let (mut session, events) = running(binding);
        let released = events.clone();
        play(
            &mut session,
            vec![
                Box::new(move |mac| mac.send(down, code, 0)),
                Box::new(move |mac| {
                    assert_eq!(drain(&released), [PttEvent::Pressed]);
                    mac.send(up, code, 0);
                }),
                Box::new(|_| thread::sleep(DEBOUNCE)),
                Box::new(|_| {}),
            ],
        )
        .unwrap();
        assert_eq!(drain(&events), [PttEvent::Released]);
    }
}
#[test]
fn physical_checks_repair_a_lost_release_without_waiting_for_the_tap_to_fail() {
    for (binding, down, up, code) in [
        (
            Binding::key(Code::F13),
            CGEventType::KeyDown,
            CGEventType::KeyUp,
            105,
        ),
        (
            Binding::mouse(MouseButton::Mouse4),
            CGEventType::OtherMouseDown,
            CGEventType::OtherMouseUp,
            3,
        ),
    ] {
        let (mut session, events) = running(binding);
        let (held, lost) = (events.clone(), events.clone());
        play(
            &mut session,
            vec![
                Box::new(move |mac| {
                    mac.keys.insert(105);
                    mac.buttons.insert(3);
                    mac.send(down, code, 0);
                }),
                Box::new(|_| thread::sleep(CHECK)),
                Box::new(|_| {}),
                Box::new(move |mac| {
                    assert_eq!(drain(&held), [PttEvent::Pressed]);
                    // The keyboard or mouse disappeared while the binding was down.
                    mac.keys.clear();
                    mac.buttons.clear();
                    thread::sleep(CHECK);
                }),
                Box::new(|_| {}),
                Box::new(move |mac| {
                    assert_eq!(drain(&lost), [PttEvent::Released]);
                    mac.send(up, code, 0);
                    mac.send(down, code, 0);
                }),
            ],
        )
        .unwrap();
        assert_eq!(drain(&events), [PttEvent::Pressed]);
    }
}
#[test]
fn a_disabled_or_overflowing_tap_releases_and_only_a_fresh_press_reopens() {
    for overflow in [false, true] {
        let control = (1 << 18) | 1;
        let (mut session, events) = running(Binding::key(Code::ControlLeft));
        let held = events.clone();
        play(
            &mut session,
            vec![
                Box::new(move |mac| {
                    mac.keys.insert(59);
                    mac.send(CGEventType::FlagsChanged, 59, control);
                }),
                Box::new(move |mac| {
                    mac.overflow = overflow;
                    if !overflow {
                        mac.enabled.set(false);
                        mac.send(CGEventType::TapDisabledByTimeout, 0, 0);
                    }
                    // Whatever is queued behind the loss is stale.
                    mac.send(CGEventType::KeyDown, 105, control);
                }),
                Box::new(move |mac| mac.send(CGEventType::KeyDown, 105, control)),
                Box::new(move |mac| {
                    assert!(mac.enabled.get());
                    assert_eq!(drain(&held), [PttEvent::Pressed, PttEvent::Released]);
                    mac.send(CGEventType::FlagsChanged, 59, 0);
                    mac.send(CGEventType::FlagsChanged, 59, control);
                }),
            ],
        )
        .unwrap();
        assert_eq!(drain(&events), [PttEvent::Pressed]);
    }
}
#[test]
fn a_modifier_pressed_while_the_tap_was_disabled_needs_a_fresh_press() {
    let (mut session, events) = running(Binding::key(Code::ControlLeft));
    play(
        &mut session,
        vec![
            Box::new(|mac| mac.send(CGEventType::TapDisabledByTimeout, 0, 0)),
            Box::new(|mac| {
                mac.keys.insert(59);
                mac.send(CGEventType::LeftMouseDown, 0, (1 << 18) | 1);
            }),
        ],
    )
    .unwrap();
    assert_eq!(drain(&events), []);
}
#[test]
fn releasing_one_side_of_a_modifier_keeps_the_other() {
    let shift = 1 << 17;
    let (mut session, events) = running(Binding::key(Code::ShiftRight));
    let held = events.clone();
    play(
        &mut session,
        vec![
            Box::new(move |mac| {
                mac.send(CGEventType::FlagsChanged, 56, shift | 2);
                mac.send(CGEventType::FlagsChanged, 60, shift | 6);
                mac.send(CGEventType::FlagsChanged, 56, shift | 4);
            }),
            Box::new(|_| thread::sleep(DEBOUNCE)),
            Box::new(|_| {}),
            Box::new(move |mac| {
                assert_eq!(drain(&held), [PttEvent::Pressed]);
                mac.send(CGEventType::FlagsChanged, 60, 0);
            }),
            Box::new(|_| thread::sleep(DEBOUNCE)),
            Box::new(|_| {}),
        ],
    )
    .unwrap();
    assert_eq!(drain(&events), [PttEvent::Released]);
}
#[test]
fn capture_includes_modifier_held_before_the_tap_started() {
    let (mut session, captured) = Player::capturing(Duration::from_secs(5));
    play(
        &mut session,
        vec![Box::new(|mac| {
            mac.send(CGEventType::KeyDown, 105, (1 << 18) | 1);
        })],
    )
    .unwrap();
    assert_eq!(
        captured.recv().unwrap().unwrap(),
        Binding::key(Code::F13).with_modifiers(ModifierSet::CTRL)
    );
}
#[test]
fn modifier_capture_completes_on_release() {
    let (mut session, captured) = Player::capturing(Duration::from_secs(5));
    play(
        &mut session,
        vec![
            Box::new(|mac| mac.send(CGEventType::FlagsChanged, 54, (1 << 20) | 0x10)),
            Box::new(|mac| mac.send(CGEventType::FlagsChanged, 54, 0)),
        ],
    )
    .unwrap();
    assert_eq!(
        captured.recv().unwrap().unwrap(),
        Binding::key(Code::MetaRight)
    );
}
#[test]
fn a_cancelled_or_empty_capture_does_not_ask_for_permission() {
    let listener = MacListener::new();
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
fn secure_input_releases_at_once_and_resumes_without_a_restart() {
    let (mut session, events) = running(Binding::key(Code::F13));
    let paused = events.clone();
    let resumed = events.clone();
    play(
        &mut session,
        vec![
            Box::new(|mac| {
                mac.keys.insert(105);
                mac.send(CGEventType::KeyDown, 105, 0);
            }),
            Box::new(|mac| mac.secure = true),
            Box::new(move |mac| {
                assert_eq!(drain(&paused), [PttEvent::Pressed, PttEvent::Released]);
                // The up is never delivered. Anything else is discarded,
                // also when the queue overflows or macOS disables the tap.
                mac.keys.clear();
                mac.send(CGEventType::KeyDown, 105, 0);
                mac.send(CGEventType::TapDisabledByUserInput, 0, 0);
                mac.overflow = true;
                mac.enabled.set(false);
            }),
            Box::new(|_| thread::sleep(CHECK)),
            Box::new(|mac| mac.secure = false),
            Box::new(move |mac| {
                assert_eq!(drain(&resumed), [], "the pause must stay silent");
                assert!(mac.enabled.get(), "resuming turns the tap on again");
                mac.send(CGEventType::KeyDown, 105, 0);
            }),
        ],
    )
    .unwrap();
    assert_eq!(drain(&events), [PttEvent::Pressed]);
}
#[test]
fn a_key_held_through_secure_input_needs_a_fresh_press() {
    let (mut session, events) = running(Binding::key(Code::F13));
    let held = events.clone();
    play(
        &mut session,
        vec![
            Box::new(|mac| {
                mac.keys.insert(105);
                mac.send(CGEventType::KeyDown, 105, 0);
            }),
            Box::new(|mac| mac.secure = true),
            Box::new(|mac| mac.secure = false),
            Box::new(|mac| mac.repeat(105)),
            Box::new(|mac| {
                thread::sleep(CHECK);
                mac.repeat(105);
            }),
            Box::new(move |mac| {
                assert_eq!(drain(&held), [PttEvent::Pressed, PttEvent::Released]);
                // Released and pressed again, so it is still down.
                mac.send(CGEventType::KeyUp, 105, 0);
                mac.send(CGEventType::KeyDown, 105, 0);
            }),
        ],
    )
    .unwrap();
    assert_eq!(drain(&events), [PttEvent::Pressed]);
}
#[test]
fn a_key_first_pressed_during_secure_input_needs_a_fresh_press() {
    let control = (1 << 18) | 1;
    // A modifier shows up in the flags of every later event.
    let (mut session, events) = running(Binding::key(Code::ControlLeft));
    let held = events.clone();
    play(
        &mut session,
        vec![
            Box::new(|mac| mac.secure = true),
            Box::new(|mac| {
                mac.keys.insert(59);
            }),
            Box::new(|mac| mac.secure = false),
            Box::new(move |mac| mac.send(CGEventType::LeftMouseDown, 0, control)),
            Box::new(move |mac| {
                assert_eq!(drain(&held), []);
                mac.keys.clear();
                mac.send(CGEventType::FlagsChanged, 59, 0);
                mac.send(CGEventType::FlagsChanged, 59, control);
            }),
        ],
    )
    .unwrap();
    assert_eq!(drain(&events), [PttEvent::Pressed]);

    // The first event after the pause can itself be the fresh press.
    let (mut session, events) = running(Binding::key(Code::ControlLeft));
    play(
        &mut session,
        vec![
            Box::new(|mac| mac.secure = true),
            Box::new(|mac| mac.secure = false),
            Box::new(move |mac| mac.send(CGEventType::FlagsChanged, 59, control)),
        ],
    )
    .unwrap();
    assert_eq!(drain(&events), [PttEvent::Pressed]);

    // Another modifier held since the pause does not undo that press.
    let (mut session, events) = running(Binding::key(Code::ControlLeft));
    play(
        &mut session,
        vec![
            Box::new(|mac| mac.secure = true),
            Box::new(|mac| {
                mac.keys.insert(56);
            }),
            Box::new(|mac| mac.secure = false),
            Box::new(move |mac| {
                mac.send(CGEventType::FlagsChanged, 59, control | (1 << 17) | 2);
            }),
        ],
    )
    .unwrap();
    assert_eq!(drain(&events), [PttEvent::Pressed]);

    // An ordinary key only repeats.
    let (mut session, events) = running(Binding::key(Code::F13));
    play(
        &mut session,
        vec![
            Box::new(|mac| mac.secure = true),
            Box::new(|mac| {
                mac.keys.insert(105);
            }),
            Box::new(|mac| mac.secure = false),
            Box::new(|mac| mac.repeat(105)),
        ],
    )
    .unwrap();
    assert_eq!(drain(&events), []);
}
#[test]
fn a_listener_started_during_secure_input_recovers() {
    let (mut session, events) = running(Binding::mouse(MouseButton::Mouse4));
    play_from(
        &mut session,
        true,
        vec![
            Box::new(|mac| {
                thread::sleep(CHECK);
                // Mouse input still arrives while keys are withheld.
                mac.send(CGEventType::OtherMouseDown, 3, 0);
                mac.send(CGEventType::OtherMouseUp, 3, 0);
            }),
            Box::new(|mac| mac.secure = false),
            Box::new(|mac| mac.send(CGEventType::OtherMouseDown, 3, 0)),
        ],
    )
    .unwrap();
    assert_eq!(drain(&events), [PttEvent::Pressed]);
}
#[test]
fn a_paused_listener_can_be_stopped() {
    // Sideband stops it when one of its own password fields has focus.
    let (mut session, events) = running(Binding::key(Code::F13));
    assert_eq!(
        play_from(&mut session, true, vec![Box::new(|_| {})]),
        Ok(())
    );
    session.close(&Ok(()));
    assert_eq!(drain(&events), []);
}
#[test]
fn losing_permission_stops_the_listener_also_during_secure_input() {
    for secure in [false, true] {
        let (mut session, events) = running(Binding::key(Code::F13));
        let result = play(
            &mut session,
            vec![
                Box::new(|mac| {
                    mac.keys.insert(105);
                    mac.send(CGEventType::KeyDown, 105, 0);
                }),
                Box::new(move |mac| mac.secure = secure),
                Box::new(|mac| {
                    mac.permitted = false;
                    thread::sleep(CHECK);
                }),
                Box::new(|_| {}),
            ],
        );
        assert_eq!(result, Err(native::permission_error()));
        session.close(&result);
        assert_eq!(drain(&events), [PttEvent::Pressed, PttEvent::Released]);
    }
}
#[test]
fn a_disabled_tap_that_meets_secure_input_does_not_stop_the_listener() {
    let (mut session, events) = running(Binding::key(Code::F13));
    play(
        &mut session,
        vec![
            Box::new(|mac| {
                mac.secure = true;
                mac.enabled.set(false);
                mac.send(CGEventType::TapDisabledByUserInput, 0, 0);
            }),
            Box::new(|mac| mac.secure = false),
            Box::new(|mac| mac.send(CGEventType::KeyDown, 105, 0)),
        ],
    )
    .unwrap();
    assert_eq!(drain(&events), [PttEvent::Pressed]);
}
#[test]
fn capture_ends_without_a_shortcut_when_secure_input_starts() {
    let (mut session, captured) = Player::capturing(Duration::from_secs(5));
    let ended = play(
        &mut session,
        vec![
            Box::new(|mac| mac.send(CGEventType::FlagsChanged, 59, (1 << 18) | 1)),
            Box::new(|mac| mac.secure = true),
            Box::new(|mac| mac.send(CGEventType::FlagsChanged, 59, 0)),
        ],
    );
    assert_eq!(ended, Err(Error::SecureInput));
    session.close(&ended);
    assert_eq!(captured.recv().unwrap(), Err(Error::SecureInput));
}
