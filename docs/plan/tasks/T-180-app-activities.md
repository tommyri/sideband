# T-180 — Keep one shared activity with private views

Status: todo
Phase: 6
Priority: P1
Size: M
Depends on: T-173, T-177, T-137
Paths: `crates/ss-server/`, `crates/ss-proto/`, `crates/ss-client-core/`, `apps/desktop/`

## Goal

Make an activity a durable object with one identity and revision, visible
through chat or a future channel panel. Keep app-specific rules outside the
general renderer.

## Implementation

1. Store the installation or built-in owner, destination, activity ID,
   revision, lifecycle, expiry and bounded published views. Built-ins own their
   state on the server. External workers own their business data and publish
   validated replacement views. Enforce namespace, view size and activity count
   limits.
2. Provide server-filtered public and per-participant projections with
   activity-local participant references. Atomically replace related views. On
   revision gaps, load the current permitted snapshot. Reuse scoped client
   refreshes and native cards. Avoid new unread messages on each change.
3. Distinguish host departure, explicit end, expiry, deletion and app removal.
   Define ownership handoff, stale status, cleanup of private state and retention
   of deliberately shared summaries. Document the trust placed in the worker.

## Acceptance criteria

- [ ] Two members see different private fields and the same public result.
      Inspect serialized events, history, caches and diagnostics for leaks. Switching
      channels or losing membership drops inaccessible views.
- [ ] Race a stale revision with a fresh one. Reconnect and restart recover the
      latest authorized state. Deleting the activity invalidates every entry point
      and prevents late writes from restoring it.
- [ ] A host disconnect leaves a shared session usable within its lifetime. A
      missing external worker marks its state stale. No implicit audio join or
      per-update unread badge occurs.

Apply the [Apps delivery checks](../07-sideband-apps.md#delivery-checks) and
follow the [FigCraft workflow](../../design/README.md#implementing-a-design)
for the proposed states before changing the UI.
