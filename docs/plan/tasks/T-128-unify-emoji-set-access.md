# T-128 — One emoji set for chat, the picker and the Manage emoji page

Status: in-progress
Phase: 3
Size: S
Depends on: T-124, T-125, T-126
Paths: `apps/desktop/src/features/emoji/`, `apps/desktop/src/features/admin/emoji/`, `apps/desktop/src/features/chat/`, `docs/`

## Goal
T-124, T-125 and T-126 ran in parallel and each read a server's custom emoji
set its own way. Keep one copy of each server's set in
`features/emoji/`, read with `get_emoji` and kept current by `ss://emoji`,
for chat, the picker and the Manage emoji page, and remove the other
duplicated code. A refactor: no change in what the app shows or says.

## Scope
- One store beneath `useEmojiSet`: one `get_emoji` read and one `ss://emoji`
  listener however many places show a server's set.
- A hook per caller on that store, keeping what each caller does today.
- One reduced-motion hook; shared removal logic for the two remove dialogs.

## Out of scope
Reactions (`features/reactions/`, `features/admin/reactions/`, T-127). Any
change to the approved frames, copy or layout.

## Interfaces kept
- `useEmojiSet(server)`, `CustomEmoji`, `EmojiSet`, `useReducedMotion` and
  `resetEmojiSets` in `features/emoji/useEmojiSet.ts`.
- `<EmojiPicker server onChoose onClose label? />` and `EmojiChoice`.

## What each reader guaranteed before, and its tests
`useEmojiSet` (T-124, chat), tests in `chat/custom-emoji.test.tsx`:

| Behaviour | Test |
|---|---|
| One copy per server for every reader; the held copy is shown while the first reader reads again | keeps each server’s set apart and applies created, deleted and replaced events |
| Read on the first reader and again once the listener is in place | drops an older reply…; reads a set again after 1 s… |
| The newest read wins; an older reply is dropped | drops an older reply and reads again when a change arrives during a read |
| `created` and `deleted` patched from the event; `replaced` read again; a change before the set is held or during a read is read again | keeps each server’s set apart…; drops an older reply… |
| Events for another server leave the set alone | keeps each server’s set apart… |
| A read that gives back the held set publishes nothing, so `byName` keeps its identity | keeps the same set when a read gives back what is already held |
| A failed read is tried again after 1, 2, 4… s, at most a minute apart, while shown | reads a set again after 1 s, then 2 s, when the shell fails, while it is shown |
| A failing shell leaves an empty, unsupported set | survives a shell that answers nothing or fails |
| `image` is `stillSrc` under reduced motion | uses the still image…; swaps a message’s image… |
| `limits` events ignored | none |

`useServerEmoji` (T-125, picker), tests in `emoji/picker/EmojiPicker.test.tsx`:

| Behaviour | Test |
|---|---|
| The whole `EmojiSetView`, limits included (at-limit footer, Add emoji checks) | the emoji limit…; Add emoji tests |
| `loading` until the first read answers (Add emoji disabled meanwhile) | none |
| Any event for the server reads again | when the set changes…; selects the new emoji in the picker after adding it |
| A failed reload keeps the last set; without one, standard emoji only | stays open, with what was typed, when the set fails to reload |
| Unsupported: standard emoji only | shows standard emoji only without the custom-emoji feature |
| Another server's set is never shown while this one loads | none |
| No retry after a failure | none |

`useServerEmoji` (T-126, Manage emoji page), tests in
`admin/emoji/emoji.test.tsx`:

| Behaviour | Test |
|---|---|
| Listener first, then the read | none |
| Read again on every event for the server, `limits` included | follows emoji events…; keeps edits when a limits event arrives…; sends only what changed since the last save… |
| `ready` only with `supported`, limits and ceilings | offers Retry when no set arrives from the server in time |
| Any failed read shows `failed` with the shell's message, even after `ready` | offers Retry when the set cannot be read |
| No fetched set within 10 s: `failed` without a message | offers Retry when no set arrives from the server in time |
| Retry shows Loading, restarts the 10 s and reads again | offers Retry when the set cannot be read |
| An event after a failure shows the set | offers Retry when no set arrives from the server in time |
| `limits` is a new object after every read; Emoji limits shows a save's reply until then | sends only what changed since the last save… (in part) |

## Acceptance criteria
- Every existing test passes with its assertions unchanged.
- Vitest: chat, the picker and the Manage emoji page mounted together for
  one server read it as often as chat alone and add one listener; each
  reader's behaviour above is tested once at the store's level.

## Notes from implementation
- `features/emoji/emojiSets.ts` holds each server's `EmojiSetView`, the
  reads answered, a revision and the newest read's error. It keeps chat's
  schedule: a read when a server's first reader arrives and one more once
  the listener is in place, the newest read winning, `created`, `deleted`
  and now `limits` applied from the event (read again when the set is not
  held yet or a read is on its way), `replaced` or an unknown change read
  again, unchanged parts kept as the same objects, and a failed read tried
  again after 1, 2, 4… s while shown.
- `useEmojiSet.ts` keeps `useEmojiSet`, `CustomEmoji`, `EmojiSet`,
  `useReducedMotion` and `resetEmojiSets`, and adds `useEmojiSetView` (the
  picker: the whole set and `loading`) and `useManagedEmojiSet` with
  `LOAD_TIMEOUT_MS` (the Manage emoji page: `failed` after any failed read,
  `ready` only with limits and ceilings, `failed` without a message after
  10 s, Retry). The 10 s and Retry belong to the page, not the store.
