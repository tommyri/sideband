import {
  allSubmitted, any, app, Box, Button, Cell, Circle, Column, discuss, Float, Form, Label, list, many, Members, number, Path, Person,
  Row, roundEnds, Scene, Sheet, submitted, Table, Tabs, text, Text, useState, type Member,
} from 'sideband'
import { readDive } from './read'
import { Murk, Sea } from './sea'

// ---------- What we keep, and who can see it

const dive = {
  dive: number({ min: 1 }),
  score: number({ min: 0, max: 700 }),
  rounds: many({ prompt: text({ max: 120 }), answer: text({ max: 60 }), points: number({ min: 0, max: 100 }) }, { max: 7 }),
}

const data = {
  // Sealed until you have added yours, or the day is over.
  dives: list(dive, {
    add: 'anyone',
    perMember: 1,
    see: { owner: true, everyone: any(submitted('dives'), roundEnds()) },
    shows: 'who',
    closes: roundEnds(),
  }),
}

type Dive = { owner: Member; score: number; rounds: { prompt: string; answer: string; points: number }[] }
interface Look { me: Member; members: Member[]; round: { number: number; closed: boolean }; size: { w: number; h: number }; dives: { all: Dive[]; mine?: Dive; who: Member[] } }

// ---------- Small helpers

const WORDS = ['No', 'One', 'Two', 'Three', 'Four', 'Five', 'Six', 'Seven', 'Eight', 'Nine']
const color = (points: number) => (points >= 100 ? '#ffcf70' : points >= 85 ? '#b79bff' : points >= 30 ? '#4fd0e8' : '#c4d2dc')
const metres = (score: number) => `${(score * 10).toLocaleString('en')} m`
const same = (a?: string, b?: string) => !!a && !!b && a.trim().toLowerCase() === b.trim().toLowerCase()
const has = (people: Member[], m: Member) => people.some((p) => p.id === m.id)
/** A diver sinks 150 points a second, and the line follows. */
const SPEED = 150

// ---------- Depth: everyone at the depth they reached

function Depth({ look, add }: { look: Look; add: () => void }) {
  const { me, members, round, dives, size: { w, h } } = look
  const open = !!dives.mine || round.closed
  const tall = h > 640, narrow = w < 500
  const surface = tall ? 196 : 148, person = narrow ? 36 : 48
  const deepest = Math.max(300, ...dives.all.map((d) => d.score))
  const floor = h - (tall ? 164 : narrow ? 112 : 152)
  const y = (score: number) => surface + 14 + ((floor - surface - 14) * score) / deepest
  const left = narrow ? 14 : 78, step = (w - left - (narrow ? 14 : 48)) / members.length
  const others = dives.who.filter((m) => m.id !== me.id).length
  const marks = [0, 100, 200, 300, 400, 500, 600, 700].filter((m) => m <= deepest + 20)

  return (
    <Scene
      title="Depth"
      says={open ? dives.all.map((d) => `${d.owner.name}, ${metres(d.score)}`).join('. ') || 'Nobody dived.' : `${others} have dived. Add your dive to see how deep.`}
    >
      <Sea w={w} h={h} surface={surface} />
      {open && !narrow && marks.map((m) => [
        <Box key={`line${m}`} x={70} y={y(m)} w={w - 70} h={1} fill="#fff" fade={0.09} />,
        <Label key={`mark${m}`} x={62} y={y(m)} align="right" size={12} color="#c9d6dd">{metres(m)}</Label>,
      ])}
      {!open && <Murk w={w} h={h} top={surface + (tall ? 96 : 72)} />}

      {members.map((m, i) => {
        const x = left + step * (i + 0.5), d = dives.all.find((one) => one.owner.id === m.id), dived = has(dives.who, m)
        if (!d) {
          return [
            dived && <Box key={`line${m.id}`} x={x - 0.75} y={surface} w={1.5} h={tall ? 190 : 130} fill="#fff" fade={0.3} />,
            <Person key={m.id} member={m} x={x} y={surface - 6} size={person} faded={!dived} notes={[dived ? 'Dived' : round.closed ? 'Missed' : 'Not yet']} moves="travel" />,
          ]
        }
        let deep = 0
        return [
          <Box key={`rope${m.id}`} x={x - 0.75} y={surface - 4} w={1.5} h={y(d.score) - surface + 6} fill="#fff" fade={0.4} moves="enter" takes={d.score / SPEED} />,
          <Box key={`float${m.id}`} x={x - 7} y={surface - 8} w={14} h={9} round={4} fill={m.id === me.id ? '#ff766d' : '#fff'} />,
          d.rounds.map((r, n) => {
            const top = deep
            deep += r.points
            if (!r.points) return null
            const middle = (y(top) + y(deep)) / 2, wait = top / SPEED
            return [
              <Box key={`${m.id}${n}`} x={x - 3.5} y={y(top) + 1} w={7} h={Math.max(3, y(deep) - y(top) - 2)} round={3.5} fill={color(r.points)} says={`${m.name}, round ${n + 1}: ${r.answer}, ${r.points}`} moves="enter" after={wait} takes={r.points / SPEED} />,
              r.points >= 100 && <Circle key={`glow${m.id}${n}`} x={x} y={middle} r={20} fill={color(100)} fade={0.25} moves="enter" after={wait + 0.4} />,
              r.points >= 100 && <Path key={`gem${m.id}${n}`} d={`M${x} ${middle - 10}l10 10l-10 10l-10 -10Z`} fill={color(100)} moves="enter" after={wait + 0.4} />,
            ]
          }),
          <Person key={m.id} member={m} x={x} y={y(d.score) + person / 2 + 4} size={person} notes={tall ? [String(d.score), metres(d.score)] : [String(d.score)]} moves="travel" takes={d.score / SPEED} />,
        ]
      })}

      {!open && [
        <Label key="title" x={w / 2} y={surface + (tall ? 294 : 176)} align="center" size={narrow ? 18 : 24} bold color="#fff">
          {others === 0 ? 'Nobody has dived yet' : `${WORDS[others] ?? others} ${others === 1 ? 'friend is' : 'friends are'} already down there`}
        </Label>,
        <Label key="says" x={w / 2} y={surface + (tall ? 330 : 204)} align="center" size={narrow ? 12 : 16} color="#b7c2ca">
          {narrow ? 'Add yours to see how deep.' : 'Add your dive to see how deep they went and open today’s answers.'}
        </Label>,
        <Float key="actions" x={w / 2} y={surface + (tall ? 380 : 246)}>
          <Row>
            <Button main link="https://krillion.io">Play today’s dive</Button>
            <Button does={add}>Add my dive</Button>
          </Row>
        </Float>,
      ]}
      {open && !narrow && <Key y={h - 26} />}
    </Scene>
  )
}

