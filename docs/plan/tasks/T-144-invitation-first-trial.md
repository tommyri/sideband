# T-144 — Compare invitation-first entry with profile-first setup

Status: awaiting-acceptance
Phase: 3
Size: S
Depends on: T-143
Paths: `docs/plan/notes/invitation-trial.md`, `docs/design/`

## Goal
Decide whether starting with a friend's invitation helps new users reach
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
- If the proposal is declined, record the decision and retain the current
  flow. Otherwise write the comparison in `notes/invitation-trial.md`
  with conditions, raw counts, median times, limitations and a recommendation.
  Use “unmeasured” for outcomes the prototype cannot exercise.
- Require explicit trust before credentials and explicit voice join in
  both paths. Recommend adoption only if median time to first message falls
  without lower unaided completion, weaker trust checks or lower backup completion.
  If evidence is incomplete, identify the missing trial and defer adoption.
- Record the maintainer's decision and preserve the original history. For
  an approved change, move the draft sections to the themed pages, retire
  the draft and open a separate implementation task covering the approved
  frames, installed-app comparison and final walkthrough cleanup.

## Notes from implementation

Started on 14 December 2026 against T-143 in `57ff993`. The workspace
has separate entry points for guided setup and a copied invitation.
The desktop check measured these as one continuous path.

The [baseline measurements](../notes/invitation-trial.md#baseline-measurements)
found 12 actions to a simulated first message at both sizes with backup
deferred, 16 with a simulated backup and 14 after a restore. Voice required
a separate join. There are no participant timings yet.

The maintainer approved the prototype and comparison on 14 December 2026.
Both [FigCraft walkthroughs](../notes/invitation-trial.md#figcraft-walkthroughs)
are on **Drafts · Invitation-first trial (#144)**. The proposal keeps the
invitation through creation or restore and offers backup after the first
message. The [simulated comparison](../notes/invitation-trial.md#simulated-comparison)
found 12 actions through Send in A and 10 in B for new profiles choosing
Later. Restore took 13 in either prototype. All 35 frames per route are
reachable. Replaying the script left the approved pages unchanged.

**Adoption deferred.** Approval covers testing only. The remaining
[participant trial](../notes/invitation-trial.md#how-to-run-the-comparison)
needs separate first-time groups and comparable completion, help, trust
and backup observations. Actual first-message and two-way voice times
need working peers. Record those results and the maintainer's decision
before promoting the draft or creating an implementation task.
