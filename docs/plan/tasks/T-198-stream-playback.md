# T-198 — Share sound and mix it independently of voice

Status: in-progress
Phase: 5
Priority: P1
Size: M
Depends on: T-196, T-159
Paths: `apps/desktop/`, `crates/ss-client-core/`, `crates/ss-audio/`, `crates/ss-server/tests/`, `docs/`

## Goal

Pick the sound source from the selected video source. Start with sound
on where supported and let the sharer turn it off. Give each viewer
independent controls without affecting anyone’s microphone.

## Implementation

1. Get FigCraft approval for the picker, live sound indicator, permission
   and failure states, and mute/volume in room, fullscreen, mini player and
   pop-out. Show one Share sound switch and explain the scope before
   Share. Never select sound by focus or ask for a separate source.
2. Connect the T-196 capture path to these choices. Stop sound independently
   of video. Show permission loss or denial. Never expand window audio
   to computer audio. Check Sideband exclusion throughout the share.
3. Schedule the stereo output of `VideoSubscription::render_app_audio`
   against the shared clock on the playback worker. Apply per-stream
   local gain and mute, master output, deafen and optional reduction during
   speech. Keep output selection and echo handling consistent with voice.

## Acceptance criteria

- [ ] Verify keyboard operation, consent and fallback at both reference sizes.
      No preview captures sound. Selecting a new source never reuses a
      previous capture handle. Missing access keeps video working.
- [x] In a two-viewer test each can mute or change gain. Microphone mute,
      local voice gain and push-to-talk do not change the stream mix.
- [ ] Measure sound against a visible flash within ±60 ms under steady
      playback. Test late join, buffering, moving the player, device changes,
      reconnect and deafen. No duplicate audio or stale playback on stop.

## Notes from implementation

17 December 2026 · Started after live quality changes in `0cd78e4`.
[T-196](T-196-screen-share-audio.md) has stereo transport and a macOS
window capture API. That task owns the display exclusion backend, hardware
isolation checks, Windows capture and Linux feasibility. Playback tests
use synthetic stereo input without OS recording permission.

### Work order

- [x] Feed each audible subscription into the existing voice output once.
      Keep decoding off the device callback. Respect device routing,
      master volume, the limiter and the echo reference.
- [x] Review the source-based picker, permission explanation and viewer
      controls in FigCraft. The maintainer approved those designs.
- [x] Compare both layouts. The maintainer chose **One row** at desktop
      and compact widths. Keep the source and both stop actions visible.
- [x] Replace the old status strip with LIVE and a details panel. Keep
      quality changes, keyboard access and immediate warnings available.
- [x] Bind sound to the macOS window owner. Stop on loss of identity,
      permission or publication. Keep video running on sound failure.
- [x] Bind playback to the subscription across player moves. Exercise
      multiple subscriptions, deafen, pause and teardown with test data.
- [x] Implement the source-based picker and check both supported and
      unavailable sources with a simulated desktop bridge.
