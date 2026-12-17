# T-198 — Share sound and mix it independently of voice

Status: todo
Phase: 5
Priority: P1
Size: M
Depends on: T-196, T-159
Paths: `apps/desktop/`, `crates/ss-client-core/`, `crates/ss-audio/`, `docs/`

## Goal

Let a sharer explicitly include one app and a viewer set its volume
without affecting anyone’s microphone.

## Implementation

1. Get FigCraft approval for the picker, live sound indicator, permission
   and failure states, and mute/volume in room, fullscreen, mini player and
   pop-out. Start off every time. Name the app and explain that its other
   windows can be audible. For a display, require a separate app selection.
2. Connect the T-196 capture path to these choices. Stop sound independently
   of video. Surface loss or denial and never broaden the selection.
3. Schedule the stereo output of `VideoSubscription::render_app_audio`
   against the shared clock on the playback worker. Apply per-stream
   local gain and mute, master output, deafen and optional reduction during
   speech. Keep output selection and echo handling consistent with voice.

## Acceptance criteria

- [ ] Verify keyboard operation, consent and fallback at both reference sizes.
      Reopening the picker never restores an earlier sound grant.
- [ ] Two viewers can independently mute or change gain. Microphone mute,
      local voice gain and push-to-talk do not change the stream mix.
- [ ] Measure sound against a visible flash within ±60 ms under steady
      playback. Test late join, buffering, moving the player, device changes,
      reconnect and deafen. No duplicate audio or stale playback on stop.

## Notes from implementation
