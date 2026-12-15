# T-152 — Customize the server welcome page

Status: todo
Phase: 3
Size: L
Depends on: T-148, T-150
Paths: `apps/desktop/`, `crates/ss-server/`, `crates/ss-client-core/`, `crates/ss-proto/`, `docs/plan/02-protocol.md`, `docs/design/`, `docs/user-guide.md`

## Goal

Let admins introduce their community without choosing a conversation or
starting audio for members. Build on the [approved member view](T-150-chat-first-voice-rooms.md#figcraft-review)
and the [settings conflict flow](T-148-live-server-settings.md).

## Tasks

1. Draft the editor in FigCraft for members with Manage server. Review
   editing, preview, save, reset, validation and concurrent changes before
   implementing. Use the existing server settings patterns.
2. Define bounded optional fields for a greeting, cover image with alt text,
   one featured announcement with attribution and ordered channel shortcuts.
   Store destination IDs. Reuse server media validation and delivery, enforce
   permissions on every operation and protect concurrent saves with revisions.
3. Deliver the published content to connected members and fresh sessions.
   Project shortcut names and availability from visible channels. Refresh on
   edits, access changes and deletion. Keep images out of the sign-in payload.
4. Render the customized Welcome states at desktop and compact sizes. Document
   publishing and reset. Add server tests and desktop interaction coverage.

## Acceptance criteria

- Only authorized admins can publish or clear content. Invalid uploads and
  stale saves preserve the previous publication and the admin's draft.
- Published content survives restart and appears on another connected client
  without changing its current page, read markers, drafts or audio.
- A hidden or deleted destination exposes no shortcut or channel details.
  Renamed channels use their current name. Shortcuts open chat only.
- Each section is optional. Missing images leave the text usable. Clearing
  the page restores the T-150 default. Verify both layouts against **Server
  welcome · #103** on **Chat and voice**.
