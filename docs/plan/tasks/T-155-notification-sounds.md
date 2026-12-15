# T-155 — Individual notification sounds

Status: done
Phase: 3
Size: M
Depends on: T-055, T-102, T-153
Paths: `crates/ss-client-core/src/`, `apps/desktop/`, `docs/design/`, `docs/user-guide.md`, `DESIGN.md`, `docs/plan/tasks/ACCEPTANCE.md`

## Goal

Resolve [#111](https://github.com/tommyri/sideband/issues/111). Let a member
silence a particular sound while keeping the corresponding desktop alert.
Reuse the same policy for active voice and output-only playback.

## Tasks and dependencies

| Step | Depends on | Deliverable |
|---|---|---|
| 1. Review the choices | T-055, T-153 | Agree on scope, mute rules and preview behavior. Draft the Notifications controls, focus, quiet and failure states in FigCraft. Get approval before changing the UI. |
| 2. Classify messages | T-102 | Separate ordinary messages from mentions in channels set to All messages. Keep direct conversations distinct, including a mention in a DM. |
| 3. Apply the policy | 1, 2 | Persist disabled sounds alongside notification preferences. Gate output-only alerts, in-voice alerts and local microphone controls. Keep server mutes scoped to their server. |
| 4. Add previews and switches | 1, 3 | Reuse the selected output and native playback. Keep preview separate from sending a test notification, saving settings or opening capture. |
| 5. Verify and document | 3, 4 | Exercise reload, keyboard navigation, both themes, compact layout, a muted voice server with incoming alerts elsewhere, and suppression in both playback paths. Update the user and design guides. |

## Acceptance criteria

- Saved notification levels, server mutes, message privacy and Do not
  disturb survive loading and saving. Missing sound preferences retain
  the previous behavior.
- Each switch affects only its sound. A message generates at most one cue.
  Disabling sound leaves desktop delivery, badge counts and presence alone.
- A preview uses the selected device, master volume and cue volume. It
  requests neither microphone nor desktop notification permission.
- Keyboard and screen reader users can identify every sound and its
  preview. A failed preview or save preserves the member’s other choices.
- Tests cover the policy, persisted data, native playback decisions and
  UI flows. Report any outstanding hardware checks separately.

## Progress

Started on 15 December alongside [T-156](T-156-sound-design.md).
The current client classifies every non-DM alert as a mention. Local mute,
unmute and deafen originate in the voice worker, so handling message
notifications alone would miss them. The existing notification settings
use an explicit Save action.
The maintainer approved ten device-wide switches and explicit previews
of disabled sounds on 15 December. The [replay](../../design/replay/notification-sounds.py)
produced an identical draft on its second run with all 49,794 previous
nodes unchanged. After frame approval, moved the 12 states to **Settings →
Notification sounds · #111** and the keyboard and playback rules to
**Interaction plan → Notification sounds · #111**.

## Verification

The first classification test reproduced an ordinary message being
classified as a mention. The fix selects DM first, then mention, then
ordinary channel message. All 181 client-core tests passed, including
muted sounds with desktop delivery and a second server’s alerts while
the voice server is muted.
All 621 desktop unit and component tests and 79 Chromium interaction tests
passed. Compared the running app with the approved compact and wide frames
at 760 × 600 and 1440 × 900. A simulated 608 × 480 viewport covered 125%
scaling at the smaller size. Adjusted scroll padding to keep the focused
control clear of the footer.

With the desktop bridge fixture, switched off Direct messages and previewed
it using the keyboard. Focus stayed on Preview. Saved, changed theme and
reopened Notifications. The DM switch stayed off. Desktop alerts and the
room’s All messages level were preserved. Tests also cover all ten preview
requests, Do not disturb, zero volume, errors and retry. A second browser
pass verified that Close discards unsaved choices and disabling Do not
disturb requires Save before previews become available.

Physical output, screen readers and multiple OSes remain separate checks under
[T-055](T-055-notifications-sounds.md) and the [acceptance matrix](ACCEPTANCE.md).
