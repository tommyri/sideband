# T-140 — Negotiate a bounded Welcome and serve authorized pages

Status: done
Phase: 4
Size: M
Depends on: T-139
Paths: `crates/ss-proto/`, `crates/ss-net/src/control.rs`, `crates/ss-server/`, `crates/ss-client-core/src/connection.rs`, `crates/ss-client-core/src/connection/pump_tests.rs`, `crates/ss-cli/src/`, `docs/plan/02-protocol.md`, `docs/protocol/`, `docs/security.md`

## Goal
A capable client can sign in even when the complete roster and visible
screen tracks cannot fit in one frame. Keep the existing 1 MiB limit.

## Scope
- Add an opt-in capability to the initial handshake using new protobuf tags.
  Identify the selected mode in the reply. Preserve the legacy exchange
  for clients that do not opt in. Keep `Welcome` or `Error` first (T-116).
- Bound the initial state by encoded bytes. Include identity, session and
  connection information, current permissions for visible rooms, read
  cursors and the caller's voice state. Account for every growing field,
  including role grants. Keep DM paging and emoji revision semantics.
- Return authorized member and track details in bounded pages tied to a
  snapshot generation. Define how later events supersede page contents,
  when to invalidate a cursor and how to restart. Recheck access on every
  page. Bound server memory and cursor lifetime. Never hold a database
  transaction or the event bus lock while waiting for the next request.
- Update the protocol and size documentation in the implementation PR.
  Include mixed-version behavior, revocation and restart semantics.

## Out of scope
Changing codecs, database engines or existing clients' frame limits.

## Acceptance criteria
- All T-139 valid limit fixtures sign in in negotiated mode. Every reply
  fits the frame limit. Paging to completion with no concurrent edits returns
  exactly the authorized snapshot, including all visible tracks.
- Integration tests cover a concurrent mention (counted once), role change,
  revoked room access, kick, stale cursor, reconnect and abandoned paging.
  No hidden member or track data escapes after access is removed.
- An older client and a client with the capability disabled get the prior
  envelope and documented legacy outcome. Existing bot and CLI tests pass.
  Add framing round trips and parser coverage for the new messages.

## Notes from implementation

On 13 December 2026 the server gained opt-in paging on the member QUIC
connection. `Hello.paged_welcome` offers the capability and `Welcome.paging`
selects it. The server change preserved the legacy behavior for all
existing clients. [T-141](T-141-paged-welcome-client.md) subsequently
enabled the offer on Rust member connections.

The initial transaction keeps the original read cursor and event subscription
boundary. It loads the caller's grants, visible rooms, roles, read states,
DM page and emoji revision. All visible seats and audio tracks remain in
the first reply. Roster and video walks have independent cursors. The
server keeps only the current keys and a five-minute deadline per connection.
See [paged sign-in](../02-protocol.md#paged-sign-in) for cursor scope,
restart, access checks and the precedence of live events.

### Measurements

Measured on 13 December 2026 against the working tree based on `cf46ac0`.
Run `cargo test -p ss-server --test welcome_bound -- --nocapture` to repeat
the [QUIC fixtures](../../../crates/ss-server/tests/welcome_bound/paging.rs).
Sizes include the full protobuf envelope. The first reply can use up to
1,048,576 bytes. Subsequent page replies can use up to 131,072 bytes each.

| Members | Grants per seeded member | Full screen and 100 DMs | Welcome (B) | Pages | Largest page (B) |
|---:|---:|---|---:|---:|---:|
| 1,000 | 5 | Yes | 399,931 | 9 | 73,914 |
| 1,000 | 14 | Yes | 399,931 | 9 | 75,953 |
| 1,000 | 18 | Yes | 399,931 | 9 | 85,169 |
| 8,000 | 2 | No | 36,553 | 63 | 13,743 |
| 262 | 248 | No | 12,289 | 15 | 113,424 |

The first three cases kept all 100 DMs. One track page and eight roster
pages completed each snapshot. With two maximum-size screen shares, each
share arrived on a separate page and both audio seats arrived in `Welcome`.
The dense roster triggered byte-based batch reduction.

### Regression fixtures from T-139

[`Live::at_caps`](../../../crates/ss-server/tests/welcome_bound/live.rs)
preserves the [legacy trim and refusal](T-139-welcome-size-coverage.md#measurements)
when the client omits the offer. With paging selected, the merged roster,
grants, read states and channels matched a fresh authorized read and the
screen retained its published codec and renditions.

A concurrent mention arrived once. Later pages reflected a removed grant
and hid media in a newly inaccessible room. A kick ended the stream and
a revoked session could read neither sequence. Reuse, a foreign connection,
expiry and a resume after an abandoned page sequence all rejected stale cursors.
The authorization audit covers the page reader and the final visibility
check before writing. Framing tests cover both directions and split reads.

`just check` passed on 13 December 2026 with 1,121 Rust tests passed and
10 ignored. The run included the bot and CLI suites, formatting, Clippy,
protocol generation checks, plan validation and documentation link checks.
