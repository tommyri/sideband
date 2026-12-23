# Deal cards for Lone wolf

A small card game. Everyone gets three cards and secretly plays one. The lowest
number that **nobody else** played wins.

**You'll learn** to shuffle, deal and move things between lists, and to reveal
everyone's answer at the same time.
**You need** [the kit](../../README.md#get-ready) and about 45 minutes. Do
[Friday dinner](../friday-dinner/README.md) first, for how secrets work.

## 1. Shuffle and deal

```bash
node experiments/sideband-apps/sideband.mjs new lone-wolf
```

```bash
node experiments/sideband-apps/sideband.mjs dev lone-wolf
```

Sideband has no playing cards. A card is just a thing in a list:

```tsx guides/lone-wolf/1
// Four of every number from 1 to 10.
const CARDS = Array.from({ length: 40 }, (_, i) => ({ number: (i % 10) + 1 }))

const data = {
  players: list({}, { perMember: 1 }),
  deck: list({ number: number() }, { starts: CARDS, see: 'owner', change: 'anyone' }),
}
```

- `starts` puts the forty cards there from the beginning. Nobody owns them.
- `see: 'owner'` means you see only the cards that are yours. While a card has no
  owner, nobody sees it, and you can't even see how many there are.
- `change: 'anyone'` lets any player deal. Without it, only someone who manages
  the server can.
- `players` has nothing in it. That someone has added one is all we need.

One press shuffles and gives everyone three:

```tsx guides/lone-wolf/1
          <Button
            off={players.count < 3 || hand.length > 0}
            does={() => { keep.shuffle('deck'); keep.deal('deck', players.who, 3) }}
          >
            Deal
          </Button>
```

The server shuffles and deals. The one who pressed doesn't learn anything about
anyone's cards either.

Now draw your hand. [The whole file](1.tsx) has the rest:

```tsx guides/lone-wolf/1
          {hand.map((card, i) => [
            <Box key={card.id} x={120 + i * 130} y={30} w={100} h={150} round={12} fill="#faf7f0" />,
            <Label key={`n${card.id}`} x={170 + i * 130} y={105} align="center" size={44} bold color="#122938">{card.number}</Label>,
          ])}
```

**Try it.** Join as Mina, Owen and Jules, and deal. **Side by side** shows three
different hands, and an empty one for you.

## 2. Play a card in secret

A card you play moves to the table:

```tsx guides/lone-wolf/2
  table: list({ number: number() }, {
    from: 'deck',
    perMember: 1,
    see: { owner: true, everyone: submitted('table') },
    shows: 'who',
    change: 'nobody', remove: 'nobody',
  }),
```

- `from: 'deck'` means that cards only get here by being moved from the deck.
  Nobody can invent one.
- `submitted('table')` means *once you have played yourself*. Play first, then
  look.
- `change` and `remove` are `'nobody'`. Without that, you could play, look at the
  others and take your card back. **Whenever something opens after you've
  answered, close this door too.**

Make the cards something you can press:

```tsx guides/lone-wolf/2
              says={`Play ${card.number}`} does={played ? undefined : () => keep.move('deck', 'table', card.id)} />,
```

Then show what's open, and who has played but is still hidden from you:

```tsx guides/lone-wolf/2
        {table.all.map((card) => <Text key={card.id}>{card.owner?.name} played {card.number}</Text>)}
        {table.hidden.map((card) => <Text key={card.owner?.id} as="note">{card.owner?.name} has played</Text>)}
```

**Try it.** Play as Mina. Owen now sees that Mina has played, but not what. Play
as Owen, and Owen sees both.

## 3. Find the wolf

```tsx guides/lone-wolf/3
/** The lowest card that nobody else played. */
function wolf(cards: { number: number; owner: Member | null }[]) {
  return cards
    .filter((card) => cards.filter((c) => c.number === card.number).length === 1)
    .sort((a, b) => a.number - b.number)[0]
}
```

```tsx guides/lone-wolf/3
    const done = players.count > 0 && table.all.length === players.count
    const winner = done ? wolf(table.all) : undefined
```

Add a round, and a button for the next hand. A new round brings a full deck:

```tsx guides/lone-wolf/3
  round: { every: 'manual', name: 'Hand {n}' },
```

```tsx guides/lone-wolf/3
          {done && <Button main does={() => keep.newRound()}>Next hand</Button>}
```

```tsx guides/lone-wolf/3
        {done && <Text as="big">{winner ? `${winner.owner?.name} is the lone wolf` : 'No lone wolf this time'}</Text>}
```

[Here is the finished file.](3.tsx)

> **What this game can't stop yet.** The right to deal and the right to change a
> card are the same rule. Someone who changed their own Sideband could rewrite a
> card in their own hand before playing it. They could never see yours. We want to
> split that rule before apps are released.

## What next

- Keep a score that lasts between hands: a `list` with
  [`lasts: 'forever'`](../../rounds-and-time.md#what-lasts).
- Move the cards nicely with [`moves` and `drops`](../../scenes.md#movement).
