# T-181 — Submit and correct a daily Krillion result

Status: todo
Phase: 6
Priority: P2
Size: M
Depends on: T-179, T-180
Paths: `examples/`, `docs/apps/`

## Goal

Build the first daily activity as an example worker using the public app
contract. Validate that a third party can build a game-specific board without a
special desktop parser or access to channel history.

## Implementation

1. Collect consented, sanitized browser result samples and verify the dive
   number and score format. Support an explicit manual submission and a paste
   preview. Treat the score as self-reported. Discard answers and the source text.
   Support an optional emoji graph only when present and safe.
2. Use a unique board per installation, channel and dive number. Bind entries
   to the invoking participant, allow correction and withdrawal and define ties.
   Use the game's dive identity across time zones. Do not depend on an unverified
   browser API or Discord account.
3. Show participation only before submission and standings to eligible
   submitters. Update the existing board in place. Recheck each view after
   corrections, withdrawal and access changes. Keep game rules in the example with
   local persistent storage.

## Acceptance criteria

- [ ] Two simultaneous first entries create one board. A repeated paste cannot
      double-count. A correction changes the order. Two players in different time
      zones land on the same dive. Reject a practice result or unrecognized paste
      with manual entry available.
- [ ] An observer inspecting the wire cannot see hidden scores or answers. An
      opted-out player receives no further private results. No channel scan,
      clipboard watcher or game login is required.
- [ ] Run from the public guide in the test room or a disposable server,
      restart the worker and demonstrate a late join. Record actual format samples
      separately from simulated data.

Apply the [Apps delivery checks](../07-sideband-apps.md#delivery-checks) and
follow the [FigCraft workflow](../../design/README.md#implementing-a-design)
for the proposed states before changing the UI.
