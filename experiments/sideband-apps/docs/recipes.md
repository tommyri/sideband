# Recipes

Short answers to “how do I…”. Each is a whole app, or a piece you can put in one.

[Answer first, then see](#answer-first-then-see) · [One each day](#one-each-day) ·
[A secret for one person](#a-secret-for-one-person) · [A score that lasts](#a-score-that-lasts) ·
[Undo](#undo) · [Are you sure?](#are-you-sure) · [A countdown](#a-countdown) ·
[Only managers](#only-managers) · [Draw together](#draw-together) ·
[Pick someone at random](#pick-someone-at-random)

## Answer first, then see

```tsx app
import { app, Column, Form, list, number, submitted, Text } from 'sideband'

app({
  name: 'Bean jar',
  about: 'How many beans are in the jar?',
  icon: '🫘',
  data: {
    guesses: list({ beans: number({ min: 0 }) }, {
      perMember: 1,
      see: { owner: true, everyone: submitted('guesses') },
      shows: 'who',
      change: 'nobody', remove: 'nobody',
    }),
  },
  room: ({ guesses, keep }) => guesses.mine.length ? (
    <Column>
      {guesses.all.map((g) => <Text key={g.id}>{g.owner?.name}: {g.beans}</Text>)}
    </Column>
  ) : (
    <Form ask={{ beans: number({ min: 0 }) }} says={`${guesses.count} have guessed.`} send="Guess"
      does={(guess) => keep.add('guesses', guess)} />
  ),
})
```

## One each day

```tsx app
import { app, Column, Form, list, Text, text } from 'sideband'

app({
  name: 'Song of the day',
  icon: '🎵',
  data: { songs: list({ song: text({ max: 100 }) }, { perMember: 1 }) },
  round: { every: 'day', name: 'Day {n}' },
  room: ({ songs, round, keep }) => (
    <Column>
      {songs.all.map((s) => <Text key={s.id}>{s.owner?.name}: {s.song}</Text>)}
      {!songs.mine.length && !round.closed && (
        <Form ask={{ song: text({ max: 100 }) }} send="Share" does={(s) => keep.add('songs', s)} />
      )}
    </Column>
  ),
})
```

## A secret for one person

`listed` shows a thing to its owner and to whoever is named in it.

```tsx app
import { app, Column, Form, list, member, Text, text } from 'sideband'

const note = { to: member(), words: text({ max: 200 }) }

app({
  name: 'Kind words',
  icon: '💌',
  data: { notes: list(note, { see: { listed: 'to' } }) },
  room: ({ notes, me, keep }) => (
    <Column>
      {notes.all.filter((n) => n.to?.id === me.id).map((n) => <Text key={n.id}>{n.owner?.name}: {n.words}</Text>)}
      <Form ask={note} send="Send" does={(n) => keep.add('notes', n)} />
    </Column>
  ),
})
```

## A score that lasts

Keep each win, not the total. Then two people can win at once, and you can always
count again.

```tsx app
import { app, Button, Column, list, Members, Row, Text } from 'sideband'

app({
  name: 'Wins',
  icon: '🏆',
  data: { wins: list({}, { lasts: 'forever' }) },
  round: { every: 'manual', name: 'Game {n}' },
  room: ({ wins, members, keep }) => (
    <Column>
      {members.map((m) => (
        <Row key={m.id}>
          <Members of={[m]} />
          <Text>{m.name}</Text>
          <Text as="strong">{wins.all.filter((w) => w.owner?.id === m.id).length}</Text>
        </Row>
      ))}
      <Button does={() => { keep.add('wins', {}); keep.newRound() }}>I won</Button>
    </Column>
  ),
})
```

## Undo

Remove the last thing that was yours:

```tsx body
const last = strokes.mine.at(-1)
return last && <Button does={() => keep.remove('strokes', last.id)}>Undo</Button>
```

## Are you sure?

```tsx body
const [sure, setSure] = useState(false)
return sure ? (
  <Row>
    <Text>Clear everything you drew?</Text>
    <Button main does={() => { strokes.mine.forEach((s) => keep.remove('strokes', s.id)); setSure(false) }}>Clear</Button>
    <Button does={() => setSure(false)}>Keep it</Button>
  </Row>
) : <Button off={!strokes.mine.length} does={() => setSure(true)}>Clear mine</Button>
```

One press can make at most 200 changes.

## A countdown

```tsx body
const now = useNow('second').getTime()
const left = Math.max(0, Math.round(((closes ?? now) - now) / 1000))
return <Text as="big">{`${Math.floor(left / 60)}:${String(left % 60).padStart(2, '0')}`}</Text>
```

Start it with two minutes on the clock:

```tsx view
<Button does={() => keep.set('closes', Date.now() + 2 * 60_000)}>Two minutes</Button>
```

## Only managers

The rule decides. Views aren't told who manages the server, so say it in words:

```tsx data
const data = {
  topic: value(text({ max: 80 }), { starts: 'Anything', change: 'manager' }),
}
```

```tsx view
<Field label="Closing time (managers only)" for={moment()} value={closes} does={(t) => keep.set('closes', t)} />
```

Anyone else who tries is told that it isn't theirs to change.

## Draw together

```tsx app
import { app, ink, list, Path, Scene } from 'sideband'

app({
  name: 'Napkin',
  icon: '✏️',
  data: { strokes: list({ line: ink() }) },
  round: { every: 'day', name: 'Napkin {n}' },
  room: ({ strokes, round, keep }) => (
    <Scene title={round.name} says={`${strokes.count} strokes.`} w={800} h={500} color="#faf7f0" ink="#006857"
      draws={round.closed ? undefined : (line) => keep.add('strokes', { line })}>
      {strokes.all.map((s) => <Path key={s.id} d={s.line} line="#006857" thick={6} />)}
    </Scene>
  ),
})
```

## Pick someone at random

The server draws a number, and you turn it into a person when you draw:

```tsx app
import { app, Button, Column, members, number, roll, Text, value } from 'sideband'

app({
  name: 'Who does the dishes?',
  icon: '🍽️',
  data: {
    drawn: value(number(), { starts: null }),
    among: value(members(), { starts: null }),
  },
  room: ({ drawn, among, members: everyone, keep }) => (
    <Column>
      {drawn !== null && among && <Text as="big">{among[drawn - 1]?.name}</Text>}
      <Button does={() => { keep.set('among', everyone); keep.set('drawn', roll(everyone.length)) }}>Draw</Button>
    </Column>
  ),
})
```

It keeps who was in the draw, so the answer stays the same when someone new joins.
