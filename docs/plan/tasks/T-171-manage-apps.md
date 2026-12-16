# T-171 — Install, inspect and remove apps on desktop

Status: todo
Phase: 6
Priority: P1
Size: M
Depends on: T-168, T-170, T-148
Paths: `apps/desktop/`, `crates/ss-client-core/`, `crates/ss-server/`

## Goal

Deliver the desktop parts of #86 and #87. A manager can explain who operates an
app, what it receives in a given channel and how to stop it.

## Implementation

1. Show installed apps, external operator and responsible manager, connection
   health, last contact, expiry and effective grants by channel. Distinguish a
   valid credential from a connected worker. Include a member-visible access
   summary.
2. Support presets, manual choices, role assignment and manifest review with a
   before/after comparison. Separate a simple webhook from a command worker. Show
   the optional identity only where needed. Confirm rotation, revocation and
   transfer. Show the secret once.
3. Wire cross-admin updates into T-148 revision handling. Extend the
   instructions and test receipts from T-168 to the approved subset. Make paused,
   ownerless, stale, denied and disconnected states actionable.

## Acceptance criteria

- [ ] Import grants nothing until confirmation. An unauthorized user cannot
      administer via UI or wire. Lost access during review prevents acceptance.
      Expansion requires fresh approval.
- [ ] A second admin sees a reduction without reconnecting. Revoking during a
      live test disconnects the worker and disables its actions. Historical
      attribution remains.
- [ ] A member can distinguish a chat reader from a command-only app and see
      how to remove a personal connection where one exists. Keyboard navigation never
      exposes a secret in an ordinary status view.

Apply the [Apps delivery checks](../07-sideband-apps.md#delivery-checks) and
follow the [FigCraft workflow](../../design/README.md#implementing-a-design)
for the proposed states before changing the UI.
