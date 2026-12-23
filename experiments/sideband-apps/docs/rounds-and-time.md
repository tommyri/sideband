# Rounds and time

## Rounds

A round is a fresh start: a new day, a new game, a new dinner.

```tsx part
round: { every: 'day', name: 'Day {n}' },
```

| | |
|---|---|
| `every: 'day'` | Starts over at midnight, in the server's time zone |
| `every: 'manual'` | Starts over when the app says so, with `keep.newRound()` |
| `name` | `{n}` becomes the number |
| `number` | The first number. 1 if you don't say |
| `on` | For days: the date that had `number`, such as `'2026-12-22'`. The day the app was installed if you don't say |

With `number` and `on` you can follow something that already counts, such as a
daily puzzle.

When a round is over, nothing in it can change, and `roundEnds()` comes true.
Members can go back to the last 60 rounds with the arrows at the top.

Two things go on after a round is over. Times still come: something hidden until
`at('opens')` opens then, and a post that waits for it is written. If a round is
cancelled, empty the time first, with `keep.set('opens', null)`. And data that
lasts forever isn't part of any round. It's the same, and can still change, when
someone looks at an old one.

`keep.newRound()` has to be the last thing in a press. What comes after it still
belongs to the old round, so the whole press is refused.

Every view gets `round`:

| | |
|---|---|
| `round.number`, `round.name` | The round being shown |
| `round.closed` | It's over. Hide the buttons |
| `round.today` | The number of the round that's open now |

Any member can press a button that starts a new round. If only some should, show
the button to them. The server doesn't check this one yet.

### What lasts

With a round, all data starts empty each time, or with what's in `starts`. Keep
something between rounds with `lasts: 'forever'`:

```tsx data
const data = {
  wins: list({ game: number() }, { lasts: 'forever' }),
  board: list({ square: number() }),
}
```

Without a `round`, everything lasts.

## Things that happen by themselves

`on` is a list of things the server does, also when everyone is offline:

```tsx part
on: [
  { when: allSubmitted('seats'), post: 'Everyone’s here!' },
  { when: every('20:00'), post: 'Time to play', card: true, unlessEmpty: 'dishes' },
],
```

| | |
|---|---|
| `when` | [Any of these](rules.md#when), or `every('20:00')`: each day, in the server's time zone |
| `post` | Writes this in the channel. Needs `posts: true` |
| `card: true` | Shows the app's [card](commands-and-posts.md#cards) in the channel |
| `set: { closes: null }` | Changes values. `set: { pick: roll(6) }` lets the server draw a number |
| `newRound: true` | Starts the next round, for `every: 'manual'` |
| `unlessEmpty: 'dishes'` | Does nothing if that list is empty |

**Each happens once in a round.** `every` happens once a day. If your app has no
round, the others happen once and then never again. Something that repeats needs a
round.

If you install an app at nine in the evening, `every('20:00')` waits until
tomorrow.

A dinner that closes by itself each evening at six:

```tsx app
import { allSubmitted, any, app, Column, every, list, Members, Text, text } from 'sideband'

app({
  name: 'Dinner tonight',
  data: { ideas: list({ dish: text({ max: 60 }) }, { perMember: 1 }) },
  round: { every: 'manual', name: 'Dinner {n}' },
  posts: true,
  on: [{ when: every('18:00'), card: true, unlessEmpty: 'ideas', newRound: true }],
  card: ({ ideas }) => (
    <Column>
      {ideas.all.map((i) => <Text key={i.id}>{i.dish}</Text>)}
      <Members of={ideas.who} />
    </Column>
  ),
})
```

## Showing the time

Use a value for a time people choose, and `useNow` to follow the clock:

```tsx body
const now = useNow('minute').getTime()
const left = closes === null ? null : Math.max(0, Math.ceil((closes - now) / 60_000))
return <Text as="note">{left === null ? 'No time yet' : `${left} minutes left`}</Text>
```

`useNow('second')` draws again every second. Use it only when you show seconds.

The server decides when something opens or closes, not this clock.
