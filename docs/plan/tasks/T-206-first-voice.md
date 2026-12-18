# T-206 — Check a headset before the first call

Status: awaiting-acceptance
Phase: 3
Priority: P1
Size: M
Depends on: T-051, T-154, T-192
Paths: `apps/desktop/`, `crates/ss-audio/src/device/manager.rs`, `docs/design/`, `docs/user-guide.md`, `docs/alpha-test-checklist.md`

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

- [x] No permission prompt on Welcome or in chat. A local test sends no
      media and creates no recording. Skipping or cancelling cannot join
      voice. The existing explicit join action remains available.
- [ ] Guests can hear the selected output and see the selected input respond.
      Device loss, permission refusal and missing shortcuts offer recovery
      without clearing a draft or transmitting unexpectedly.
- [x] Check both window sizes and keyboard navigation.
- [ ] Verify on an installed
      Windows build first, then macOS and Linux where supported. Record a
      listener-confirmed first conversation separately from the local check.

## Progress

**18 December · Implemented.** Default and customized Welcome offer
**Check your headset** until the guest dismisses it, finishes the check
or joins voice on this device. **Personal settings → Audio** keeps the
check available outside calls. Choose the output and microphone, play a
cue, test the microphone and set a push-to-talk key. Only **Apply** saves
changes. Escape and Cancel discard them. The existing delayed loopback
is still available under advanced audio controls.

**Local audio.** Only **Test microphone** starts capture in the panel.
The meter receives numeric levels up to 20 times per second for up to ten
seconds. No audio leaves the native test. Cancellation is registered before
waiting for a device. Closing, losing a device or joining voice stops the
test. The join waits for release of the audio devices. Checks stay
unavailable during a call, including while muted.

**Verification.** The [browser checks](../../../apps/desktop/e2e/headset.mjs)
exercise both window sizes, keyboard controls, focus return, device selection,
the meter, cancellation, Apply and dismissal. The compact panel fits at
760 × 600. Unit and native checks include permission refusal, missing
devices, silence, cancellation while waiting and retry after device loss.
The combined suites passed 765 desktop unit tests, 116 browser tests and
285 native desktop tests. Two OS credential tests stayed skipped. All 36
focused browser checks passed again after the final edits.

No live microphone or physical device was used. Run the
[first headset check](../../alpha-test-checklist.md#first-headset-check)
on a Windows gaming PC first. Confirm USB routing and permission recovery.
Record the two-way conversation with a friend separately.

## FigCraft review

Approved on 18 December. The sections moved to their named pages in
the [Sideband workspace](../../design/Sideband%20workspace.figcraft).
Every screen below has a **· compact** (760 × 600) and **· desktop**
(1440 × 900) version. The [replay script](../../design/replay/first-setup.py)
checks both the default compact Welcome and the custom desktop Welcome.

| Section | Frames |
|---|---|
| Chat and voice · Headset on Welcome · #206 | **Welcome ·** First visit, Dismissed, After setup, Reading chat. |
| Settings · Headset check · #206 | **Headset ·** Start, Test sound, Mic active, Mic stopped, Choose output, USB output, Choose microphone, USB headset, Set up key, Key selected, Access denied, No signal, Disconnected, Voice activation, Keyboard focus, No devices, Choose input first, USB microphone, Choose output second. Each of **Headset · USB**, **Headset · Output** and **Headset · Input** also has **cue**, **meter**, **stopped**, **key** and **ready** states, such as **Headset · USB meter · compact**. |
| Settings · Return to the check · #206 | **Headset ·** Audio settings, From Audio, Audio meter, In a call, Audio cue. |
| Interaction plan · First headset check · #206 | **Before the first call** and **Stop safely and return**. |

Start at **Welcome · First visit · desktop**. Choose **Check your headset**,
select **USB Headset** under Output device and play the cue. Select
**USB Headset mic**, choose **Test microphone** → **Stop test**, then
**Set up key**. Press Space or select the waiting prompt, then **Apply**.
Try **Dismiss** on a fresh visit and reopen from **Audio settings**.
The prototype simulates hardware, sound, permission and key input.
