# T-138 — Refresh only the desktop views affected by a change

Status: done
Phase: 3
Size: M
Depends on: T-137
Paths: `crates/ss-client-core/src/state/mod.rs`, `apps/desktop/src/lib/`, `apps/desktop/src/store/`, `apps/desktop/src/features/`, `apps/desktop/src-tauri/src/`, `apps/desktop/e2e/`

## Goal
Keep reaction traffic local to chat and make state ordering consistent across
the workspace. Previously `messagesChanged` scheduled a voice view rebuild
and requested all saved servers even when no unread count changed.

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

On 13 December 2026 the desktop started consuming `ss://view-change`.
Rust projects the requested status, unread counts, channels, members,
permissions and call state through `get_view_updates`. Reconnecting also
invalidates call readiness when the seat stays the same. The workspace
owns navigation and loading older direct messages. Previews and clients
without stamps retain the previous refresh path.

The store tracks sequence per session and revision per view. A sequence
gap triggers directory, server and open chat reads. A duplicate triggers
none. A replaced account loses its old view and selection immediately.
The active call carries its own revision because the shell reads it
separately from the roster.

### Verification

- The [reaction comparison](T-132-desktop-snapshot-ordering.md#reaction-baseline-for-t-138)
  used the production web build with a mocked bridge. In 100 changes, two
  reads of `general` were the only requests for view data. The badge, call,
  reply and focus stayed unchanged. The Rust replay independently produced
  100 conversation-only changes, an unchanged unread revision and the same
  final two reactions, including the current user's.
- Native projection tests compare scoped data to the same fields in a full
  snapshot. Store tests cover a duplicate mention, a remote read, delayed
  and reversed replies, a gap, a moderator move with a draft, revoked
  access and a different account at the same address.
- Desktop tests cover older DM restoration and keyboard focus. The compact
  browser suite exercised automatic recovery, manual rejoin and leaving
  while offline with scoped events enabled.
