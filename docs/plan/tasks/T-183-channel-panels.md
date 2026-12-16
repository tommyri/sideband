# T-183 — Add a persistent app panel to a channel

Status: todo
Phase: 6
Priority: P2
Size: M
Depends on: T-179, T-180, T-149
Paths: `crates/ss-server/`, `crates/ss-proto/`, `crates/ss-client-core/`, `apps/desktop/`

## Goal

Let a channel manager add a persistent app panel to #minecraft. The panel stays
available as chat scrolls. Members can open or collapse it without changing the
shared binding.

## Implementation

1. Confirm the panel placement, management permission and compact interaction
   in FigCraft. Start with a single bounded panel per channel. Choose an installed
   app and an allowed activity or status source, preview it as a member, then add,
   replace or remove it. Handle concurrent managers.
2. Persist a channel-to-view reference with a revision. Reuse T-180 projections
   and T-179 actions. Store each person's display preference separately. Resolve
   the current view on open and resume, and keep the composer, history, mini
   player and voice controls reachable.
3. Differentiate collapse, detach, end and uninstall. Handle an offline worker,
   last successful update, no data, channel removal and lost rights. Opening the
   panel may fetch its view but must never start a server, game or audio session.

## Acceptance criteria

- [ ] Add a panel, post enough messages to scroll its origin away and reopen
      from a second device. The same binding survives sign-in and server restart. A
      member's collapse does not affect anyone else.
- [ ] A member without management rights cannot replace it by a crafted
      request. Revocation drops private state and pending actions. Removing a panel
      leaves chat and the underlying installation intact.
- [ ] Mount a second fixture such as the Krillion board without adding
      game-specific UI. Verify screen reader navigation and compact access to chat
      alongside a busy panel and a voice call.

Apply the [Apps delivery checks](../07-sideband-apps.md#delivery-checks) and
follow the [FigCraft workflow](../../design/README.md#implementing-a-design)
for the proposed states before changing the UI.
