# T-143 — Make onboarding transitions explicit and testable

Status: done
Phase: 3
Size: M
Depends on: T-135, T-138, T-142
Paths: `apps/desktop/src/App.tsx`, `apps/desktop/src/features/onboarding/`, `apps/desktop/src/features/profile/`, `apps/desktop/src-tauri/src/profile/vault.rs`, `apps/desktop/e2e/`, `docs/design/`

## Goal
Make every join, cancellation and retry path testable independently of the
dialog layout. Keep the approved profile-first journey as the baseline.

## Scope
- Characterize the current `ConnectDialog.tsx` paths before extracting a
  transition model. Cover profile setup or restore, discovery, certificate
  review, account choice, join, recovery and cancellation. Give each pending
  operation an identity so a stale completion cannot advance the flow.
- Keep profile policy in T-142 and view subscriptions in T-138. React owns
  focus, field values and navigation. Distinguish provider unavailable,
  provider locked, no local profile, missing key and membership declined.
- Check **Join a server** and **Interaction plan** in the
  [workspace](../../design/README.md#implementing-a-design). If an error
  lacks an approved state, request confirmation and update FigCraft first.
  A permanent platform limitation must not lead to an endless retry.

## Out of scope
Reordering first launch or moving the backup reminder. Those are proposals
for T-144.

## Acceptance criteria
- Table-driven tests cover new, returning, multiple and conflicted profiles,
  declined membership, new and changed pins, provider failures and failed
  invitations. Discovery sends no credentials. Cancelling a pin replacement
  preserves the saved pin. Rapid submit sends one join.
- Cancel or switch server during each asynchronous step. Late replies do not
  change the new flow. A retry retains the intended destination and username.
- Keyboard-only tests cover focus, Escape and recovery. Compare installed
  760 × 600 and 1440 × 900 layouts with approved frames. Verify that chat
  works before microphone setup and voice requires an explicit join.

## Notes from implementation

Completed on 14 December 2026 after T-142 landed in `eb939e2`.
The [transition model](../../../apps/desktop/src/features/onboarding/joinFlow.ts)
owns the steps and pending operations. React handles form fields and focus.
Client core and the desktop host retain the profile and membership rules.

The baseline onboarding and profile suites passed 76 tests across eight
files. A new regression test reproduced two native join requests from
two submissions in the same render.

On 14 December the maintainer approved both frames in the
[FigCraft workspace](../../design/Sideband%20workspace.figcraft) under
**Join a server → Unsupported profiles · #143** (**Unsupported profiles · First launch**
and **Unsupported profiles · Saved server**) and the board now under
**Interaction plan → Join a server → Archive · Profile-first join**.
The active workspace now includes both entry points. Temporary access
failures keep Try again. A permanent platform limitation offers Close.

The join dialog now claims an operation before submitting to the bridge.
Only its own completion can release that operation. A cancelled response
cannot start another lookup or finish a replacement request. The repeat
submit test now sends one join. The transition suite covers stale successes
and failures and reopening restore, pairing and backup sheets.

The first native pass used separate macOS test bundles for 760 × 600
and 1440 × 900. Escape kept required setup open. The name field received
focus on entry and empty submission. Escape from Restore returned to its
opener. The comparison exposed differences in the setup column width,
step label and secondary buttons. These now follow the approved
**First profile · guided setup** frames.

Two further regression tests reproduced a slow startup profile check
replacing an open server picker and a dismissed restore sheet reporting
success to its former opener. Startup now yields to an explicit join or
server switch. Restore completion checks that the sheet is still mounted.

## Verification

On 14 December 2026, `just check` passed with 1,138 Rust tests and
10 ignored. In `apps/desktop`, `pnpm check` passed type checking, lint,
formatting and 573 tests. All 61 Chromium cases passed with
`pnpm run test:compact`. With the test bridge, both window sizes delivered
a chat message before any microphone test. Previewing a voice room sent
no join request. Pressing **Join voice** entered the room. The keyboard
checks also covered retry, Escape and focus return.

Compared the rebuilt, separately installed macOS debug apps at 760 × 600
and 1440 × 900 with **First profile · guided setup**. The compact build
also joined a loopback server with a temporary Keychain profile. The
displayed fingerprint matched the server. A rejected invitation kept the
username and returned focus to the invite code. Replacing only that code
opened **#general**. A message sent before audio setup was still there
after quitting and signing in with the saved membership. Escape from the
picker returned focus to **Sign-in options**. The voice preview waited
for **Join voice**. No microphone or listening test was performed.
The test server, QA profiles, bundles and temporary key were removed.

The browser bridge simulated unsupported systems and keyring errors.
Replaying the draft and approval in memory reproduced the active FigCraft
document exactly, with both entry points and no remaining draft page.
The setup order and backup reminder remain the baseline for T-144.
