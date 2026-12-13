# T-140 — Negotiate a bounded Welcome and serve authorized pages

Status: todo
Phase: 4
Size: M
Depends on: T-139
Paths: `crates/ss-proto/`, `crates/ss-server/`, `docs/plan/02-protocol.md`, `docs/protocol/`, `docs/security.md`

## Goal
A capable client can sign in even when the complete roster and visible
screen tracks cannot fit in one frame. Keep the existing 1 MiB limit.

## Scope
- Add an opt-in capability to the initial handshake using new protobuf tags.
  Identify the selected mode in the reply. Preserve the legacy exchange
  for clients that do not opt in. Keep `Welcome` or `Error` first (T-116).
- Bound the initial state by encoded bytes. Include identity, session and
  connection information, current permissions for visible rooms, read
  cursors and the caller's voice state. Account for every growing field,
  including role grants. Keep DM paging and emoji revision semantics.
- Return authorized member and track details in bounded pages tied to a
  snapshot generation. Define how later events supersede page contents,
  when to invalidate a cursor and how to restart. Recheck access on every
  page. Bound server memory and cursor lifetime. Never hold a database
  transaction or the event bus lock while waiting for the next request.
- Update the protocol and size documentation in the implementation PR.
  Include mixed-version behavior, revocation and restart semantics.

## Out of scope
Changing codecs, database engines or existing clients' frame limits.

## Acceptance criteria
- All T-139 valid limit fixtures sign in in negotiated mode. Every reply
  fits the frame limit. Paging to completion with no concurrent edits returns
  exactly the authorized snapshot, including all visible tracks.
- Integration tests cover a concurrent mention (counted once), role change,
  revoked room access, kick, stale cursor, reconnect and abandoned paging.
  No hidden member or track data escapes after access is removed.
- An older client and a client with the capability disabled get the prior
  envelope and documented legacy outcome. Existing bot and CLI tests pass.
  Add framing round trips and parser coverage for the new messages.

## Notes from implementation

### Regression fixtures from T-139

Reuse [`Live::at_caps`](../../../crates/ss-server/tests/welcome_bound/live.rs)
with 14 and 18 grants, a live `screen(true)` track and 100 group DMs.
The [legacy measurements](T-139-welcome-size-coverage.md#measurements)
include a successful trim and a refusal after all DMs were deferred.
Keep those outcomes for clients without the capability. In negotiated mode,
verify the same viewer can sign in at both grant counts, page through all
authorized entries and lose access to the hidden room and its tracks.