- Emoji limits used to show a save's reply until the `limits` prop was a new
  object, which happened after every read. The store keeps unchanged limits
  as the same object, so the page now compares `revision`, which changes
  with every read and every event, as reads did before.
- Removed: `emoji/picker/useServerEmoji.ts`, `admin/emoji/useServerEmoji.ts`
  and the picker's and the Manage emoji page's own reduced-motion hooks.
  `emoji/remove.ts` is the removal both remove dialogs share (`not_found`
  counts as removed).
- Behaviour that changed, all from sharing one copy:
  - The picker and the Manage emoji page show a set another reader already
    holds at once, without Loading, and do not read it again.
  - Both now get the automatic retry. The page's failed state clears by
    itself when a retry succeeds, as it already did when an event brought
    the set.
  - A reader arriving while the newest read failed reads again at once; the
    page shows Loading until that read answers, as when it read for itself.
  - Events are applied rather than read again for the picker and the page.
    Starting cold, the page now costs two reads (chat's schedule) instead of
    one; with chat open it costs none. Three readers together cost what
    chat alone does: two reads at the start, not one, because chat's tests
    pin the read once the listener is in place.
  - Chat's set now takes `limits` events and reads again on a change it
    does not know (or none); before, both were ignored. `byName` keeps its
    identity either way.
  - When the shell answers nothing, the picker gets an empty unsupported set
    instead of none; it shows the same.
  - The page's 10 s timer is no longer stopped by a failed read, and an
    answer without limits after a failure ends the failure; both matter
    only for a server that never sends a fetched set.
  - If the automatic retry clears a failure while Retry has focus, focus
    falls to the document, as it already did when an event brought the set.
  - The page hook starts again for another server instead of showing the
    previous server's state until the new read.
- Not unified, because the approved frames or the copy differ:
  - The two remove dialogs: same text, but the picker's date is fixed
    “3 Dec” (`shortDate`) where the page uses the system's format with the
    year for older emoji (`addedOn`); different spacing, background,
    `disabled` against `aria-disabled`, and fallback error text.
  - The images: chat's inline emoji (`:name:` text on failure, retried),
    the `:` suggestions' (empty place on failure), the picker's (Raised
    square while loading, image icon on failure, status lifted for the
    grid's spoken names) and the page's (empty Raised box on failure).
  - Number formats: the picker writes “1,000” in English, the page in the
    system's format.
  - Creator names: the picker's footer leaves out a creator who is not a
    member, the page writes “Unknown member”.
- The notes of T-125 and T-126 still name the removed `useServerEmoji`
  files; they describe those tasks as built.
- The two remove dialogs shared the class `emoji-remove-dialog` (and
  `emoji-remove-confirm`), and both stylesheets load with the app, so each
  dialog took the other's rules. The Manage emoji page's dialog now uses
  `emoji-admin-remove-*`; `stylesheets.test.ts` fails if `chat.css`,
  `picker.css` and `emoji-admin.css` share a class again other than the
  app's own and the composer's Emoji tool. Vitest now reads stylesheets
  imported as `?raw` (`vite.config.ts`), which it otherwise leaves empty.
- Measured offscreen in Chromium (Playwright with Vite, every stylesheet
  the app loads, each dialog inside the elements it sits in) against the
  frames **Remove :mic_drop:? · from the picker** and **Remove :tapeloop:? ·
  compact**, which are drawn alike: 440 × 316, Canvas, Edge border, title
  at 24, 22, text at 62, 114 and 166 in one 392 px column, buttons 192 × 36
  at 252, 28 px below.
  - Picker, before: 440 × 500, no background (the page's rule asked for
    `--voice-canvas`, which the picker does not set), its text in two
    165 px columns 42 px down, the buttons at 411. After: 440 × 314,
    Canvas, one 390 px column at 63, 115 and 167, buttons 191 × 36 at 253.
  - Manage emoji page, before: 440 × 350, the title 48 px tall (the
    picker's 22 px padding on top of the dialog's), the text at 85, 137 and
    189, buttons 165 px wide at 285. After: 440 × 314, text at 63, 115 and
    167, buttons 191 × 36 at 249.
  - Left as they were, against the frames: both measure from inside the
    1 px border, so they sit 1 px right and down and the buttons are 191
    wide; the picker leaves 24 px below its buttons (frame 28) and the page
    42 px above them (frame 46), so both are 314 tall. The picker's buttons
    are 400 weight without the Keep emoji border (frame: 600, Edge border),
    because `.emoji-picker button` resets them; it reaches every picker
    dialog.
- The notes of T-125 and T-126 still name the removed `useServerEmoji`
  files; they describe those tasks as built.
- Found, not changed: `picker.css` and `emoji-admin.css` both style
  `.emoji-remove-dialog`, and both load with the app, so each dialog also
  gets the other's rules. By specificity the page's `> div` rule likely
  gives the picker dialog's text block two columns and a 42 px top margin,
  and the picker's `> div:first-of-type` rule the page dialog's buttons its
  padding and 12 px gap. Not checked in a browser; worth comparing both
  dialogs with their frames.
