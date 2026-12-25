# ss-input

Push-to-talk bindings that still reach the focused game. Decision D8: one
raw listener per operating system (Windows Raw Input, a listen-only macOS
event tap, X11 XInput2, the Wayland GlobalShortcuts portal, opt-in evdev),
not a hotkey registration API.

Bindings, capture gestures and the press/release state machine are
platform-independent. One worker (`src/worker.rs`) runs sessions, commands,
pauses and release recovery for every system. A backend is only its event
source: it reports edges and which held inputs are physically up. A check
every 250 ms finds lost releases; the app's release delay follows as usual.
`Backend::detect` picks the backend. Linux details: [linux.md](linux.md).

Windows uses Raw Input for keyboard and mouse on a dedicated thread's
message-only window. It maps physical scan codes, preserves left/right
modifiers and supports Mouse4/5. It never registers or consumes a hotkey. An
input that never reads down counts as released 1.2 s after its last event. A
non-elevated client cannot observe an elevated foreground application.

macOS asks for Input Monitoring at start/capture, never during detection.
The tap uses a bounded event ring. Revocation and secure input force release
and appear in `Handle::status`. Recheck access on app focus.
Keep blocking controls and capture off the UI/async runtime thread. Handlers
must stay short and send controls from another thread.

Manual check: `cargo run -p ss-input --example macos_ptt` (F13/Mouse4), or add
`capture` to record a chord. T-049's notes list the game and TCC checks.
TCC grants depend on signing identity: use a stable app identifier/path and
signing identity; rebuilds signed ad-hoc may need a new grant. Do not request
Accessibility or change TCC settings automatically.

## May depend on

`ss-core`, plus the platform crates each backend needs.

## Must not depend on

`ss-proto`, `ss-net`, `ss-audio`, `ss-client-core`, `ss-server`, `ss-cli`.
No audio and no network.
