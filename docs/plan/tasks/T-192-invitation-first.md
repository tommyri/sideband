# T-192 — Join from an invitation and land on Welcome

Status: awaiting-acceptance
Phase: 3
Priority: P0
Size: L
Depends on: T-143, T-150, T-152
Paths: `apps/desktop/src/`, `apps/desktop/src-tauri/src/`, `apps/desktop/e2e/`, `docs/design/`, `docs/user-guide.md`, `docs/alpha-test-checklist.md`

## Goal

A friend who has just installed Sideband can paste the whole invitation
immediately, know which server they are joining, and greet the host without
setting up voice. The maintainer chose this direction on 16 December 2026.
See the [approved walkthrough](../notes/invitation-trial.md#figcraft-walkthroughs). [T-144](T-144-invitation-first-trial.md)
tracks first-time guest evidence separately.

## Implementation

1. Align the host's copied instructions with the first screen and Add server.
   Accept a complete invitation or a bare address and keep advanced ports,
   help and existing profile recovery reachable. Confirm that a code was
   found without displaying it on the address screen.
2. Extend the existing join state machine. Keep the pending destination and code
   in memory through profile creation, linking, restore and retry. Discovery
   gets only the address and ports. Follow the existing certificate policy.
   Require explicit comparison when prompted. Invalidate verification and
   pending secrets on destination change or dismissal. Ignore late results.
3. Keep a profile required. Show the verified server during setup. Take a new,
   restored or sole eligible profile straight to confirmation. For multiple
   profiles, reuse the existing membership and profile policy and present a
   choice when needed. Keep a single place to remember a profile for the server.
   Preserve a manually edited username on Back. Never create another identity
   to work around a read error. Submit proof and invitation only on explicit join.
4. Land on the published or default Welcome page. Move keyboard focus to
   Welcome. Offer **Open #general** only for a visible text channel with that
   name. Reuse an existing matching shortcut, respect the admin's layout
   and recheck permissions on activation. Keep Channels available on compact
   windows, including servers with no visible text channels.
5. For a newly created, unprotected profile, offer backup after the first
   acknowledged message without moving focus. Later leaves the conversation
   usable. If the guest exits early, keep backup available in Profile and
   devices and retain eligibility for the reminder on the next successful send.
   Reuse the existing backup flow and suppress redundant prompts after recovery.
6. Update the approved walkthrough, guide and installed checklist following the
   [FigCraft workflow](../../design/README.md#implementing-a-design). Keep the
   original trial measurements available for comparison.

## Acceptance criteria

- [x] Exercise a whole invite, raw address, trusted domain, fingerprint mismatch,
      rejected or expired code, cancelled restore and failed key access. No
      re-paste after successful restore or retry at the same destination. No
      secret in logs, diagnostics, persistent drafts or discovery.
- [x] Test zero, one and multiple profiles, returning membership, and a name
      that cannot yield a valid suggested username. Back preserves an edit
      without repeating creation. Exactly one join request can win.
- [x] At 760 × 600 and 1440 × 900, keyboard and pointer users reach Welcome
      without a channel, audio or microphone prompt. Check default, customized,
      hidden or removed #general and voice-only servers. A room's chat icon
      opens messages silently. Choosing its name explicitly joins voice.
- [x] A rejected send triggers no backup prompt. A confirmed send offers it
      once, without swallowing the next keystroke. Verify Later, early exit,
      backup completion and a restored profile.
- [ ] Compare installed screens against approved frames. Record actions to
      Welcome and first delivered message separately from simulations, plus
      the remaining [guest checks](../notes/invitation-trial.md#how-to-run-the-comparison).

## Progress

16 December 2026 · The maintainer approved both designs and interaction plans.
The sections moved to their themed pages. The comparison remains archived
for T-144.

16 December 2026 · The host and guest paths now use the same invitation
instructions. The first-join browser fixture reached Welcome by keyboard at
760 × 600 and 1440 × 900. The backup reminder passed simulated send refusal,
delayed acknowledgement, restart, Later and backup completion. The
full-window backup and recovery screens reuse the existing safeguards.

16 December 2026 · On macOS 27.0.1 the isolated 1440 × 900 build accepted the
whole localhost invitation, matched the server fingerprint, created a QA
profile and focused Welcome with no voice session. After Open #general the
first posted message showed the reminder with the caret still in the composer.
Later dismissed it. Reopening the channel after a full quit showed the
persisted message.

## Verification

On 16 December, `just check` passed with 1,238 Rust tests and 10 ignored.
The desktop build, type checks, lint, formatting, 700 Vitest checks and
94 Chromium cases passed. Compared the invitation, confirmation, Welcome,
restore and backup paths with the approved frames. The browser runs covered
both reference sizes. They used a simulated native bridge, including for
saving a file and copying the example recovery words.

The [action log](../notes/invitation-trial.md#implemented-path-on-16-december)
separates Chromium from the packaged macOS run. Both reached Welcome in seven
actions and sent in ten. The local server persisted the greeting. At 760 × 600,
Add server recognized a full invitation for the existing profile. The room
chat bubble opened messages while Join voice remained available. The isolated
QA app, local server, data and temporary Keychain item were removed.

Remaining [INV1–INV7 checks](../../alpha-test-checklist.md#mac-and-windows--join-from-a-copied-server-invitation)
include a first join at compact size, installed recovery and backup handoff,
Windows and Linux, and a second person confirming delivery. T-144 owns guest
timings and understanding of recovery. If device storage is unavailable, the
pending reminder survives only the current session.
