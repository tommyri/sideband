# T-196 — Capture and deliver selected app audio

Status: in-progress
Phase: 5
Priority: P0
Size: L
Depends on: T-070, T-071, T-074, T-157
Paths: `crates/ss-audio/`, `crates/ss-video/`, `crates/ss-net/`, `crates/ss-proto/`, `crates/ss-client-core/`, `crates/ss-server/`, `apps/desktop/src-tauri/`, `docs/`

## Goal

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
3. Capture by application on Windows and macOS. Map the selected window to
   its owner or allow a separately chosen audio app for an entire display.
   Exclude Sideband. Validate the app identity again at start. Investigate
   Linux isolation. If unsupported, unavailable or denied, stay video-only.
   Never fall back to system-wide audio.
4. Require deliberate selection every time. No audio in previews, stored
   choices, diagnostics or logs. Stop capture on source loss and teardown.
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
- [ ] Demonstrate isolated window and whole-display choices with a second,
      unrelated app and Sideband playing distinct tones. Record platform,
      permissions, source exit, app restart, cleanup and unavailable backends.
      Track real hardware separately from automated coverage.

## Notes from implementation

17 December 2026 · The maintainer chose both window-owner capture and an
explicit sound source for full screens. Microphone mute is independent.
Only the named app may be captured, including other windows of that app.

The first implementation uses a separate datagram kind with the screen’s
track ID. The server reads the current subscriber list and voice seats
under the same lock. It checks the publisher’s connection, screen opt-in,
SPEAK and moderator mute on each packet. App audio has its own bitrate
budget and yields to voice when the outbound queue is under pressure.
The desktop still publishes video only.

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

After the transport commit (`0b7a8a8`), the macOS backend now resolves
window owners and offers a separate app list for displays. It excludes
Sideband, its helpers, missing identities and duplicate display labels.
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
joins the worker before another share can start. The normal desktop path
still uses `start_owned` with sound off.

The expanded command above passed all 29 focused tests on macOS. Nine
audio tests cover selection, tap and device descriptions and synthetic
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

## Next implementation steps

1. Review the macOS permission explanation and sound choices in the
   [picker and playback task](T-198-stream-playback.md) before adding
   `NSAudioCaptureUsageDescription` to the desktop bundle. With that key
   absent the backend refuses to open. Verify startup and video-only
   sharing on macOS 13 and 14.0–14.1, below the tap availability check.
2. On macOS 14.2 or later, verify the process and device on hardware.
   The first implementation accepts interleaved 48 kHz float stereo.
   Test 44.1 kHz and planar output, then add conversion on the worker for
   observed formats. Check apps that delegate playback to helper processes.
   If a chosen process is silent, keep it silent.
3. On Windows probe [application loopback](https://learn.microsoft.com/en-us/samples/microsoft/windows-classic-samples/applicationloopbackaudio-sample/)
   and include the chosen process tree. Test a game launched by a separate
   launcher, a browser with several tabs and a game that restarts. Never
   widen a silent or failed capture to the launcher or the default output.
4. On Linux investigate [PipeWire node targeting](https://docs.pipewire.org/page_module_loopback.html)
   and whether the selected app can be reliably identified across a portal
   session. Prove isolation and node removal before offering sound. A
   desktop monitor source is ineligible.
5. Reuse the same session lifetime for the other supported backends.
   Verify that a different process never inherits the grant. Keep playback
   mixing and controls in [T-198](T-198-stream-playback.md).

For each supported backend, play different tones in the chosen app, a
second app and Sideband. Measure the isolated stream on a second client.
Repeat for window and display, deny permission, quit and relaunch the app,
stop watching, mute the mic, deafen and reconnect. Check both leakage and
silence with a working positive control. Record the OS, audio route, selected
source type, result and observed delay without storing names or recordings.
