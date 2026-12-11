# T-120 — Let a server add custom emoji: server and protocol

Status: awaiting-acceptance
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
- `ListEmoji`, `DeleteEmoji`, `SetEmojiLimits`; `EmojiCreated`,
  `EmojiDeleted` and `EmojiLimitsChanged` events, each with the marker
  before and after it; `Snapshot.emoji_revision`; the `custom-emoji`
  feature; bot routes `GET /api/v1/emoji` and `DELETE /api/v1/emoji/{id}`.
- Ceilings in `config.toml` (`limits.emoji_*`), the shared built-in
  shortcode catalog in `crates/ss-core/data/emoji-catalog.json`, read by the
  server and the desktop app.

## Out of scope
Desktop UI, image cache and rendering; reactions; stickers; the full emoji
catalog and picker.

## Decisions (#78)
Copied from issue #78 on 2026-12-11, so the record is in the repository.

Decided on 2026-11-29 and revised on 2026-11-30 and 2026-12-01 after review.
Nothing is open; the default ceilings were confirmed on 2026-12-06.

1. **Stored form.** Plain `:name:` in the message text. The id-bearing token
   `<:name:ULID>` was rejected: it survives a rename, but costs readable text
   for bots, webhooks, search and older clients.
2. **Permissions.** Two bits: `CREATE_EMOJI` (add, and remove your own while
   you hold it) and `MANAGE_EMOJI` (remove any, change limits). A member who
   loses `CREATE_EMOJI` can no longer remove the emoji they added (changed on
   2026-12-06; before that, your own emoji could always be removed).
   `CREATE_EMOJI` is seeded into `@everyone` on new servers and, on upgrade,
   only where `@everyone` has `ATTACH_FILES`.
3. **Limits.** Defaults follow Slack (128 KiB, 50 frames) with our own default
   of 1,000 emoji. They are adjustable in the app up to ceilings the operator
   sets in `config.toml`. This replaces the earlier "no fixed ceilings"
   decision.
4. **Collisions with built-in shortcodes.** Refused on add. If a later catalog
   addition collides with an existing custom emoji, the custom emoji wins on
   that server.
5. **Picker.** A browsable grid picker is wanted. It moved to #99 with the
   full standard emoji catalog, because reactions need it independently.
6. **Image loading.** The desktop loads images through a local scheme handler
   backed by a disk cache. Images are downloaded on first view and kept up to
   256 MiB per server, with no background pre-download. Open, unguessable
   image addresses were considered and set aside for now: the webview still
   could not load them from servers with self-signed certificates.
7. **Formats and pixel size.** PNG, JPEG and GIF only. At most 128 pixels per
   side and at least 32 on the longer side, fixed.
8. **Names.** Start and end with a letter or digit, contain a letter, reserved
   words refused.
9. **Access.** Members of the server only, through a route that requires a
   session and accepts no signed links.
10. **Upload.** One streamed request, following the attachment upload pattern.
11. **Name reuse.** A removed name is held for 30 days, during which only
    `MANAGE_EMOJI` can reuse it.
12. **No per-member emoji cap.** The adjustable add rate limit, the daily
    upload quota and the per-server cap bound what one member can do, and
    `MANAGE_EMOJI` can remove anything.
13. **Add rate limit.** 30 adds per member per 10 minutes by default,
    adjustable like the other limits.
14. **Reduced motion.** Follows the operating system's setting; no setting in
    the app.
15. **Bots.** Can list, fetch images and receive events; add and remove only
    by token scope.
16. **Built-in names.** Checked by the server against a catalog file shared
    with the desktop app.
17. **Emoji list on the client.** Kept on disk and refetched only when the
    server's marker changes.
18. **Metadata.** The server strips metadata that could expose personal
    information and keeps what affects how the image looks, including the
    rotation tag. Rule set on 2026-12-06 after two reversals: stripping
    everything turned photos sideways, and stripping nothing published
    location data to every member.
19. **Where emoji are added in the app.** From the picker only, for members
    with `CREATE_EMOJI`; the management page sits under Server administration
    and is for `MANAGE_EMOJI` only. The crop starts square and can be
    unlocked. The `:` suggestions get a visible header. Decided on 2026-12-06
    from the design draft.

