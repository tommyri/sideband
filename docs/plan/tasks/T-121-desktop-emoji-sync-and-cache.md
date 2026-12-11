# T-121 — Custom emoji in the desktop app: set sync and image cache

Status: awaiting-acceptance
Phase: 3
Size: L
Depends on: T-120
Paths: `crates/ss-client-core/src/emoji/`, `crates/ss-client-core/src/state/`, `apps/desktop/src-tauri/src/emoji.rs`, `apps/desktop/src-tauri/src/emoji/`, `apps/desktop/src-tauri/tauri.conf.json`, `apps/desktop/src/features/emoji/api.ts`, `docs/`

## Goal
The desktop app holds each server's custom emoji set and loads emoji images
without a token or server URL reaching the webview, so the chat rendering,
`:` suggestions, picker and settings UI can be built on it. No visible UI.

Source: issue #78, "Image loading and caching on the desktop" and decisions
6, 14 and 17. The server and protocol are T-120.

## Scope
- `ss-client-core`: the set, its limits and ceilings and its revision marker
  in `State::emoji`; the marker rules of `02-protocol.md` ("Custom emoji"):
  a `Snapshot` marker other than the one held, or an event whose
  `previous_revision` is not the marker held, makes the set stale; events
  during a fetch (or before a saved copy is given back) are held and checked
  against the marker the fetch ends with; `ListEmoji` paging restarts when a
  page states another marker. `Client::sync_emoji`, `seed_emoji`,
  `delete_emoji`, `set_emoji_limits`, and `EmojiHttp` for the add and image
  routes.
- Shell: a task per connected client that gives back the saved copy, fetches
  while stale, saves each change to `<app data>/emoji/<server>/set.json` and
  sends `ss://emoji`; commands `get_emoji`, `add_emoji`, `remove_emoji`,
  `set_emoji_limits` with a typed `EmojiError`.
- The `sideband-emoji://localhost/<url-encoded server>/<attachment id>`
  scheme (and `/still` for reduced motion), on a disk cache keyed by server
  and attachment id, 256 MiB per server, least recently used out; downloads
  on first view only, four at a time per server, paused for a `429`'s
  `Retry-After`. Only ids of the server's current set are served. The CSP's
  `img-src` gains the scheme and nothing else.
- Removing an emoji drops its files; removing a server from the app drops
  its set and cache.