const Key = ({ y }: { y: number }) => [
  <Box key="key" x={16} y={y - 14} w={322} h={28} round={8} fill="#0d1116" fade={0.88} />,
  [10, 30, 85].map((p, i) => [<Box key={`k${p}`} x={30 + i * 46} y={y - 7} w={5} h={14} round={2.5} fill={color(p)} />, <Label key={`t${p}`} x={41 + i * 46} y={y} size={12} color="#b7c2ca">{p}</Label>]),
  <Path key="gem" d={`M171 ${y - 6}l6 6l-6 6l-6 -6Z`} fill={color(100)} />,
  <Label key="krillion" x={182} y={y} size={12} color="#b7c2ca">Krillion</Label>,
  <Label key="rarer" x={240} y={y} size={12} color="#98a8b5">Longer = rarer</Label>,
]

// ---------- Catch: everyone's answers, round by round

function Catch({ look }: { look: Look }) {
  const { me, members, dives, round } = look
  const of = (m: Member) => dives.all.find((d) => d.owner.id === m.id)
  const longest = dives.all.reduce<Dive['rounds']>((best, d) => (d.rounds.length > best.length ? d.rounds : best), dives.mine?.rounds ?? [])
  return (
    <Table
      mine={members.findIndex((m) => m.id === me.id)}
      heads={members.map((m) => (
        <Column>
          <Members of={[m]} />
          <Text as="strong">{`${m.id === me.id ? 'You' : m.name}${of(m) ? ` · ${of(m)!.score}` : ''}`}</Text>
        </Column>
      ))}
      rows={longest.map((r, i) => ({
        title: r.prompt,
        cells: members.map((m) => {
          const d = of(m), a = d?.rounds[i]
          if (!d) return i === 0 ? <Text as="note">{round.closed ? 'Missed' : 'Not yet'}</Text> : null
          if (!a?.answer) return <Cell><Text as="note">No answer</Text><Text as="note">0</Text></Cell>
          const match = m.id !== me.id && same(a.answer, dives.mine?.rounds[i]?.answer)
          return (
            <Cell marked={match} says={`Talk about ${a.answer}`} does={() => discuss({ title: `Round ${i + 1}`, text: a.answer, note: String(a.points), color: color(a.points), member: m })}>
              <Text as="strong">{a.answer}</Text>
              <Text as="note" color={color(a.points)}>{`${a.points >= 100 ? '◆ ' : ''}${a.points}${match ? ' · Same as you' : ''}`}</Text>
            </Cell>
          )
        }),
      }))}
    />
  )
}

