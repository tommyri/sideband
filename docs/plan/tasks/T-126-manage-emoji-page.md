# T-126 — Manage emoji page, emoji limits and role permissions

Status: in-progress
Phase: 3
Size: M
Depends on: T-121
Paths: `apps/desktop/src/features/admin/emoji/`, `apps/desktop/src/features/admin/roles.ts`, `apps/desktop/src/features/settings/`, `apps/desktop/src-tauri/src/voice_view.rs`, `docs/`

## Goal
Members with Manage emoji see every custom emoji on a server, remove any of
them and change the server's emoji limits. The role editor offers Create
emoji, Manage emoji and Add reactions.

Source: issue #78 (custom emoji) and the role-editor row of #79, as drawn on
**Server administration → Custom emoji · #78** and **Interaction plan →
Emoji and reactions · #78 #99 #79** (approved 2026-12-07). Notes:
[emoji-and-reactions.md](../../design/emoji-and-reactions.md).

## Scope
- **Emoji** in Server administration, listed only with Manage emoji on a
  server with the `custom-emoji` feature. It opens a page inside Settings,
  below the way back to Server administration: the whole set (image, name,
  who added it and when, Animated), “7 of 1,000 emoji”, the Limits row, the
  at-limit line, and Remove on every emoji. No Add emoji.
- Remove asks “Remove :name:?” with focus on Keep emoji.
- Emoji limits: image size (KiB), animation frames, emoji on the server and
  adds per member per 10 minutes, each from 1 to the operator's ceiling.
- The role editor's rows for bits 20, 21 and 22.

## Out of scope
Adding emoji and the picker's right-click Remove (T-125's picker), emoji in
chat (T-124), the reaction limits in Server settings and the reactions UI,
and a channel override for Add reactions (not drawn).

## Acceptance criteria
- Vitest: the Emoji row only with Manage emoji; the page lists the set with
  who added each, the count, the limits summary and the at-limit line; it
  follows `ss://emoji` for its server; the still image under reduced motion;
  Remove starts on Keep emoji, Escape keeps it, removing announces it and
  moves focus to the next Remove (else the previous, else Limits); a refusal
  stays in the dialog; limits show the operator's range, refuse a value out
  of range with “Enter a number from 1 to 512.”, focus the first invalid
  field on Save and send only changed limits (image size in bytes); the
  three role-editor rows in their groups and bits.
- In the running app: the page, the dialog and the limits match the frames
  at 760 × 600 and the wide sheet; emoji images load through
  `sideband-emoji://` under the CSP.

## Notes from implementation
- `ServerView` gains `canManageEmoji` (optional, only `true`), true with
  Manage emoji on a server that offers `custom-emoji`; like
  `canCreateChannels`, absent otherwise. `ServerView.ts` was regenerated
  by `cargo test export_bindings_serverview`.
- The page is a nested page of Server administration in Settings, as drawn,
  not a dialog like the other tools. The server menu above the channel list
  leaves Emoji out, because its tools open as dialogs.
- The set is read with `get_emoji` and read again on every `ss://emoji`
  event for the server (`admin/emoji/useServerEmoji.ts`; the listener is set
  up first). The replies to removals and limit changes never change the
  set, so a removed emoji is hidden at once and its event follows. A
  `not_found` refusal counts as removed.
- Emoji limits fields show the limit in force until edited; an edited field
  is kept when a limits event arrives. Only edited fields that differ are
  sent; Save with nothing to send reports “Emoji limits saved.” A refusal
  from the server replaces the note beside Save.
- Dates and numbers use English formats (“2 Dec”, “1,000”), as drawn,
  because the copy around them is English.
- After a limit is lowered below the number of emoji, the line reads
  “Night Shift has 7 emoji, more than its limit of 4. Members can’t add
  more …” (not drawn).
- `voice_view` has a Rust test for the flag: the permission (or
  Administrator) and the feature are both needed.
- Compared in a browser with the e2e bridge fixture (`e2e/connected-room.mjs`
  plus emoji commands) at 760 × 600 and 900 × 600: Server administration,
  the Emoji page, at the limit, focus on Remove, the remove dialog, Emoji
  limits with an invalid value, and the role editor. Not yet run against a
  real server in the native app, so `sideband-emoji://` images in this page
  are unverified here (T-124 checks them in chat).
