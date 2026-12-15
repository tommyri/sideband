# T-146 — Load chat history during live activity

Status: done
Phase: 3
Size: M
Depends on: T-096, T-138
Paths: `crates/ss-client-core/src/history.rs`, `crates/ss-client-core/src/state/`, `crates/ss-server/tests/`

## Goal
Let readers load history in a busy conversation without retries for
ordinary chat events. Keep the latest authorized version of each message.

## Scope
- Extend [T-096](T-096-chat-history-notices-redaction.md) to handle
  activity in the requested channel during older, newer and around-page
  fetches. Preserve range boundaries, scoped changes and read position.
- Keep evidence of edits, reactions and removals bounded. Retain stale
  response checks for changes to the session and access rights.

## Out of scope
Changing server history routes, adding UI or altering read receipts.

## Acceptance criteria
- Deterministically interleave new messages, edits, reactions and deletions
  with page loads. Ordinary activity allows the first response to merge.
  Rows stay ordered and unique, with no reverted edits or restored deletions.
- Exercise overlapping pages, a jump with a gap and its closure. The
  newest run and unrelated conversations remain intact.
- Prove that a stale or unauthorized response cannot repopulate a cleared
  channel. Bound tracking across completion, cancellation and failure.
  Run the client history and state tests.

## Notes from implementation

On 15 December 2026 the first regression test reproduced `StateChanged`
on a single full response with live edits, reactions, deletions and a new
message. Some affected rows were outside the cache when the events arrived.

History requests now share a bounded stream of changes for their channel.
Each request sees events from its own start. The merge uses the original
page length and endpoints to establish coverage, then applies live edits,
reaction counts and deletions. A later request that finished first keeps
its overlapping rows. The host receives the same rows the cache retained.
A message lost to the rolling live window still leaves a loadable gap.

The last outstanding request releases the stream on success, failure or
cancellation. A request more than 512 changes behind discards its response
before modifying the cache. The existing limit of three fetch attempts
still applies. A session reset, channel revocation, permission change or
reconnect resync also invalidates an outstanding response. History requires
the server's resolved `VIEW_CHANNEL` permission.

## Verification

- `cargo test -p ss-client-core --lib state::` passed 36 tests.
  `cargo test -p ss-client-core --lib history` passed 12, including some
  of the same tests. The interleaving tests merge the first response
  directly and check returned rows, read state, view changes, a jump and
  gap closure, access loss, cancellation, eviction and overflow.
- `cargo test -p ss-server --test client_core https_history_uses_session_bearer_and_exact_quic_pin -- --exact`
  passed against the loopback HTTPS server.
- `cargo clippy -p ss-client-core --all-targets -- -D warnings` passed.
