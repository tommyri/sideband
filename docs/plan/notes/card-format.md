# Card format

Approved on 24 December 2026 for [#89](https://github.com/tommyri/sideband/issues/89). The server
accepts, checks and stores cards, and the app draws them. Webhook settings have a private preview. The
[screens](../../design/README.md#desktop-prototypes) show how cards look, and this page says what a
bot or webhook sends.

## Write a card

Add `card` to a post. It is a list, drawn from top to bottom.

```json
{
  "content": "Season 2 of The Last Ferry is ready",
  "card": [
    {"text": "The Last Ferry", "as": "title"},
    {"text": "Season 2 · 8 episodes", "as": "note"},
    {"text": "The harbour has closed for the winter, and someone has to keep the light on."},
    {"button": "Open in Jellyfin", "link": "https://jellyfin.example.org/show/42"}
  ]
}
```

`content` is required, 1 to 2,000 characters, and works as it does in any other post. Chat shows
the card instead of it. Notifications, search, replies and screen readers use `content`, so one or
two sentences that make sense alone are enough. Searching doesn't find words that are only in the card.

### The five parts

| Part | Fields |
|---|---|
| `{"text": "…"}` | `as`: `title`, `note` for a smaller line of detail, or `strong` for a short value. Leave it out for a paragraph. |
| `{"picture": "https://…", "alt": "…"}` | `alt` is required and can't be empty. Members read it when they have previews off, and screen readers use it. Say what the picture shows or, in a template, what it is for: `Poster for The Last Ferry`. In a row, `"as": "poster"` makes it tall. |
| `{"button": "…", "link": "https://…"}` | Both are required. Sideband shows the link's site next to the label, so don't repeat it. |
| `{"row": […]}` | Parts side by side. |
| `{"column": […]}` | Parts below each other, inside a row. |

- Each part has exactly one of these names. Other names and fields are refused, including colours,
  fonts and sizes. Sideband decides those, for light, dark and small windows.
- Text is shown exactly as written. Markdown, HTML, mentions, custom emoji and addresses do nothing
  in a card. Use a button for a link. Unicode emoji work, and `\n` makes a new line.
- A picture in the card itself is wide, and cropped to about 5:2. A picture anywhere inside a row is
  small and square, or 2:3 as a `poster`. Cropping keeps the middle. A poster outside a row is refused.
- In a row, pictures and buttons take the room they need. Text and columns share the rest equally,
  and long text wraps. Buttons move to a new line when they don't fit.
- **An empty part is left out.** That means a text, picture, button or link that is there but is
  `null`, `""` or only spaces, and a row or column with nothing left in it. An empty `as` or
  `fallback` is ignored. If the whole card is empty, the post shows `content` as usual. A template can
  send every part without checking first.

A small picture beside text:

```json
{
  "content": "New album: Harbour Lights by North Pier",
  "card": [
    {"row": [
      {"picture": "https://northpier.example/harbour-lights.jpg", "alt": "Album cover with northern lights over a fjord"},
      {"column": [
        {"text": "Harbour Lights", "as": "title"},
        {"text": "North Pier · 10 tracks", "as": "note"},
        {"button": "Listen", "link": "https://northpier.example/harbour-lights"}
      ]}
    ]}
  ]
}
```

For a film or a season, use the poster: `{"picture": "…", "alt": "Poster for The Last Ferry", "as": "poster"}`.

Facts next to each other:

```json
{
  "content": "The backup is done. It took 12 minutes.",
  "card": [
    {"text": "The backup is done", "as": "title"},
    {"row": [
      {"column": [{"text": "Took", "as": "note"}, {"text": "12 minutes", "as": "strong"}]},
      {"column": [{"text": "Size", "as": "note"}, {"text": "48 GB", "as": "strong"}]},
      {"column": [{"text": "Free space", "as": "note"}, {"text": "1.2 TB", "as": "strong"}]}
    ]}
  ]
}
```

A wide picture first, and two buttons:

```json
{
  "content": "Music on the wharf, Saturday at 20:00. Tickets: https://wharf.example/tickets",
  "card": [
    {"picture": "https://wharf.example/blue-hour.jpg", "alt": "Wooden houses on the wharf at blue hour"},
    {"text": "Music on the wharf", "as": "title"},
    {"text": "Saturday at 20:00 · Bergenhus Fortress", "as": "note"},
    {"text": "Doors open at 19:00. Bring something warm."},
    {"row": [
      {"button": "Get tickets", "link": "https://wharf.example/tickets"},
      {"button": "Open map", "link": "https://maps.example/wharf"}
    ]}
  ]
}
```

### Limits

| What | Limit |
|---|---|
| All text in the card, counting labels, `alt` and `fallback` | 2,000 characters |
| Parts, counting rows and columns | 50 |
| Buttons | 5 |
| Pictures | 4 |
| Parts in one row | 4 |
| Button label | 40 characters, on one line, without hidden characters |
| Link or picture address | 2,048 characters |
| Nesting | A row in the card, and columns in that row. A column can't hold another row or column. |

- **Too much text is shortened, not refused.** Sideband cuts the longest paragraph and ends it with
  `…` until the card fits. Titles, notes, labels and `content` are never cut, so a post is refused if
  they are too long. So is anything over the other limits.
- Characters are Unicode code points, as Python's `len` counts them. Parts that are left out don't count.
- An address is stored the way browsers write it, so `ø` becomes `%C3%B8`. It must fit in both forms.
- Chat shows the first six lines of paragraphs, all together, and at most two lines of each title,
  note or strong text. **Show more** opens the rest. Pictures and buttons always show.

These limits can grow later. They can't shrink without breaking someone's bot, so they start small.

### Links and pictures

- Every address starts with `https://` and has no username or password in it. A button may use any
  port, or an address on your own network. It only works for members who can reach it.
- The server fetches pictures, never a member's device. They must be on the public internet on the
  usual port 443, without redirects, as PNG, JPEG, GIF or WebP up to 4 MiB. A GIF stands still.
- A picture on a private address is never fetched. If the address itself shows that, as with
  `localhost`, `nas`, `nas.local`, `nas.lan` or `192.168.1.5`, the post is refused.
- A picture that fails for any other reason is shown as unavailable, and the rest of the card works.

### Parts Sideband doesn't know

A server may be older than your bot. Add `fallback` to a part to say what to show if the server or
someone's app doesn't know it:

```json
{
  "content": "Film for Saturday: Northern Skies, The Silent Fjord or Last Ferry Home?",
  "card": [
    {"text": "Film for Saturday", "as": "title"},
    {"poll": ["Northern Skies", "The Silent Fjord", "Last Ferry Home"],
     "fallback": "Northern Skies, The Silent Fjord or Last Ferry Home? Reply with your pick."}
  ]
}
```

`poll` doesn't exist. It stands for something added later. The fallback replaces the whole part and
is shown as a paragraph. The same happens when a part has a field or an `as` that Sideband doesn't
know. Without a fallback, the post is refused, because an unknown name is usually a typing mistake.

## When a card is refused

Nothing is posted. The answer is `400` with every problem in the card, up to 10:

```json
{
  "error": "card[3].link: must start with https://",
  "problems": [
    {"at": "card[3].link", "problem": "must start with https://"},
    {"at": "card[4]", "problem": "unknown part \"titel\". Use text, picture, button, row or column, or add \"fallback\""}
  ]
}
```

`error` is the first problem, for people reading a log. `at` counts from 0, so `card[3]` is the
fourth part. A common name from elsewhere gets a hint, such as `unknown field "url" on a button. Use "link"`.

All refused webhook posts answer this way, not only those with a card. `at` is then a field, or
`body` when the JSON itself is broken. A bot's answer also has the `code` its other errors have.

A post that worked says so if Sideband changed the card, so nothing disappears unnoticed:

```json
{"id": "MESSAGE-ID", "changes": [{"at": "card[2]", "change": "shortened"}, {"at": "card[4]", "change": "left out, empty"}]}
```

The third kind of change is `replaced by its fallback`. An answer lists up to 50 changes. A bot gets
them next to its `messageId`. A bot's edit that changed something answers `200` with `changes`
instead of an empty `204`.

## Who can send one

- **Webhooks** send `card` next to `content` and `username`, as in the
  [posting guide](../../apps/README.md). A post can't have both `card` and `embeds`.
- **Bots** send the same `card` in channels and DMs. Editing a message replaces both, so send
  `content` and `card` again. Leave `card` out to remove it. A bot on the native protocol sends the
  same parts as `CardPart` messages and is told only the first problem.
- **Members** can't send cards.

`content` in a post with a card gets no link previews, because it isn't shown. The TEST tag is
added by the preview's test button. A post can't ask for it.

## For whoever builds it

- The server and the private preview use one checker, so they can't disagree. It is
  [`cards`](../../../crates/ss-server/src/cards/mod.rs) in the server. The preview says **Line 8**: the
  app finds the position in the text for each `at`, in
  [`post-notes.ts`](../../../apps/desktop/src/features/admin/post-notes.ts).
- Store and send the checked card, never the original. Drop empty parts first. Replace an unknown
  part with its fallback and don't keep the rest: a newer app would draw content nobody checked.
- An older app that meets a part it doesn't know, with no fallback, shows `content` instead of the card.
- Check the webhook's token before the card, so a stranger learns nothing.
- Treat a label like a name: no line breaks or hidden characters. Text that changes reading
  direction could otherwise disguise the site next to it. Show that site in its ASCII form.
- A card names the picture by its place in the message. The app never asks the server for an address
  of its own choosing. The route is `GET /api/v1/messages/{message_id}/card/pictures/{index}`, where
  `index` counts the card's pictures from 0 in reading order. A post being previewed has no message,
  so the app sends the post itself and the server checks it again. Only a manager can do that.

## Why it looks like this

- **It uses the app kit's names.** `{"button": "Listen", "link": "…"}` here is
  `<Button link="…">Listen</Button>` in [an app](app-platform-sketches.md). Learn it once. The kit's
  sketch needs two changes to match: `strong` for text, and `alt` for pictures.
- **The part's name is the key**, instead of `"type": "text"`. It is shorter, and it is easy to read
  in a template. The cost is that a part's name can never be used as a field.
- **No Markdown in cards.** A link in text could hide where it goes, while a button always shows it.
- **Empty parts disappear and long text is shortened.** Templates can't check what they fill in. A
  film with no description, or a very long one, should still be announced. This replaces the criterion
  in #89 that any card over a limit is refused.

## Tried on paper

A throwaway checker followed these rules. Three coding agents then wrote cards from this page alone:
a Jellyfin template, two alerts made for Discord, and a script with rankings and very long input.
Every card they made was accepted the first time. Their questions led to the rules above for empty
parts, long text, folding and `fallback`, and raised the limit from 30 parts to 50. The server's own
checker accepts every one of those cards too.

They also ran into three things the first draft couldn't do:

| Question | Answer |
|---|---|
| Can a button open an `http://` address? Many home servers have no certificate. | No, for now. It is easy to allow later and hard to take back. |
| Can a small picture be tall? Film posters are, and a square cuts off the title. | Yes, as a `poster`. |
| Can a card show a picture that only exists at home, such as a door camera? | Later, by uploading it with the post. |

## Not in this version

Buttons that do something ([#88](https://github.com/tommyri/sideband/issues/88)), forms
([#243](https://github.com/tommyri/sideband/issues/243)), drawing
([#244](https://github.com/tommyri/sideband/issues/244)), uploaded pictures, tables, times
shown in each member's own time zone, and turning `embeds` made for Discord into cards.
