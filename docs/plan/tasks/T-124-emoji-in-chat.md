# T-124 — Custom emoji in chat messages and the `:` suggestions

Status: awaiting-acceptance
Phase: 3
Size: M
Depends on: T-121, T-122
Paths: `apps/desktop/src/features/chat/`, `apps/desktop/src/features/emoji/useEmojiSet.ts`, `docs/`

## Goal
Members see a server's custom emoji inline in messages and can pick them from
the `:` suggestions, as drawn in the approved #78 frames (Chat and voice →
**Custom emoji · #78**: “Custom emoji in messages · desktop”, “Custom emoji ·
: suggestions · compact / desktop”, “Custom emoji as text · reply preview”).

Source: issue #78, Desktop section and acceptance criteria; built on T-121's
`get_emoji`, `ss://emoji` and `sideband-emoji:` images, and T-122's `:name:`
boundary rule.

## Scope
- `useEmojiSet(server)` in `features/emoji/`: the server's set from
  `get_emoji`, kept current by `ss://emoji`, one copy per server for every
  reader, with `image` set to `stillSrc` while the operating system asks for
  reduced motion.
- Messages: `:name:` of the conversation's server's set renders as a 22 px
  image on the text line, named `:name:`, with a hover tooltip “:name: /
  Added by …”. Unknown and removed names stay as typed; a custom emoji wins
  over a standard one of the same name. Same boundary rule and exclusions
  (code, link text) as standard emoji.
- Copying a selection that includes custom emoji gives `:name:` for each.
- `:` suggestions: heading “Emoji matching :ta”, custom emoji with their image
  and the server's name, ranked with the standard ones.
- Plain-text places (reply bar, reply quote, notifications, search snippets,
  the message menu's Copy) keep showing `:name:`.

## Out of scope
The picker, Add emoji, right-click menu and recently used (T-125); the Manage
emoji page and role editor rows (T-126); reactions (#79).

## Acceptance criteria
- Tests cover known, unknown, removed and reserved names in plain text, link
  text, tables, headings and code; ranking; copy; server switching; reduced
  motion; image loading and failure.
- In a running app on macOS, an emoji added over the API shows in a message
  under the app's content security policy.

## Notes from implementation
- **Ranking** (maintainer default in the brief): the emoji named exactly as
  typed first, then custom emoji whose name starts with the text, by name,
  then standard emoji whose name or alias starts with it, in catalog order;
  8 rows. A standard shortcode a custom emoji has taken is skipped (another
  alias of that emoji may still match). Custom emoji insert `:name: `,
  standard ones the emoji. Names match regardless of case.
- **Suggestion list**: only the `:` list has the drawn container and
  heading; the `@` list keeps its earlier look, which has no design in #78.
  The heading is shown in capitals and hidden from screen readers; the list's
  own name, “Emoji matching :ta”, keeps the typed case.
- **Loading and failure**: not drawn for messages. While an image loads its
  22 px place is kept empty, so the line does not move when it appears; its
  accessible name is `:name:` throughout. If it fails, `:name:` shows as
  text and the image is tried again after 2, 4, 8… seconds (at most a minute
  apart), at once when the emoji set changes, and when the row is shown
  again. Images that loaded once show at once when a row mounts again. A
  failed `get_emoji` is tried again after 1, 2, 4… seconds (at most a minute
  apart) while the conversation is open. A set read again unchanged is not
  published, so messages are not parsed again. In the `:` suggestions an
  image that fails leaves its place empty; the row still names the emoji.
- **Tooltip**: drawn as a card (Raised, Edge, 8 px radius, name and “Added by
  Owen” in Secondary), 20 px left of the emoji and 8 px below it, kept 8 px
  inside the window on both sides. It appears after 500 ms of hover, is not a tab stop, is hidden from screen readers and
  lives outside the message, so copying and the accessible name stay
  `:name:`. “Added by you” for your own emoji; when the creator is not in
  the roster (a member who left), only the name shows.
- **Headings and table cells** were left as plain text before this task and
  their text was not decorated, for standard emoji and mentions too. They are
  now decorated like paragraphs, still shown as plain text; the separators
  between cells and rows are kept. **Link text** stays undecorated, as for
  standard emoji (T-122), although #78's text lists link text among the
  places emoji render.
- **Copy**: a `copy` handler on the message list puts each selected emoji's
  name, as typed, in the page in place of its image, reads the webview's own
  `Selection.toString()` and puts everything back before the event returns,
  so line breaks inside a paragraph and the spacing between paragraphs, code
  blocks and messages are the webview's own. Selections without custom emoji
  copy as the webview does. The message menu's Copy already copied the raw
  text.
- **Plain-text places** already used the raw text (`replyPreview`, the reply
  quote, `notifications::body`, the search excerpt), so nothing changed
  there; tests pin the reply bar.
- **Skin tone**: the app has no default skin tone yet (the picker task adds
  it), so the suggestions do not apply one.
- **In the running app (macOS)**: a debug build under its own identifier,
  signed in to a local `ss-server` by a scratch entry that was not committed,
  showed three emoji a bot added over the API in a bot's message. Under the
  app's CSP each image reported `complete` with natural width 64 (128 for a
  2:1 image), from `sideband-emoji://localhost/%5B127.0.0.1%5D%3A17124/<id>`,
  and the three images were in the app's emoji cache. Removing one over the
  API turned it back into `:name:` text at once. The copy check made there
  used the first copy handler, which read `innerText` off screen; review
  found it lost line breaks inside a paragraph and added blank lines, and it
  was replaced (see Copy). A real Cmd+C and the reduced-motion setting were
  not exercised there.
- **WebKit harness**: a `WKWebView` serving a page from a custom `tauri:`
  scheme with the production CSP as a header loaded `sideband-emoji:` images
  and their `/still` form, refused another custom scheme under `img-src`,
  and passed the path to the handler with `%3A` still encoded.
- The set is read again once the `ss://emoji` listener is in place, so a
  change made before then is not missed.
- **Copy in WebKit**: the built frontend, with the browser test's stand-in
  shell, ran in a `WKWebView` under the production CSP with images from a
  `sideband-emoji:` handler. For selections within one paragraph with typed
  line breaks, across paragraphs, across a code block, across messages,
  through a message that is only an emoji, with a rendered mention and a
  link, made with `caretRangeFromPoint` and with `Selection.modify`, the
  copied text with each `:name:` taken out equalled WebKit's own
  `Selection.toString()`; the page, the selection and the scroll position
  were unchanged afterwards, and a selection without custom emoji was left
  to WebKit. The one difference: a message that is only an emoji, selected
  alone and whole, copies as `:lgtm:` plus a line break, where WebKit's own
  text is empty; WebKit ends any whole selected paragraph that has text with
  a line break, as it does for `no emoji here` + line break. The same
  harness showed a loading image keeping its 24 px place (the text after it
  did not move), a failing image retried after 2 and 4 s and then shown, and
  the hover card ending 8 px from the window's right edge.
  `e2e/compact-call.mjs` runs the same copy cases in Chromium and fails on
  the first handler.
