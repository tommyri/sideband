# T-120 — Let a server add custom emoji: server and protocol

Status: in-progress
Phase: 3
Size: L
Depends on: —
Paths: `crates/ss-proto/proto/socialspeak/v1/`, `crates/ss-core/src/emoji.rs`, `crates/ss-core/data/`, `crates/ss-server/src/emoji/`, `crates/ss-server/src/handlers/emoji.rs`, `crates/ss-server/src/http/emoji.rs`, `crates/ss-server/src/db/custom_emoji.rs`, `crates/ss-server/migrations/`, `docs/`

## Goal
A server keeps its own set of custom emoji. Members with `CREATE_EMOJI` add
them by upload and remove their own while they hold the bit;
`MANAGE_EMOJI` removes anyone's and sets the server's emoji limits under
the operator's ceilings. Bots list, add and remove them under their token's
scopes.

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
- The revision marker also changes when the limits in force or the ceilings
  change (a `SetEmojiLimits` that changes a value, or a start after a
  `config.toml` edit; maintainer decision after review), so clients read
  limits and ceilings from `ListEmoji` whenever it changes. There is still
  no limits event. `SetEmojiLimits` writes only the fields it names.
- Metadata (#78, decision 18, after two reversals): the server removes what
  could expose personal information and keeps what changes how the image
  looks, the EXIF orientation included, without decoding or re-encoding.
  The keep and remove lists are in `02-protocol.md`. A non-default
  orientation is written back as a one-entry EXIF block (`APP1`, or `eXIf`
  with its CRC); the `image` crate (the attachment store's measurement),
  macOS ImageIO (WebKit's decoder) and Chromium were checked to honour it.
  Width and height are as shown, and the size rule and the stored
  measurement compare the shown sizes. A GIF plain text extension is kept;
  there is no `image_metadata` code.
- A file is refused beyond the stated rules only where its size, end or
  orientation cannot be established or the attachment store cannot measure
  it: an unknown critical PNG chunk, a second `IHDR`; a JPEG with a second
  `SOI`, `RSTn` outside a scan, a lossless, differential, arithmetic or
  12-bit frame or `DAC`, the hierarchical `DHP` or `EXP`, `JPG` (`0xC8`),
  `JPGn` (`0xF0`–`0xFD`) or a reserved marker, no frame header or more than
  one, a scan before it, a zero height left to `DNL`, or no scan; a JPEG or
  PNG with two EXIF blocks that disagree on the orientation. `TEM` and
  unknown GIF extensions are dropped rather than refused.
- Removing your own emoji needs `CREATE_EMOJI` at the time (#78 decision 2,
  changed on 2026-12-06): a member who loses the bit can no longer remove
  the emoji they added. For a bot the bit must be in its token's scopes and
  its roles, as for every bot command.
- Outside the server the change touches `apps/desktop` and
  `crates/ss-client-core` only as far as the shared catalog and compiling
  need: `rich-model.ts` reads the built-in shortcodes from
  `crates/ss-core/data/emoji-catalog.json` (with a Vite `fs.allow` entry), so
  the app and the server's name check agree; `ss-client-core` maps the two
  new events to a stub `ClientEvent::EmojiChanged`, which the Tauri shell
  drops, because its event match is exhaustive.
- `tsc`, `eslint`, `prettier` and `vitest` were not run on this worktree (no
  `node_modules`; `pnpm` must not run here). Prettier passed on the three
  changed frontend files with the main checkout's binary; `tsc -b` accepted
  the JSON import in a scratch project only.
- The spec asks for a generated catalog; this task moved the 31 existing
  entries by hand, and #99 (picker and full catalog) will generate it.
