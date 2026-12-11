# T-125 — The emoji picker, with adding and removing custom emoji

Status: awaiting-acceptance
Phase: 3
Size: L
Depends on: T-121, T-122
Paths: `apps/desktop/src/features/emoji/picker/`, `apps/desktop/src/features/chat/Composer.tsx`, `apps/desktop/src-tauri/src/voice_view.rs`, `apps/desktop/src/lib/generated/ServerView.ts`, `docs/`

## Goal
The desktop emoji picker from #99, opened from the composer's Emoji tool,
with adding a custom emoji (#78) and removing your own from its right-click
menu. Reactions (#79) open the same picker and get the choice back.

Source: issues #99 and #78 and the approved FigCraft frames under **Chat and
voice → Emoji picker · #99** and **Custom emoji · #78**, with
[the design notes](../../design/emoji-and-reactions.md).

## Scope
- `EmojiPicker` in `features/emoji/picker/`: the server's custom emoji first,
  named after the server; Recently used (per server and member, 16 emoji);
  the standard emoji by category in the catalog's order; search by name,
  alias and keyword; no-results, loading and failed-image states; keyboard
  navigation in the grid; screen reader names and announcements as the
  interaction plan gives them. Standard emoji only without `custom-emoji`.
- The default skin tone button beside Search, kept on this device per server
  and member; Shift+Enter or right-click picks a tone for one use.
- **Add emoji** with Create emoji: image choice, the crop (Keep square on at
  first, free crop when off), the live preview, and every message on the
  validation board, before upload and from the server's refusals. At the
  emoji limit, the footer line and the short dialog.
- The right-click menu (also Shift+F10 and the menu key): **Copy :name:** on
  every custom emoji, **Remove :name:** on your own while you have Create
  emoji, and the confirmation that starts on **Keep emoji**.
- The composer's Emoji tool, third after Attach and Format.
- `ServerView.canCreateEmoji` (optional, present when true), so the app knows
  whether the member holds `CREATE_EMOJI`.

## Out of scope
Inline rendering, the `:` suggestions and copy handling (T-124), the Manage
emoji page and role-editor rows (T-126), reactions (#79).

## Public interface
```tsx
import { EmojiPicker, type EmojiChoice } from 'features/emoji/picker/EmojiPicker'

<EmojiPicker server={serverId} onChoose={(choice: EmojiChoice) => …} onClose={() => …} label="Add reaction" />
```
`EmojiChoice` is `{ kind: 'standard', text, name, tone }` or
`{ kind: 'custom', text, name, emoji }`. `text` is what a message holds: the
emoji's characters, with the tone applied, or `:name:`. The picker reads the
server name, the member and Create emoji from the stores, loads the set,
records Recently used, and stops its key events from reaching the voice
shortcuts. The opener places it and returns focus after `onClose`.
`defaultSkinTone(server, user)` in `preferences.ts` gives the default tone to
other surfaces, such as the `:` suggestions.

## Decisions (#99, 2026-12-06)
Decisions 1 and 2 are in [T-122](T-122-emoji-catalog.md). Copied from issue #99
on 2026-12-11.

3. **Skin tones.** Offered, with a per-member default.
4. **App design.** Custom section first and named after the server, Emoji as
   the composer's third tool, skin tone default beside Search, and custom
   emoji added and removed from the picker (see #78). Decided on 2026-12-06
   from the design draft.

## Maintainer decision (2026-12-11)
The default skin tone is kept per member and per server: a member can use a
different tone on another server.

## Decisions
1. **What a standard emoji inserts:** its characters, with the tone applied,
   as #78 says messages hold them. A custom emoji inserts `:name:`, with a
   space added where a letter, digit, `_` or `:` touches it, so it renders.
2. **Category order:** the catalog's. The frames draw Activities before
   Travel and places; the catalog (and Unicode) has Travel first. Swapping
   them is one line in `model.ts` if the design wins.
3. **People and body** is a second section under the smileys tab, as drawn.
4. **GIFs:** an animated GIF is uploaded as it is, without a crop; the
   dialog shows its size and frame count, and checks 128 × 128, frames and
   bytes before upload. A one-frame GIF is a still image: it can be cropped
   and becomes a PNG when redrawn.
5. **Still images** that fit, are not cropped and end at their end marker
   upload their original bytes (the server keeps a JPEG's rotation tag);
   otherwise the crop is drawn on a canvas scaled to fit 128 × 128 and
   encoded as PNG, or JPEG for a JPEG. A redrawn image comes out in sRGB
   without its colour profile.
6. **Native `<dialog>`** for Add emoji, the limit and the remove
   confirmation, so push-to-talk ignores keys while they are open.
7. **Reading an image:** a file over 25 MiB (the attachment limit) is not
   read, and a header declaring more than 50 megapixels or 16,384 px on a
   side is refused before decoding. 50 megapixels is about 200 MB decoded
   and takes a 48-megapixel camera photo; 16,384 px is the largest canvas
   side WebKit draws. A file that cannot be read or decoded gets the
   “Choose a PNG, JPEG or GIF” message. The checks on files uploaded as they
   are follow `ss-server`: an animation chunk anywhere marks an animated
   PNG, and a GIF must end exactly at its trailer.
8. **During an upload** Add emoji cannot be dismissed: Cancel, Close and
   Escape do nothing and the buttons are marked unavailable until the server
   answers, since an upload cannot be taken back. The frames draw no upload
   state, so there is no other progress display. Add emoji stays available
   after a connection, rate limit or quota error, to try again.
9. **Set changes:** the keyboard position, the menu and the one-time tone
   hold their emoji by key (the menu also by id), so a new set never moves
   them to another emoji. A menu whose emoji goes closes and focus returns
   to the grid; the keyboard position moves to the emoji in its place. A
   failed reload keeps the last set, so no dialog closes. Removing an emoji
   someone else removed first counts as done.

## Gaps (the design is silent; nothing new was drawn)
- `name_held` gives no removal date, so the message has no dates, and the
  app cannot know whether a held name is usable by someone with Manage emoji.
- A failed copy to the clipboard shows nothing.
- A failed removal shows the server's message above the buttons.
- An emoji whose creator is not in the member list shows only the server
  name in the footer.
- Spoken names come from the shortcodes (`thumbsup, medium skin tone`), not
  Unicode names.
- `upload_rate_limited`, `too_many_transfers` and `rate_limited` use the
  generic “Couldn’t add” message.
- Recently used and its tab are hidden while empty; the custom section and
  its tab are hidden when the server has none and the member cannot add one.
- The no-results line leaves out the shorter-word sentence when no shorter
  word matches.
- The search clear button is not a Tab stop, to keep the drawn tab order.
- “Page Up and Page Down move one section”: from inside a section, Page Up
  first goes to that section's first emoji, then to the previous section.
- An emoji that would take the message past 4,000 characters is not
  inserted, and nothing says so.
- A file or image too large to open has new copy: “This file is N MiB, too
  large to open. Choose one under 25 MiB.” and “This image is W × H px, too
  large to open. Choose a smaller one.”
- Search takes at most 64 characters.
- `useServerEmoji` duplicates T-124's `useEmojiSet`; they can be merged.

## Acceptance criteria
- The picker matches the frames apart from the differences above, stays
  responsive with the full catalog and 1,000 custom emoji, loads images
  lazily and uses the still image under reduced motion.
- Vitest covers search, sections and order, keyboard navigation, recents,
  skin tones, permission gating, the menu, validation messages, the limit
  state and insertion at the cursor.

## Notes from implementation
- The grid renders only the rows in view (fixed heights), so 1,000 custom
  emoji and the 1,906 catalog emoji cost a few dozen cells.
- The picker is portaled out of the composer's form; a file pasted or
  dropped on it is kept from the form's attachment handlers.
- Checked visually in a throwaway Vite page (not the Tauri app) against the
  frames for the picker, the composer placement, the right-click menu, the
  default tone menu, Add emoji and the remove confirmation: the sizes match
  (picker 352 × 420, list 267 px, 40 px cells, 28 px custom emoji). The Add
  emoji dialog is 573 px tall empty against the frame's 560. The running
  app, with a server, was not compared.
- EXIF rotation was checked in an offscreen WKWebView (macOS 27 WebKit)
  with the real `image.ts`, on JPEGs carrying orientation 6: the size read
  is the rotated one, the crop box, the preview and the redrawn upload all
  come out the right way up, and an uncropped small JPEG uploaded as it is
  shows the right way up from its tag.
- `src-tauri` changed in one place: the optional `can_create_emoji` field in
  `voice_view.rs`, regenerated into `ServerView.ts`.
