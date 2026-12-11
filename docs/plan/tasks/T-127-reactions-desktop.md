# T-127 — Reactions in the desktop app

Status: awaiting-acceptance
Phase: 3
Size: L
Depends on: T-123, T-125
Paths: `crates/ss-client-core/src/`, `crates/ss-core/`, `scripts/emoji-catalog.py`, `scripts/emoji-catalog.test.py`, `apps/desktop/src-tauri/src/`, `apps/desktop/src/features/emoji/picker/picker.css`, `apps/desktop/src/features/channels/ChannelWorkspace.tsx`, `apps/desktop/src/features/reactions/`, `apps/desktop/src/features/admin/reactions/`, `apps/desktop/src/components/`, `apps/desktop/src/features/chat/`, `apps/desktop/e2e/`, `docs/`

## Goal
Members react to messages in the desktop app: counters under a message,
their own in Mint, Add reaction through the emoji picker, who reacted on
hover or focus and the full list, a toast when the server refuses, and the
reaction limits in Server settings.

Source: the Desktop part of issue #79, as drawn on **Chat and voice →
Reactions · #79**, **Server administration → Reactions · #79** and
**Interaction plan → Emoji and reactions · #78 #99 #79** (approved
2026-12-07). Notes: [emoji-and-reactions.md](../../design/emoji-and-reactions.md).

## Scope
- Counters under each message in the server's order; one's own in Mint;
  clicking adds or removes one's own. Optimistic, rolled back with a toast
  when the server refuses: both limits, missing permission, rate limit,
  disconnected, message gone and emoji removed.
- Add reaction from the message toolbar, first in the message menu and as
  the chip after the counters, through the shared picker, for standard and
  custom emoji. Only with Add reactions; one's own stay removable without.
- Who reacted: up to 10 names on hover or focus; “and N others” opens
  everyone, grouped by emoji (`list_reactions`, paged).
- Live updates from `reaction_added` / `reaction_removed`, also for
  messages loaded from history.
- Reaction limits in Server settings (Manage server), only with the
  `reactions` feature, like everything else here.
- Keyboard and screen reader as in the Interaction plan; reduced motion.

## Out of scope
Counters in Search results (not drawn); a channel override for Add
reactions (not drawn); mobile.

## Acceptance criteria
- Vitest: counters and own highlight; rollback and toast text per refusal;
  the picker and an emoji already added; who reacted, “and N others” and
  the full list with paging; live events; permission and feature gating;
  the limits (range, focus, only changed fields, edits cleared after save,
  loading and failure).
- Rust: client-core reaction rights and naming; the Tauri commands against
  a real `ss-server`, including history and live events in a second shell.
- In the running app against a server: counters, popover, picker, toast and
  limits match the frames at 760 × 600 and the wide sheet.