## Maintainer decisions (2026-12-11)
After the audit of #78 against `main`, the maintainer accepted these as built:

- `:name:` inside link text stays as typed (T-124), where #78's text says it
  renders.
- Emoji images download in the order they are requested, not on-screen ones
  first (T-121).
- A cropped or scaled image is uploaded in sRGB without its colour profile
  (T-125).
- Review points left as built: emoji images may be cached for a day, the
  image size ceiling is bounded by the general upload limit, and taking many
  names is bounded by the add rate limit and `MANAGE_EMOJI`.

Wanted as a follow-up: custom emoji shown as images in the message box while
writing (#157).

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
  limits and ceilings from `ListEmoji` whenever it changes. `SetEmojiLimits`
  writes only the fields it names.
- After a review found that a limits change moved the marker without an
  event (a later `EmojiCreated` then carried a newer marker, and a client
  adopting it kept old limits and skipped the fetch on reconnect), every
  event that moves the marker carries `previous_revision` as well as
  `revision`, and a limits change sends `EmojiLimitsChanged` (tag 36) with
  the limits and ceilings. A client applies an event only when
  `previous_revision` is the marker it holds and refetches otherwise, which
  also catches dropped or reordered events. A start that moves the marker
  sends no event: no connection is open then.
- Metadata (#78, decision 18, after two reversals): the server removes what
  could expose personal information and keeps what changes how the image
  looks, the EXIF orientation included, without decoding or re-encoding.
  The keep and remove lists are in `02-protocol.md`. A non-default
  orientation is written back as a one-entry EXIF block (`APP1`, or `eXIf`
  with its CRC); the `image` crate (the attachment store's measurement),
  macOS ImageIO (WebKit's decoder) and Chromium were checked to honour it.
  Width and height are as shown, and the size rule and the stored
  measurement compare the shown sizes. There is no `image_metadata` code.
- After a second review: GIF plain text extensions are removed (no decoder
  the apps use draws them, so they are a hidden text field). Every block
  kept byte for byte must have the length its structure gives it, or the
  file is refused as malformed; the Adobe segment is cut to its 12 bytes
  and a looping extension to its loop count sub-block, since decoders read
  no more. Colour profiles keep their colour tags byte for byte and lose
  the header's date, device fields, creator and profile ID, the
  description and copyright text (fixed neutral text instead), every other
  tag, and a PNG profile's name (`emoji/icc.rs`); the `moxcms` tests check
  that 11 macOS system profiles and two made-up ones with personal fields
  convert the same before and after. The image limit holds for the stored
  file, which rewriting can grow by a few bytes.
- After a security review of that change: each kept colour tag must be of
  a type its tag takes, at that type's length (so a kept signature cannot
  carry text), the header's reserved bytes are zeroed, kept tags whose data
  overlaps in part are refused and the rebuilt profile may grow by at most
  1 KiB (256 overlapping tags would otherwise rebuild a 1 MiB profile into
  256 MiB). A second kept PNG chunk other than `IDAT` is refused; a
  repeated Adobe segment or looping extension is dropped when it says the
  same and refused when it differs; only the last graphic control before a
  frame is written. Colour equality is checked with `moxcms` only. Private
  and unregistered tags (Apple's `aarg`, `aagg`, `aabg`, `vcgt`, for
  example) are dropped by choice, as not colour data the ICC specification
  defines; whether ColorSync reads them when drawing was not checked.
- After a second review (maintainer decision): table-based colour profiles
  are removed. A profile is kept only as a display, input or colour space
  profile, version 2 or 4, RGB with `wtpt`, `rXYZ`/`gXYZ`/`bXYZ` and
  `rTRC`/`gTRC`/`bTRC`, or grey with `wtpt` and `kTRC`, to the XYZ
  connection space, with `bkpt`, `chad`, `cicp` and `lumi` kept when
  present. Each kept tag is rewritten at its type's exact length with
  reserved bytes zeroed; tone curves may have at most 4096 points. A
  profile with tables beside a complete matrix keeps the matrix (chosen
  because every CMM reads a matrix profile; a CMM that preferred the tables
  now converts by the matrix); one without a complete matrix (tables only,
  CMYK, Lab, device link, a longer curve) is removed and the image accepted
  in default colours. The header keeps only the version, classes, spaces
  and rendering intent (0 to 3), with the D50 illuminant; everything else
  is zero. A kept tag whose data overlaps any other tag's, unless it is
  another kept tag's whole range, is refused (a curve over a removed
  description would bring its text back as points), as is a kept tag given
  twice with different data. The rebuilt profile holds only the kept tags'
  own bytes, so its size is bounded by construction and the earlier growth
  guard is gone. Of the 14 macOS system profiles, 11 matrix and grey ones
  convert the same in `moxcms` and 3 (CMYK, Lab, XYZ, all table-based) are
  removed; none has both a matrix and tables.
- Also after that review: an `iCCP` with a bad CRC is dropped instead of
  rewritten with a good one; `tRNS` in colour types 4 and 6 and identical
  repeats of kept PNG chunks are dropped instead of refused (repeats that
  differ are still refused); a GIF application extension with an empty
  identifier block is dropped as before; a looping extension where WebKit
  and the `gif` crate could read different counts is refused. Events are
  still published after the write lock is released; the concurrent-add
  test shows a client following the `previous_revision` rule ends with the
  server's set in either arrival order. The `icc_profile` fuzz target runs
  `icc::sanitize` directly from six committed made-up seed profiles in
  `fuzz/seeds/icc_profile/` (from an empty corpus it never passed the
  header in three minutes). Beyond the system profiles in the tests, 16
  display profiles and 91 other profiles found on a Mac were run through
  `sanitize` by hand: none was refused, every matrix and grey one converted
  the same in `moxcms`, and the 26 removed were abstract, named-colour,
  CMYK, Lab and XYZ profiles.
- Dependencies: `png` reads `IHDR`, `miniz_oxide` (the version `png`
  already uses) inflates and deflates `iCCP`. `gif` and `moxcms` are
  dev-dependencies only, to build GIF fixtures and apply colour profiles in
  tests; the GIF walk itself uses no crate.
- A file is refused beyond the stated rules only where its size, end or
  orientation cannot be established or the attachment store cannot measure
  it: an unknown critical PNG chunk, a second `IHDR`; a JPEG with a second
  `SOI`, `RSTn` outside a scan, a lossless, differential, arithmetic or
  12-bit frame or `DAC`, the hierarchical `DHP` or `EXP`, `JPG` (`0xC8`),
  `JPGn` (`0xF0`–`0xFD`) or a reserved marker, no frame header or more than
  one, a scan before it, or no scan; a JPEG or PNG with two EXIF blocks that
  disagree on the orientation; a kept block of the wrong length or a colour
  profile that cannot be read. A zero height left to `DNL` is refused as
  `image_dimensions`, not as unreadable. `TEM` and unknown GIF extensions
  are dropped rather than refused.
- Pixel data is never re-encoded, so bytes can still hide inside compressed
  image data; `docs/security.md` section 12 records this residual risk and
  its mitigations. The `emoji_image` fuzz target covers `prepare` and runs
  in `fuzz.yml`.
- Removing your own emoji needs `CREATE_EMOJI` at the time (#78 decision 2,
  changed on 2026-12-06): a member who loses the bit can no longer remove
  the emoji they added. For a bot the bit must be in its token's scopes and
  its roles, as for every bot command.
- Outside the server the change touches `apps/desktop` and
  `crates/ss-client-core` only as far as the shared catalog and compiling
  need: `rich-model.ts` reads the built-in shortcodes from
  `crates/ss-core/data/emoji-catalog.json` (with a Vite `fs.allow` entry), so
  the app and the server's name check agree; `ss-client-core` maps the three
  new events to a stub `ClientEvent::EmojiChanged`, which the Tauri shell
  drops, because its event match is exhaustive.
- `tsc`, `eslint`, `prettier` and `vitest` were not run on this worktree (no
  `node_modules`; `pnpm` must not run here). Prettier passed on the three
  changed frontend files with the main checkout's binary; `tsc -b` accepted
  the JSON import in a scratch project only.
- The spec asks for a generated catalog; this task moved the 31 existing
  entries by hand, and #99 (picker and full catalog) will generate it.
