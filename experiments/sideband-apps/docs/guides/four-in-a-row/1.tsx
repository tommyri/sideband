import { app, Box, Circle, list, number, Scene } from 'sideband'

const data = {
  discs: list({ column: number({ min: 0, max: 6 }) }, { change: 'nobody', remove: 'nobody', limit: 42 }),
}

app({
  name: 'Four in a row',
  icon: '🔴',
  data,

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
})
