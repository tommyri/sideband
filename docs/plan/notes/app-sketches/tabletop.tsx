// A design sketch. The "sideband" SDK does not exist yet. See ../app-platform-sketches.md
import { app, Button, Column, Field, list, member, number, optional, picture, Person, Picture, roll, Row, Scene, Text, text, value } from 'sideband'
// Roleplaying: a map with tokens to drag, dice nobody can fake, and notes only the game master sees.
app({
  name: 'Tabletop',
  data: {
    master: value(member(), { starts: { id: '', name: '' }, change: 'manager' }),
    map: value(optional(picture()), { starts: undefined, change: { only: 'master' } }),
    heroes: list({ x: number(), y: number(), hp: number() }, { add: 'anyone', perMember: 1, change: 'owner' }),
    notes: list({ secret: text({ max: 4000 }) }, { add: { only: 'master' }, change: 'owner', see: 'owner' }),
    rolls: list({ d20: number() }, { add: 'anyone', change: 'nobody' as never, limit: 200 }),
  },
  room: ({ map, heroes, rolls, notes, keep }) => (
    <Column>
      <Scene title="Map" says={`${heroes.count} heroes`} x={[0, 1200]} y={[0, 800]}>
        {map && <Picture src={map} w={1200} h={800} />}
        {heroes.all.map((h) => h.owner && <Person key={h.id} member={h.owner} name x={h.x} y={h.y} drag="free" drops={([x, y]) => keep.edit('heroes', h.id, { x, y })} />)}
      </Scene>
      <Row><Button main does={() => keep.add('rolls', { d20: roll(20) })}>Roll d20</Button><Text as="big">{rolls.all.at(-1)?.d20}</Text></Row>
      {notes.mine.map((n) => <Field key={n.id} label="Secret notes" for={text()} value={n.secret} does={(secret) => keep.edit('notes', n.id, { secret })} />)}
    </Column>
  ),
})
