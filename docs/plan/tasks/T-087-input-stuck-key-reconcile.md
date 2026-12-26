# T-087 — Push-to-talk cannot stick: XI 2.1 and physical-state reconcile

Status: awaiting-acceptance
Phase: 3
Size: S
Depends on: T-048, T-049, T-050
Paths: `crates/ss-input/src/state.rs`, `crates/ss-input/src/worker.rs`, `crates/ss-input/src/linux/`, `crates/ss-input/src/macos/`, `crates/ss-input/src/windows/`, `crates/ss-input/README.md`, `crates/ss-input/linux.md`, `docs/plan/tasks/T-058-global-app-shortcuts.md`

## Goal
A missed key-up never leaves the microphone open.

The 2026-11-09 review at `d861a0a` identified the following failure modes.
Installed builds on each OS are required for final acceptance.

## Scope
- The original X11 backend negotiated XInput 2.0. Per the XI2 protocol, 2.0 clients
  receive raw events only while the device is ungrabbed; 2.1 and later
  always receive them. A Mouse4/5 press over a window that selects
  ButtonPress starts an implicit grab and the raw release is filtered;
  keyboard grabs (fullscreen SDL games, menus, lockers) drop both edges.
  Call `xi_query_version(2, 2)`, require a reply of at least 2.1 and report
  the backend as unavailable otherwise.
- Add an X11 physical-state guard that periodically checks
  `XIQueryPointer`/`QueryKeymap`, like the Windows `StuckGuard`, that
  releases a held binding whose key is physically up.
- macOS previously reconciled only on tap-disable or overflow. Add the same periodic
  check so a key-up lost across sleep with no lock screen is released.
- If the input source becomes unreliable, close transmission immediately.
  Discard stale events and require a fresh press after recovery. Preserve
  normal release-tail behavior for an ordinary observed key-up.
- Windows, reported and not confirmed: a key swallowed by AutoHotkey or
  PowerToys still reaches Raw Input while `GetAsyncKeyState` reports it up,
  so `StuckGuard` would synthesise a release every 250 ms and PTT would
  flap. Raw-input registration is per process and tao/winit may register
  too; `RIDEV_REMOVE` on drop removes it for the process. Test both in the
  packaged app and fix what reproduces.

## Out of scope
Wayland portal behaviour (T-050 acceptance matrix).

## Acceptance criteria
- In Xvfb, a client window selects ButtonPress and grabs the keyboard.
  The listener sees both edges during each grab.
- Unit tests cover a held binding followed by physical-up, device removal,
  interrupted input and recovery. Each loss yields one release. Repeated
  polls and a delayed event cannot open transmission again.
- Rows added to the T-058 manual matrix for grab scenarios and sleep.
- On installed builds exercise keyboard and mouse, focus changes, sleep,
  device removal and the platform-specific grabs or remaps above. A second
  client confirms speech stops and stays off until the next deliberate
  press. Record backend, build and observations in [ACCEPTANCE.md](ACCEPTANCE.md)
  and these notes. Keep untested platforms open.

## Notes from implementation

### 13 December 2026

- X11 requests XI 2.2 and checks for at least 2.1 during detection and
  startup. It queries held keys and buttons every 250 ms. Device hierarchy
  and mapping changes clear the pending batch and reset the listener.
  macOS checks held inputs on the existing 250 ms health timer and after
  tap recovery. Neither backend infers a new press from a state query.
- A repaired up closes the last held chord immediately. Another valid
  chord keeps the gate open. An ordinary observed up retains its configured
  tail. Tests cover modifiers, two bindings, keyboard and mouse loss,
  suppression, repeated checks, late releases and a subsequent fresh press.
- On macOS, `cargo test -p ss-input` passed 42 unit tests and one doctest.
  Strict Clippy passed for the host and the Linux GNU and Windows MSVC
  x86-64 targets, including test code.
- On Linux, a network-disabled container ran the input and core crates
  with Rust 1.99.1. All 38 standard input tests and the doctest passed.
  The two normally ignored tests passed separately under `dbus-run-session`
  and `xvfb-run`. The Xvfb test uses a second client with a mapped window,
  a keyboard grab and an implicit Mouse5 grab. It checks raw edges and
  replays a missed up against the live keymap and pointer state. Requesting
  XI 2.0 in an isolated copy timed out on the grabbed key press. The final
  version passed three consecutive runs.

### 25 December 2026

- One worker (`crates/ss-input/src/worker.rs`) now runs all three systems
  ([#274](https://github.com/tommyri/sideband/issues/274)). Each check reads
  the physical state before it takes queued edges. An observed release keeps
  the listener's delay; a missed one skips it.
- The desktop app sets the listener's delay to zero, and the voice session
  adds the configured release delay (150 ms by default) after every release.
  So "immediately" in the notes above means the listener's `Released`. The
  microphone stays open for up to 250 ms until the check, plus that delay.
- Windows now repairs a missed release like macOS and Linux. Before, its
  check sent an ordinary up, which waited for the 30 ms debounce and could
  complete a shortcut capture. `GetAsyncKeyState` reads up when it fails: on
  another desktop, such as the lock or elevation screen, and when a window
  running as administrator has focus. Raw Input is silent there too, so
  releasing is right.
- Windows runs low-level hooks before it updates that state, for up to one
  second per hook, and a hook that swallows the input keeps it up for good.
  An up reading therefore ends a hold only after a down reading, or when the
  input sent no down event for 1.2 seconds. The worker asks on every pass
  until it reads down, normally within milliseconds. So one early reading
  cannot end a press, and a normal missed release still closes at the next
  check.
- A key swallowed by AutoHotkey or PowerToys, if it reads up as reported,
  stays open while it repeats. Only the last key pressed repeats, so pressing
  another key, or holding a swallowed mouse button, closes the microphone
  1.2 seconds after the last event. Nothing tells that hold from a missed
  release. Restoring the debounce would not have helped: it is shorter than
  the wait before the first repeat, and buttons never repeat.
- A numpad key counts as down under its virtual key for either NumLock state.

### 26 December 2026

- Tried on a Windows 11 PC (build 26300, not elevated) at `961420b5`. The
  `ss-input` tests passed, including the one that sends real input.
- A console probe printed every edge while a person pressed, without a
  release delay. V, Mouse4 and Mouse5 held for over 5 seconds gave one press
  and one release each. 82 quick taps all closed again. V stayed open while
  other keys were pressed, and so did Numpad 1 with NumLock on and off.
- With V held, Win+L gave a release about 0.2 seconds after the lock screen
  appeared, and nothing more after sign-in. The elevation prompt gave a
  release within 0.2 seconds, and a new press on return because V was still
  held.
- In a release build of the app with Mouse5 and the 150 ms release delay,
  voice packets reached a local server for all 15 presses and at no other
  time. They started 26 to 45 ms after the press and ended 188 to 225 ms
  after the release.
- Not tried: a release missed during sleep, a release delay of 0 ms in the
  app, and remapped inputs. Nobody listened at the other end, and the window
  in front was not recorded.

### Outstanding installed checks

All three [platform cells](ACCEPTANCE.md) remain open. Use the
[T-058 matrix](T-058-global-app-shortcuts.md#manual-acceptance-matrix)
with an installed build and a listening peer. Record the build, OS, backend,
hardware, focus and sleep transitions, unplug behavior and remote audio
here. Reproduce the remapping and registration reports in the packaged app
before working around either.
