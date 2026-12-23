import { app, Box, Button, Circle, Column, Float, Label, list, Path, Person, Row, Scene, Text, text } from 'sideband'

// Everyone who sits down by the fire, and what they're up to.
const data = {
  seats: list({ doing: text({ max: 40 }) }, { perMember: 1 }),
}

const PLANS = ['Just here', 'Up for a game', 'Need a break']

app({
  name: 'Campfire',
  about: 'See who is around.',
  icon: '🔥',
  data,

  // Under the app's name in the sidebar.
  line: ({ seats }) => <Text as="note">{seats.count ? `${seats.count} by the fire` : 'The fire is lit'}</Text>,

  // The whole middle of the window.
  room: ({ seats, me, keep }) => {
    const mine = seats.mine[0]
    return (
      <Scene title="Campfire" says={`${seats.count} people are sitting by the fire.`} w={800} h={600} color="#151b2e">
        {/* A few stars, ground and a fire. All of it is yours to change. */}
        {Array.from({ length: 40 }, (_, i) => <Circle key={`star${i}`} x={(i * 211) % 800} y={(i * 97) % 230} r={1 + (i % 3) / 2} fill="#fff" fade={0.5} />)}
        <Path d="M0 340 Q400 280 800 340 L3000 640 V3000 H-2200 V640Z" fill="#22301f" />
        <Circle x={400} y={350} r={110} fill="#ffb45e" fade={0.15} />
        <Path d="M370 372 Q360 330 395 290 Q400 320 420 312 Q442 340 430 372Z" fill="#ff8a3d" />
        <Path d="M385 372 Q382 348 402 326 Q418 350 414 372Z" fill="#ffd36b" />
        <Box x={350} y={368} w={100} h={12} round={6} fill="#5b3b26" />

        {seats.all.map((seat, i) => {
          const angle = Math.PI * (1 - (i + 1) / (seats.count + 1))
          return seat.owner && (
            <Person key={seat.owner.id} member={seat.owner} x={400 + 300 * Math.cos(angle)} y={400 - 210 * Math.sin(angle)} notes={[seat.doing]} moves="travel" takes={0.6} />
          )
        })}

        <Label x={400} y={40} align="center" size={22} bold color="#fff">{mine ? `Good to see you, ${me.name}` : 'Come and sit down'}</Label>
        <Float x={400} y={535}>
          <Column>
            <Row>
              {PLANS.map((doing) => (
                <Button key={doing} main={mine?.doing === doing} does={() => (mine ? keep.edit('seats', mine.id, { doing }) : keep.add('seats', { doing }))}>{doing}</Button>
              ))}
              {mine && <Button does={() => keep.remove('seats', mine.id)}>Leave</Button>}
            </Row>
          </Column>
        </Float>
      </Scene>
    )
  },
})
