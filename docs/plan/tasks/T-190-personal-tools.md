# T-190 — Pair one personal control with the desktop

Status: todo
Phase: 6
Priority: P3
Size: M
Depends on: T-189
Paths: `apps/desktop/`, `crates/ss-client-core/`, `examples/`, `docs/apps/`

## Goal

Allow a personal utility or Stream Deck control to show readiness and invoke
one bound action through the local desktop.

## Implementation

1. Prototype a narrowly scoped local pairing in Rust with explicit on-device
   approval. Bind it to a profile, server, action and lifetime. Expose only the
   readiness indicator and the member's own ready action. Include an inspector and
   immediate unpair.
2. Route input through existing action authorization. Reject arbitrary
   commands, file paths and server-selected local destinations. Store device
   credentials locally, outside webview state and exported settings. Describe
   trust in separately installed OS software.
3. Publish a tiny simulated key and a reproducible physical-device checklist.
   Do not require hardware for automated tests.

## Acceptance criteria

- [ ] A key shows the current permitted status and invokes the same action as a
      click. A server manager cannot pair a member's device. Deny unknown peers and
      stale sessions.
- [ ] Switch profile, revoke access, unplug and unpair. Clear indicators and
      stop delivery. No room messages, roster, local account credentials or raw
      device secrets reach the other side.
- [ ] Complete a pairing, status update and unpair with the simulated key
      on a clean profile. Record a separate physical Stream Deck trial,
      including device reconnect and a press after the activity ends.

Apply the [Apps delivery checks](../07-sideband-apps.md#delivery-checks) and
follow the [FigCraft workflow](../../design/README.md#implementing-a-design)
for the proposed states before changing the UI.