// ---------- The app

app({
  name: 'Krillion',
  about: 'Compare your daily dive without spoiling it.',
  data,
  round: { name: 'Dive', day: '00:00', number: 160, on: '2026-12-22' },
  chat: { name: 'Answers', opensWith: 'dives', locked: 'Add your dive to read along.' },
  on: [{ when: any(allSubmitted('dives'), roundEnds()), card: true }],

  line: ({ dives, members }) => (
    <Row>
      <Members of={dives.who} />
      <Text as="note">{dives.count === members.length ? 'Everyone’s in' : `${dives.count} of ${members.length} dived`}</Text>
    </Row>
  ),

  room: (look) => {
    const [adding, setAdding] = useState(false)
    const { dives, round, keep } = look
    const depth = <Depth look={look} add={() => setAdding(true)} />
    const open = !!dives.mine || round.closed
    return [
      <Tabs key="views" end={open && <Button link="https://krillion.io">Open Krillion</Button>}>
        {{ Depth: depth, ...(open && { Catch: <Catch look={look} /> }) }}
      </Tabs>,
      adding && !open && (
        <Sheet key="add" title="Add your dive" says="Paste your two screenshots from Krillion." close={() => setAdding(false)}>
          <Form
            ask={dive}
            starts={{ dive: round.number, rounds: Array.from({ length: 7 }, () => ({ prompt: '', answer: '', points: 0 })) }}
            read={{ says: 'Paste a screenshot', does: readDive }}
            check={(now) => {
              const sum = now.rounds.reduce((all, r) => all + (r.points || 0), 0)
              if (now.dive !== round.number) return { ok: false, says: `This is dive ${now.dive}. Today is dive ${round.number}.` }
              if (now.score === undefined) return { ok: false, says: 'Add your score.' }
              if (sum !== now.score) return { ok: false, says: `The rounds add up to ${sum}, not ${now.score}.` }
              return { ok: true, says: 'Rounds match the score' }
            }}
            says="Everyone who has dived will see your score and answers."
            send="Share dive"
            does={(d) => { keep.add('dives', d); setAdding(false) }}
          />
        </Sheet>
      ),
    ]
  },

  card: ({ dives, members, me, round, size: { w } }) => {
    const best = [...dives.all].sort((a, b) => b.score - a.score)[0]
    const found = dives.all.filter((d) => d.rounds.some((r) => r.points >= 100))
    if (!best) return null
    const others = found.filter((d) => d !== best), name = (m: Member) => (m.id === me.id ? 'You' : m.name)
    return (
      <Column>
        <Scene title={`Dive ${round.number}`} says={dives.all.map((d) => `${d.owner.name} ${d.score}`).join(', ')}>
          <Sea w={w} h={176} surface={40} evening />
          {dives.all.map((d, i) => {
            const x = 60 + (i * (w - 120)) / Math.max(1, dives.all.length - 1), end = 56 + (76 * d.score) / best.score
            let deep = 0
            return [
              d.rounds.map((r, n) => { const top = 40 + ((end - 55) * deep) / (d.score || 1); deep += r.points; return <Box key={`${i}${n}`} x={x - 2} y={top} w={4} h={((end - 55) * r.points) / (d.score || 1)} round={2} fill={color(r.points)} /> }),
              <Person key={d.owner.id} member={d.owner} x={x} y={end} size={30} />,
              <Label key={`s${i}`} x={x} y={end + 26} align="center" size={12} color="#fff">{d.score}</Label>,
            ]
          })}
        </Scene>
        <Text as="title">{dives.all.length === members.length ? `Everyone’s in for dive ${round.number}` : `Dive ${round.number} has closed`}</Text>
<Text as="note">{`${name(best.owner)} went deepest${found.includes(best) ? ', with a krillion' : ''}.${others.length ? ` ${others.map((d) => name(d.owner)).join(' and ')} got ${found.includes(best) ? 'one too' : 'a krillion'}.` : ''}`}</Text>
      </Column>
    )
  },
})
