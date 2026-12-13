# T-135 — Align the architecture, guides and interaction plan with profile sign-in

Status: done
Phase: 3
Size: S
Depends on: T-043, T-131
Paths: `docs/plan/01-architecture.md`, `docs/plan/tasks/T-043-onboarding-ui.md`, `README.md`, `docs/testing-app.md`, `docs/user-guide.md`, `docs/design/`

## Goal
Give a tester and a contributor the same description of first launch,
authentication and recovery as the shipping code.

## Scope
- Correct the HTTPS arrow in `01-architecture.md`. Show Rust holding pins
  and credentials, and distinguish profile keys from saved session tokens.
  Replace the password-hash description using the
  [identity contract](../../protocol/profile-identity.md). Describe what
  the shell owns today and label planned moves separately.
- Reconcile the README, first-launch instructions, testing guide and
  [T-043 manual script](T-043-onboarding-ui.md#manual-acceptance-script)
  with profile creation, restore, saved sessions and declined membership.
  Keep historical implementation notes intact.
- In FigCraft review **Interaction plan → Join a server → New member entry
  and recovery** and **Per-server profile choice · pairing and recovery**.
  Identify obsolete password instructions. Follow the
  [workspace approval process](../../design/README.md#implementing-a-design)
  for any edit. Preserve decision history and archived alternatives.

## Out of scope
Changing the approved join sequence or introducing new authentication methods.

## Acceptance criteria
- Walk through clean first launch, a returning member, an expired session
  and a rejected invitation. The current instructions match visible actions
  and identify when certificate review is required. No active step directs a
  user to enter a server password.
- Record the reviewed frames and maintainer decision. After approval, check
  the active walkthrough links and regenerate affected previews. Keep any
  pending decision in the [matrix](ACCEPTANCE.md).
- `just plan-check` passes, including the relative links and protocol checks.

## Notes from implementation

On 13 December 2026 the maintainer approved both sections on **Drafts ·
Profile access (#133, #135)**. On **Interaction plan → Join a server**,
**New member entry and recovery** now covers certificate review, username,
invitation and saved sessions. **Per-server profile choice · pairing and
recovery** keeps the remembered choice on refusal and separates key errors
from profile creation. Removed the obsolete password instructions and
layer name. The existing frames, links and archived alternatives remain.

The [design guide](../../design/README.md) links the refreshed walkthrough,
the four T-133 recovery states and the replay script. Verified the workspace
opens, all previous flow entries remain and each new **Try again** link
reaches **Profile-first · join with your profile**. Removed the draft page.

Checked first launch, returning membership, expired saved session, rejected
invitation and certificate review against the onboarding tests and the
updated [manual script](T-043-onboarding-ui.md#manual-acceptance-script).
The desktop checks and `just plan-check` passed. Installed platform checks
remain with T-043 and T-134.
