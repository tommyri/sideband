# T-141 — Merge member and track pages with live client events

Status: todo
Phase: 4
Size: M
Depends on: T-138, T-140
Paths: `crates/ss-client-core/src/`, `crates/ss-server/tests/`, `apps/desktop/src-tauri/src/`, `apps/desktop/src/features/`, `docs/plan/02-protocol.md`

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
