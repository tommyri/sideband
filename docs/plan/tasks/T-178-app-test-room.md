# T-178 — Test an external app with synthetic events and failures

Status: todo
Phase: 6
Priority: P1
Size: M
Depends on: T-168, T-177
Paths: `scripts/`, `examples/`, `docs/apps/`, `apps/desktop/`

## Goal

Let someone test and debug an app with the same instructions an AI agent sees.
Extend the single-post playground to event-driven apps.

## Implementation

1. Start a disposable local room using the real service, two synthetic members
   and scoped test credentials. Include an example worker, fixed seed, test clock,
   reset and one documented run command. Keep the workflow usable without an
   assistant, internet account or public callback.
2. Provide a redacted timeline of the selected synthetic envelopes, action
   validation, delivery, response and exact denial reason. Make it clear which
   member can see each result. Expose no real server payload capture.
3. Simulate duplicate events, slow responses, an expired cursor, permission
   reduction and disconnect. Allow exporting only scrubbed reproducible test
   cases. Grow the fixture library with each new activity and panel.

## Acceptance criteria

- [ ] A fresh checkout and the single T-166 entry point suffice to run the
      example, observe a private reply and fix a malformed option. A second author
      can connect a small worker in one evening.
- [ ] Replaying an exported fixture yields the same outcome and no external
      posts. Test secrets and personal data do not appear in copied output. Reset
      removes test state.
- [ ] The proposed desktop inspection view and the command-line run agree on
      errors and audience. Record any divergence from production transport rules.

Apply the [Apps delivery checks](../07-sideband-apps.md#delivery-checks) and
follow the [FigCraft workflow](../../design/README.md#implementing-a-design)
for the proposed states before changing the UI.
