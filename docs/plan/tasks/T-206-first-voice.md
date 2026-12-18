# T-206 — Check a headset before the first call

Status: todo
Phase: 3
Priority: P1
Size: M
Depends on: T-051, T-154, T-192
Paths: `apps/desktop/`, `docs/design/`, `docs/user-guide.md`, `docs/alpha-test-checklist.md`

## Goal

Help a friend confirm that their headset works before talking. Keep reading,
messaging and connecting to a server independent of microphone access.

## Work

1. Review when to offer a skippable local check in FigCraft. Reuse
   [Audio settings](T-051-audio-settings-ui.md) and [microphone controls](T-154-microphone-controls.md)
   for device selection, input level, output test and push-to-talk readiness.
2. Start local capture only on request. Explain denied permission, silence,
   missing devices and an unassigned key. Stop the check on exit, device
   loss or joining voice. Leave an existing call and its mute state intact.
3. Make the check available again from Audio. Document Windows gaming
   headset setup and test a switch between the system default and a USB device.

## Acceptance criteria

- [ ] No permission prompt on Welcome or in chat. A local test sends no
      media and creates no recording. Skipping or cancelling cannot join
      voice. The existing explicit join action remains available.
- [ ] Guests can hear the selected output and see the selected input respond.
      Device loss, permission refusal and missing shortcuts offer recovery
      without clearing a draft or transmitting unexpectedly.
- [ ] Check both window sizes and keyboard navigation. Verify on an installed
      Windows build first, then macOS and Linux where supported. Record a
      listener-confirmed first conversation separately from the local check.
