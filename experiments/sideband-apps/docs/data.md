# Data

`data` is what Sideband keeps for your app. There are three kinds.

| | What it is | Example |
|---|---|---|
| [`list`](#list) | Many things, each belonging to a member | Votes, seats, cards, scores |
| [`value`](#value) | One thing for the whole group | Whose turn it is, a closing time |
| [`personal`](#personal) | One thing for each member, only on their computer | A chosen colour, a draft |

```tsx data
const data = {
  scores: list({ points: number({ min: 0 }), note: optional(text({ max: 80 })) }),
  turn: value(member(), { starts: null }),
  color: personal(choice('coral', 'mint'), { starts: 'coral' }),
}
```

The names are yours, except `me`, `members`, `keep`, `round` and `size`, which
Sideband uses.

## list

`list(shape, rules)` says what each thing looks like and [who may do
what](rules.md). In a view you get:

| | |
|---|---|
| `scores.all` | Everything this member may see, oldest first |
| `scores.mine` | The ones that belong to this member |
| `scores.count` | How many there are |
| `scores.who` | Members who have something here, in member order |
| `scores.hidden` | One for each hidden thing, with its `owner`, if the list [`shows: 'who'`](rules.md#what-others-can-tell) |

Each thing has your own fields and three more: `id`, `owner` (a member, or `null`)
and `at` (when it was added, in milliseconds).

`starts` puts things there from the beginning. Nobody owns them:

```tsx data
const data = {
  deck: list({ number: number() }, { starts: [{ number: 1 }, { number: 2 }, { number: 3 }], see: 'owner' }),
}
```

## value

`value(kind, { starts, … })`. In a view it's simply the value. It is `null` when
it's empty, or when this member may not see it.

Use `starts: null` when it can be empty, such as a turn nobody has yet.

## personal

Never leaves the computer, so it needs no rules. Change it with `keep.set`, like a
value. It's still there when the app is opened again. For something that only
matters while the view is open, use [`useState`](views.md#remembering-something-for-a-moment).

## Kinds of value

| Write | You get | Good to know |
|---|---|---|
| `text({ max })` | `string` | Up to 2,000 characters if you don't say. At most 20,000 |
| `number({ min, max })` | `number` | |
| `yesNo()` | `boolean` | |
| `choice('a', 'b')` | One of the words | TypeScript knows which |
| `moment()` | `number` | Milliseconds, as from `Date.now()`. Show it with `new Date(value)` |
| `member()` | `Member \| null` | `{ id, name }`, or `null` for nobody |
| `members()` | `Member[]` | At most 500 |
| `ink()` | `Point[]` | A line someone drew. At most 2,000 points |
| `many({ … }, { max })` | An array | Rows inside one thing. At most 100 if you don't say |
| `optional(kind)` | The value or `undefined` | |

The server checks every change against these. Something that doesn't fit is
refused, and so are fields you haven't described.

Members are kept as who they are, not as a name. If someone changes their name,
your app shows the new one. Someone who has left is shown as “Someone who left”,
and keeps the same `id`. What they had is still there.

## Changing things

Every view and command gets `keep`:

| | |
|---|---|
| `keep.add('scores', { points: 3 })` | Adds a thing. It belongs to whoever pressed |
| `keep.add('scores', { points: 3 }, { unowned: true })` | Adds a thing that belongs to nobody. Not where there's a limit [for each member](rules.md#how-many-and-until-when) |
| `keep.edit('scores', id, { points: 4 })` | Changes some of its fields |
| `keep.remove('scores', id)` | Removes it |
| `keep.give('scores', id, member)` | Gives it to someone else, or to nobody with `null` |
| `keep.move('hand', 'table', id)` | Moves it to another list with the same shape |
| `keep.set('turn', member)` | Changes a value |
| `keep.more('cups', 1)` | Adds to a number. Two people at once both count |
| `keep.shuffle('deck')` | Mixes a list, on the server. `{ again: true }` first takes everything back |
| `keep.deal('deck', members, 3)` | Gives each member three of what nobody owns. It can give someone what they put in themselves |
| `keep.newRound()` | [Starts the next round](rounds-and-time.md) |

Three things worth knowing:

- **All or nothing, in order.** Everything in one press is saved together. If the
  server refuses one change, none of them happen. Each change is checked against
  what the ones before it did: if you close something first, the next change to it
  is refused.
- **Only in a press.** Change things in `does`, in a command, or when a form is
  sent. Doing it while drawing stops the app with a message.
- **Afterwards, not at once.** `keep.add` doesn't change `scores.all` on the next
  line. The view runs again with the new data.

Shuffling also gives everything a new `id`, so nobody can follow a card they have
seen.

## What not to keep

Don't keep what you can work out. The winner follows from the discs, and the total
follows from the scores. Work it out each time you draw, and it can never be
wrong.
