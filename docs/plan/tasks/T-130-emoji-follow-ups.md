# T-130 — Emoji and reaction follow-ups: tone in the `:` suggestions and three proofs

Status: done
Phase: 3
Size: S
Depends on: T-125, T-127
Paths: `apps/desktop/src/features/chat/`, `apps/desktop/src/features/emoji/`, `apps/desktop/src-tauri/src/notifications.rs`, `crates/ss-client-core/src/state/`, `crates/ss-server/tests/`

## Goal
Close three criteria of #99 and #79 that T-125 and T-127 left open, and add
a group DM proof for reactions. The maintainer approved all four pieces on
2026-12-12. No protobuf fields, no new UI.

1. **Default skin tone in the `:` suggestions** (#99: “Default skin tone
   applies in picker and `:` suggestions”). The picker applied the member's
   default tone; the suggestions always showed and inserted the untoned
   emoji. They now show and insert the toned form of every standard emoji
   that has tones, with the same helper as the picker (`withTone`). The
   tone is the member's on that server (decided on 2026-12-11), read as the
   picker reads it, and follows a change made in any picker while the list
   is open. A toned row's accessible name says the tone as the picker's cells
   do: “:wave:, medium skin tone”. The 8 rows, their order and layout do not
   change.
2. **A reaction never marks a conversation unread or alerts** (#79: “…no
   unread, notification or edited marker”). It held by reading only; tests now
   pin it at each level: the client state, the client's event stream against
   a real server, the desktop shell's alert decision and the server's read
   states.
3. **Responsive with 1,000 custom emoji** (#99: “Responsive with full catalog
   plus 1,000 custom emoji; lazy image loading”). A test mounts the picker
   with 1,000 custom emoji and the full catalog and shows what it renders
   stays bounded and lazy.
4. **Reactions in a group DM** (added on 2026-12-12): two members of a group
   DM react, each hears the other's live, history gives both the same
   counters, one takes theirs back; the third member hears every event and a
   member outside the group hears none.

## Tests
- `custom-emoji.test.tsx`:
  - `shows and inserts the default skin tone in standard emoji that have
    tones, and only those`: `completeOptions` with a tone gives 👍🏽 for
    `:thumbsu`, the exact match and a two-person emoji toned. For six queries,
    custom emoji, emoji without tones and tone 0 give exactly today's rows, in
    the same order and number.
  - `follows the member’s default skin tone on this server in the composer,
    as it changes`: the mounted composer shows `:wave:, medium skin tone`
    (👋🏽) beside untoned rows. Another member's tone and this member's tone
    on another server do not apply. Changing the default to dark, then none,
    updates the open list. Enter inserts the toned emoji.
- `EmojiPicker.test.tsx`, `renders only the rows in view with the full
  catalog and 1,000 custom emoji`: at the top, in the middle of the custom
  section, in the middle of the grid, at its end and after a search every
  custom emoji matches, the grid holds at most 160 cells (20 rows), never the
  2,906 items. Every image rendered has `loading="lazy"`. It prints the open
  and search times and fails only past 4 s.
- `ss-client-core` `state::tests::reactions_leave_unread_state_mentions_and_the_newest_message_alone`:
  another member's and the member's own adds and removes, on a read message
  and an unread mention in a channel and on a DM message, give
  `MessagesChanged` and leave read states, the DM's unread count (3), the
  mention count, `is_unread`, `unread_conversations` and the newest message
  as they were.
- `ss-server` `client_core::reactions_reach_the_author_as_changes_never_as_new_messages`:
  a real client gets another member's reactions as `MessagesChanged`, never
  `MessageReceived` (what the shell alerts on) or `ReadStatesChanged`. Its
  read state, unread mark, mention count (1) and the channel's newest
  message do not change.
- `socialspeak-desktop` `notifications::tests::only_a_received_message_alerts_and_a_reaction_never_does`:
  `observe`'s choice of what may alert is now `alert_candidate`, a pure
  function (no behaviour change). `MessagesChanged` and `ReadStatesChanged`
  give nothing; only `MessageReceived` does.
