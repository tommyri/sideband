# T-137 — Publish versioned client views and scoped change events

Status: done
Phase: 3
Size: M
Depends on: T-089, T-127, T-130, T-132
Paths: `crates/ss-client-core/src/`, `apps/desktop/src-tauri/src/`, `apps/desktop/src/lib/generated/`, `apps/desktop/src/lib/fixtures/view-events.json`, `apps/desktop/src/lib/view-events.test.ts`

## Goal
Give the desktop a small, ordered interface to the Rust state it already
mirrors. A change to one message should identify its conversation and leave
other views alone.

## Scope
- Define view identities for the saved directory, per-server status and
  unread counts, channels and members, active call and open conversation.
  Keep session, permission, membership and message decisions in client core.
  The shell owns the saved directory and translates events to typed IPC.
- Bind snapshots and notifications to the server, account and live connection
  generation where applicable. Give each view a monotonic revision captured
  with its contents. Invalidate old generations on replacement or disconnect.
- Map each event to affected views. Distinguish reactions and edits from
  events that change unread counts. Specify the initial subscription,
  revision gap and lag recovery rules. Preserve the existing full refresh
  during migration and regenerate the TypeScript bindings.

## Out of scope
Wire protocol changes, rendering decisions and a second message cache in JS.

## Acceptance criteria
- Rust tests exercise a table of message, reaction, read, role, channel,
  participant, profile and reconnect events. A reaction changes only its
  conversation. Revoking access invalidates cached content immediately.
- Race an update with snapshot creation. Consumers can detect a gap or
  duplicate and converge on a fresh snapshot. Old-generation events are
  distinguishable even after reconnecting as the same user.
- A shell integration test forces a lagged receiver and verifies resync.
  Generated types round-trip the Rust fixtures. Existing desktop consumers
  remain functional until [T-138](T-138-scoped-desktop-refresh.md) switches over.

## Notes from implementation

On 13 December 2026 the client core began publishing changes under the same
write lock that updates the corresponding state. Rust owns account identity,
membership, permissions, unread counts and conversation revisions. The
desktop shell owns the directory revision and adds the canonical server ID.
The webview still uses the existing full refresh until
[T-138](T-138-scoped-desktop-refresh.md). Snapshot stamps are optional in
the TypeScript bindings for older fixtures. A disconnected directory entry
has no live server stamp.

### How to consume the events

1. Subscribe to `ss://view-change` **before** reading `get_snapshot`.
   Buffer notifications until the initial snapshots arrive. A directory
   notification gives the latest revision. Several writes may coalesce.
   Reread the directory whenever its revision advances and discard views
   for removed or replaced clients.
2. Match server ID, account ID and generation together. A generation lasts
   only within one process. On a new generation or a `reset`, discard the
   old views and in-flight replies and read the current server again. The
   active call can belong to a different server and carries its own stamp.
3. Track the contiguous **sequence** for each live generation, including
   events about hidden views. Ignore duplicates. A jump requires a fresh
   server read, including any open conversation. The native bridge also
   resubscribes and emits a reset if its bounded receiver falls behind.
   Replay buffered notifications after the read. A partial reply covers
   only its listed views and cannot acknowledge updates to other views.
4. A view's revision is the sequence of its last change and may skip
   numbers. Reject replies older than the latest invalidation of any
   included view. A reaction dirties only its conversation. Edits and
   history merges invalidate badges when their values change. A `revoked`
   event immediately removes the conversation and cancels pending reads.
   Server removal clears access even when only a transport close code arrives.

### Verification

Core tests cover message, edit, reaction, read, channel, role, profile and
participant changes, a concurrent writer, same-account reconnect, changed
account and revocation. Shell tests force receiver lag, resume with the next
change and compare the serialized sequence with the shared
[fixture](../../../apps/desktop/src/lib/fixtures/view-events.json) checked
against generated TypeScript types. A directory test checks two renames
against one fresh snapshot.
