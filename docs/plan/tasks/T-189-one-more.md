# T-189 — Fill a roster and start a game or watch night

Status: todo
Phase: 6
Priority: P3
Size: M
Depends on: T-179, T-180, T-175
Paths: `crates/ss-server/`, `crates/ss-client-core/`, `apps/desktop/`, `docs/apps/`

## Goal

Prove a built-in shared activity can run without any installed worker or bot
account. Start with a four-seat game and reuse it for a Jellyfin watch night.

## Implementation

1. Let authorized members start a time-limited roster in chat or explicitly
   from an existing announcement. Add reserve, ready, withdraw, waitlist, host
   handoff and end. Support a rematch that copies setup only.
2. Match a person's temporary interests locally against visible availability.
   Respect notification policy, expiry and quiet hours. Disclose connected-device
   requirements. Never publish the list of people waiting for a match.
3. Allow separate deliberate actions to open a game or movie, request Minecraft
   status where installed, and join voice. Keep the basic activity usable when
   every external connector is unavailable.

## Acceptance criteria

- [ ] Race two people for the last seat. Exactly one wins and the other may
      wait. A text-only member can participate. A late arrival sees the current
      roster after the host disconnects.
- [ ] A person who opted in gets at most one timely prompt. A muted or
      inaccessible room generates none. No worker receives personal matching rules.
- [ ] Trial a group session and a rematch. Record whether the group fills the
      seat without a broad ping. No previous participants, device permissions or
      media sessions carry over.

Apply the [Apps delivery checks](../07-sideband-apps.md#delivery-checks) and
follow the [FigCraft workflow](../../design/README.md#implementing-a-design)
for the proposed states before changing the UI.
