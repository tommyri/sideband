# T-177 — Deliver actions and accept public or private replies

Status: todo
Phase: 6
Priority: P1
Size: M
Depends on: T-172, T-176
Paths: `crates/ss-server/`, `crates/ss-proto/`, `examples/`, `docs/apps/`

## Goal

Finish #88 delivery for an external worker. A bot can answer one action without
access to the conversation.

## Implementation

1. Persist bounded pending work with an expiry and an idempotency key. Deliver
   to the owning worker over the existing SSE or native path. Define one active
   recipient when several connections exist. Do not hold the database writer while
   waiting for a response.
2. Bind a reply capability to the request, recipient, installation generation,
   audience and deadline. Allow immediate response, deferral, limited edit and
   follow-up. Keep private responses out of shared events, history, logs, search
   and notifications to others.
3. Recheck rights before delivery and accepting the result. Specify offline,
   timeout, replay after restart and lost response behavior. Update both example
   workers with a typed roll action. Show how to reconcile external effects that
   cannot safely be retried.

## Acceptance criteria

- [ ] A command-only worker answers once after a lost acknowledgement. Two open
      connections cannot both claim the invocation. Another worker cannot respond.
      Replay never revives expired work.
- [ ] A second member sees the public answer and no private answer, even after
      reconnect. Revocation mid-request blocks replies and follow-ups. The member
      gets a bounded outcome if the worker vanishes.
- [ ] A slow worker leaves unrelated chat responsive. Document queue bounds and
      test overflow under sustained load on both transports.

Apply the [Apps delivery checks](../07-sideband-apps.md#delivery-checks).
