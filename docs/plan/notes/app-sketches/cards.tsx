// A design sketch. The "sideband" SDK does not exist yet. See ../app-platform-sketches.md
import { app, Button, Column, list, member, Person, Scene, text, value } from 'sideband'
import { after, deal, deck, Face, held, left, type Card } from './card-kit'
// Crazy Eights again, with no card, seat or turn features in Sideband itself.
const none = { id: '', name: '' }
app({
  name: 'Crazy Eights',
  data: {
    players: list({}, { add: 'anyone', perMember: 1, limit: 6, remove: 'owner', lasts: 'round' }),
    cards: list({ suit: text(), rank: text() }, { starts: deck, see: 'owner', shows: 'who', change: { only: 'turn' }, lasts: 'round' }),
    pile: list({ suit: text(), rank: text() }, { from: 'cards', add: { only: 'turn' }, lasts: 'round' }),
    turn: value(member(), { starts: none, change: { only: 'turn' }, lasts: 'round' }),
  },
  check: (before, { key, to }) => { const top = before.pile.all.at(-1); return key !== 'pile' || !top || to.rank === '8' || to.suit === top.suit || to.rank === top.rank || 'That card doesn’t fit.' },
  room: ({ players, cards, pile, turn, me, keep }) => {
    const all = players.all.flatMap((p) => p.owner ?? []), top = pile.all.at(-1)
    const play = (c: Card & { id: string }) => { keep.move('cards', 'pile', c.id); keep.set('turn', after(all, me)) }
    return (
      <Column>
        <Scene title="Table" says={`${turn.name || 'Nobody'} to play, ${left(cards)} left in the deck`} x={[0, 1000]} y={[0, 600]} color="#1b4332">
          {all.map((p, i) => { const a = (i / all.length) * 6.28; return <Person key={p.id} member={p} name x={500 + Math.cos(a) * 400} y={230 + Math.sin(a) * 180} says={`${p.name}, ${held(cards, p)} cards`} /> })}
          {top && <Face card={top} x={465} y={180} />}
          {cards.mine.map((c, i) => <Face key={c.id} card={c} x={500 + (i - cards.mine.length / 2) * 60} y={470} turn={(i - cards.mine.length / 2) * 2} does={() => play(c)} />)}
        </Scene>
        {players.mine.length === 0 && <Button main does={() => keep.add('players', {})}>Sit down</Button>}
        {!turn.id && all.length > 1 && <Button main does={() => { deal(keep, 'cards', all, 7); keep.set('turn', all[0]!) }}>Deal</Button>}
        {turn.id === me.id && <Button does={() => { keep.deal('cards', [me], 1); keep.set('turn', after(all, me)) }}>Draw</Button>}
      </Column>
    )
  },
})
