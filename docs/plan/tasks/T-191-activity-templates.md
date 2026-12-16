# T-191 — Share reusable setups across servers

Status: todo
Phase: 6
Priority: P3
Size: M
Depends on: T-189, T-171
Paths: `crates/ss-server/`, `apps/desktop/`, `docs/apps/`, `examples/`

## Goal

Let another community reuse a successful setup without copying private state or
installing executable code.

## Implementation

1. Test a second use such as a volunteer help queue. Derive the smallest common
   template fields from the two actual setups. Document a bounded data-only format
   with built-in behaviors and optional named binding slots.
2. Export settings only. Import into a preview, validate limits and references
   and ask the destination manager to choose channels, roles and optional app
   bindings. Recheck authority on apply. Support cancelling and creating an
   independent second instance.
3. Add sanitized examples to the author guide. Keep scripting, arbitrary
   network requests, code deployment and a public directory out of the format.

## Acceptance criteria

- [ ] Export a used game night and inspect the file. No source IDs, member
      data, credentials, activity history, local devices or grants survive. Import on
      another server and run with fresh participants.
- [ ] A malformed, oversized or executable template fails with no partial
      installation. Removing a binding or importing twice cannot expand access or
      change an existing activity.
- [ ] Record whether a second group adapts the setup without editing code. If
      the two examples need incompatible behaviors, document the limit before adding
      a general automation language.

Apply the [Apps delivery checks](../07-sideband-apps.md#delivery-checks) and
follow the [FigCraft workflow](../../design/README.md#implementing-a-design)
for the proposed states before changing the UI.
