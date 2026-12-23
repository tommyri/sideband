import { app, Box, Circle, Path, Scene } from 'sideband'

app({
  name: 'Campfire',
  icon: '🔥',

  room: () => (
    <Scene title="Campfire" says="A fire by the water." w={760} h={860} color="#122938">
      <Path d="M-1000 700 Q380 460 1760 700 V1400 H-1000Z" fill="#0a1a23" />
      <Circle x={380} y={590} r={170} fill="#ffcf70" fade={0.12} />
      <Path d="M334 632 C318 578 350 556 370 494 C380 536 402 534 404 518 C444 556 446 602 426 632Z" fill="#ff766d" />
      <Path d="M356 632 C346 600 364 580 380 548 C392 574 416 598 402 632Z" fill="#ffcf70" />
      <Box x={320} y={628} w={120} h={14} round={7} fill="#6b432c" />
    </Scene>
  ),
})
