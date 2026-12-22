// A design sketch. The "sideband" SDK does not exist yet. See ../app-platform-sketches.md
import { app, choice, Circle, Group, ink, Label, list, live, number, Path, Scene, useState } from 'sideband'
// Everyone draws on one wall, and sees the others' pens move.
const COLORS = ['#ff5d5d', '#ffd166', '#4ecdc4', '#f7f7ff'] as const
app({
  name: 'The wall',
  data: { strokes: list({ points: ink(), color: choice(...COLORS) }, { add: 'anyone', remove: 'owner', limit: 5000 }), pens: live({ x: number(), y: number() }) },
  room: ({ strokes, pens, keep }) => {
    const [color, setColor] = useState<(typeof COLORS)[number]>('#ffd166')
    return (
      <Scene title="The wall" says={`${strokes.count} strokes`} x={[0, 1600]} y={[0, 900]} color="#14141f"
        pointer={([x, y]) => keep.send('pens', { x, y })} draws={(points) => keep.add('strokes', { points, color })}>
        {strokes.all.map((s) => <Path key={s.id} d={s.points} line={s.color} thick={5} />)}
        {pens.others.map((p) => <Group key={p.member.id} x={p.x} y={p.y} moves="travel"><Circle r={6} fill="#fff" /><Label y={-14}>{p.member.name}</Label></Group>)}
        {COLORS.map((c, i) => <Circle key={c} x={40 + i * 50} y={860} r={c === color ? 20 : 14} fill={c} says={`Colour ${i + 1}`} does={() => setColor(c)} />)}
      </Scene>
    )
  },
})
