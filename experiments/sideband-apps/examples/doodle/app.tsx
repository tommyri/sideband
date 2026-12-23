import { app, Box, Button, Circle, choice, ink, list, Members, number, Path, postCard, Row, Scene, Tabs, Text, useState, type Color, type List, type Point } from 'sideband'

// One sheet of paper that everyone draws on. A fresh one each morning.
const COLORS = ['#f2f5f6', '#ff766d', '#ffcf70', '#86dac3', '#8fb8ff', '#d3a4ff'] as const

const data = {
  strokes: list({ line: ink(), color: choice(...COLORS), thick: number({ min: 1, max: 30 }) }, { limit: 1500 }),
}
type Stroke = { line: Point[]; color: Color; thick: number }

const Paper = ({ strokes }: { strokes: List<Stroke> }) =>
  strokes.all.map((s) => <Path key={s.id} d={s.line} line={s.color} thick={s.thick} says={s.owner?.name} />)

app({
  name: 'Doodle',
  about: 'Draw together on today’s sheet.',
  icon: '✏️',
  data,
  round: { every: 'day', name: 'Sheet {n}' },
  posts: true,

  line: ({ strokes }) => (strokes.count ? <Row><Members of={strokes.who} /><Text as="note">{`${strokes.count} ${strokes.count === 1 ? 'stroke' : 'strokes'}`}</Text></Row> : <Text as="note">An empty sheet</Text>),

  room: ({ strokes, round, keep }) => {
    const [color, setColor] = useState<(typeof COLORS)[number]>('#ff766d'), [thick, setThick] = useState(6)
    const last = strokes.mine.at(-1)
    return (
      <Tabs end={!round.closed && (
        <Row>
          {last && <Button does={() => keep.remove('strokes', last.id)}>Undo</Button>}
          {strokes.count > 0 && <Button does={() => postCard('Look what we drew')}>Show in chat</Button>}
        </Row>
      )}>
        {{
          Paper: (
            <Scene title={round.name} says={`${strokes.count} strokes by ${strokes.who.map((m) => m.name).join(', ') || 'nobody yet'}`} w={1000} h={620} color="#1b2129"
              ink={color} draws={round.closed ? undefined : (line) => keep.add('strokes', { line, color, thick })}>
              <Paper strokes={strokes} />
              {!round.closed && [
                <Box key="tray" x={330} y={556} w={340} h={48} round={24} fill="#0d1116" fade={0.9} />,
                ...COLORS.map((c, i) => <Circle key={c} x={362 + i * 38} y={580} r={c === color ? 14 : 10} fill={c} says={`Color ${i + 1}`} does={() => setColor(c)} />),
                ...[3, 6, 14].map((t, i) => <Circle key={`t${t}`} x={592 + i * 27} y={580} r={3 + i * 3.5} fill={t === thick ? '#fff' : '#75838e'} says={['Thin', 'Medium', 'Thick'][i]} does={() => setThick(t)} />),
              ]}
            </Scene>
          ),
        }}
      </Tabs>
    )
  },

  card: ({ strokes, round }) => (
    <Scene title={round.name} says={`A drawing by ${strokes.who.map((m) => m.name).join(', ')}`} w={1000} h={620} color="#1b2129">
      <Paper strokes={strokes} />
    </Scene>
  ),
})
