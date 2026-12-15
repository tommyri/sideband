# T-154 — Simplify microphone controls and voice terminology

Status: done
Phase: 3
Size: M
Depends on: T-058, T-087, T-150
Paths: `apps/desktop/`, `docs/design/`, `DESIGN.md`, `docs/user-guide.md`, `docs/testing-app.md`, `docs/alpha-test-checklist.md`

## Goal

Resolve [#105](https://github.com/tommyri/sideband/issues/105) and
[#131](https://github.com/tommyri/sideband/issues/131). Members can speak
using voice activation or an assigned push-to-talk shortcut. Make it clear
when the microphone transmits and use consistent language for joining,
switching and leaving voice.

## Tasks and dependencies

| Step | Depends on | Deliverable |
|---|---|---|
| 1. Review the flow | T-150 | Agree on handling saved Open microphone preferences. Draft the compact and desktop voice controls, Audio, missing-key setup, status changes and wording in FigCraft. Get frame approval. |
| 2. Update preferences | 1 | Retire Open microphone in the desktop app. Migrate saved preferences without disturbing devices, shortcuts or other audio settings. Keep active and pending modes distinct when applying or retrying a change. |
| 3. Require a working shortcut | 2, T-058 | Check in-app and global bindings when choosing push-to-talk and joining voice. Offer key setup when missing. Cover cancelled setup, unavailable global shortcuts and clearing the last binding. |
| 4. Simplify the dock | 3, T-087 | Remove the Hold to talk button and its event handlers. Keep key and mouse bindings, release handling and a noninteractive transmission indicator. Update room guidance, accessible names and shortcut help. |
| 5. Align terminology | 1, T-150 | Audit visible copy including switching, reconnecting, voice details, notifications, testing reports and native update warnings. Add a vocabulary note to `DESIGN.md`. Preserve internal identifiers and technical terms such as PLC calls. |
| 6. Verify and document | 4, 5 | Add native preference tests and desktop interaction coverage. Compare both window sizes with approved frames. Update the FigCraft walkthroughs and previews, voice design guide, user guide and shortcut table, testing guide and alpha checklist. |

## Acceptance criteria

- Only Voice activation and Push-to-talk are available. A saved Open
  microphone preference moves to Voice activation with a one-time
  explanation in Audio. The choice survives relaunch. Switching modes
  requires applying the change and a failed apply retains the active mode.
- A new installation or saved push-to-talk profile without a usable key
  joins silently and prompts for setup. Dismissing it cannot transmit.
  A member can reopen setup from voice controls. Choosing push-to-talk
  in Audio requires a binding. Guidance never suggests a talk button.
- A working global shortcut takes priority. Recording a shortcut or typing
  a password suspends global listening. In-app keys and supported mouse
  bindings work outside editors and dialogs. Preserve normal activation of
  focused controls. Cover release, lost focus, mute, server mute, listen-only
  and reconnecting.
- At 760 × 600 and desktop size, members can see when they transmit and
  reach Audio, mute, deafen, sharing and Leave voice. A status indicator
  has no button semantics. Keyboard navigation skips it.
- Product text and instructions consistently describe being in voice.
  Tests exercise the revised labels and guidance, including the native
  update warning.

## Progress

Implemented on 15 December 2026 alongside [T-153](T-153-display-settings.md).
The maintainer approved the migration, silent setup and vocabulary after
reviewing the #68 microphone panel and #103 navigation. The
[replay module](../../design/replay/microphone_controls.py) shares the
Settings sidebar with T-153.

- Desktop preference loading converts Open microphone to Voice activation
  before a room can start transmitting. **Got it** saves only that change.
  A failed save preserves the original preferences.
- A new installation or an unbound push-to-talk profile joins silently.
  **Later** leaves key setup in the dock. Audio records keys and supported
  mouse buttons, shows the active mode until Apply succeeds and guards
  against removing the last usable binding.
- The dock reports actual transmission. Mute, deafen, server mute,
  listen-only and loss of connection take precedence. A configured global
  shortcut that stops working leaves the microphone off.
- Updated voice terminology in the app, native update warning, design
  guidance, user guide, testing guide and alpha checklist. Internal view
  names and diagnostic counters stay unchanged.

## FigCraft review

Open [Sideband workspace.figcraft](../../design/Sideband%20workspace.figcraft)
on **Settings** or **Chat and voice**.

Start at **First join · before voice**. Choose **Join voice**, then
**Later** to stay silent or **Set up key** to configure a shortcut. In
the prototype, select the recording field to simulate pressing Space.
Apply the change, close Audio and check the dock. The separate
**Transmitting · compact** walkthrough shows the indicator during speech.

To try the migration, start at **Audio · updated talking mode**.
Choose **Got it**, open **Talking mode** and select **Push-to-talk**.
Try closing Audio with a change pending, or assign a key and apply.

| Section | Frame names |
|---|---|
| Chat and voice · Speaking in voice · #105 | First join · before voice, First join · choose a key, First join · listening, Key assigned · before voice |
| Chat and voice · Speaking in voice · #105 | Push-to-talk · compact, Transmitting · compact, Muted · compact, Voice activation · compact, Push-to-talk · desktop, Transmitting · desktop |
| Settings · Talking mode · #105 | Audio · setup · key needed, Audio · setup · recording a key, Audio · setup · Space selected, Audio · Push-to-talk, Audio · Push-to-talk · desktop |
| Settings · Talking mode · #105 | Audio · updated talking mode, Audio · Voice activation, Audio · choose talking mode, Audio · switch · key needed, Audio · switch · recording a key, Audio · switch · Space selected, Audio · Voice activation selected |
| Settings · Talking mode · #105 | Audio · apply failed, Discard changes · Push-to-talk, Discard changes · Voice activation, Audio · global shortcut unavailable, Global shortcuts · check permissions |
| Chat and voice · Voice controls · #105 | Voice controls · Global shortcut, Voice controls · Global shortcut unavailable, Voice controls · Server muted, Voice controls · Listen only |
| Chat and voice · Voice connection · #131 | Switch voice rooms, In voice · Backstage, Voice reconnecting |
| Interaction plan · Microphone controls · #105 | Set up push-to-talk, Microphone status and voice controls |

## Verification

Compared the running Green Room dock at 760 × 600 and 1440 × 900 to the
approved frames. Checked the first-join prompt, key capture and applied
state in compact Audio. Adjusted the spacing so Keyboard shortcuts
remains visible below Microphone check.

- 17 native audio, input and update tests passed, including migration,
  saved device and shortcut preservation and the update warning.
- 75 desktop tests passed across the channel workspace, Audio, shortcuts
  and voice. TypeScript and focused ESLint checks passed.
- 15 Chromium tests passed against the desktop build. They cover joining
  silently from chat, assigning Space, release, migration acknowledgement,
  pending changes, retry, room navigation and reconnecting with a reply.
- The browser tests use the desktop bridge fixture. They exercise the UI
  and its requests. Installed shortcut and audio checks stay with T-058,
  T-087 and the [alpha checklist](../../alpha-test-checklist.md#mac-and-windows--change-the-microphone-while-in-voice).
