# T-147 — Prepare installed-call validation

Status: todo
Phase: 4
Size: S
Depends on: T-076, T-087, T-141
Paths: `docs/alpha-test-checklist.md`, `docs/plan/notes/installed-call.md`, `docs/plan/tasks/ACCEPTANCE.md`, `scripts/`

## Goal
Give two testers a repeatable way to run [T-136](T-136-installed-call-recovery.md)
and correlate their evidence after a recovery failure.

## Scope
- Prepare the checklist and blank run record for T-136. Reuse the
  [evidence workflow](../05-testing-app.md#evidence-workflow) and T-076
  reports. Include builds, platforms, devices, network settings, relative
  timestamps, run and report IDs, observations and reproduction steps.
- Provide a repeatable local preflight for the existing voice, input and
  recovery checks, including the ignored outage test. Explain what still
  requires two installed clients and a listener.

## Out of scope
Running or signing off T-136, changing audio defaults or collecting
personal data from participants.

## Acceptance criteria
- A dry run identifies the exact build, checks run, failures and skipped
  checks. A failed automated check returns failure.
- Two testers can follow the same hour-long sequence and record separate
  observations for voice alone, constrained sharing, shortcuts, mute,
  device changes, sleep, restart, offline leave, draft and message delivery.
- A sanitized sample links both reports to one run and distinguishes
  untested steps from failures. The dry run leaves all installed checks open.

## Notes from implementation
