# T-129 — Fixes from the real-app pass of custom emoji and reactions

Status: awaiting-acceptance
Phase: 3
Size: S
Depends on: T-127, T-128
Paths: `apps/desktop/src-tauri/capabilities/default.json`, `apps/desktop/src-tauri/src/`, `apps/desktop/src/features/emoji/`, `apps/desktop/src/features/admin/emoji/`, `apps/desktop/src/features/chat/`, `crates/ss-server/src/`, `crates/ss-server/tests/`, `docs/`

## Goal
Fix six findings from a verification pass of custom emoji and reactions in
the running app against a scratch server. No protobuf fields, no new UI.

## Findings, causes and fixes
1. **Unhandled rejection on every page load** (“notification.is_permission_granted
   not allowed”). The app sends notifications from Rust
   (`src-tauri/src/notifications.rs`, `NotificationExt`); the frontend never
   imports the plugin or uses `window.Notification`. But
   `tauri_plugin_notification::init()` always attaches the plugin's
   `init-iife.js` (2.8.1 has no builder to leave it out), which replaces
   `window.Notification` and invokes `plugin:notification|is_permission_granted`
   once per page with no `catch`. The webview held only the two event
   permissions, so the invoke was refused. Nothing broke: only
   `window.Notification.permission` stayed `default`. On desktop the command
   is a plain read (`permission_state` returns `Granted`, no prompt).
   Fix: grant exactly `notification:allow-is-permission-granted`, not
   `notification:default`. `config_tests.rs` gains `INIT_SCRIPT_PERMISSIONS`:
   a plugin registered in `lib.rs` whose own init script needs a permission;
   the capability must still equal what imports and init scripts need.
   `04-conventions.md` says so.
2. **The rate-limit line named the limit as a count.** The server's
   `emoji_rate_limited` refusal carries only the wait; the add window counts
   adds in memory, removed emoji included, so the client's set cannot give
   the real count. The sentence now names no number (table below). The
   wait was wrong in the same case: `AddWindow::reserve_at` returned the
   time until the oldest add leaves, but after a lowered limit more than
   one must leave before another fits (limit 1 after 3 adds: the second
   oldest). It now returns the time until enough have left.
3. **A reactor created while the app was connected showed as having left.**
   Registration (`announce_member` in `Hello`) and in-app `CreateBot`
   already send `MemberJoined`. `ss-server bot create` writes the database
   from another process, which cannot reach the running server's sessions,
   so connected clients never heard of the bot until they reconnected; the
   control protocol has no member-list read for the client to refresh
   with. Fix, on the server: `Bots` keeps the bots connected members have
   heard of (the permission snapshot's at start, those created in-process,
   those announced since), and the first sign-in of any other bot, over
   HTTPS (`bot_caller`) or QUIC (`Hello` with a bot token), publishes
   `MemberJoined`, once. It is not keyed on the permission snapshot, which
   every `Hello` reloads.
4. **Two date formats in the two remove dialogs.** The picker used a fixed
   `en-GB` “3 Dec”, the Manage emoji page the system's format with the year
   for older emoji. `addedOn` moved to `features/emoji/dates.ts` and both
   use it; `shortDate` is gone. The picker's dialog now also shows the year
   for an emoji added in another year.
5. **Who reacted showed “alex (you)”.** Not confirmed in the code: who
   reacted already resolves names as the message author line does (display
   name, else username, from the server's user row; `reactor_views` and
   `message_view`). Registration stores the username as the display name,
   and the desktop app has no way to change it, so on a server whose
   members never set one, both show the username. No change; a Rust test
   against a real server pins it (display names “Alex” and “Bobby” in both
   the author line and who reacted, “carol” where none was set).
6. **Raw client text in the chat alert.** History pages (older, newer, and
   around a search result) passed `ss-client-core` errors through the
   shared `api_error`: “history rate limited”, “state changed while loading
   history; retry the page”, reqwest's text with the page URL, protocol and
   JSON errors. A history-only mapper (`chat::history_error`) gives each a
   sentence and keeps the `code`. The shared `api_error` is unchanged.

## Copy for the maintainer to approve

The maintainer approved the two rate-limit lines and the four “Couldn’t load
messages. …” sentences on 2026-12-11. The FigCraft frames for the rate-limit
line now show it
([`emoji-rate-limit-wording.py`](../../design/replay/emoji-rate-limit-wording.py),
[decision](../../design/decisions.md#emoji-rate-limit-wording-2026-12-11));
no frame draws the chat alert. The remove dialog's date row was not named in
that approval and still awaits it.

| Where | When | Copy |
|---|---|---|
| Add emoji, footer | Emoji rate limit, retry time known (was “You’ve added 30 emoji in the last 10 minutes. Try again at 18:52.”) | “You’ve reached the limit for emoji added in the last 10 minutes. Try again at 18:52.” |
| Add emoji, footer | Emoji rate limit, retry time unknown (was “You’ve added 30 emoji in the last 10 minutes.”) | “You’ve reached the limit for emoji added in the last 10 minutes.” |
| Remove :name:? from the picker | Always (was a fixed “3 Dec”) | “You added it on 3 Dec. …” in the system's format, with the year when not this year (“Dec 3”, “3 Dec 2025”), as on the Manage emoji page |
| Chat alert, beside Retry | A history page was rate limited (was “history rate limited”) | “Couldn’t load messages. Wait a moment and try again.” |
| Chat alert | The page changed three times while loading (was “state changed while loading history; retry the page”), the server's reply could not be read, the server failed or refused the session | “Couldn’t load messages. Try again.” |
| Chat alert | The request timed out | “Couldn’t load messages. The server didn’t answer in time.” |
| Chat alert | The request did not reach the server | “Couldn’t load messages. Check the connection and try again.” |
| Chat alert | The server answered 404 (a channel the member cannot see) | “This channel is no longer visible.” (existing) |
| Chat alert | Disconnected | “That server is not connected.” (existing) |

## Tests
- `config_tests::capability_grants_only_what_the_frontend_imports` now
  requires the notification permission while `lib.rs` registers the plugin.
- `emoji::tests::after_a_lowered_limit_the_wait_lasts_until_one_more_fits`
  (ss-server); `validation.test.ts` and `EmojiPicker.test.tsx` for the new
  line, with and without limits.
- `event_correctness::a_bot_the_operator_cli_creates_is_announced_once_on_its_first_sign_in`:
  two bots written to the database as the CLI does, another sign-in
  reloading the snapshot first, then two HTTPS calls and two QUIC sign-ins:
  one `MemberJoined` each, with the bot's names. Fails without the fix
  (“announced 0 times over HTTPS”).
- `EmojiPicker.test.tsx` builds the remove dialog's date with `Intl`.
- `chat::tests::history_failures_read_as_sentences_and_keep_their_codes`;
  `chat.test.tsx` mocks the new sentence.
- `reactions::tests::who_reacted_names_members_as_the_author_line_does`.

## Not done or not verified
- Not run in the app: the rejection being gone (the build accepts the
  permission and the capability test passes), the new lines and dates on
  screen, and a CLI-created bot appearing in a connected app's member list.
- `hhmm` (“Try again at 18:52”) still formats a fixed 24-hour `en-GB` time;
  chat timestamps use the system's. Left as approved; one place only.
- The shared `api_error` still passes “client is disconnected” and “request
  timed out; its outcome may be unknown” to other commands.
- Other CLI changes made from another process (`user delete`, `user ban`)
  still reach connected clients only on reconnect; out of scope.
- The opener plugin's init script would invoke `open_url` for a
  `target="_blank"` link without a permission; the app renders none.
