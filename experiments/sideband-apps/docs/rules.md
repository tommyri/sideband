# Rules

Rules say who may see and change your data. You write them once, next to the data.
The server checks them for everyone, including administrators.

```tsx data
const data = {
  answers: list({ words: text({ max: 200 }) }, {
    perMember: 1,
    see: { owner: true, everyone: submitted('answers') },
    shows: 'who',
    change: 'nobody', remove: 'nobody',
  }),
}
```

Read it aloud: *one answer each. You see your own, and everyone's once you've
answered. Others can tell who has answered. Nobody can change or take back an
answer.*

> **A rule beats hiding.** If you leave something out of your drawing, it was still
> sent to everyone's computer. If `see` says no, it never leaves the server.

## Who may do what

| Rule | For | If you don't say |
|---|---|---|
| `add` | Lists | `'anyone'` |
| `change` | Lists: edit, give and move away | `'owner'` |
| `change` | Lists: [shuffle and deal](#shuffling-and-dealing) | `'manager'` |
| `change` | Values | `'anyone'` |
| `remove` | Lists | `'owner'` |

And who that can be:

| | |
|---|---|
| `'anyone'` | Every member |
| `'owner'` | Whoever the thing belongs to |
| `'manager'` | Someone with the **Manage server** permission |
| `'nobody'` | No one, ever |
| `{ only: 'turn' }` | The member in the value `turn`, or anyone while it's empty |

`{ only: … }` is how you take turns, and also how you take a seat. Remember the
last part: while `turn` is empty, everyone can add to `moves`, also someone who
goes around your buttons.

```tsx data
const data = {
  turn: value(member(), { starts: null, change: { only: 'turn' } }),
  moves: list({ square: number() }, { add: { only: 'turn' }, change: 'nobody', remove: 'nobody' }),
}
```

## Who may see it

| `see` | Who |
|---|---|
| nothing, or `'everyone'` | Everyone |
| `'owner'` | Only whoever it belongs to. Cards in a hand |
| `{ owner: true, everyone: <when> }` | The owner now, and everyone [when it's time](#when) |
| `{ listed: 'to' }` | The owner, and the member or members in the field `to` |
| `'nobody'` | No one. Useful for a pile to deal from |

Works for lists. A `value` has no owner, so there you can use `'nobody'` or
`{ owner: true, everyone: <when> }`. While it's hidden, everyone gets `null`.

### When

| | |
|---|---|
| `submitted('answers')` | This member has added something to `answers`. Someone who never does, never sees them |
| `allSubmitted('answers')` | Every member of the server has |
| `at('closes')` | The time in the value `closes` has passed |
| `roundEnds()` | [The round](rounds-and-time.md) is over |
| `any(a, b)` | One of these |

Combine them for the usual wish, *when you've answered, or when the day is over*:

```tsx data
const data = {
  answers: list({ words: text() }, {
    perMember: 1,
    see: { owner: true, everyone: any(submitted('answers'), roundEnds()) },
    closes: roundEnds(),
  }),
}
```

That needs a `round` in the app too.

### Close the back door

If answers open when you've answered, someone could answer, look at the others,
and then change theirs. Stop that in one of two ways:

- Nobody can change an answer: `change: 'nobody', remove: 'nobody'`.
- Answers stay hidden until nobody can change them: use the same time in `see`
  and in `closes`.

Krillion's example app lets people fix a typing mistake after the others are
open. That's a choice, not an accident.

### What others can tell

By default an app doesn't know that hidden things exist. `count`, `who` and
`hidden` leave them out. If you want people to know:

| `shows` | They learn |
|---|---|
| nothing | Nothing at all |
| `'count'` | How many there are |
| `'who'` | How many, and whose. Never in which order they came |

## How many, and until when

| Rule | |
|---|---|
| `perMember: 1` | How many each member can have |
| `once: 'word'` | One per member for each value of the field `word` |
| `limit: 42` | How many there can be in all. 2,000 if you don't say, and at most 5,000 |
| `closes: <when>` | No more changes after this |
| `from: 'deck'` | Things only get here by being [moved](data.md#changing-things) from `deck`. Nobody can invent one |
| `lasts: 'forever'` | [Keep it between rounds](rounds-and-time.md#what-lasts) |

`perMember` and `once` hold however someone gets a thing: by adding it, or with
`keep.give`, `keep.move` or `keep.deal`. If one person would get too many, nobody is
dealt anything. Everything in such a list belongs to someone, so `{ unowned: true }` and
giving something to nobody are refused.

`closes` works on a `value` too, and the time can be the value itself. Then it can
be moved until it has passed, and never after:

```tsx data
const data = {
  opens: value(moment(), { starts: null, closes: at('opens') }),
}
```

## Shuffling and dealing

Both follow the rule `change`, but only a **manager** can do them if you don't
say. Write `change: 'anyone'` to let the players deal.

`change` also decides who can edit a card. With `'anyone'` or `'owner'`, someone
who changed their own Sideband could rewrite a card in their own hand, though
never see anyone else's. We want to split this rule before apps are released.

## When a rule says no

The change isn't saved, the view goes back to how it was, and Sideband tells the
member why: “You've already added yours.” [All the messages](problems.md#when-the-server-says-no).

Still, don't show buttons that can't work. A rule keeps things right. A disabled
button is kinder.
