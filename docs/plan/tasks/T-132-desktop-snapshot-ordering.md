# T-132 — Prevent stale server summaries from overwriting newer state

Status: done
Phase: 3
Size: S
Depends on: T-043, T-089
Paths: `apps/desktop/src/App.tsx`, `apps/desktop/src/lib/`, `apps/desktop/src/store/`, `apps/desktop/src/features/`, `apps/desktop/e2e/`

## Goal
A late reply cannot restore an obsolete server list, account or connection
status. At `3c9d475`, applying a saved connected snapshot after a disconnect
event returned the Zustand store to connected in a local store test.

## Scope
- Capture that sequence as a failing test. Drive the event listener with
  deferred bridge replies so the test exercises the real refresh path.
- Give startup, client events, profile changes and server actions one way to
  refresh summaries. Invalidate outstanding reads on a newer event or local
  mutation, coalesce bursts and repeat a read if changes arrived meanwhile.
  A stale response must never commit, even briefly.
- Preserve selection by server ID and the existing fallback when the selected
  server is removed. Keep the explicit full refresh on `Resynced`.

## Out of scope
Changing the Rust event contract or the meaning of unread counts.
[T-137](T-137-versioned-client-views.md) owns scoped updates.

## Acceptance criteria
- Vitest resolves two requests in reverse order and also delivers a disconnect
  between request and response without a newer reply. Neither regresses status.
- Remove and re-add the same address, switch profiles, rename, reorder and
  reconnect while a read is pending. Old data never replaces the new identity,
  unread count, order or selection. A failed read does not prevent a retry.
- A burst of 100 invalidations while one read is stalled issues at most one
  follow-up after release in the absence of further events. Record directory
  and server-view calls and serialized bytes for the reaction fixture in T-138.

## Notes from implementation

- `refreshServers` in `apps/desktop/src/store/app-store.ts` now owns the
  only production `getSnapshot` call. Startup, server actions, profile
  installation and voice actions all await or request that refresh. A
  successful local change can supersede a slow read. Earlier callers follow
  its result, including a failure that arrives before the old reply.
- Connection events update status immediately. Background invalidations
  mark an outstanding read stale and request one follow-up when it settles.
  Reconnect results also invalidate outstanding reads. Selection is checked
  against the current store at commit time.
- Seven Vitest cases in `apps/desktop/src/store/app-store.test.ts` use
  deferred bridge replies and observe every committed server list. Before
  the fix, the event listener committed disconnected then connected before
  the fresh reply. One resync, 100 message changes and a profile-default
  event started 102 reads while the first was stalled. The fixed version
  starts one read and one follow-up, with no stale commit. Tests also cover
  reversed replies, renamed and reordered servers, profile changes, removal
  and rejoining at the same address, startup, failure and retry.
- `just check-desktop` passed with loopback networking available. TypeScript,
  ESLint, Prettier and Clippy passed, along with 519 frontend tests and
  221 native desktop tests. Two native tests remained ignored.
- All 54 browser tests passed with `pnpm run test:compact` in `apps/desktop`.
  The `reaction burst` case in `e2e/compact-call.mjs` starts with two saved
  servers, three members, an active call and a two-line reply. It sends 100
  reaction changes in one turn while the first reply is pending. The final
  count was two, including the current user's reaction. The reply target,
  draft and voice controls survived.

### Reaction baseline for T-138

The same Playwright fixture ran against all three production web builds. Bytes
measure UTF-8 JSON for mocked command replies after startup. They exclude
transport framing and chat reads.

| Build | Directory reads | Directory bytes | Full server reads | Full server bytes |
|---|---:|---:|---:|---:|
| `3c9d475` | 100 | 28,200 | 1 | 1,891 |
| T-132 | 2 | 564 | 1 | 1,891 |
| T-138 | 0 | 0 | 0 | 0 |

[T-138](T-138-scoped-desktop-refresh.md) also made zero `get_view_updates`
requests, including roster reads. Only the open chat was read, twice for
a total of 1,914 bytes. The test enforces these read counts.
