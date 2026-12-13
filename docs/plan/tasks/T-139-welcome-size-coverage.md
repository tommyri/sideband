# T-139 — Measure the complete Welcome with live video tracks

Status: todo
Phase: 4
Size: S
Depends on: T-074, T-112, T-116, T-121
Paths: `crates/ss-server/src/connection.rs`, `crates/ss-server/src/observe.rs`, `crates/ss-server/tests/welcome_bound.rs`, `docs/security.md`

## Goal
Measure the real sign-in envelope and identify when optional state crowds
out a login. The T-112 cap fixture at `3c9d475` left 61,286 bytes in a
1 MiB frame. It counted audio seats only. One video codec description may
use 65,536 bytes before rendition metadata. A live refusal remains unverified.

## Scope
- Drive the production envelope builder and voice snapshot from
  `tests/welcome_bound.rs`. Include current feature strings, profile fields,
  read cursors, guild limits, live audio and screen tracks, the full codec
  description and both rendition descriptions. Vary roster and role grants.
- Measure before and after DM trimming. Test changes in channel visibility
  between sessions. Use a realistic small fixture alongside the limit cases.
- Export aggregate encoded sizes, trimming and oversize refusal counts through
  server diagnostics without identities, credentials or per-room labels.
  Reconcile the size claim in section 7 of the security guide.

## Out of scope
Increasing the frame cap, deleting existing content or changing wire behavior.

## Acceptance criteria
- `cargo test -p ss-server --test welcome_bound -- --nocapture` reports
  measured sizes for each fixture. Compare against `MAX_FRAME_LEN`, including
  framing of fields inside the protobuf. Keep existing assertions.
- A loopback sign-in verifies the actual outcome for a visible live share,
  a hidden share and a viewer whose access changed. Check the final envelope
  and diagnostics against the measurements. Record any refusal as a legacy
  limitation and reuse that fixture in T-140.
- No oversize frame reaches the wire. Tests distinguish a recoverable DM
  trim from an oversized remainder with no DMs left.

## Notes from implementation
