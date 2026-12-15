# T-136 — Verify an hour-long call from invitation through recovery

Status: todo
Phase: 4
Size: S
Depends on: T-074, T-076, T-084, T-085, T-087, T-089, T-132
Paths: `docs/alpha-test-checklist.md`, `docs/plan/notes/installed-call.md`, `docs/plan/tasks/ACCEPTANCE.md`

## Goal
Verify the whole journey from a clean installation to a recovered call with
two people on separate machines. Use [T-076](T-076-guided-voice-testing.md)
reports and keep [T-018](T-018-spike-evaluation.md) as the listening verdict.

## Scope
- Run the two-person session from the alpha checklist.
  [T-147](T-147-installed-call-preparation.md) covers preparation of the
  checklist and run record. Start with Mac and Windows.
  Repeat on Linux once T-134 permits a clean join. Record each platform
  separately. Run the applicable T-081 through T-085 checks first.
- Install matching labelled builds, join by invitation, exchange messages,
  join voice explicitly and verify two-way sound. Keep a reply draft open.
- Over at least 60 minutes, exercise global push-to-talk during a game,
  headset unplug/replug, mute, sleep/wake and an intentional server restart.
  Send one identifiable test message during recovery. Include a separate
  interval with screen sharing on a constrained uplink and compare it to
  voice alone. Record impairment settings and incident times.
- Use the [evidence rules](../05-testing-app.md#evidence-workflow). Keep
  sanitized results in `notes/installed-call.md` and link the relevant
  matrix rows to the same run IDs.

## Out of scope
Changing voice defaults or substituting an automated reconnect test for
listener observations.

## Acceptance criteria
- Each pair confirms two-way audio before and after recovery. With one client
  muted, peers hear no speech across the interruption. A held shortcut cannot
  restart transmission without a fresh press. Leaving while offline prevents
  rejoin in a separate attempt.
- The intended room and reply draft survive recovery, each queued message
  appears exactly once, and the server has one voice seat per active account.
  Verify the T-083 playback queue target (about 25 ms or less in steady state)
  and zero overflow. Report dropouts, clipped onsets and recovery times.
- Record builds, devices, backend, network, per-step pass/fail and report IDs.
  A missing platform stays open. Give each failure a reproduction and a
  follow-up task before retesting. A completed report alone earns no pass.

## Notes from implementation
