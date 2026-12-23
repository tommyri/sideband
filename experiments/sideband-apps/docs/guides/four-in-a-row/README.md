# Play four in a row

A board game for two, with everyone else watching. The server knows whose turn
it is.

**You'll learn** how to press things in a scene, take turns and play again.
**You need** [the kit](../../README.md#get-ready) and about 45 minutes.

## 1. Draw a board you can press

```bash
node experiments/sideband-apps/sideband.mjs new four-in-a-row
```

```bash
node experiments/sideband-apps/sideband.mjs dev four-in-a-row
```

```tsx guides/four-in-a-row/1
import { app, Box, Circle, list, number, Scene } from 'sideband'

const data = {
  discs: list({ column: number({ min: 0, max: 6 }) }, { change: 'nobody', remove: 'nobody', limit: 42 }),
}
```

A disc only remembers its column. How high it lands follows from the ones that
came before, so there's nothing to get wrong. Once it's dropped, nobody can
change it or take it back.

```tsx guides/four-in-a-row/1
  room: ({ discs, keep }) => (
    <Scene title="Four in a row" says={`${discs.count} discs on the board.`} w={760} h={760}>
      <Box x={20} y={80} w={720} h={620} round={24} fill="#24506b" />
      {Array.from({ length: 42 }, (_, i) => (
        <Circle key={`hole${i}`} x={80 + (i % 7) * 100} y={140 + Math.floor(i / 7) * 100} r={40} fill="#12242f" />
      ))}

      {discs.all.map((disc, i) => {
        const below = discs.all.slice(0, i).filter((d) => d.column === disc.column).length
        return <Circle key={disc.id} x={80 + disc.column * 100} y={640 - below * 100} r={40} fill="#ff766d" moves="enter" />
      })}

      {Array.from({ length: 7 }, (_, column) => (
        <Box key={column} x={30 + column * 100} y={80} w={100} h={620} fill="#ffffff00"
          says={`Column ${column + 1}`} does={() => keep.add('discs', { column })} />
      ))}
    </Scene>
  ),
```

The last part is seven see-through boxes on top of the board. Any shape can be
pressed if it has `does`. It then needs `says` too, so it also works with a
keyboard and a screen reader.

**Try it.** Drop some discs. Everyone can, as often as they like. That's next.

## 2. Take turns

Three values: who plays red, who plays yellow, and whose turn it is.

```tsx guides/four-in-a-row/2
const data = {
  red: value(member(), { starts: null, change: { only: 'red' } }),
  yellow: value(member(), { starts: null, change: { only: 'yellow' } }),
  turn: value(member(), { starts: null, change: { only: 'turn' } }),
  discs: list({ column: number({ min: 0, max: 6 }) }, { add: { only: 'turn' }, change: 'nobody', remove: 'nobody', limit: 42 }),
}
```

`{ only: 'turn' }` means the member in `turn`, or anyone while it's empty. Read
`discs` again with that in mind: only the one whose turn it is can add a disc. And
only they can hand the turn on.

The seats work the same way. While `red` is empty anyone can take it, and
afterwards it's theirs.

One press can do several things. They're saved together or not at all:

```tsx guides/four-in-a-row/2
    const playing = red !== null && yellow !== null
    const myTurn = playing && turn?.id === me.id
    const height = (column: number) => discs.all.filter((d) => d.column === column).length

    function drop(column: number) {
      keep.add('discs', { column })
      keep.set('turn', me.id === red?.id ? yellow : red)
    }
```

The columns can only be pressed when it's your turn and there's room:

```tsx guides/four-in-a-row/2
        {myTurn && Array.from({ length: 7 }, (_, column) => height(column) < 6 && (
          <Box key={column} x={30 + column * 100} y={80} w={100} h={620} fill="#ffffff00"
            says={`Column ${column + 1}`} does={() => drop(column)} />
        ))}
```

And two buttons to sit down. The second player also starts the game:

```tsx guides/four-in-a-row/2
        {!red && <Float x={250} y={730}><Button does={() => keep.set('red', me)}>Play red</Button></Float>}
        {red && !yellow && red.id !== me.id && (
          <Float x={510} y={730}>
            <Button does={() => { keep.set('yellow', me); keep.set('turn', red) }}>Play yellow</Button>
          </Float>
        )}
```

[The whole file](2.tsx) also shows the players and colours the discs.

**Try it.** Press **Side by side**. Let Mina play red and Owen yellow. Only one of
them can press the board at a time, and Jules can only watch.

> The server knows whose turn it is. It doesn't know that a column holds six, or
> what four in a row means. Your app does. Someone who changed their own Sideband
> could break those rules, and everyone would see it. Among friends that's fine.
> [More about what is checked where](../../safety.md#what-is-checked-where).

## 3. Find the winner

This is plain TypeScript. Nothing here is about Sideband:

```tsx guides/four-in-a-row/3
type Disc = { column: number; owner: Member | null }

/** The member with four in a row, if there is one. */
function winner(discs: Disc[]): Member | null {
  const board: (Member | null)[][] = Array.from({ length: 7 }, () => [])
  for (const disc of discs) board[disc.column]!.push(disc.owner)
  for (let x = 0; x < 7; x++) {
    for (let y = 0; y < 6; y++) {
      const first = board[x]?.[y]
      if (!first) continue
      for (const [dx, dy] of [[1, 0], [0, 1], [1, 1], [1, -1]] as const) {
        if ([1, 2, 3].every((n) => board[x + dx * n]?.[y + dy * n]?.id === first.id)) return first
      }
    }
  }
  return null
}
```

Don't keep the winner in `data`. It follows from the discs, so work it out each
time you draw. What isn't kept can't be wrong.

```tsx guides/four-in-a-row/3
    const won = winner(discs.all)
    const over = won !== null || discs.count === 42
    const myTurn = playing && !over && turn?.id === me.id
```

## 4. Play again

```tsx guides/four-in-a-row/4
  round: { every: 'manual', name: 'Game {n}' },
```

```tsx guides/four-in-a-row/4
        {over && <Float x={380} y={730}><Button main does={() => keep.newRound()}>Play again</Button></Float>}
```

A new round starts with an empty board and empty seats, because all the data
belongs to the round. The old games stay.

Tell people in the sidebar whose turn it is, and you're done:

```tsx guides/four-in-a-row/4
  line: ({ red, yellow, turn, discs }) => {
    const won = winner(discs.all)
    return <Text as="note">{won ? `${won.name} won` : red && yellow ? `${turn?.name} to play` : 'Two can play'}</Text>
  },
```

[Here is the finished file.](4.tsx)

## What next

- Post the winner in chat with [`postCard`](../../commands-and-posts.md#cards).
- Build [Lone wolf](../lone-wolf/README.md), a card game with secret hands.