- [x] Connect the macOS window sender to its independent Stop sound action.
- [x] Connect the same controls to the Windows and macOS display backends
      in [T-196](T-196-screen-share-audio.md#checking-display-audio).
- [x] Use the same window switch and live Stop sound action for the
      [Windows process tree](T-196-screen-share-audio.md#windows-window-audio).
- [ ] Check installed sound timing and isolation on hardware, starting
      with a game and voice chat on a Windows PC.
- [x] Compare the running layouts with approved desktop and compact frames.
- [ ] Record live two-viewer checks separately from synthetic results.

### Playback worker

The headless client can attach a watched track to the voice output with
`VideoSubscription::enable_share_sound`. Each subscription owns one
decoder, mix and playback clock. The worker keeps weak references between
10 ms renders. Session changes and pauses drop queued samples. A separate
manual reader cannot consume the same audio once the worker owns it.

App audio enters the stereo mixer after per-user speech gain and before
master volume, limiting, device output and the echo reference. The picture
uses the app clock adjusted for the playback queue and reported device
delay. A video-only share retains its voice timing reference. For the
optional speech setting the initial tuning reduces the share to half its
chosen gain over 50 ms, holds across brief speech gaps and restores it
over 400 ms. These timings still need listening tests.

The desktop attaches playback once when opening a subscription.
The room, fullscreen and mini player use the same mix from the stream
snapshot. The pop-out can read or change only its own mix. Slider writes
are serialized so a slow earlier reply cannot undo the latest value.

### Live controls and native capture

The maintainer selected **One row** at both widths. The separate strip
used another 44 px of chat height. Open LIVE for the source, viewer count,
sound scope, quality presets, frame rate, bitrate and connection. Failures
remain visible with the panel closed. Escape closes the quality menu
before the details panel, then restores focus to LIVE.

The first implementation in `eba4c56` sent sound from a supported macOS
window. The display path now uses the same controls for full-screen audio
on Windows and macOS. Both platforms require a verified window owner.
On Windows, sound includes that process and its children. Choosing the
game window leaves its launcher out.
Each picker refresh generates new source IDs. Previews use video only.
After Share the publisher checks the source and speaking rights before
preparing the native capture. The macOS bundle has the permission
explanation. A failed capture leaves video available. Silent input alone
is never a failure.

Stop sound targets a single publication and joins the capture worker
outside the UI thread, even while a new encoder starts or a frame is
pending. A later quality change never recreates the tap. The track’s
initial sound capability stays fixed. The sender reads actual capture
status separately for the live row. No source, mute or sound choice is
stored with the server’s quality and cursor preferences.

### Verification

The desktop build, lint, formatting, 708 frontend tests, 14 focused
native desktop tests and 16 capture and playback tests passed. The
frontend tests cover denied permission, source loss, exclusion loss,
speaking restrictions and a late Stop sound result after a new share
starts. A new sound failure closes the quality menu and returns focus
to LIVE so the warning stays visible.

All 97 Playwright checks in `e2e/compact-call.mjs` passed with a simulated
desktop bridge. The nine focused checks cover keyboard use, keeping
sound off across tab switches and refresh, a fresh picker, per-share
volume and mute, deafen, switching players and
leaving a volume panel without exiting fullscreen. Compared Chromium
renders of the picker, volume menu, live bar, details and warnings with
FigCraft at 1440 × 900, 760 × 600 and 608 × 480 logical pixels. The last
size represents a 760 × 600 window at 125%. Fixed an overlap between
the compact quality menu and a warning, then repeated the comparison.

Checked the FigCraft replay, including 20 walkthroughs at the two sizes,
frame bounds and navigation targets. All 614 links resolve. The 126 active
screens and 40 archived comparison frames preserve the original 88,376
nodes. Closing details after Stop sound stays on a silent share at both
sizes.

All 198 client library tests and both local QUIC app sound tests passed.
Workspace Clippy, formatting, plan validation and whitespace checks passed.
The two QUIC tests used generated stereo tones and silent voice devices.
The first checks channel separation, liveness and the manual reader. The
second connects a publisher and two listeners to the same share. One
listener receives 50% while the other receives 25%. It checks separate
mute, deafen, pause, resume, a second share starting muted and closing
the original share. Muting the microphone, holding push-to-talk and muting
the publisher’s voice leave the independent mix intact. Sampling begins
after the jitter buffer primes and the 500 ms diagnostics report refreshes.

```sh
cargo test -p ss-client-core --features screen-share --lib
cargo test -p ss-server --test client_core --features ss-client-core/screen-share -- app_audio
```

The test clock crosses the 32-bit wrap point. A mixer test injects 25 ms
of queued playback and checks the expected timestamp and stereo levels.
These playback tests used no recording permissions or physical devices.
See [the separate Mac isolation run](T-196-screen-share-audio.md#checking-display-audio).
The visible flash, device changes, game audio isolation and live listening
checks remain open.

### FigCraft review

Open [Sideband workspace](../../design/Sideband%20workspace.figcraft)
on **Chat and voice**. [Replay](../../design/replay/share-sound.py)
from the workspace at `0cd78e4`. Screen names end in **· desktop** or
**· compact** except Fullscreen and Pop out. The approved prototype now
goes from the picker to the live row and back. The slim strip and the
comparison frames remain under **Archive** without active flow starts.

| Section | States and walkthrough |
|---|---|
| Chat and voice → One row · #198 | Each name starts with **One row ·**. **Sharing screen** → LIVE → **Details screen** → **Quality screen**. Select the preset list to return. Stop sound → **Silent screen** → **Silent details screen** → **Silent quality screen**. Repeat with **window** in place of **screen**. Stop sharing → **Ready** → Share screen. Select 2 watching in Details to simulate **Exclusion lost** or **Window sound lost**. Also **Screen access denied**, **Window access denied**, **Speaking restricted** and **Keyboard focus**. |
| Interaction plan → Live sharing bar · #198 | **One row while sharing**. |
| Chat and voice → Sound by source · #198 | **Screen fresh** → Screen 1 → **Screen on** → Share → **Allow screen sound**. Turn sound off for **Screen off**, then Refresh or Windows for **Screen fresh · off** or **Window fresh · off**. **Window fresh** → Studio → **Window on** or **Window off**. Share with sound on for **Allow window sound**. See also **Unavailable** and **Keyboard and light**. |
| Chat and voice → Listening to a share · #198 | **Room · Watching · 50%** → speaker → **Room · Volume · 50%**. Both Watching and Volume show **50%** or **25%**, each alone or with **· muted**, **· conversation** or both in that order. Try the slider, Mute and Lower sound during conversation in any order. Also **Deafened**, **Video only** and **Keyboard focus**. |
| Chat and voice → Sound across players · #198 | **Two shares** and **Both audible**, each with a **· Owen’s volume** variant. Select Owen’s speaker, then Unmute. **Mini player**, **Fullscreen** and **Pop out** each have **· Watching** or **· Volume** followed by **· 50%** or **· 25%**. From Room on desktop set 25%, close the menu and choose #general, Fullscreen or Pop out. Check the level, then return. |
| Interaction plan → Share sound · #198 | **Share sound by source**, **Mix a share**, **Keep the same sound**. |

The first draft offered a separate app choice and started with sound off.
The maintainer chose a single **Share sound** switch, initially on for
each new share. Off persists across selection, tab changes and refresh
in that picker. Stop sound releases the capture. Starting sound again
requires a new share. No samples are taken until the user presses Share.

A window includes its owning app’s sound, including other windows. A
whole screen includes computer audio, including notifications, other
calls and other displays. Always exclude Sideband. If the backend cannot
prove exclusion, use video only. A window never falls back to computer
audio. The permission prompt in FigCraft previews the app’s explanation.
macOS supplies the actual dialog and its buttons.

Start the first watched share with audio at 50%. Additional shares with
audio start muted, including when another share is hidden. Closing one
never unmutes another. Remember volume, mute and optional speech reduction
only for the life of that subscription. The reduction starts off. The
slider covers 0–100% in the app. The prototype samples 25% and 50%,
demonstrates all combinations in Room and simulates the permission dialog
without recording or playing audio.
