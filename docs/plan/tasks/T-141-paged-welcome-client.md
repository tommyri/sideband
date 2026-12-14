# T-141 — Merge member and track pages with live client events

Status: done
Phase: 4
Size: M
Depends on: T-138, T-140
Paths: `crates/ss-client-core/src/connection.rs`, `crates/ss-client-core/src/connection/`, `crates/ss-client-core/src/state/`, `crates/ss-client-core/src/events.rs`, `crates/ss-server/tests/`, `apps/desktop/e2e/`, `docs/plan/01-architecture.md`, `docs/plan/02-protocol.md`

## Goal
Start a usable session from the bounded reply, finish synchronization in
the background and keep live events authoritative throughout.

## Scope
- Advertise the new mode only when the client can handle it. Detect the
  server's selection and accept existing servers' full snapshots.
- Install the initial state, restore the user's seat and prioritize tracks
  needed for the current call. Let media, control events and heartbeats
  proceed while member and track pages arrive.
- Apply pages through the Rust state store. Bind them to the active identity
  and generation. Reject stale pages, retain later edits and removals, and
  restart a stale cursor using T-140's rules. Keep unknown rights closed.
- Publish T-137 scoped changes as data arrives. Exercise existing approved
  loading and reconnect states. Follow the design workflow for any gap.

## Out of scope
A second client-side roster in React or a flag day for self-hosted servers.

## Acceptance criteria
- Run new client/old server, old client/new server and new/new fixtures,
  including the T-139 case that exceeds a legacy frame. Legacy limitations
  stay explicit. With paging, the final view matches a fresh authorized read.
- Delay the last page while receiving voice, chat, a moderator move and a
  role revocation. Heartbeats continue, voice resumes before unrelated pages
  finish, the mention count is exact and removed data never reappears.
- Switch accounts, disconnect and restart mid-page. Discard old replies,
  recover without duplicate seats or messages and stop paging on sign-out.
  Repeat the randomized outage test with paging enabled.

## Notes from implementation

On 14 December 2026 the Rust client began offering
[paged sign-in](../02-protocol.md#paged-sign-in) for member connections.
When the server selects it, the client installs the first reply and restores
audio before requesting video, then roster pages. The connection worker
owns one pending page alongside commands, events and history recovery.
Dropping the worker cancels the request. Bots keep the original handshake.

### Verification

The [1,000-member test](../../../crates/ss-server/tests/welcome_bound/paging.rs)
first reproduced the legacy refusal, then signed in the Rust client to the
same server with 18 grants per seeded member, a maximum-size screen share
and 100 DMs. After paging, the client's roster, grants, channels, read states,
DMs, seat and tracks matched a fresh authorized read. The call revision
advanced before the roster finished. The unread revision stayed unchanged.

The [random outage test](../../../crates/ss-server/tests/client_core.rs)
now requires a second member to arrive on every resume. It passed in
124.31 seconds with one seat and one audio track for the caller after
each outage and one stored message per send.

The [scripted QUIC tests](../../../crates/ss-client-core/src/connection/pump_tests/paging.rs)
simulate an older server ignoring the offer, rate limiting, a stale cursor
and reconnect during a request. An idle ping and logout both reached the
server while a page was pending. With the final page delayed, datagrams
flowed both ways, the caller followed a moderator
move and the new message counted once. A removed member, a removed screen
and revoked grants stayed gone. The [store tests](../../../crates/ss-client-core/src/state/paging/tests.rs)
reject stale sessions, other accounts, incomplete rows and tracks without
current visibility and a matching seat.

A page refusal for a revoked session clears access immediately, even
before a sign-out notice arrives. The [account deletion test](../../../crates/ss-server/tests/sessions.rs)
waits for the former member's row and checks that older messages retain
their anonymized author, distinct from a replacement account.

The [compact desktop test](../../../apps/desktop/e2e/compact-call.mjs)
uses the existing view bridge fixture. After reconnect and voice restoration
the Members panel grows from one row to three across two scoped updates.
The draft, reply target and call stay intact. The production desktop uses
the existing member and call views without a second roster or new UI state.
All 532 desktop unit tests and 56 browser tests passed.

`just check` passed on 14 December 2026 with 1,130 Rust tests passing
and 10 ignored by default. The randomized outage run above was separate.
