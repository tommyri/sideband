# T-185 — Manage a Minecraft world with approved actions

Status: todo
Phase: 6
Priority: P2
Size: M
Depends on: T-184
Paths: `examples/`, `docs/apps/`

## Goal

Give members and operators clearly separated Minecraft controls. A command and
a panel action must reach the same authorization and execution path.

## Implementation

1. Bind explicit operations to the verified host interface. Start with save,
   then operator-approved start, backup and stop where supported. Starting a
   stopped process needs a separate host controller. Hide unsupported operations
   and document deployment requirements.
2. Let authorized members request a start. Restrict host changes to designated
   operators. Show current occupancy and impact, confirm disruptive operations and
   recheck authority, revision and occupancy at execution. No arbitrary console
   strings, shell input or client-selected host.
3. Persist a request receipt. Use provider idempotency where available.
   Otherwise reconcile the observed state after a lost acknowledgement and require
   review on an uncertain outcome. Audit actor, world, action and outcome without
   host secrets.

## Acceptance criteria

- [ ] Exercise both entry points and direct denied requests with a simulated
      host. A hidden action, removed role, second world or changed player count
      cannot bypass confirmation. Cancellation makes zero host calls.
- [ ] Two retries of the same intent do not repeat the effect. Restart the
      worker during an ambiguous result and verify no blind retry. Opening the panel
      never executes an operation.
- [ ] On a disposable host verify one supported operation end to end, the
      observed status change and the redacted audit entry. Keep production worlds out
      of automated tests.

Apply the [Apps delivery checks](../07-sideband-apps.md#delivery-checks) and
follow the [FigCraft workflow](../../design/README.md#implementing-a-design)
for the proposed states before changing the UI.
