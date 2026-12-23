# Views

An app can show up in three places. You need at least one of them, or a
[command](commands-and-posts.md).

| View | Where | Keep it |
|---|---|---|
| `line` | Under the app's name in the sidebar | One short line |
| `card` | Inside a message in a channel | A summary people can read in passing |
| `room` | The whole middle of the window | As big as you like |

```tsx part
line: ({ seats }) => <Text as="note">{seats.count} here</Text>,

room: ({ seats, me, keep }) => (
  <Column>
    <Text as="title">Hi {me.name}</Text>
    <Members of={seats.who} />
  </Column>
),
```

An app that only has a command still gets a page. It lists its commands.

## What a view gets

| | |
|---|---|
| Your data | Under the names you gave it. Only [what this member may see](rules.md#who-may-see-it) |
| `me` | The member who's looking: `{ id, name }` |
| `members` | Everyone on the server |
| `keep` | [Changes](data.md#changing-things), for when something is pressed |
| `round` | [The round](rounds-and-time.md) being shown |
| `size` | The space there is: `{ w, h }` in pixels |

Compare members by `id`, never by name: `turn?.id === me.id`.

`size` matters. A room can be 320 pixels wide or 1,600:

```tsx body
const narrow = size.w < 500
return narrow ? <Column>{seats.all.map((s) => <Text key={s.id}>{s.doing}</Text>)}</Column> : <Members of={seats.who} />
```

## Your own parts

Any function that returns a picture can be used as a part. Split things up the way
you like, also into other files in the same folder:

```tsx app
import { app, list, number, Row, Members, Column, Text, type Member } from 'sideband'

const Score = ({ of, points }: { of: Member; points: number }) => (
  <Row>
    <Members of={[of]} />
    <Text as="strong">{points}</Text>
  </Row>
)

app({
  name: 'Scores',
  data: { scores: list({ points: number() }) },
  room: ({ scores }) => (
    <Column>
      {scores.all.map((s) => s.owner && <Score key={s.id} of={s.owner} points={s.points} />)}
    </Column>
  ),
})
```

Give everything you repeat a `key` that stays the same, such as its `id`. Then
Sideband knows that it's the same thing, and can move it instead of making a new
one.

## Remembering something for a moment

`useState` remembers something while the view is open, for this member only: an
open window, a chosen tab, a draft.

```tsx body
const [asking, setAsking] = useState(false)
return asking
  ? <Text>Are you sure?</Text>
  : <Button does={() => setAsking(true)}>Leave</Button>
```

If others should see it, it belongs in [`data`](data.md). If it should still be
there tomorrow, use [`personal`](data.md#personal).

| | |
|---|---|
| `useState(starts)` | Remembers something in this view |
| `useNow('second' \| 'minute')` | The time, and draws again when it changes |
| `useFrame(step, running)` | [Runs before every picture](scenes.md#frame-by-frame) |

They follow React's rule: always use them, in the same order, never inside an
`if`.

## Names for the app itself

| | |
|---|---|
| `name` | Required. At most 40 characters |
| `about` | One sentence. It's shown when someone tries or installs it |
| `icon` | One emoji |
