import { app, Box, Button, Circle, Float, Label, list, member, number, Person, Scene, value } from 'sideband'

const data = {
  red: value(member(), { starts: null, change: { only: 'red' } }),
  yellow: value(member(), { starts: null, change: { only: 'yellow' } }),
  turn: value(member(), { starts: null, change: { only: 'turn' } }),
  discs: list({ column: number({ min: 0, max: 6 }) }, { add: { only: 'turn' }, change: 'nobody', remove: 'nobody', limit: 42 }),
}

app({
  name: 'Four in a row',
  icon: '🔴',
  data,

  room: ({ discs, red, yellow, turn, me, keep }) => {
    const playing = red !== null && yellow !== null
    const myTurn = playing && turn?.id === me.id
    const height = (column: number) => discs.all.filter((d) => d.column === column).length

    function drop(column: number) {
      keep.add('discs', { column })
      keep.set('turn', me.id === red?.id ? yellow : red)
    }
    return (
      <Scene title="Four in a row" says={playing ? `${turn?.name} to play.` : 'Waiting for two players.'} w={760} h={760}>
        <Box x={20} y={80} w={720} h={620} round={24} fill="#24506b" />
        {Array.from({ length: 42 }, (_, i) => (
          <Circle key={`hole${i}`} x={80 + (i % 7) * 100} y={140 + Math.floor(i / 7) * 100} r={40} fill="#12242f" />
        ))}

        {discs.all.map((disc, i) => {
          const below = discs.all.slice(0, i).filter((d) => d.column === disc.column).length
          return (
            <Circle key={disc.id} x={80 + disc.column * 100} y={640 - below * 100} r={40}
              fill={disc.owner?.id === red?.id ? '#ff766d' : '#ffcf70'} moves="enter" />
          )
        })}

        {myTurn && Array.from({ length: 7 }, (_, column) => height(column) < 6 && (
          <Box key={column} x={30 + column * 100} y={80} w={100} h={620} fill="#ffffff00"
            says={`Column ${column + 1}`} does={() => drop(column)} />
        ))}

        {red && <Person member={red} x={60} y={36} size={44} faded={turn?.id !== red.id} />}
        {yellow && <Person member={yellow} x={700} y={36} size={44} faded={turn?.id !== yellow.id} />}
        <Label x={380} y={40} align="center" size={26} bold>
          {!playing ? 'Two can play' : myTurn ? 'Your turn' : `Waiting for ${turn?.name}`}
        </Label>

        {!red && <Float x={250} y={730}><Button does={() => keep.set('red', me)}>Play red</Button></Float>}
        {red && !yellow && red.id !== me.id && (
          <Float x={510} y={730}>
            <Button does={() => { keep.set('yellow', me); keep.set('turn', red) }}>Play yellow</Button>
          </Float>
        )}
      </Scene>
    )
  },
})
