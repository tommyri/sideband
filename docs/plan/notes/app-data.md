# What an app remembers

How an app keeps things that everyone on a server shares, for
[#243](https://github.com/tommyri/sideband/issues/243). The author describes the data and who may do
what. The server keeps it and enforces the rules, so a mistake in an app can't reveal a secret.

**Approved on 29 December 2026.** What comes first is built, and
[an app's file](app-file.md) can be installed. [What an app shows](app-views.md) is the other half. The part
`about` on this page is new there. The whole of Krillion is in
[the examples](../../../examples/apps/krillion/app.js). A room drawn as a
[web page](../07-sideband-apps.md#web-pages) uses the same data and actions. An app's picture and which places it shows in
belong to [its file](app-file.md).

**First comes what the small Krillion needs:** lists, `each`, `see`, `shows`, `change`, rounds, forms with
`check`, and `earlier`. The chat and the post are built too. Values, actions and looking back follow, but the format
has room for them from the start.

## A shared list

```js
app({
  format: 1,
  name: "To do",
  data: {
    jobs: {
      list: { what: { text: "What needs doing?" }, done: { yes: "Done", starts: false } },
      see: "everyone",
      change: { done: "anyone" },
      one: "job",
    },
  },
  forms: { job: { adds: "jobs", title: "Add a job", asks: ["what"], send: "Add" } },
  view: ({ jobs }) => [
    { button: "Add a job", form: "job", main: true },
    ...jobs.all.map((job) => ({
      row: [
        { text: job.what, as: job.done ? "note" : "strong" },
        { button: job.done ? "Not done" : "Done", does: "tick", with: job.id },
      ],
    })),
  ],
  actions: {
    tick: ({ jobs }, id) => [
      { change: "jobs", id, to: { done: !jobs.all.find((job) => job.id === id).done } },
    ],
  },
});
```

Anyone can add a job and tick any of them. Only the one who added a job can remove it, or a manager, and
nobody can rewrite the words. Everyone sees a change at once.

## A daily game with sealed answers

```js
const START = Date.parse("2026-07-16");
const number = (round) => (Date.parse(round.day) - START) / 86400000 + 1;
const total = ({ prompts }) => prompts.reduce((sum, { points }) => sum + points, 0);

app({
  format: 1,
  name: "Krillion",
  round: { every: "day", at: "00:00", in: "America/New_York" },
  data: {
    dives: {
      list: {
        prompts: {
          rows: "Rounds",
          one: "Round",
          count: 7,
          of: {
            answer: { text: "Answer", max: 60, optional: true },
            points: { number: "Points", min: 0, max: 100 },
          },
        },
      },
      each: 1,
      see: "added",
      shows: "who",
      change: "owner",
      one: "dive",
    },
  },
  forms: {
    dive: {
      adds: "dives",
      title: "Add your dive",
      says: "Type your answers and what each was worth.",
      send: "Share dive",
      fix: "Fix your dive",
      check: (dive) => ({ good: `That makes ${total(dive)} points` }),
    },
  },
  view: ({ where, round, dives }) => {
    const all = dives.who.length + dives.waiting.length;
    if (where === "line")
      return { text: `${dives.who.length} of ${all} dived`, waits: round.open && !dives.mine.length };
    const [mine] = dives.mine;
    return [
      { earlier: `Dive ${number(round)}`, says: `${dives.who.length} of ${all} have dived` },
      round.open && !mine && { button: "Add my dive", form: "dive", main: true },
      round.open && mine && { button: "Fix my dive", form: "dive", id: mine.id },
      ...dives.all.map((dive) => ({ row: [{ person: dive.by }, { text: `${total(dive) * 10} m` }] })),
    ];
  },
});
```

The sea is left out here. It is a [scene](scene-format.md) in the same view.

`format` is the version of these rules, and required. When something has to change, Sideband can then still read
older apps.

## Lists and values

`data` names everything the app keeps. Each is a `list`, or one `value` that everyone shares:

```js
data: { hungry: { value: { yes: "Hungry" }, starts: true, change: "anyone" } }
```

A value is always seen by everyone. `change` is required, and is `anyone` or `manager`.

### Fields

A field's kind is its name, and what stands after it is the label in the form.

| Field | Options |
|---|---|
| `{ text: "Answer" }` | `max`, 200 characters if left out and 2,000 at most. `lines: true` for a large box |
| `{ number: "Score" }` | `min`, `max`. Whole numbers, or up to `decimals: 3` |
| `{ yes: "Done" }` | A switch, `true` or `false` |
| `{ pick: "Size", choices: ["Small", "Large"] }` | One of up to 50 |
| `{ day: "When?" }` | A date such as `"2026-12-29"`, without a time |
| `{ person: "Who?" }` | A member of the server |
| `{ entry: "Film", list: "films" }` | An entry in another list. See below |
| `{ rows: "Rounds", of: { … } }` | Up to 50 rows of fields. `count` for exactly that many, `one` for what a row is called, `once` for a field that can't have the same value in two rows |

A field must be filled in, unless it is `optional: true` or has a value in `starts`. An optional field
that is empty is `null`, and so are rows without any. Line breaks become spaces in a text without `lines`.

**Use `entry` to point at something, never its id as text.** A vote for a film is one. The server checks that
the entry exists, that this member can see it and, if both lists belong to rounds, that it is in the same
round. The value is its id.
**It can't point at something sealed that others who see it don't.** A comment that everyone sees would tell
that there is a dive to comment on. So `see` must be at least as strict as in the list it points into. A list with
`lasts: "always"` can point into a sealed one once that round has closed. If the entry is removed the field becomes `null`, also where it is required, so
a view must expect that.

### Rules

| Rule | Means | If left out |
|---|---|---|
| `see` | Who sees it: `everyone`, `owner`, [`added` or `closed`](#seals). **Required** | Refused |
| `add` | Who can add: `anyone` or `manager` | `anyone` |
| `change` | Who can change it later: `owner`, `anyone` or `manager`. Or each field for itself, as in `{ done: "anyone" }` | Nobody |
| `remove` | Who can remove it: `owner`, `anyone`, `manager` or `nobody`. A manager always can, except with `nobody` or behind a [seal](#seals) | `owner` |
| `each` | How many each member may have: in one round, or in all if the list goes on | 100 |
| `once` | A field where each member may use a value only once, such as one heart for each quote | – |
| `lasts` | `round`, or `always` for a list that goes on across rounds | `round` if the app has rounds |
| `one` | What to call one of them: "Who can see your **dive**" | `entry` |

`anyone` and `everyone` are those who may use the app here. The owner is the member who added it, always. An app can't add something in someone else's name. A manager
is a member with **Manage apps**. A manager gets no other rights than these, and can't look behind a seal.

## Rounds

```js
round: { every: "day", at: "00:00", in: "America/New_York" }
round: { every: "week", on: "monday", at: "18:00", in: "Europe/Oslo" }
```

- A new round starts at that time, and the one before closes. The server does it, also when nobody is online.
- The author sets the time and the time zone, and the clocks can change without moving it.
- Rounds have no gaps. A round that nobody took part in still exists, and is empty.
- After a round closes, nothing in it can be added, changed or removed. A list with `lasts: "always"` isn't
  part of a round, so it can change at any time, whichever round someone looks at. If someone is typing just then, Sideband
  says so and lets them copy what they typed.
- A round stays until the app is removed for good. `{ earlier: "Dive 160", says: "…" }` in a view draws its name with
  arrows to the earlier ones. The first one like it in the view also gives a round its name in what Sideband says about it. Each member picks their own, and the same view is asked for that round.

## Seals

| `see` | Before the round closes | After |
|---|---|---|
| `added` | Those who have added theirs | Everyone |
| `closed` | Only yourself | Everyone |

- **Nobody gets around it,** also not administrators and the owner of the server. Sideband sends nothing
  about what is hidden, not even that it exists.
- `shows: "count"` tells how many have added, and `shows: "who"` also tells who. Without it, the app and its
  members learn neither.
- Sideband writes who can see it, in the form and before it is sent. An app can't change those words.
- **An app with [internet access](../07-sideband-apps.md#internet-access) can send out what a member sees,** so
  its seal is only as good as its author. Sideband says so in the same line.
- With `added`, every change gets the mark "Changed 12:40". What was there before isn't shown. With
  `closed`, nobody has seen it yet, so there is no mark.
- **Nothing in a sealed list can be removed,** or someone could add nonsense, look and start again. Such a
  list can't have `remove`. Two things still can: a moderator removes something harmful unseen, and members
  delete [what is theirs](#whose-data-it-is). Neither lets that member add again in the round.
- Someone can still add nonsense to look, and fix it afterwards. Everyone sees the mark.
- `added` and `closed` need a list that lasts for a round. **`added` also needs `each: 1`.** With more, someone
  could add nonsense, read everything and then add their real ones without a mark.

### A chat behind the seal

`chat: { name: "Answers", follows: "dives" }`, beside `data`, gives each round a chat beside the app. It follows that
list's seal: whoever can't see the
entries can't see the chat, search it, get a notification from it or see that it has anything new. Use a
plural word, because Sideband writes "Answers are sealed". The chat goes on after the round closes.

- **The list must last for a round,** and can't be one where only owners see their own.
- An app that gets a chat in an update opens it at once for everyone who had already added theirs. An update
  can't move the chat to another list.
- Otherwise a round gets its chat when someone adds the first entry. Before that there is nothing to read.
- With 860 pixels or more, the chat stands beside the app. With less, a button in the app's header opens it on top.

`{ button: "Reply", about: { list: "dives", id } }` opens the chat with that entry above the message. With
`row: 3` it is the fourth row in it. In a [scene](scene-format.md#press-it-or-point-at-it) and on a `column` in
[a table](app-views.md#tables-and-lists), `about` works the same way.

### A post when it's done

`post: { says: "Today’s dive is open", about: "dives" }`, beside `data`, puts one message in the channel that whoever installs the app has chosen. It
comes when everyone's in, or else when the round closes, and not at all if nobody took part.

- **"Everyone" is those who took part in any of the last seven rounds** and are still members. It needs at
  least two.
- It waits for the round to close if `see` is `closed`, because there is nothing to look at before. The same
  goes without `shows: "who"`, because the post would tell on people.
- `about` names a list that lasts for a round, and `says` is one line of at most 200 characters.
- The app draws it as a card, with `where: "card"` and that round, so `card` must be one of
  [its places](app-file.md). A button with `opens: "room"` goes to the app's own room with that round. It follows the seal: someone who hasn't
  added theirs gets the view without what is hidden.
- The words are the same each time, so they can't name a winner. The card can. Notifications and search use
  the words. Someone who can't use the app reads them too, instead of the card.
- **It's quiet:** no sound, no notification and no mention. The channel gets a new message like any other.
- Each round gets one at most, also when someone deletes it. A round that closed before the channel was chosen, or
  while the app was removed, gets none. When a server has been off for days, only the latest round gets one.
- Without a channel, or when it's deleted, the app posts nowhere.

## What a view gets

| Name | What it is |
|---|---|
| `where` | [The place](app-views.md#one-app-several-places) |
| `me` | The member who is looking |
| `manager` | `true` if they are one. Hide buttons that only a manager can use |
| `round` | `{ day, opens, closes, open }`. `day` is the date it started in the round's time zone. `open` is `false` in an earlier round |
| `screen` | [What only this member sees](#what-only-one-member-sees) |
| `back` | What the app [looks back](#looking-back) at |
| Each list | See below |
| Each value | The value itself |

| In a list | What it is |
|---|---|
| `all` | What this member may see, oldest first |
| `mine` | Their own, also when the rest is sealed |
| `count` | How many there are. While something is sealed, only with `shows` |
| `who` | Those who have added. While something is sealed, only with `shows: "who"` |
| `waiting` | Those who took part in the last seven rounds and haven't yet. Someone new isn't there until they have. Only with `shows: "who"` |

`count`, `who` and `waiting` are `null` when this member may not know. Every entry has its fields and:
`id`, `by` for the member who added it, `at` for when, and `changed` for when it was changed, or `null`.
Members are ids, which [`person`](app-views.md#the-parts) draws. Times are milliseconds, as `Date` uses.

## Changes

An action returns a list of changes. All of them are saved, or none.

| Change | |
|---|---|
| `{ add: "votes", item: { film: "…" } }` | |
| `{ change: "jobs", id, to: { done: true } }` | Only the fields that are there |
| `{ remove: "jobs", id }` | |
| `{ set: "hungry", to: false }` | A value |
| `{ show: "chosen", to: id }` | Something in `screen` |
| `{ more: "berries", by: 1 }` | Adds to a number. Two people at once both count |

An action gets the same as the view, and then what the button sent in `with`. It can't choose the round:
new entries go in the one that is open. If a rule says no, nothing is saved and Sideband tells the member
why.

### What only one member sees

An app remembers nothing between two presses. For something like "choose a card, then where to put it", use
`screen`:

```js
screen: { chosen: null }
```

`{ show: "chosen", to: id }` changes it, and the view finds it in `screen.chosen`. It stays on this member's
device, separately for each place, and starts over when they leave. It is never sent, so it can hold a move
nobody else should know about yet.

## Forms

| Field | |
|---|---|
| `adds` | The list it adds to. A form that only changes entries has `changes` instead |
| `title`, `says`, `send` | The heading, a line below it and the button |
| `asks` | The fields to show, in order. All of them if left out. A form that adds must have every field that has to be filled in |
| `fix` | The heading when a form with `adds` changes an entry instead |
| `check` | Looks at what is typed |
| `reads`, `pictures` | Fills in fields from pictures, and the line that asks for them |

`{ button: "Add my dive", form: "dive" }` opens it, and with an `id` it changes that entry.

`check` gets the typed values and what the view gets. A text it returns says what is wrong, and the form
can't be sent. `{ good: "…" }` says that it fits, and nothing is fine too. It runs when every required field
is filled in, on the member's own device. It helps people who type something wrong. It can't stop someone
who has changed Sideband, so never rely on it for fairness.

### Reading pictures

With `reads`, a form also takes up to four pictures, pasted, dropped or chosen:

```js
pictures: "Paste your two screenshots from Krillion.",
reads: (pictures, data) => ({ fill: { prompts }, keep: score, says: "Found 6 of 7 rounds." }),
check: (dive, data, score) => …
```

Sideband reads the text on the member's own device, and the pictures go nowhere. The app never gets them. For
each one, in the order they came, it gets the pieces of text from the top as `{ text, x, y, wide, tall }`.
The numbers are shares of the picture, from its top left corner, so the size of the screen doesn't matter.

- A text says what is wrong with the pictures, and nothing is filled in.
- `fill` has values for the fields. In rows, `null` leaves a row as it is. What isn't there stays, and the
  member can correct everything.
- `says` is a line below the form.
- `check` gets `keep` as its third value, or `null` without pictures. So a total that doesn't fit is caught
  before it's shared.

It runs again each time a picture is added or removed. Expect mistakes in small letters on top of a drawing: O for
0, or NANE for NAME. Letters from Latin alphabets are read, æ, ø and å too.

## Looking back

After the daily dive. `back` asks for entries from earlier rounds:

```js
back: {
  week: { list: "dives", over: "week" },
  gems: { list: "dives", rows: "prompts", where: { points: 100 }, newest: 200 },
}
```

- `over: "week"` is Monday to Sunday around the round that shows. `over: 30` is that one and the 29 before.
  Without it, all of them.
- `where` finds entries, or rows, where each field has exactly that value.
- The view gets `back.week` and `back.gems`: entries as in `all`, each with its `round`, such as
  `{ day: "2026-12-29" }`. If it looks for rows, `row` is the number of the one it found, from 0.
- At most 400 rounds and 1,000 entries, the newest first.
- **What is still sealed for this member isn't there.** Nothing says that something is missing.

## Limits

Suggestions, not measured.

| | Most |
|---|---|
| Lists and values in an app | 20 |
| Fields in a list | 20 |
| `each` | 1,000 |
| Entries sent to a view from one list | The newest 500, and 4 MB for all lists together. Your own always come |
| Changes from one action | 50 |
| One entry | 16 KB |
| Everything an app keeps on a server | 50 MB, and 5 MB of it from one member |

Names are letters and digits, start with a small letter and can't be `where`, `me`, `manager`, `round`, `screen`,
`back`, `id`, `by`, `at`, `changed` or `row`.

## When the rules change

An update can add lists, fields that are optional or have `starts`, and forms. Entries that are there get
the new fields too. Everyone gets the new version at once, also in the middle of a round.

That is fair because **an update can't change what members trusted when they added something.** The server
refuses one that:

- shows more than before: a looser `see`, or `shows` that tells more
- changes when rounds start, or `lasts`
- takes away a list or a field, or gives a field another kind. Keep it, and stop using it
- makes an optional field required, or gives rows a new field

It can hide more, and it can change words, limits and who may add, change or remove.

## Whose data it is

A member can export and delete what is theirs, in every app, also from closed rounds. Points that are counted
from it change too. Deleting something from a round that is still sealed doesn't let them add again. **Whoever runs the server's computer can read its files,** also what is
sealed. Sideband says so in its [security notes](../../security.md#83-app-code).

## Tried on three apps

Three agents each built an app from this page alone: a film vote, guesses at football scores, and shopping,
shared costs and cleaning for a flat. All three worked in a throwaway simulator, played by four people with
one of them cheating. No real group has used them. The tests led to `entry`, `changes`, `manager` and `once`
in rows, and to clearer rules for removing and for when the post comes. What they couldn't do:

| Wanted | For now |
|---|---|
| Totals over more than 500 entries, such as who owes whom | Next, as sums that the server counts. Until then, one entry each a round keeps lists short |
| Something filled in after a round closes, once, such as a result | A list that goes on, where a manager adds it |
| A form with one line for each entry in another list | One form for each |
| A result that stays when someone deletes what they added | No. It follows the data |
| An app for only some members of a server | Whoever installs it chooses [who can use it](../07-sideband-apps.md#access) |

## Not in this version

Rounds that someone starts, ends or cancels, reminders, dice and dealing, secrets for chosen people, turns,
private data on your own devices, pictures that others can see, and
[the rest of what the server decides](../07-sideband-apps.md#what-the-server-decides). Nor
[what five Discord apps would need](../07-sideband-apps.md#what-five-discord-apps-would-need), such as seats, closing
times of their own and data for each channel.

## For whoever builds it

The code is in `crates/ss-server/src/apps`, and [the messages](../02-protocol.md#app-data) are in the protocol.
In the desktop, `live.ts` in `apps/desktop/src/features/apps` follows each server's apps and gives them their data.
`pretend.ts` makes the friends for **Try it first** from the same rules.

- **The server never runs the app.** The rules stand as plain data in the app's file, and the screen before
  installing is written from them. The server checks them and trusts nothing else.
- One function decides what a member may see. Views, live updates, history, search, notifications, exports,
  bots and errors all ask it.
- Two rounds that differ only in hidden data must send the same bytes to someone who may not see it. That
  includes sizes, order, ids, times and whether an update is sent at all. With `shows: "who"`, exactly that is
  sent and no more: not when.
- Ids are random. An add carries an id made by the device, so sending twice makes one entry.
- In a list that belongs to rounds, an add or a change names the round the member was looking at. If that
  isn't the open one, it is refused.
- A removed entry must not tell its owner that a sealed entry pointed at it.
- **Send only what has changed,** not the whole list each time. A device that was away gets everything once.
- **A timeout means you can look, not take part.** The server refuses every change.
- The server's clock decides, inside the same transaction. A server that slept opens and closes on the first
  read, before it answers.
- A missing time when the clocks go forward moves to the next minute that exists. A time that comes twice
  counts the first time.
- `each` and `once` are checked where it is saved, so two devices at once can't get past them.
- A deleted entry in a sealed round leaves a mark that this member has added.
