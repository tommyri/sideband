# T-182 — Add Krillion statistics, recaps and reminders

Status: todo
Phase: 6
Priority: P2
Size: M
Depends on: T-181, T-175
Paths: `examples/`, `docs/apps/`

## Goal

Turn the daily board into an opt-in group ritual without spoilers or repeated
posts.

## Implementation

1. Record the verified reset rule or let the host configure the cutoff. Close a
   dive once and publish at most one optional recap after closing. Include only
   players who opted into public sharing. Offer opt-in local reminders from
   the active board's deadline. Suppress them if a private view reports a
   submission or current participation cannot be checked.
2. Compute personal bests, wins, individual and group streaks, weekly, monthly
   and all-time standings and head-to-head comparisons. Specify ties, missed days,
   late corrections and retention. Use a stable per-installation alias only with
   explicit consent for cross-day statistics.
3. Support leaving, clearing stored results and rebuilding aggregates. Explain
   that already posted public summaries may persist. Reuse private views and topic
   notification controls. Keep the app blind to the follower list.

## Acceptance criteria

- [ ] Replay a week across a month boundary with ties, an absent player,
      corrections and a worker restart at cutoff. Totals match a hand-calculated
      fixture and each recap appears once.
- [ ] There are no raw answers, reminders for a submitted dive or private
      cross-player statistics for nonparticipants. Opt-out stops future sharing and
      clears the intended stored data.
- [ ] Run a seven-dive group pilot. Record duplicate posts, surprises around
      visibility and whether participants choose to keep using it. Keep field results
      distinct from the clock-driven test.

Apply the [Apps delivery checks](../07-sideband-apps.md#delivery-checks) and
follow the [FigCraft workflow](../../design/README.md#implementing-a-design)
for the proposed states before changing the UI.