- `ss-server` `reactions::reactions_leave_read_states_unread_counts_and_newest_messages_alone`:
  four reactions and a removal, by both members, in a channel and a DM, leave
  both members' read states (with a mention and a DM message unread), unread
  counts and newest messages as the server's snapshot has them. They send no
  `ReadStateUpdated`, `MessageCreated` or `MessageUpdated`, and no message
  shows as edited.
- `ss-server` `reactions::group_dm_members_react_and_hear_each_other_and_outsiders_hear_nothing`:
  ada, bea and cyd in a group DM (`GROUP_DM`). Bea and cyd react, and all
  three hear each event with its count. History gives bea and cyd 👍 2 with
  `me` and ada the same counters without it. Bea removes hers and all three
  hear it. Dan, outside the group, is refused (`NOT_FOUND`), cannot read the
  history (404), and the first reaction event he hears is a later one in
  the general channel.

## Not done or not verified
- Not run in the app: the toned suggestions on screen, and how the picker
  feels with 1,000 custom emoji in the webview. jsdom measures React's and
  the model's work, not layout, paint or image decoding.
- The suggestion frames in FigCraft show untoned rows; they were not changed
  and the running UI was not compared with them. Only the emoji shown and
  inserted and the row's accessible name change.

## Notes from implementation
- `SkinTone`, `skinToneNames` and `withTone` moved from `picker/model.ts`
  to `features/emoji/skin-tone.ts`, which `picker/model.ts` re-exports, so
  nothing that imports them changed. `rich-model.ts` could not import them
  from the picker's model: that module reads `catalog` from `rich-model.ts`
  at load, so the import cycle would break on load order. `spokenTone`
  (“medium skin tone”) is shared by the picker's `spokenName` and the
  suggestion rows.
- `completeOptions` takes the tone as a fifth argument (default 0). The
  `Composer` reads it with `useDefaultSkinTone(server, ownUserId)`, which
  is the picker's hook and storage key. A row carries `tone` only when the
  emoji has tones, so an untoned row is the same object as before.
- In jsdom the picker with 1,000 custom emoji opened in about 56 ms and a
  search over them took about 14 ms on the development Mac. The test prints
  both times and fails only past 4 s. Without windowing the grid rendered
  all 2,906 cells.
- Each new test was checked against a deliberate break, then restored:
  - Passing tone 0 in `Composer` fails the composer test.
  - Rendering every row fails the picker test: 2,906 cells, cap 160.
  - `loading="eager"` also fails the picker test.
  - A reaction that bumps `unread_count` fails the client-core test.
  - The client emitting `MessageReceived` for `ReactionAdded` fails the
    real-client test.
  - A reaction that deletes read states fails the server read-state test.
- Behaviour was as the audit said; nothing needed fixing. In the app, unread
  and badges come from `ss_client_core::unread` and
  `notifications::mention_count`. The frontend reloads them on
  `messagesChanged` but computes none itself. The conversation's “New
  messages” line marks messages newer than the read cursor at opening, and
  a reaction adds none.
- The server read-state test reads each member's snapshot with
  `snapshot::build` instead of signing in again. `build` wraps
  `build_live`, which `Hello` runs.
  Two more sign-ins per account met the sign-in limit.
- The client handles group DMs like any other conversation in
  `direct_messages`; the reaction reducer does not look at the kind. A
  client-core group DM case would repeat the DM case, so none was added.
- `docs/user-guide.md` already says the default tone “applies to every emoji
  that has skin tones”, which is now true of the suggestions too; unchanged.
- `tasks/ACCEPTANCE.md` still lists, under T-125, “Code still owed: the `:`
  suggestions do not apply the default skin tone; responsiveness with 1,000
  custom emoji is not measured”. This task covers that row. It was not
  edited here, because another change is editing the file.
