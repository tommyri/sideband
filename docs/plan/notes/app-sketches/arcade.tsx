// A design sketch. The "sideband" SDK does not exist yet. See ../app-platform-sketches.md
import { app, Box, Button, Circle, Column, Label, list, number, play, Scene, Table, useFrame, useState } from 'sideband'
// A real-time game on your own device, with a scoreboard for everyone.
app({
  name: 'Flappy fish',
  data: { scores: list({ score: number({ min: 0 }) }, { add: 'anyone', limit: 1000 }) },
  room: ({ scores, keep }) => {
    const [fish, move] = useState({ y: 300, speed: 0, far: 0, alive: false })
    const gap = (n: number) => 150 + ((n * 7919) % 300)
    useFrame((dt) => move((f) => {
      const next = { ...f, speed: f.speed + 1200 * dt, y: f.y + f.speed * dt, far: f.far + 220 * dt }
      const n = Math.floor(next.far / 300), near = next.far % 300 > 240
      const hit = next.y > 600 || next.y < 0 || (near && Math.abs(next.y - gap(n)) > 80)
      if (hit) { play('bonk.wav'); keep.add('scores', { score: n }) }
      return { ...next, alive: !hit }
    }), fish.alive)
    const flap = () => { play('blub.wav'); move((f) => (f.alive ? { ...f, speed: -420 } : { y: 300, speed: -420, far: 0, alive: true })) }
    const first = Math.floor(fish.far / 300)
    const best = [...scores.all].sort((a, b) => b.score - a.score).slice(0, 5)
    return (
      <Column>
        <Scene title="Flappy fish" says={fish.alive ? 'Swimming' : 'Press space to start'} x={[0, 800]} y={[0, 600]} color="#0b3954" keys={(k, down) => { if (k === 'Space' && down) flap() }}>
          {[0, 1, 2, 3].map((i) => { const n = first + i, x = 140 + i * 300 - (fish.far % 300) + 60; return [<Box key={`t${n}`} x={x} w={60} h={gap(n) - 90} fill="#2a9d8f" />, <Box key={`b${n}`} x={x} y={gap(n) + 90} w={60} h={600} fill="#2a9d8f" />] })}
          <Circle x={140} y={fish.y} r={18} fill="#ffb703" />
          <Label x={400} y={50} bold>{first}</Label>
        </Scene>
        <Button main does={flap}>Flap</Button>
        <Table heads={['Best', '']} rows={best.map((s) => [s.owner?.name, s.score])} />
      </Column>
    )
  },
})
