# T-126 — Manage emoji page, emoji limits and role permissions

Status: awaiting-acceptance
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
  sent. After a save the sent fields follow the server again, so a later
  save never resends them over another admin's change. Save with nothing
  to send says nothing. A refusal from the server replaces the note beside
  Save. Leaving with unsaved edits (Back, Escape, another section) asks
  first through the shared Settings leave guard.
- An image size that is not a whole number of KiB shows exactly (100,000
  bytes as 97.65625 KiB, in the field and the Limits row); a typed fraction
  of a KiB is accepted only when it is a whole number of bytes, so the
  value shown and the value sent never disagree.
- Dates and numbers use the system's formats, like DeviceList and the audit
  log; the frames' “2 Dec” and “1,000” are the English forms.
- The set loads from the shell. A failed read, or no set fetched from the
  server within 10 seconds, shows the error (or the line below) with
  **Retry**; the shell keeps fetching on its own, and its event shows the
  set when it arrives.
- Losing Manage emoji while the page is open returns to the Server
  administration list, focus on its heading; the page does not reopen if
  the permission comes back.
- The role editor shows Create emoji and Manage emoji only on servers with
  `custom-emoji`, and Add reactions only with `reactions`, like Create
  channels with room administration: an older server refuses unknown bits.
  `RoleSnapshot` gains `supportsCustomEmoji` and `supportsReactions`
  (optional, only `true`; regenerated `RoleSnapshot.ts`).
- Bots are members, so an emoji a bot added reads “Added by Dice”.
  “Unknown member” is for a creator no longer in the member list.
- Rust tests: `voice_view` for `canManageEmoji` (the permission or
  Administrator, and the feature), and `role_admin` for the two feature
  flags.
- Compared in a browser with the e2e bridge fixture (`e2e/connected-room.mjs`
  plus emoji commands) at 760 × 600 and 900 × 600: Server administration,
  the Emoji page, at the limit, focus on Remove, the remove dialog, Emoji
  limits with an invalid value, and the role editor. Not yet run against a
  real server in the native app, so `sideband-emoji://` images in this page
  are unverified here (T-124 checks them in chat).

## Copy for the maintainer to approve
Not in the approved frames or the copy list in
[emoji-and-reactions.md](../../design/emoji-and-reactions.md); kept until
approved or changed.

| Where | When | Copy |
|---|---|---|
| Emoji page, Alert line above Limits | More emoji than a lowered limit | “Night Shift has 7 emoji, more than its limit of 4. Members can’t add more until you remove some or raise the limit.” |
| Emoji page, below Limits | No custom emoji | “Night Shift has no custom emoji yet.” |
| Emoji page, below the count | Before the set arrives | “Loading emoji…” |
| Emoji page, in place of the list, with **Retry** | No set fetched from the server within 10 s | “Couldn’t load emoji from Night Shift.” (while disconnected: the existing “Reconnect to manage this server.”) |
| Emoji page row, and the remove dialog | The creator is no longer a member | “Added by Unknown member · 2 Dec”, “Unknown member added it on 2 Dec. …” |
| Emoji page row, for screen readers | An animated emoji | “:vinyl_spin:, added by Mina, 4 December, animated” |
| Emoji limits, in place of the note beside Save | After a save that sent changes | “Emoji limits saved.” |
| Leave guard over Settings | Leaving Emoji limits with unsaved edits | “Discard the emoji limit changes?”, “Your emoji limits have unsaved changes. Return to Emoji limits to save them, or discard them.”, **Keep editing**, **Discard changes** |
