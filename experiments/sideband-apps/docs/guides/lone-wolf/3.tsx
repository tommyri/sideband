import { app, Box, Button, Column, Label, list, Members, number, Row, Scene, submitted, Text, type Member } from 'sideband'

// Four of every number from 1 to 10.
const CARDS = Array.from({ length: 40 }, (_, i) => ({ number: (i % 10) + 1 }))

const data = {
  players: list({}, { perMember: 1 }),
  deck: list({ number: number() }, { starts: CARDS, see: 'owner', change: 'anyone' }),
  table: list({ number: number() }, {
    from: 'deck',
    perMember: 1,
    see: { owner: true, everyone: submitted('table') },
    shows: 'who',
    change: 'nobody', remove: 'nobody',
  }),
}

/** The lowest card that nobody else played. */
function wolf(cards: { number: number; owner: Member | null }[]) {
  return cards
    .filter((card) => cards.filter((c) => c.number === card.number).length === 1)
    .sort((a, b) => a.number - b.number)[0]
}

app({
  name: 'Lone wolf',
  icon: '🐺',
  data,
  round: { every: 'manual', name: 'Hand {n}' },

  room: ({ players, deck, table, keep }) => {
    const hand = deck.mine, played = table.mine.length > 0
    const done = players.count > 0 && table.all.length === players.count
    const winner = done ? wolf(table.all) : undefined
    return (
      <Column>
        <Row>
          <Members of={players.who} />
          {!players.mine.length && <Button does={() => keep.add('players', {})}>Join</Button>}
          <Button
            off={players.count < 3 || hand.length > 0 || table.count > 0}
            does={() => { keep.shuffle('deck'); keep.deal('deck', players.who, 3) }}
          >
            Deal
          </Button>
          {done && <Button main does={() => keep.newRound()}>Next hand</Button>}
        </Row>
        {done && <Text as="big">{winner ? `${winner.owner?.name} is the lone wolf` : 'No lone wolf this time'}</Text>}
        <Scene title="Your hand" says={`You hold ${hand.map((c) => c.number).join(', ') || 'nothing'}.`} w={600} h={220}>
          {hand.map((card, i) => [
            <Box key={card.id} x={120 + i * 130} y={30} w={100} h={150} round={12} fill="#faf7f0" fade={played ? 0.4 : 1}
              says={`Play ${card.number}`} does={played ? undefined : () => keep.move('deck', 'table', card.id)} />,
            <Label key={`n${card.id}`} x={170 + i * 130} y={105} align="center" size={44} bold color="#122938">{card.number}</Label>,
          ])}
        </Scene>
        {!hand.length && <Text as="note">Three or more can play.</Text>}
        {table.all.map((card) => <Text key={card.id}>{card.owner?.name} played {card.number}</Text>)}
        {table.hidden.map((card) => <Text key={card.owner?.id} as="note">{card.owner?.name} has played</Text>)}
      </Column>
    )
  },
})
