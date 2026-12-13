# T-139 — Measure the complete Welcome with live video tracks

Status: done
Phase: 4
Size: S
Depends on: T-074, T-112, T-116, T-121
Paths: `crates/ss-server/src/connection.rs`, `crates/ss-server/src/connection/bots.rs`, `crates/ss-server/src/observe.rs`, `crates/ss-server/src/http/internal.rs`, `crates/ss-server/src/limits.rs`, `crates/ss-server/tests/ops.rs`, `crates/ss-server/tests/welcome_bound.rs`, `crates/ss-server/tests/welcome_bound/live.rs`, `docs/security.md`

## Goal
Measure the real sign-in envelope and identify when optional state crowds
out a login. The T-112 cap fixture at `3c9d475` left 61,286 bytes in a
1 MiB frame. It counted audio seats only. One video codec description may
use 65,536 bytes before rendition metadata. Verify whether a live share can
prevent sign-in.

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

On 13 December 2026 the size fixtures switched to the production envelope
builder. The authenticated listener measures the encoded candidate before
and after the existing DM halving loop. Internal metrics aggregate bytes,
trimmed candidates, DM entries removed and oversize refusals. No member,
session, channel or credential is a metric label.

The [loopback fixtures](../../../crates/ss-server/tests/welcome_bound/live.rs)
use a real voice seat and a screen publisher. The viewer signs in again
after a room permission change. Compare the first reply with the diagnostics
using `cargo test -p ss-server --test welcome_bound -- --nocapture`.

### Measurements

Measured on 13 December 2026 against the working tree based on `f835ef5`.
Bytes include the whole protobuf envelope. The limit is 1,048,576 B before
the separate transport prefix. A refused row reports the final candidate
size. Only the error crossed the wire.

| QUIC sign-in | Before (B) | After (B) | DMs deferred | First reply |
|---|---:|---:|---:|---|
| 8 members, visible screen | 2,263 | 2,263 | 0 | Welcome |
| Same viewer, room hidden | 1,803 | 1,803 | 0 | Welcome |
| Same viewer, access restored | 2,263 | 2,263 | 0 | Welcome |
| 14 grants, full screen descriptions | 1,027,052 | 1,027,052 | 0 | Welcome |
| 14 grants, same screen and 100 DMs | 1,065,652 | 1,046,370 | 50 | Welcome |
| 18 grants, audio only | 1,025,025 | 1,025,025 | 0 | Welcome |
| 18 grants, audio and 100 DMs | 1,063,625 | 1,044,343 | 50 | Welcome |
| 18 grants, visible screen and 100 DMs | 1,137,508 | 1,098,926 | 100 | INVALID |
| Same viewer, room hidden | 1,063,018 | 1,043,736 | 50 | Welcome |

The small group used 32-byte codec descriptions. The larger fixtures had
998 long profiles plus a publisher and viewer, 250 roles, 498 text rooms
with read cursors, one voice room, one category and 65,536 topic bytes.
Grants are per background profile, in addition to `@everyone`. A visible
screen with 65,536 + 4,096 + 4,096 description bytes added 73,883 B with
metadata and framing. The refusal exceeded the limit by 50,350 B with
only the DM paging cursor left. This is a legacy sign-in limitation.

The separate T-112 synthetic audio example measured 987,137 B with
61,439 B spare using current feature strings. It budgets a seat on every
connection and a cursor on every channel. The typical 8,000-member example
measured 884,214 B. See [section 7](../../security.md#7-input-limits).

The loopback tests compare encoded replies with Prometheus deltas, check
the retained DM page and cursor, and reconstruct the refused candidate.
The process test checks the actual internal `/metrics` output after sign-in.
Reuse both grant counts in [T-140](T-140-paged-welcome-server.md).
