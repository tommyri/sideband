# T-119 — Let members name a server for themselves

Status: in-progress
Phase: 3
Size: M
Depends on: —
Paths: `apps/desktop/src-tauri/src/profile/`, `apps/desktop/src-tauri/src/persistence.rs`, `apps/desktop/src-tauri/src/onboarding.rs`, `apps/desktop/src/components/`, `apps/desktop/src/features/onboarding/`, `docs/design/`

## Goal
A member can give a saved server their own name to tell servers apart. Only
they see it, and it follows their profile to their paired computers.

Source: maintainer request, 2026-12-01. Decisions: the name syncs with the
profile; rename from the server ⋯ menu and the rail's right-click menu; the
server page keeps the server's own name as a subtitle; FigCraft frames first.

## Scope
- A `names` map of causal registers beside the per-server preferences in the
  profile, relay copy and backups (format 3 when present). Concurrent names
  resolve the same on every device; clears sync.
- Servers outside every local profile keep the name in desktop storage.
- **Rename…** in the ⋯ menu (offline server page and connected header) and a
  right-click / Shift+F10 menu on rail icons. The dialog trims, caps at 64
  characters, and an empty name or **Use server name** clears it.
- The name replaces the server's in the rail, headings, voice dock, settings
  and sign-in screens. Invitations keep the server's own name.

## Out of scope
Server-side or shared nicknames; per-channel names.

## Acceptance criteria
- Unit tests: a rename reaches a paired profile, concurrent renames
  converge, a clear propagates, a reconnect keeps the name, old storage
  files load, a never-set clear writes nothing, and backups carry names.
- Loopback relay test: a name alone is a reported sync change.
- Frontend tests: rename from the server menu, the connected menu and the
  rail; reset; local-only explanation.
- Manual: SN1–SN5 in the alpha checklist on Mac and Windows.

## Notes from implementation
- FigCraft: **Chat and voice → Name a server · local names**, flow
  **Rename a server**, and **Interaction plan → Name a server · local names**.
  The new node ids (28178–28374) collide with the
  `design/join-naming-and-workspace-sections` branch; replay
  `docs/design/replay/server-local-names.py` on that file rather than merging
  the binary.
- Older builds reject a sync copy that contains `names` and keep their own
  copy, as with `roster` and `devices`.