## Out of scope
Rendering `:name:` in chat, the `:` suggestions, the picker, the emoji
settings page and the role editor rows (later tasks, on the FigCraft frames
of 2026-12-07); reactions (#79).

## Acceptance criteria
- Client-core tests: a first sign-in fetches and a current saved copy skips
  the fetch; chained events apply and a gap makes the set stale; limits
  change, then add, then reconnect; an add while paging restarts the fetch;
  a remove after the last page is applied after it; held events in either
  order; a reconnect voids a running fetch.
- Shell tests: cache hit, miss, eviction, removal and restart; the handler's
  `429` pause, single download per image, refusal of ids outside the
  server's set, of other servers' ids and of path tricks in the address;
  the still frame; the CSP; and the whole path against a real `ss-server`
  (sync, add with typed refusals, download, offline hit, reconnect without
  a fetch, limits, removal, server removal).
- In a running app on macOS, Windows and Linux: an `<img>` with an emoji's
  `src` and `stillSrc` loads under the CSP (`http://sideband-emoji.localhost/…`
  on Windows). Needs the chat rendering task, which first puts one on screen.

## Notes from implementation
- The sync lives in `ss-client-core` (`emoji/mod.rs`, state machine in
  `EmojiState`) and is driven by the host: the client never fetches on its
  own, so `ss-cli` is unchanged. Events are applied in control-stream order
  inside `State::apply`; a fetch's pages come back through `Client::command`
  on another select branch, so the state holds events from the moment a
  fetch begins (and while no set is held at all) and checks them after it.
  Replay follows revision links back from the fetched marker to identify
  events already included, then applies later events in revision order.
  A gap or ambiguous chain triggers another fetch. After a failed fetch or
  three fetches in a row that end stale, the shell sets a retry deadline
  (1 s to 1 min). Unrelated client events leave that deadline in place.
- `ClientEvent::EmojiChanged` now carries an `EmojiChange` (`Created`,
  `Deleted`, `LimitsChanged`, `Replaced`, `Stale`, `Unchanged`). The replies
  to adds, removals and limit changes never change the set; their events do.
- The webview API is `get_emoji(serverId) → EmojiSetView`,
  `add_emoji({serverId, name, data}) → EmojiView`,
  `remove_emoji(serverId, emojiId)`,
  `set_emoji_limits({serverId, imageBytes?, frames?, emoji?, addsPer10Minutes?}) → EmojiLimitsView`,
  each rejecting with `EmojiError {code, message, field, retryAfterMs}`
  (`code` keeps the add route's names, `field` is `name` or `file`), and the
  event `ss://emoji` (`EmojiEvent {serverId, change}`, `change.kind`
  `created`, `deleted`, `limits` or `replaced`). `EmojiView` carries `src`
  and `stillSrc`, so the UI never builds an address; `stillSrc` is meant for
  `prefers-reduced-motion: reduce` (the webview reports the OS setting; no
  native API is needed). Thin wrappers are in
  `apps/desktop/src/features/emoji/api.ts`.
- The add takes the image as base64 over IPC, like attachments, and sends
  one multipart request (`name`, then `file`) that reqwest streams. The
  image type is sniffed before anything is sent.
- The cache keeps the files of the server's current set only: a hit for an
  id the set no longer holds is refused, and a download that finishes after
  its emoji was removed is not kept. The original of an animated emoji is
  cached alongside its still frame. Least-recently-used order survives a
  restart through file modification times. Server removal and membership
  checks share a lock with original and still-image writes. Session
  replacement waits for an in-flight catalog publication. If saving fails,
  the image handler uses the latest membership and the watcher retries
  writing the current set after five seconds.
- Downloads reuse one `EmojiHttp` (one connection pool) per server and
  client snapshot. Four at a time per server leaves most of the server's 16
  image transfers per account to the member's other devices. The webview's
  `loading="lazy"` decides what is asked for, so images in view come first;
  the queue itself is first come, first served.
- Tauri documentation relied on (Context7, `docs.rs/tauri` and
  `tauri.app/security/csp`): `Builder::register_asynchronous_uri_scheme_protocol`
  with `UriSchemeResponder::respond` (checked in the vendored
  `tauri-2.12.5` source); custom schemes are `<scheme>://localhost/…` on
  macOS and Linux and `http://<scheme>.localhost/…` on Windows and Android
  unless `useHttpsScheme` is set (it is not); the CSP example lists both
  forms (`asset: http://asset.localhost`). The CSP uses the scheme source
  `sideband-emoji:` because WebKit's matching of a custom scheme's host
  source was not verified; the handler refuses every host but `localhost`
  and `sideband-emoji.localhost` itself.
- To check on Windows and Linux (and, in a running app, on macOS): that
  WebView2 hands the handler `http://sideband-emoji.localhost/<server>/<id>`
  with the server segment still percent-encoded (the parser reads only the
  path, so either host works); that the CSP lets the image load; that
  `prefers-reduced-motion` follows the OS setting in WebView2 and WebKitGTK;
  and that the folder names (hex of the server id, hashed for long ids) and
  atomic renames behave on NTFS.
- The real-server tests are in the desktop crate (`emoji/tests.rs`, `live`),
  because `crates/ss-server/tests` belongs to the reactions work running at
  the same time. Deadline and overlapping `429` tests use Tokio's paused
  clock. The real-server tests also cover watcher replacement and removal.
