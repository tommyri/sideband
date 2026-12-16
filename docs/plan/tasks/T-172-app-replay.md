# T-172 — Resume permitted events after a disconnect

Status: todo
Phase: 6
Priority: P1
Size: M
Depends on: T-170
Paths: `crates/ss-server/`, `crates/ss-proto/`, `examples/bot-python/`, `docs/bots.md`

## Goal

Resolve #80 with a bounded reconnect guarantee that respects both original and
current access.

## Implementation

1. Compare retaining the filtered stream briefly with re-filtering a shared
   bounded log. Measure bytes, CPU, stream slots and correctness across grant
   changes. Record a choice and explicit window, memory and eviction bounds before
   committing to a mechanism.
2. Issue SSE event IDs and handle Last-Event-ID. Bind cursor to installation,
   credential generation and stream policy. Order replay and live delivery at one
   boundary. Expire unverifiable gaps with cursorExpired and a fresh permitted
   snapshot. Define and exercise native QUIC recovery explicitly.
3. Update the Python example and the author contract. Document the distinction
   between transient replay, refreshing current state and durable history. Do not
   buffer unbounded per-worker history.

## Acceptance criteria

- [ ] Drop the stream at the forced nine-minute cutoff and during a publish.
      Resume within the window without gaps or duplicate logical events. Expired,
      foreign, pre-restart and rotated cursors trigger explicit recovery.
- [ ] Lose and regain access while disconnected. No event from an unauthorized
      period is delivered. A newly granted channel cannot reveal earlier events.
- [ ] Enforce both stream slots, memory and request budgets with slow readers.
      A reconnect never turns an expired invocation into an active one.

Apply the [Apps delivery checks](../07-sideband-apps.md#delivery-checks).
