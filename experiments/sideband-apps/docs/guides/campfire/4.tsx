import { app, Box, Button, Circle, Float, list, Path, Person, Row, Scene, Text, text } from 'sideband'
import { Fjord } from './fjord'

const data = {
  seats: list({ doing: text({ max: 40 }) }, { perMember: 1 }),
}

const PLANS = ['Just here', 'Up for a game', 'Making tea']

app({
  name: 'Campfire',
  icon: '🔥',
  data,

  line: ({ seats }) => (
    <Text as="note">{seats.count ? `${seats.count} by the fire` : 'The fire is lit'}</Text>
  ),

  room: ({ seats, keep }) => {
    const mine = seats.mine[0]
    const space = 760 / (seats.count + 1)
    return (
      <Scene title="Campfire" says={`${seats.count} by the fire.`} w={760} h={860} color="#122938">
        <Fjord />
        <Circle x={380} y={590} r={170} fill="#ffcf70" fade={0.12} />
        <Path d="M334 632 C318 578 350 556 370 494 C380 536 402 534 404 518 C444 556 446 602 426 632Z" fill="#ff766d" />
        <Path d="M356 632 C346 600 364 580 380 548 C392 574 416 598 402 632Z" fill="#ffcf70" />
        <Box x={320} y={628} w={120} h={14} round={7} fill="#6b432c" />

        {seats.all.map((seat, i) => seat.owner && (
          <Person key={seat.id} member={seat.owner} notes={[seat.doing]}
            x={space * (i + 1)} y={664} moves="travel" />
        ))}

        <Float x={380} y={800}>
          <Row>
            {PLANS.map((doing) => (
              <Button key={doing} main={mine?.doing === doing}
                does={() => mine ? keep.edit('seats', mine.id, { doing }) : keep.add('seats', { doing })}>
                {doing}
              </Button>
            ))}
            {mine && <Button does={() => keep.remove('seats', mine.id)}>Leave</Button>}
          </Row>
        </Float>
      </Scene>
    )
  },
})
