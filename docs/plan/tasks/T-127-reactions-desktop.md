# T-127 — Reactions in the desktop app

Status: in-progress
Phase: 3
Size: L
Depends on: T-123, T-125
Paths: `crates/ss-client-core/src/`, `apps/desktop/src-tauri/src/`, `apps/desktop/src/features/reactions/`, `apps/desktop/src/features/admin/reactions/`, `apps/desktop/src/components/`, `apps/desktop/src/features/chat/`, `apps/desktop/e2e/`, `docs/`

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
  whether the event or the reply arrives first. It is dropped once the
  snapshot after the reply is read. A second click while one is on its way
  only changes what is wanted, and the next request follows.
- The Toast is a new shared component (`components/Toast.tsx`, store in
  `components/toast-store.ts`): 440 px, 24 px from the right and 16 px
  above the composer, `role="status"`, never takes focus, 8 s, paused
  while hovered or focused, Close or Escape (with focus in it). One at a
  time; a new one replaces it.
- The emoji picker gains one optional prop, `hint`, the footer line while
  nothing is under the keyboard or pointer
  (`features/emoji/picker/EmojiPicker.tsx`, 4 lines).
- Spoken emoji names are the catalog's (Slack's) names: “fire”, “tada”.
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
  28 px counters 6 px apart, 16 px emoji text, the Mint stroke and count,
  the popover 10 px below the counter from its left edge, the picker under
  the toolbar and right-aligned with it with focus in Search, the toast's
  size and place, focus in the full list and back. The Reactions limits
  were rendered once in the same way (not kept as a test) and compared with
  the frame: the range in Alert and focus on the field after Save settings.

## Differences from the frames
- Reaction limits are a **Reactions** section inside the existing Server
  settings dialog, with its own **Save settings**, not a nested Settings
  page (“‹ Server administration / Server settings”): that page does not
  exist yet. Unsaved limits join the dialog's discard question.
- The message menu keeps its items (Edit, Copy, Copy link, Copy ID,
  Delete) with **Add reaction** first, not the frame's three items.
- The add chip after the counters opens the picker left-aligned with the
  chip; from the toolbar and menu it is right-aligned with the toolbar. It
  opens above when there is no room below.
- So Server settings has two **Save settings** buttons: the existing one
  for name, icon and registration, and the Reactions section's own, which
  sits below a divider.

## Choices where the design is silent
- When the focused counter goes away (one's last reaction of that emoji
  taken back, or one's own counter that stops being a button without Add
  reactions), focus moves to the counter now in its place; when the row
  goes away, to the message.
- In a window too short for the picker below or above the message, it
  sits as low as it fits.
- A click on a counter does not show who reacted at once; hover (after the
  delay) or keyboard focus does.
- One toast at a time; a new one replaces it. Without a composer the toast
  sits 24 px above the window's bottom.
- A reactor counts as having left when their account is deleted or they
  are not in the server's member list.
- In a DM, copy names the conversation by the DM's name (“You can’t add
  reactions in Mina.”).
- Search results show no counters.

## Copy for the maintainer to approve
Not in the approved frames or the copy list; kept until approved or changed.

| Where | When | Copy |
|---|---|---|
| Toast | Removing is refused | “Couldn’t remove 🎸. …” (same reasons) |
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
| Full list, group heading (screen readers) | Always | “tada, 24 reactions” |
| Counter row (screen readers) | Always | toolbar “Reactions” |
| Reaction limits | Before they arrive | “Loading reaction limits…” |
| Reaction limits, beside Save settings | After a save | “Reaction limits saved.” |
| Reaction limits, Save settings | While saving | “Saving…” |
| Picker footer, full list subtitle | The author has no name | “Unknown author” |
| Who reacted, full list | A reactor with no name | “Unknown member” |
| Toast | The server's name is unknown | “This server” |
| Toast, popover | A DM or channel without a name | “this conversation”, “#channel” |
| Counter names (screen readers) | Skin tones | “thumbsup, medium-dark skin tone” (light, medium-light, medium, medium-dark, dark) |
| Full list | A group loading or failed | “Loading who reacted with 🎉…”, “24 reactions with 🎉. Names couldn’t load.” (the popover's approved lines) |
| Reaction limits, in Alert | A read or save fails | the shell's message: “That server is not connected.”, “The server did not answer in time. The change may still have happened.”, “The request failed.”, “This server has no reactions.”, “The server sent no limits.”, or the server's own message |
| Not shown in the UI | Malformed input | “Invalid server identity.”, “Invalid message id.”, “Invalid page cursor.” |
