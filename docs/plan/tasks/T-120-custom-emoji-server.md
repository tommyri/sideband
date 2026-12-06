# T-120 — Let a server add custom emoji: server and protocol

Status: in-progress
Phase: 3
Size: L
Depends on: —
Paths: `crates/ss-proto/proto/socialspeak/v1/`, `crates/ss-core/src/emoji.rs`, `crates/ss-core/data/`, `crates/ss-server/src/emoji/`, `crates/ss-server/src/handlers/emoji.rs`, `crates/ss-server/src/http/emoji.rs`, `crates/ss-server/src/db/custom_emoji.rs`, `crates/ss-server/migrations/`, `docs/`

## Goal
A server keeps its own set of custom emoji. Members with `CREATE_EMOJI` add
them by upload and remove their own; `MANAGE_EMOJI` removes anyone's and sets
the server's emoji limits under the operator's ceilings. Bots list, add and
remove them under their token's scopes.

Source: issue #78 (decisions of 2026-11-29 to 2026-12-06). This task is the
server and protocol slice; the desktop app's emoji settings page, the
`sideband-emoji://` image cache, `:name:` rendering in messages and the role
editor rows for the two new bits come in later tasks. Reactions (#79) and the
picker with the full catalog (#99) are out of scope.

## Scope
- Permission bits 20 `CREATE_EMOJI` (default role; migration 0017 adds it to
  `@everyone` where `@everyone` has `ATTACH_FILES`) and 21 `MANAGE_EMOJI`.
- Tables `custom_emoji` (image as an attachment row) and
  `custom_emoji_removed` (30-day name hold); limits and a random revision
  marker in `server_settings`.
- `POST /api/v1/emoji` (multipart, name before file, checks before the image
  is read) and `GET /api/v1/emoji/images/{attachment_id}`, for a member
  bearer or a bot token. Images are PNG, JPEG or GIF, at most 128 px a side
  and at least 32 px on the longer side, checked without decoding pixels.
- `ListEmoji`, `DeleteEmoji`, `SetEmojiLimits`; `EmojiCreated` and
  `EmojiDeleted` events; `Snapshot.emoji_revision`; the `custom-emoji`
  feature; bot routes `GET /api/v1/emoji` and `DELETE /api/v1/emoji/{id}`.
- Ceilings in `config.toml` (`limits.emoji_*`), the shared built-in
  shortcode catalog in `crates/ss-core/data/emoji-catalog.json`, read by the
  server and the desktop app.

## Out of scope
Desktop UI, image cache and rendering; reactions; stickers; the full emoji
catalog and picker.

## Acceptance criteria
- `tests/emoji.rs`: add, list, serve and remove with events and audit
  entries; every refusal with its code and field; the permission bits; the
  name hold; limits, ceilings, add rate and count; paging and the marker;
  bots; backup and restore.
- `tests/welcome_bound.rs`: the set costs the `Welcome` only its 18-byte
  marker.
- Image checks refuse oversized, animated PNG, too many frames, frames
  outside the screen, truncated and unsupported files without decoding.
- `authorization_audit.rs` lists the commands and routes.

## Notes from implementation
- The emoji routes take a member bearer or a bot token, unlike the other bot
  routes, so the desktop app and bots share one add and image path.
- A limit change sends no event and keeps the revision marker; clients read
  the limits with the next `ListEmoji`.
