# T-144 — Compare invitation-first entry with profile-first setup

Status: awaiting-acceptance
Phase: 3
Size: S
Depends on: T-143
Paths: `docs/plan/notes/invitation-trial.md`, `docs/design/`

## Goal
Measure whether starting with a friend's invitation helps new users reach
a conversation sooner while keeping trust and recovery understandable.

## Scope
- Measure the existing three-step profile setup and copied invitation path.
  Propose preserving the invitation through profile creation or restore,
  showing the verified destination and offering backup after the first
  conversation. Explain the recovery trade-off to the maintainer.
- Obtain confirmation before drafting a change. Use the
  [single-workspace draft process](../../design/README.md#one-workspace-file-and-draft-pages)
  with a replay script. Review **Join a server → First profile · guided
  setup**, **Join from a copied invitation · #71**, **After joining · first
  conversation and voice** and the matching **Interaction plan**. Record
  page, section and frame names for both alternatives.
- With approval, compare both flows under the same conditions using sample
  accounts. Counterbalance order or use separate groups of first-time users.
  Start the clock when the tester receives the invitation. Record sample
  size, unaided completion, time to first delivered message and first
  two-way voice, prompts for help, trust mistakes and backup completion at
  the same follow-up point. Label simulated prototype steps separately.

## Out of scope
Shipping a new onboarding flow, changing profile requirements or treating
prototype clicks as proof of two-way audio.

## Acceptance criteria
- Record the conditions, raw counts, median times, limitations and conclusions
  in [the trial log](../notes/invitation-trial.md). Keep scripted actions,
  participant results and live delivery separate. Mark missing results unmeasured.
- Require trust before credentials and explicit voice entry in both paths.
  Report whether time to first delivery falls without worse unaided completion,
  trust or backup outcomes. Flag regressions for follow-up.
- Preserve the original baseline and decision history. Track the new UI and
  installed-app checks in [T-192](T-192-invitation-first.md) and
  [T-193](T-193-preferred-server.md). Keep the comparison reproducible
  after promotion using the recorded revision and replay script.

## Notes from implementation

Started on 14 December 2026 against T-143 in `57ff993`. The workspace
has separate entry points for guided setup and a copied invitation.
The desktop check measured these as one continuous path.

The [baseline measurements](../notes/invitation-trial.md#baseline-measurements)
found 12 actions to a simulated first message at both sizes with backup
deferred, 16 with a simulated backup and 14 after a restore. Voice required
a separate join. There are no participant timings yet.

The maintainer approved the prototype and comparison on 14 December 2026.
The original walkthroughs were on **Drafts · Invitation-first trial (#144)**. The proposal keeps the
invitation through creation or restore and offers backup after the first
message. The [simulated comparison](../notes/invitation-trial.md#simulated-comparison)
found 12 actions through Send in A and 10 in B for new profiles choosing
Later. Restore took 13 in either prototype. All 35 frames per route are
reachable. Replaying the script left the approved pages unchanged.

**16 December 2026.** The maintainer chose invitation-first and a separate,
optional preference for returning to one server's Welcome page on this device.
The [revised walkthroughs](../notes/invitation-trial.md#figcraft-walkthroughs)
and both interaction plans were approved. Use **Archive · A · Profile first**
as the comparison on **Join a server**. The [participant trial](../notes/invitation-trial.md#how-to-run-the-comparison)
remains open to validate the choice. The earlier action counts do not measure
the revised paths or show that a real guest can complete them.
