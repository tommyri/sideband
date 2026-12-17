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
The macOS implementation currently captures a single app. The revised
design needs a separate computer audio path for screens. Both paths
must exclude Sideband and leave video running when sound is unavailable.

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

## Native capture in progress

The first macOS capture implementation (`9d68dc7`) included separate
display app choices. T-198 removed that API. A window grant now requires
a valid window ID and its exact owner. A screen, portal or malformed ID
cannot use it. The owner check excludes Sideband, its helpers and apps
without a verifiable identity. Display audio remains unavailable until
the computer audio path can guarantee Sideband exclusion.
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
window path for an eligible selection with Share sound on. It uses
`start_owned` for video only.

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

After removing the separate display app list, the 16 focused audio and
client tests passed. The window binding test rejects displays, portal
sources and malformed window IDs. These tests do not open a recording
device or prove live exclusion.

```sh
cargo test -p ss-audio -p ss-client-core --features ss-client-core/screen-share \
  --lib -- app_audio media::sender::capture viewer_sound
```

## Next implementation steps

1. The [picker and playback task](T-198-stream-playback.md) added the
   approved `NSAudioCaptureUsageDescription` to the desktop bundle.
   The publisher now accepts an eligible macOS window and exposes
   independent Stop sound. Verify startup and video-only sharing on
   macOS 13 and 14.0–14.1.
2. On macOS 14.2 or later, verify the process and device on hardware.
   The first implementation accepts interleaved 48 kHz float stereo.
   Test 44.1 kHz and planar output, then add conversion on the worker for
   observed formats. Check apps that delegate playback to helper processes.
   If a chosen process is silent, keep it silent.
3. On Windows probe [application loopback](https://learn.microsoft.com/en-us/samples/microsoft/windows-classic-samples/applicationloopbackaudio-sample/)
   and include the chosen process tree. Test a game launched by a separate
   launcher, a browser with several tabs and a game that restarts. Use the
   exclusion mode for a display after verifying it excludes Sideband and
   its helpers. Never widen a silent or failed window capture.
4. On Linux investigate [PipeWire node targeting](https://docs.pipewire.org/page_module_loopback.html)
   and whether the selected app can be reliably identified across a portal
   session. Prove isolation and node removal before offering sound. A
   desktop monitor source is ineligible.
5. Reuse the same session lifetime for the other supported backends.
   Verify that a different process never inherits the grant. Keep playback
   mixing and controls in [T-198](T-198-stream-playback.md).

For display audio on macOS, test the [Core Audio stereo tap with process
exclusions](https://developer.apple.com/documentation/coreaudio/catapdescription/initstereoglobaltapbutexcludeprocesses%3A?language=objc).
An exclusion list must cover Sideband’s output and helpers. Fail closed if
that coverage cannot be established or changes. Probe route changes,
helper launches, calls and local preview sounds during an active share.

For each supported backend, play different tones in the window’s app, a
second app and Sideband. Measure the resulting mix on a second client.
Repeat for window and display, deny permission, quit and relaunch the app,
stop watching, mute the mic, deafen and reconnect. Check both leakage and
silence with a working positive control. Record the OS, audio route, selected
source type, result and observed delay without storing names or recordings.