## Notes from implementation
- What existed: the protocol, server, client-core commands and state
  (T-123), reactions on messages from history and search in the client
  core, and the role editor's Add reactions row (T-126). New here:
  `ChatRights.react`, `ss_client_core::reactions` (emoji text ↔
  `ReactionEmoji`, the server's key), Tauri commands `react`,
  `list_reactions`, `get_reaction_limits` and `set_reaction_limits`,
  `BridgeMessage.reactions`, `ChatSnapshot.reactions` / `canReact` and
  `ServerView.supportsReactions` (bindings regenerated with
  `export_bindings`). A refused command carries a `ReactionError` whose
  `code` names the reason, with the limit in force for the two limit
  refusals (read with `get_reaction_limits` after the refusal).
- Fixed in client-core: a deleted message's marker kept the reactions of
  the cached message; deleting a message now clears them.
- The client maps reaction events to `messagesChanged`, so the
  conversation reads its snapshot again; counters carry absolute counts.
  A pending change is kept per message and emoji and shown as the
  difference from what the server holds, so the count does not jump
  whether the event or the reply arrives first. After the reply it is kept
  until a snapshot shows it, or for 5 s at most. A second click while one
  is on its way only changes what is wanted, and the next request follows;
  if the first is refused, the second (back to the server's state) is
  dropped without a toast. A refusal after the conversation closed still
  shows its toast.
- Each message carries `reactionsRevision`, a count of the reaction events
  the client has applied to it (`MessageCache::reaction_revision`). Who
  reacted is read again whenever it moves, as names can change while every
  count stays the same; the popover reads afresh each time it shows, and the
  full list reads a group again when its count or the revision moves. The
  full list reads at most `count / 100 + 2` pages a group and stops when it
  closes or the counts move.
- Counters merge two summaries with one key and leave out a count of 0, in
  the shell (`chat.rs`) and again in the UI.
- A history page read while a reaction arrived (`StateChanged`) is read
  again, up to three times (`history.rs`, `load_page`), for history, newer
  pages and the context around a search result.
- An unknown custom emoji and a deleted message are both `NOT_FOUND`; the
  server's words (“unknown custom emoji”, “unknown message”) tell them
  apart, as the protocol has no other signal and no field was added. The
  Tauri test against a real server pins both
  (`who_reacted_pages_and_marks_reactors_missing_from_the_member_list`).
- Another member's counter of a removed custom emoji is not a button (the
  server would refuse it); one's own stays a toggle to take it back.
- The Toast is a new shared component (`components/Toast.tsx`, store in
  `components/toast-store.ts`): 440 px, 24 px from the right and 16 px
  above the composer, `role="status"`, never takes focus, 8 s, paused
  while hovered or focused, Close or Escape (with focus in it). One at a
  time; a new one replaces it.
- The emoji picker gains one optional prop, `hint`, the footer line while
  nothing is under the keyboard or pointer
  (`features/emoji/picker/EmojiPicker.tsx`, 4 lines), and `picker.css`
  reads two optional variables, `--emoji-picker-height` (420 px when unset)
  and `--emoji-picker-grid` (the emoji list's row, 267 px when unset), so
  Add reaction can shrink it in a small window (380 and 227 as in frame
  35214). Other callers are unchanged (`picker.css`, 3 lines).
- Spoken emoji names are Unicode's (maintainer, 2026-12-11): the catalog
  gains `spoken` per entry, generated by `scripts/emoji-catalog.py` from
  the vendored iamcal data's Unicode character name in lower case, without
  a closing “sign” or “symbol” when two or more words remain (“thumbs up”,
  “party popper”, “hundred points”, but “atom symbol”). The data has
  Unicode's formal names, not CLDR's short names, so some differ from what
  phones say: “heavy black heart” for ❤️ (CLDR “red heart”), “person with
  folded hands” for 🙏 (“folded hands”), “white heavy check mark” for ✅
  (“check mark button”), “smiling face with open mouth and smiling eyes”
  for 😄 (“grinning face with smiling eyes”). Vendoring CLDR's names is
  left to the maintainer. Counters, announcements and the full list's
  headings use them; custom emoji keep `:name:`. The picker still speaks
  `:shortcode:` names and is unchanged.
- Counters' accessible names follow the plan (“fire, 4 reactions,
  including yours”, “:old_logo:, 2 reactions, removed emoji”). A custom
  emoji counts as removed only once the server's set has loaded without it.
- Who reacted shows at once on keyboard focus and after 500 ms on hover; a
  click does not show it at once. Escape hides it without moving focus;
  Tab from the counter goes to “and N others”, then leaves the row.
- DMs use the same counters, picker, toast and list (the notes say so);
  the conversation is named by the DM's name in copy.
- History and search: messages loaded around a search result or from
  history carry their counters (Rust test with `message_context_for` and
  live events in a second shell). Search results show no counters.
- Checked offscreen in Chromium with the e2e bridge fixture
  (`e2e/compact-call.mjs`, “reaction counters, who reacted, the picker and
  the toast sit where the frames put them”, at 1280 × 800 and 760 × 600):
  28 px counters 6 px apart and 8 px under the text, a 50 px standard-emoji
  counter and a 36 px add chip, 16 px emoji text, the Mint stroke and count,
  the popover 10 px below the counter from its left edge (38 px for one
  line) with its own colours in both themes, Escape hiding it with focus
  elsewhere, the picker under the toolbar and right-aligned with it with
  focus in Search, the toast's size (440 × 66), place and colours, the full
  list (520 wide, 520 × 560 at y 20 in 760 × 600, 38 px Close, 156 px name
  columns 160 px apart), focus in it and back. “Reaction limits keep the
  frame’s type and spacing inside Server settings at 760 × 600” checks the
  section against frame 37070: 19/26 heading, 13 px text, 110 × 42 fields
  on #11161C, the range 8 px under the field, the second column 239 px
  over, Save reaction limits at least 130 px wide (158 with its longer name)
  22 px under, off until something is edited.
- The popover, full list and toast render outside the conversation, so
  they carry the shared FigCraft colours (dark and light) themselves, as
  the picker does; the Reactions limits section does too.

## Differences from the frames
- Reaction limits are a **Reactions** section inside the existing Server
  settings dialog, with its own **Save reaction limits**, not a nested Settings
  page (“‹ Server administration / Server settings”): that page does not
  exist yet. Unsaved limits join the dialog's discard question.
- The message menu keeps its items (Edit, Copy, Copy link, Copy ID,
  Delete) with **Add reaction** first, not the frame's three items.
- The add chip after the counters opens the picker left-aligned with the
  chip; from the toolbar and menu it is right-aligned with the toolbar. It
  opens above when there is no room below.
- The Reactions section's button is **Save reaction limits**, off until
  something is edited; the dialog's **Save settings** (name, icon and
  registration) is unchanged (maintainer, 2026-12-11).

