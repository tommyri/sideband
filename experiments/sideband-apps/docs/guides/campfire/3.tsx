import { app, Box, Button, Circle, Float, list, Path, Person, Scene, Text, text } from 'sideband'
import { Fjord } from './fjord'

const data = {
  seats: list({ doing: text() }, { perMember: 1 }),
}

app({
  name: 'Campfire',
  icon: '🔥',
  data,

  line: ({ seats }) => (
    <Text as="note">{seats.count ? `${seats.count} by the fire` : 'The fire is lit'}</Text>
  ),

  room: ({ seats, keep }) => (
    <Scene title="Campfire" says={`${seats.count} by the fire.`} w={760} h={860} color="#122938">
      <Fjord />
      <Circle x={380} y={590} r={170} fill="#ffcf70" fade={0.12} />
      <Path d="M334 632 C318 578 350 556 370 494 C380 536 402 534 404 518 C444 556 446 602 426 632Z" fill="#ff766d" />
      <Path d="M356 632 C346 600 364 580 380 548 C392 574 416 598 402 632Z" fill="#ffcf70" />
      <Box x={320} y={628} w={120} h={14} round={7} fill="#6b432c" />

      {seats.all.map((seat, i) => seat.owner && (
        <Person key={seat.id} member={seat.owner}
          notes={[seat.doing]} x={170 + i * 210} y={664} />
      ))}
      {!seats.mine.length && <Float x={380} y={800}>
        <Button does={() => keep.add('seats',
          { doing: 'Just here' })}>Sit down</Button>
      </Float>}
    </Scene>
  ),
})
