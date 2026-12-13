# T-138 — Refresh only the desktop views affected by a change

Status: todo
Phase: 3
Size: M
Depends on: T-137
Paths: `apps/desktop/src/lib/`, `apps/desktop/src/store/`, `apps/desktop/src/features/`, `apps/desktop/src-tauri/src/`, `apps/desktop/e2e/`

## Goal
Keep reaction traffic local to chat and make state ordering consistent across
the workspace. Today `messagesChanged` schedules a voice view rebuild and
requests all saved servers even when no unread count changed.

## Scope
- Use T-137 in the event listener and stores. Give navigation and older DM
  restoration to the workspace, separate from active call state. Keep drafts,
  scroll position, focus and selection in React, scoped to the right account.
- Coalesce dirty views, drop duplicates and obsolete results, and recover
  from a gap using an authoritative snapshot. Preserve startup and explicit
  resync. Remove superseded broad refreshes once all consumers migrate.
- Instrument bridge calls and serialized payload sizes in tests only. Use the
  same fixture before and after, with two servers, a populated roster, an
  active call and an open conversation. Count after initial loading settles.

## Out of scope
New UI, production telemetry or fetching history directly from the webview.

## Acceptance criteria
- Replay 100 reaction additions/removals in one channel, including a burst
  while a read is pending. Verify final counts and own flags against Rust.
  Require zero directory, full server, unrelated chat or roster reads and
  unchanged badges. Record call counts and bytes beside the T-132 baseline.
- A new mention updates the correct badge once. Reading it on a second
  device clears it. A moderator move changes the dock without losing a draft.
  A profile switch never shows the previous account's conversation.
- Simulate a dropped event, duplicate event, late old response and reversed
  replies. After recovery, the affected views equal a clean snapshot. Exercise
  compact call recovery, older DM restore and keyboard focus in desktop tests.

## Notes from implementation
