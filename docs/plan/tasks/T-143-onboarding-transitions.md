# T-143 — Make onboarding transitions explicit and testable

Status: todo
Phase: 3
Size: M
Depends on: T-135, T-138, T-142
Paths: `apps/desktop/src/features/onboarding/`, `apps/desktop/src/features/profile/`, `apps/desktop/src-tauri/src/profile.rs`, `apps/desktop/e2e/`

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
