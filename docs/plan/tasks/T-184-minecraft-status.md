# T-184 — Show Minecraft status in a channel panel

Status: todo
Phase: 6
Priority: P2
Size: M
Depends on: T-183
Paths: `examples/`, `docs/apps/`

## Goal

Make the Minecraft panel the first live operational example. Use only the
worker contract available to an ordinary third-party author.

## Implementation

1. Record the actual edition, version, hosting arrangement and read interface
   before choosing the connector. Evaluate the Java management protocol where
   supported. Start with a simulated host. Keep deployment instructions and the
   connector outside the Sideband server.
2. Publish online state, player count, capacity and last successful update,
   with names only when approved. Include a status command and refresh action. Add
   uptime or backup time only when the host reports it. Coalesce bursts of join
   and leave events.
3. Use stable world bindings and keep host credentials on the connector.
   Distinguish known offline, unavailable host, stale worker and unknown fields.
   Document a read-only configuration independent of T-185.

## Acceptance criteria

- [ ] Panel, refresh and slash status agree on the same world and revision.
      Rapid player changes create no chat spam. A stale poll cannot overwrite a later
      report.
- [ ] Stop the connector while the server is online. The panel shows dated
      information and recovers after restart. Concealed player names, addresses and
      admin credentials never enter the card or logs.
- [ ] A read-only install cannot operate the host. Demonstrate on a controlled
      Minecraft instance when available and record the supported host and version.

Apply the [Apps delivery checks](../07-sideband-apps.md#delivery-checks) and
follow the [FigCraft workflow](../../design/README.md#implementing-a-design)
for the proposed states before changing the UI.