## Choices where the design is silent
- When the focused counter goes away (one's last reaction of that emoji
  taken back, or one's own counter that stops being a button without Add
  reactions), focus moves to the counter now in its place; when the row
  goes away, to the message.
- The picker is 420 px tall, and 380 px in a compact window (narrower than
  900 px or lower than 700 px, frame 35214). When neither below nor above
  the opener has room for that, it shrinks to the larger side (200 px at
  least), so it stays beside its message and never covers the control that
  opened it (maintainer, 2026-12-11). Opened from the toolbar and placed
  below, it lies over the right part of the message's first lines, as the
  compact frame draws it.
- A click on a counter does not show who reacted at once; hover (after the
  delay) or keyboard focus does.
- One toast at a time; a new one replaces it. Without a composer the toast
  sits 24 px above the window's bottom.
- A reactor counts as having left when their account is deleted or they
  are not in the server's member list.
- Reactions stay in DMs; copy there says “this conversation”, not the
  person's or group's name (maintainer, 2026-12-11).
- Reaction limits: saving reads the limits in force first and
  sends only the fields that differ from them; after a refusal the limits
  are read again.
- Search results show no counters.

## Copy for the maintainer to approve
Not in the approved frames or the copy list; kept until approved or changed.

| Where | When | Copy |
|---|---|---|
| Toast | Removing is refused | “Couldn’t remove 🎸. …” (same reasons, but never the permission one: removing needs no Add reactions, so a removal refused as forbidden says “Couldn’t remove 🎸. Try again.”) |
| Toast | A limit refusal without the limit | “… This message already has the most different reactions Night Shift allows.”, “… You’ve added the most reactions one member can add to this message.” |
| Toast | Rate limited | “Couldn’t add 🎸. You’re reacting too quickly. Wait a moment and try again.” |
| Toast | Disconnected | “Couldn’t add 🎸. Night Shift isn’t connected. Try again when it reconnects.” |
| Toast | Message deleted | “Couldn’t add 🎸. The message was deleted.” |
| Toast | Custom emoji removed | “Couldn’t add :old_logo:. This custom emoji was removed from Night Shift.” |
| Toast | Timed out | “Couldn’t add 🎸. Night Shift didn’t answer in time.” |
| Toast | Anything else | “Couldn’t add 🎸. Try again.” |
| Toast, full list | Close button's name | “Close” |
| Picker footer | Reacting to one's own message | “Choose an emoji to react to your message.” |
| Full list subtitle | One's own message | “Your message in #general · 35 reactions” |
| Popover, full list | One | “1 reaction”, “and 1 other” |
| Full list, group heading (screen readers) | Always | “party popper, 24 reactions” |
| Counter row (screen readers) | Always | toolbar “Reactions” |
| Reaction limits | Before they arrive | “Loading reaction limits…” |
| Reaction limits | The section's button (maintainer, 2026-12-11) | “Save reaction limits” |
| Reaction limits, beside Save reaction limits | After a save | “Reaction limits saved.” |
| Reaction limits, Save reaction limits | While saving | “Saving…” |
| Picker footer, full list subtitle | The author has no name | “Unknown author” |
| Who reacted, full list | A reactor with no name | “Unknown member” |
| Toast | The server's name is unknown | “This server” |
| Toast, popover | A channel without a name | “#channel” |
| Counters, announcements, full-list headings (screen readers) | A standard emoji (maintainer: Unicode names) | the catalog's `spoken`: “thumbs up, 4 reactions”, “Added party popper”, “hundred points, 2 reactions” |
| Counter names (screen readers) | Skin tones | “thumbs up, medium-dark skin tone” for 👍🏾 (light, medium-light, medium, medium-dark, dark) |
| Counter names (screen readers) | Two people, two tones | “handshake, light and medium-light skin tones” for 🫱🏻‍🫲🏼; the same tone twice is “handshake, light skin tone” |
| Popover | A DM, without Add reactions (maintainer) | “You can’t add reactions in this conversation.” |
| Toast | A DM, add refused for permission (maintainer) | “Couldn’t add 🎸. You can’t add reactions in this conversation any more.” |
| Full list subtitle | A message in a DM (maintainer) | “Mina’s message in this conversation · 3 reactions”, “Your message in this conversation · 3 reactions” |
| Full list, group heading (screen readers) | A removed custom emoji | “:old_logo:, 2 reactions, removed emoji” |
| Full list | A group loading or failed | “Loading who reacted with 🎉…”, “24 reactions with 🎉. Names couldn’t load.” (the popover's approved lines) |
| Reaction limits, in Alert | A read or save fails | the shell's message: “That server is not connected.”, “The server did not answer in time. The change may still have happened.”, “The request failed.”, “This server has no reactions.”, “The server sent no limits.”, or the server's own message |
| Not shown in the UI | Malformed input | “Invalid server identity.”, “Invalid message id.”, “Invalid page cursor.” |
