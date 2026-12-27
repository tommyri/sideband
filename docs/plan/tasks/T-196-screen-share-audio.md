# T-196 — Capture sound by window or screen

Status: in-progress
Phase: 5
Priority: P0
Size: L
Depends on: T-070, T-071, T-074, T-157
Paths: `crates/ss-audio/`, `crates/ss-video/`, `crates/ss-net/`, `crates/ss-proto/`, `crates/ss-client-core/`, `crates/ss-server/`, `apps/desktop/src-tauri/`, `docs/`

## Goal

During [desktop review](T-198-stream-playback.md#figcraft-review), the
maintainer requested sound on by default and no separate app choice.
A window sends only its app. A whole screen sends computer audio.
Both must exclude Sideband and leave video running when sound is
unavailable. Windows gaming PCs are the first desktop test target.

A friend can share the sound of a game while talking or using push-to-talk.
Only people watching the share receive its sound. Preserve the existing
microphone path, voice latency and video-only mode.

## Implementation

1. Record the architecture, permissions and lifecycle. Use a distinct stream
   audio track tied to the current screen publication. Encode stereo Opus on
   the video timeline. Forward opaque packets without decoding or mixing.
   Bound queues, isolate slow viewers and protect voice under congestion.
2. Publish and receive on the existing QUIC connection. Validate ownership
   and current subscription. Keep the microphone, speaking indicators and
   voice codec settings independent. Never send app samples as room speech.
3. Resolve windows to their owning app. A whole screen captures computer
   audio with Sideband excluded. Remove the independent app list. Check
   source identity and exclusion at start and throughout. If unsupported,
   unavailable or denied, keep video only. Never substitute another app,
   follow focus or fall back from app audio to computer audio.
4. Default Share sound to on for each fresh share. Honor off across source
   changes in one picker. No audio in previews, stored choices, diagnostics
   or logs. Stop capture on source loss and teardown.
   Expose availability and failure states for the approved desktop controls
   in [T-198](T-198-stream-playback.md). That task owns user-facing activation,
   playback, mute, gain and optional voice ducking.

## Acceptance criteria

- [x] With synthetic stereo input, exercise actual transport and decode.
      Prove timestamps, channel separation, bounds and independent voice.
- [x] Two subscribers receive the same packets. Unsubscribed and deafened
      peers receive none. Verify removal on unwatch, leave, lost permissions,
      stop and disconnect. Reject forged and stale track IDs.
- [x] Microphone mute leaves shared audio alone. Moderator mute and loss of
      speaking rights block it. Playback never triggers a speaking indicator.
      Local deafen silences the next quantum before server acknowledgement.
- [x] With both QUIC send queues under pressure, shed app packets while a
      full-size voice frame still fits. Exercise independent bitrate limits.
- [ ] Verify live voice latency with a stalled viewer, release push-to-talk
      and move a watcher to another room while streaming. Check that two
      watchers hear the chosen app through the desktop playback path.
- [ ] Play distinct tones in two apps and Sideband. Window sharing must
      capture only the owner. Screen sharing must capture both external
      apps. Neither may capture Sideband. Verify loss of exclusion stops
      audio, with video continuing when permitted. Record platform,
      permissions, source exit, app restart, cleanup and unavailable backends.
      Track real hardware separately from automated coverage.

## Notes from implementation

17 December 2026 · The original design used an explicit app choice for
full screens. The revised T-198 decision above supersedes that choice.
Microphone mute remains independent in both designs.

The first implementation uses a separate datagram kind with the screen’s
track ID. The server reads the current subscriber list and voice seats
under the same lock. It checks the publisher’s connection, screen opt-in,
SPEAK and moderator mute on each packet. App audio has its own bitrate
budget and yields to voice when the outbound queue is under pressure.
This transport milestone preceded desktop activation in [T-198](T-198-stream-playback.md).

The [wire contract](../02-protocol.md#42-screen-share-audio-kind-2) and
[encoder policy](../../design/voice.md#screen-share-sound) are in place.
Local authenticated QUIC tests decoded separate left and right tones across
timestamp wrap with a muted microphone and silent voice output. Two watchers
received the same bytes. Other members, a deafened watcher, a former watcher
and a rejoined member received none. Forged, unannounced, stopped, muted and
revoked publications were rejected.

A lost connection previously retained the share alongside the voice seat
for 60 seconds. Release publications and subscriptions before granting
the voice lease. The disconnect test sees both the removed track and the
remaining publisher’s zero-viewer hint. The separate resume test preserves
the original voice seat. All 40 video, voice-session and bounded sign-in
tests passed. Native capture and installed playback remain open.

The native callback handoff now accepts uneven blocks of 48 kHz interleaved
stereo. It holds up to three complete 20 ms frames. Overflow, a clock gap
and a dropped capture handle cannot splice a partial frame into a later
share. The receiver caps its handoff at six packets and uses the existing
jitter buffer and music decoder. Local deafen takes effect before the
control reply. Pause clears the decoder and queue before unsubscribing.

## Verification

On 17 December the workspace run reported 1,244 passes and 10 ignored
tests. It started before the capture module was added, so the client
documentation test saw an earlier audio library. A fresh
`cargo test --workspace --doc` passed. Workspace Clippy, formatting and
plan checks passed. The 13 focused tests passed for the transport commit
both in the screen-share build and with workspace features.

These tests used synthetic input and local QUIC on macOS.
The callback allocation check measured zero allocations. The pressure
test filled the client and server queues separately, then submitted a
maximum-size microphone packet on each. For a repeatable check run

```sh
cargo test -p ss-audio -p ss-net -p ss-client-core -p ss-server \
  --lib --test loopback --test media --test video_streams \
  --test client_core --test voice_session --features ss-client-core/screen-share \
  -- app_audio stalled_worker voice_session_routes client_viewers_demux \
  resume_token_reattaches media::sender::tests
```

## Windows window audio

17 December 2026 · After full-screen audio in `99a1cb5`. Reuse the
[approved window controls](T-198-stream-playback.md#figcraft-review).
Selecting a game window should include the owning process and its child
processes, including audio from its other windows. Never walk up to a
launcher, search by executable name or switch to a full-screen mix.

- [x] Bind the native window and process instance to the picker entry.
      Reject ambiguous windows and process trees overlapping Sideband.
- [x] Use [WASAPI process inclusion](https://learn.microsoft.com/en-us/windows/win32/api/audioclientactivationparams/ne-audioclientactivationparams-process_loopback_mode)
      for windows. Keep display exclusion separate. Recheck ownership
      before starting and while capturing. Stop on loss or replacement.
- [x] Simulate malformed selections, restarts, closure, stale grants
      and process-tree boundaries. Check the Windows target from macOS.
- [x] Add a repeatable Windows isolation check with positive and negative
      audio controls that runs without another listener.
- [ ] Verify on a gaming PC with a real game, a browser and a voice call.
      Unrelated processes and Sideband stay out. Check a silent app too.
      Changing focus and quality must not retarget the audio, and Stop
      sound must leave the microphone and video running.

The Windows picker binds the native window handle, thread ID, process ID
and process creation time. It verifies the executable against the label
from Windows Graphics Capture. No audio client opens during selection.
At Share, the sender pins the original process with a query and wait
handle. One process snapshot checks that the selected tree and Sideband’s
tree do not overlap. Shared shell hosts and unverifiable sources stay
video-only. The app rechecks the window owner and original process after
activation, around start and before each 10 ms drain. Losing either drops
pending audio and ends capture for this share, even on a static frame.

A game launched from a launcher can include its own child audio. It
doesn’t include the launcher or sibling games. Selecting a launcher can
include games it starts as children. Other windows or tabs in a selected
browser process tree can also be audible. Audio from an independent
helper outside the selected tree stays out.

### Checking Windows window audio

On Windows build 20348 or later, select the usual gaming headset and run
this from a development checkout. It plays quiet tones for a few seconds.
It uses no microphone, audio files or network during measurement.

```powershell
cargo run --locked -p ss-audio --features share-audio --example share_isolation -- --check-window
```

The test creates a hidden native window. The owner, an unrelated process
and the capturing process play different tones. The owner starts a child
with a fourth tone after capture begins. All four processes use the same
executable, so matching by name cannot pass. Over two seconds, require
at least 50 frames from the owner and 20 from its new child. The other
two counts must be zero. Finally, close only the window. The sender must
report source loss while the owner continues playing. Trying to reuse
the old selection must fail before recording. A silent result fails.
Run the [display check](#checking-display-audio) separately.

**Local verification · 17 December.** The Windows x64 Rust audio code,
tests and both probe modes passed Clippy in the temporary cross-target
workspace described below. The Mac ran the selection and process-tree
tests with synthetic identities, including reused handles and process
IDs. All 70 audio, 199 client, 14 focused desktop and two local QUIC
audio tests passed. Workspace Clippy, formatting and plan checks passed.

The native Windows checks and installed gaming session remain open.
The hidden window verifies audio targeting only. Use a visible game
for the actual picker, video and playback checks.

## Full-screen audio · 17 December

The [single-row controls and playback](T-198-stream-playback.md) landed
in `eba4c56`. The maintainer prioritizes Windows gaming PCs. Reuse the
approved **Computer audio** switch, independent Stop sound action and
video-only fallback. Keep window capture a separate grant.

- [x] Bind a display selection to its own native source ID. A window,
      portal, stale grant or malformed ID must never start computer audio.
- [x] Windows first. Use [process loopback](https://learn.microsoft.com/en-us/samples/microsoft/windows-classic-samples/applicationloopbackaudio-sample/)
      with the current process tree excluded on build 20348 or later.
      Never open an endpoint-wide monitor as a fallback.
- [x] macOS. Use private Core Audio capture. Exclude Sideband and helper
      output even when new audio processes appear during a share.
- [x] Check failure, teardown and stereo timing with generated samples.
      Keep platform build checks separate from live listening tests.
- [ ] Windows gaming PC first, then Mac. Have a listener identify a game
      and second external tone while the sharer hears a distinct Sideband
      tone, a friend talking and attachment playback. Only external sounds
      may arrive. Repeat with new helpers, a headset change, a quality
      change, permission loss and Stop sound. Check the video, microphone
      and absence of stale sound after each step.

### Checking display audio

On a Windows gaming PC with the build tools installed, close unrelated
audio sources, choose the usual headset and run this from the repository.

```powershell
cargo run --locked -p ss-audio --features share-audio --example share_isolation -- --check
```

The check plays quiet tones and inspects two seconds of computer audio
in memory. It never opens the microphone, writes audio or uses the network
during measurement. A parent plays a reference tone. The capturing child
plays a different tone. After capture starts, a second external process
and a child of the capturing process start playing. Expect at least 50
frames of the reference and 20 frames of the new external tone. Both
local counts must be zero. Silence alone fails. Repeat with the headset
and speakers, then use the two-computer checklist above. Keep this test
out of unattended runs.

The Windows backend requests [WASAPI process loopback](https://learn.microsoft.com/en-us/samples/microsoft/windows-classic-samples/applicationloopbackaudio-sample/)
with Sideband’s process tree excluded. The capture thread owns the COM
interfaces, converts 48 kHz stereo PCM and maps the packet timestamp to
the video clock. Its first acknowledgement means the device is ready.
The second follows server approval and capture start. A blocked preview,
cancelled start or failed activation cannot open a different device.
The Windows target of the audio crate, exclusion test and local test tool
passed Clippy in a temporary workspace on macOS using unbundled Opus and
omitting the Criterion benchmark dependency. This checks Rust code and
Windows API types. The bundled C build requires Visual Studio. Windows
runtime verification remains open.

On macOS 14.2 or newer the private [Core Audio tap](https://developer.apple.com/documentation/coreaudio/catapdescription)
includes verified external process objects only. The sender checks the
client list every 200 ms and updates the tap when membership changes.
A new process is silent until checked. Sideband, its descendants, shared
WebKit services and unidentified clients are left out. This can also
silence unrelated WebKit audio. A failed update or an empty verified
list ends sound for this share. Video continues.

For the Mac check, build the same example and package it in two temporary
app bundles with distinct bundle IDs. Include `NSAudioCaptureUsageDescription`
in the measuring app and sign both locally. Run the reference app’s binary
with `--check` followed by the measuring app’s executable path. The
measuring process needs macOS system audio permission.

**Local result · macOS 27.0.1, 17 December 2026.** The first run detected
the external tone in all 99 frames and the capturing app in none. The
expanded run detected the reference in 99 of 99 frames, the external app
that started mid-share in 54, and the capturing app and its new child in
zero frames each. This exercised the real tap and live membership update.
Installed Sideband, WebKit playback, a device switch, game latency and
a real call remain separate checks.

**Regression checks.** The Mac desktop built with weak imports for both
process tap functions. All 67 audio tests, 198 client tests, 14 focused
desktop tests and two local QUIC audio tests passed. The Windows packet
tests also ran on the Mac with generated samples. They cover silence,
clock wrap, discontinuities and stereo conversion without allocations.
Workspace Clippy, formatting, plan validation and whitespace checks passed.

## Window capture and shared lifecycle

The first macOS capture implementation (`9d68dc7`) included separate
display app choices. T-198 removed that API. A window grant now requires
a valid window ID and its exact owner. A screen, portal or malformed ID
cannot use it. The owner check excludes Sideband, its helpers and apps
without a verifiable identity. A display has its own capture path.
The [private Core Audio tap](https://developer.apple.com/documentation/coreaudio/capturing-system-audio-with-core-audio-taps)
includes only the selected process. The client checks the launch time,
running app, Core Audio object and window owner before starting and
periodically during capture. An unsupported format or a lost source
leaves video running without sound. No path uses output-device loopback.

`ScreenShareSession::start_owned_with_app_audio` consumes a fresh selection.
Preparation leaves the device stopped. Only after the server confirms the
track and the client verifies its owner and permissions does audio start.
A separate worker drains the bounded queue every 10 ms, including when the
video is static. Video and audio share a monotonic 48 kHz clock. Revocation
ends capture. Stopping sound, stopping the share or dropping the session
joins the worker before another share can start. The desktop uses the
bound source with Share sound on. It uses `start_owned` for video only.

At `9d68dc7` the expanded command above passed all 29 focused tests on
macOS. Nine audio tests covered selection, tap descriptions and synthetic
stereo through the callback, including a wrapping timestamp. The callback
test measured zero allocations. No live apps or recording permissions
were used. Client tests cover source loss, teardown without video frames,
a 25-hour clock, muted microphones and loss of each required permission.
These checks do not establish live isolation, permission behavior or
end-to-end latency.

The previous desktop debug binary imported the two process tap functions
as required symbols, even with app sound off. The macOS desktop build now
weak-links Core Audio so the availability check can run on older systems.
After a fresh build, `nm -mu target/debug/socialspeak-desktop` showed weak
imports for both `AudioHardwareCreateProcessTap` and
`AudioHardwareDestroyProcessTap`. `xcrun vtool -show-build` reported a
minimum OS of 13.0. An installed launch on that OS remains unverified.
The minimum became macOS 15 on 27 December 2026, so the weak link and the
version checks were removed.

After removing the separate display app list, the 16 focused audio and
client tests passed. The window binding test rejects displays, portal
sources and malformed window IDs. These tests do not open a recording
device or prove live exclusion.

```sh
cargo test -p ss-audio -p ss-client-core --features ss-client-core/screen-share \
  --lib -- app_audio media::sender::capture viewer_sound windows_pcm windows_identity
```

## Next implementation steps

1. Test [Windows window audio](#windows-window-audio) and
   [display audio](#checking-display-audio) on a gaming PC. Use a game
   launched by a separate launcher, a browser with multiple windows and
   a game that restarts. Never widen a failed window capture.
2. Startup on macOS 13 and 14.0–14.1 no longer needs a check: the minimum is macOS 15.
   The [picker and playback task](T-198-stream-playback.md) added the
   approved `NSAudioCaptureUsageDescription` to the desktop bundle.
3. On macOS 14.2 or later, test 44.1 kHz and planar output. The first
   implementation accepts interleaved 48 kHz float stereo. Add conversion
   on the worker for observed formats. Check apps that delegate playback
   to helpers. If a chosen window’s process is silent, keep it silent.
4. On Linux investigate [PipeWire node targeting](https://docs.pipewire.org/page_module_loopback.html)
   and whether the selected app can be reliably identified across a portal
   session. Prove isolation and node removal before offering sound. A
   desktop monitor source is ineligible.
5. Reuse the same session lifetime for the other supported backends.
   Verify that a different process never inherits the grant. Keep playback
   mixing and controls in [T-198](T-198-stream-playback.md).

For each supported backend, play different tones in the window’s app, a
second app and Sideband. Measure the resulting mix on a second client.
Repeat for window and display, deny permission, quit and relaunch the app,
stop watching, mute the mic, deafen and reconnect. Check both leakage and
silence with a working positive control. Record the OS, audio route, selected
source type, result and observed delay without storing names or recordings.
