import {
  app, Box, Button, Circle, Column, Form, Group, ink, Label, list, member, Members, number, optional, Path, roll, Row,
  Scene, Sheet, Text, text, useState, value, type Look, type Member, type Point,
} from 'sideband'
import { WORDS } from './words'

const FOR_GUESSING = 3
const FOR_DRAWING = 2
const MOST_STROKES = 600

// One round is one drawing. What `lasts` is the group's: who plays, and the score.
const data = {
  // Anyone can take someone out, so the game never waits for a player who went to bed.
  players: list({}, { perMember: 1, remove: 'anyone', lasts: 'forever' }),
  // One for each finished drawing. The score is counted from these.
  turns: list({ round: number(), word: text({ max: 60 }), winner: optional(member()) }, {
    add: { only: 'turn' }, change: 'nobody', remove: 'nobody', once: 'round', limit: 5000, lasts: 'forever',
  }),
  // The score counts from this turn on.
  countsFrom: value(number({ min: 0 }), { starts: 0, lasts: 'forever' }),

  // Who draws. Empty until they say they're ready.
  turn: value(member(), { starts: null, change: { only: 'turn' } }),
  // Numbers of words to choose between, drawn by the server. No second try.
  offers: list({ n: number() }, { add: { only: 'turn' }, change: 'nobody', remove: 'nobody', perMember: 6, see: 'owner' }),
  // The word. It is never sent to anyone but the one who draws.
  secret: list({ word: text({ max: 60 }) }, {
    add: { only: 'turn' }, change: 'nobody', remove: 'nobody', perMember: 1, see: 'owner', shows: 'who',
  }),
  strokes: list({ line: ink(), color: number({ min: 0, max: 20 }), thick: number({ min: 1, max: 60 }) }, {
    add: { only: 'turn' }, change: 'nobody', limit: MOST_STROKES,
  }),
  guesses: list({ words: text({ max: 60 }) }, { change: 'nobody', remove: 'nobody' }),
}
type Game = Look<typeof data>
type Guess = Game['guesses']['all'][number]

// ───────────── The rules of the game

const plain = (s: string) => s.toLowerCase().normalize('NFKD').replace(/\p{M}/gu, '').trim()
  .replace(/^(a|an|the)\s+/, '').replace(/[^\p{L}\p{N}]/gu, '')

/** Capitals, spaces, hyphens, “a” or “the” and a plural s don't matter. */
function same(guess: string, word: string) {
  const a = plain(guess), b = plain(word)
  return a !== '' && (a === b || [`${b}s`, `${b}es`].includes(a) || [`${a}s`, `${a}es`].includes(b))
}

/** The one who has waited longest. Someone who hasn't drawn yet goes first. */
function nextUp({ players, turns }: Game): Member | null {
  const last = (m: Member) => turns.all.findLastIndex((t) => t.owner?.id === m.id)
  const waiting = players.all.flatMap((p) => (p.owner ? [p.owner] : []))
  return waiting.sort((a, b) => last(a) - last(b))[0] ?? null
}

function score({ players, turns, countsFrom }: Game) {
  const points = new Map<string, { member: Member; points: number }>()
  const give = (m: Member | null | undefined, n: number) => {
    if (m) points.set(m.id, { member: m, points: (points.get(m.id)?.points ?? 0) + n })
  }
  players.all.forEach((p) => give(p.owner, 0))
  for (const t of turns.all.slice(countsFrom ?? 0)) {
    if (!t.winner) continue
    give(t.winner, FOR_GUESSING)
    give(t.owner, FOR_DRAWING)
  }
  return [...points.values()].sort((a, b) => b.points - a.points)
}

/** Three different words, and none of the last hundred if that can be helped. */
function choices({ offers, turns }: Game) {
  const words = [...new Set(offers.mine.flatMap((o) => WORDS[o.n - 1] ?? []))]
  const used = new Set(turns.all.slice(-100).map((t) => t.word))
  return [...words.filter((w) => !used.has(w)), ...words.filter((w) => used.has(w))].slice(0, 3)
}

const result = ({ turns, round }: Game) => turns.all.find((t) => t.round === round.number)

// ───────────── The paper

const W = 800, H = 500, PAPER = '#fffdf7'
// The place in the list is what's kept. Add new ones last, and never above 20.
const COLORS = [
  { name: 'Black', color: '#22252b' }, { name: 'Red', color: '#e0453a' }, { name: 'Yellow', color: '#f5b921' },
  { name: 'Green', color: '#2f9e5b' }, { name: 'Blue', color: '#2f74d0' }, { name: 'Brown', color: '#8a5a34' },
  { name: 'Pink', color: '#f08bb4' }, { name: 'Eraser', color: PAPER },
] as const
const ERASER = COLORS.length - 1
const colorOf = (i: number) => COLORS[i]?.color ?? COLORS[0].color

/** Keeps a stroke on the paper, and drops points too close to matter. */
function tidy(points: Point[], left: number): Point[] {
  const on = points.map(([x, y]) => [x - left, y] as const)
  if (!on.some(([x, y]) => x >= 0 && x <= W && y >= 0 && y <= H)) return []
  const line: Point[] = []
  on.forEach(([x, y], i) => {
    const p = [Math.round(Math.min(W - 4, Math.max(4, x))), Math.round(Math.min(H - 4, Math.max(4, y)))] as const
    const last = line.at(-1)
    if (!last || Math.hypot(p[0] - last[0], p[1] - last[1]) >= (i === on.length - 1 ? 1 : 4)) line.push(p)
  })
  return line.slice(0, 2000)
}

function Paper({ game, words, pen, draws }: {
  game: Game; words?: string; pen?: number; draws?: (line: Point[]) => void
}) {
  const { strokes, size, turn } = game
  // As wide as the window, but never so tall that the guesses end up out of sight.
  const tall = Math.max(200, (size.h || 800) - 360)
  const w = Math.max(W, Math.round((H * (size.w || W)) / tall)), left = (w - W) / 2
  return (
    <Scene title="The drawing" w={w} h={H} color="panel"
      says={turn ? `${turn.name}’s drawing. ${strokes.count} strokes so far.` : 'An empty sheet of paper.'}
      ink={pen === undefined ? undefined : colorOf(pen)}
      draws={draws && ((points) => { const line = tidy(points, left); if (line.length) draws(line) })}>
      <Group x={left} y={0}>
        <Box x={0} y={0} w={W} h={H} round={10} fill={PAPER} line="border" thick={2} />
        {strokes.all.map((s) => s.line.length > 1
          ? <Path key={s.id} d={s.line} line={colorOf(s.color)} thick={s.thick} />
          : s.line[0] && <Circle key={s.id} x={s.line[0][0]} y={s.line[0][1]} r={s.thick / 2} fill={colorOf(s.color)} />)}
        {words && <Label x={W / 2} y={H / 2} align="center" size={30} bold color="#6b6f78">{words}</Label>}
      </Group>
    </Scene>
  )
}

/** Paper, pens and guesses for the one who draws. */
function Drawing({ game, word }: { game: Game; word: string }) {
  const { strokes, guesses, round, size, keep } = game
  const [pen, setPen] = useState(0)
  const [thick, setThick] = useState(6)
  const [stopping, setStopping] = useState(false)
  // Guesses are in the order the server got them, so this is the first right one.
  const right = guesses.all.find((g) => g.owner && same(g.words, word))
  const finish = (g?: Guess) => keep.add('turns', { round: round.number, word, ...(g?.owner && { winner: g.owner }) })
  const last = strokes.mine.at(-1)
  const strip = Math.max(280, (size.w || W) - 40), gap = Math.min(52, strip / ERASER)

  return (
    <Column>
      <Row>
        <Text as="title">Draw: {word}</Text>
        <Text as="note">Only you can see this. No letters or numbers!</Text>
      </Row>
      {/* Only this computer knows the word, so it has to be the one that says
          a guess is right. The next stroke does it, if the button hasn't. */}
      <Paper game={game} pen={pen} draws={(line) => {
        // A press is saved whole or not at all, so a full paper mustn't stop the points.
        if (!right || strokes.count < MOST_STROKES) keep.add('strokes', { line, color: pen, thick: pen === ERASER ? thick * 3 : thick })
        if (right) finish(right)
      }} />
      {right && (
        <Row>
          <Button main does={() => finish(right)}>Yes! {right.owner?.name} got it</Button>
          <Text as="note">{right.owner?.name} guessed “{right.words}”. Press yes, or just keep drawing.</Text>
        </Row>
      )}
      <Scene title="Colours" says={`Drawing with ${COLORS[pen]?.name.toLowerCase()}.`} w={strip} h={48}>
        {COLORS.slice(0, ERASER).map((c, i) => [
          pen === i && <Circle key={`ring${i}`} x={gap * (i + 0.5)} y={24} r={18} line="text" thick={3} />,
          <Circle key={c.name} x={gap * (i + 0.5)} y={24} r={13} fill={c.color} line="border" says={c.name} does={() => setPen(i)} />,
        ])}
      </Scene>
      <Row>
        <Button main={thick === 6} does={() => setThick(6)}>Thin</Button>
        <Button main={thick === 16} does={() => setThick(16)}>Thick</Button>
        <Button main={pen === ERASER} does={() => setPen(pen === ERASER ? 0 : ERASER)}>Eraser</Button>
        <Button off={!last} does={() => { if (last) keep.remove('strokes', last.id) }}>Undo</Button>
        <Button off={!last} does={() => strokes.mine.slice(-200).forEach((s) => keep.remove('strokes', s.id))}>Clear</Button>
        <Button does={() => setStopping(true)}>Give up</Button>
      </Row>
      <Text as="strong">Guesses</Text>
      {!guesses.count && <Text as="note">None yet. If someone is close enough, you can say yes to them too.</Text>}
      {guesses.all.slice(-12).reverse().map((g) => (
        <Row key={g.id}>
          <Text>{g.owner?.name}: {g.words}</Text>
          {g.owner && !right && <Button does={() => finish(g)}>Close enough</Button>}
        </Row>
      ))}
      {stopping && (
        <Sheet title="Give up on this one?" says="Everyone sees the word, and nobody gets points." close={() => setStopping(false)}>
          <Row>
            <Button main does={() => { finish(); setStopping(false) }}>Show the word</Button>
            <Button does={() => setStopping(false)}>Keep drawing</Button>
          </Row>
        </Sheet>
      )}
    </Column>
  )
}

/** The paper and a box to guess in, for everyone else. */
function Guessing({ game, drawer }: { game: Game; drawer: Member }) {
  const { guesses, players, round, secret, keep } = game
  const drawing = secret.count > 0
  return (
    <Column>
      <Row>
        <Text as="title">{drawing ? `What is ${drawer.name} drawing?` : `${drawer.name} is choosing a word`}</Text>
      </Row>
      <Paper game={game} words={drawing ? undefined : 'Get ready…'} />
      {drawing && (players.mine.length > 0 ? (
        <Form key={`guess${round.number}`} ask={{ words: text({ max: 60 }) }} labels={{ words: 'Your guess' }} send="Guess"
          says={`${drawer.name} sees it at once, and says yes when it’s right.`}
          check={({ words }) => guesses.all.some((g) => plain(g.words) === plain(words) && plain(words) !== '')
            ? { ok: false, says: 'Someone already guessed that.' }
            : { ok: plain(words) !== '', says: '' }}
          does={({ words }) => keep.add('guesses', { words: words.trim() })} />
      ) : <Join game={game} />)}
      {guesses.all.slice(-12).reverse().map((g) => <Text key={g.id}>{g.owner?.name}: {g.words}</Text>)}
      <Away game={game} who={drawer} />
    </Column>
  )
}

// ───────────── Around the drawing

const Join = ({ game: { keep } }: { game: Game }) => (
  <Row>
    <Button main does={() => keep.add('players', {})}>Join the game</Button>
    <Text as="note">You guess, and draw when it’s your turn.</Text>
  </Row>
)

/** Lets the others go on without someone who has left. */
function Away({ game, who }: { game: Game; who: Member }) {
  const { players, turn, keep } = game
  const [asking, setAsking] = useState(false)
  const seat = players.all.find((p) => p.owner?.id === who.id)
  if (!players.mine.length) return null
  return [
    <Row key="ask"><Button does={() => setAsking(true)}>{who.name} isn’t here</Button></Row>,
    asking && (
      <Sheet key="sheet" title={`Go on without ${who.name}?`} close={() => setAsking(false)}
        says={`${turn ? 'This drawing ends without points. ' : ''}${who.name} keeps their points and can join again.`}>
        <Row>
          <Button main does={() => {
            if (seat) keep.remove('players', seat.id)
            if (turn) keep.newRound()
            setAsking(false)
          }}>Go on</Button>
          <Button does={() => setAsking(false)}>Wait</Button>
        </Row>
      </Sheet>
    ),
  ]
}

function Waiting({ game }: { game: Game }) {
  const { players, me, keep } = game
  const next = nextUp(game), enough = players.count > 1, mine = next?.id === me.id
  return (
    <Column>
      <Text as="title">{!enough ? 'Draw, and let the others guess' : mine ? 'Your turn to draw' : `${next?.name} draws next`}</Text>
      <Paper game={game} words={enough ? (mine ? 'Ready?' : `Waiting for ${next?.name}`) : 'Two or more can play'} />
      {!players.mine.length && <Join game={game} />}
      {players.mine.length > 0 && !enough && <Text as="note">You’re in. Waiting for one more.</Text>}
      {enough && mine && (
        <Row>
          <Button main does={() => {
            keep.set('turn', me)
            for (let i = 0; i < 6; i++) keep.add('offers', { n: roll(WORDS.length) })
          }}>I’m ready, show me the words</Button>
        </Row>
      )}
      {enough && next && !mine && <Away game={game} who={next} />}
    </Column>
  )
}

const Choosing = ({ game }: { game: Game }) => (
  <Column>
    <Text as="title">What will you draw?</Text>
    <Text as="note">Only you can see these.</Text>
    <Row>
      {choices(game).map((word) => <Button key={word} does={() => game.keep.add('secret', { word })}>{word}</Button>)}
    </Row>
  </Column>
)

function Finished({ game }: { game: Game }) {
  const { players, round, me, keep } = game
  const end = result(game), next = nextUp(game), name = (m: Member) => (m.id === me.id ? 'You' : m.name)
  return (
    <Column>
      <Text as="big">{!end ? 'This one wasn’t finished' : end.winner ? `${name(end.winner)} got it: ${end.word}` : `It was: ${end.word}`}</Text>
      {end && (
        <Text as="note">
          {end.winner
            ? `${end.winner.name} gets ${FOR_GUESSING} points, and ${end.owner?.name} gets ${FOR_DRAWING} for the drawing.`
            : 'Nobody guessed it, so there are no points this time.'}
        </Text>
      )}
      <Paper game={game} />
      {!round.closed && (players.mine.length > 0 ? (
        <Row>
          <Button main does={() => keep.newRound()}>Next drawing</Button>
          {next && <Text as="note">{next.id === me.id ? 'It’s your turn to draw.' : `${next.name} draws.`}</Text>}
        </Row>
      ) : <Join game={game} />)}
    </Column>
  )
}

function Score({ game }: { game: Game }) {
  const { players, turns, keep } = game
  const [asking, setAsking] = useState(false)
  const rows = score(game), mine = players.mine[0]
  if (!rows.length) return null
  return (
    <Column>
      <Text as="title">Score</Text>
      {rows.map((r) => (
        <Row key={r.member.id}>
          <Members of={[r.member]} />
          <Text>{r.member.name}</Text>
          <Text as="strong">{r.points}</Text>
        </Row>
      ))}
      {mine && (
        <Row>
          <Button off={!rows.some((r) => r.points)} does={() => setAsking(true)}>Start the score over</Button>
          {game.turn?.id !== game.me.id && <Button does={() => keep.remove('players', mine.id)}>Leave the game</Button>}
        </Row>
      )}
      {asking && (
        <Sheet title="Start the score over?" says="Everyone goes back to zero. You can’t undo this." close={() => setAsking(false)}>
          <Row>
            <Button main does={() => { keep.set('countsFrom', turns.count); setAsking(false) }}>Start over</Button>
            <Button does={() => setAsking(false)}>Keep the score</Button>
          </Row>
        </Sheet>
      )}
    </Column>
  )
}

app({
  name: 'Sketch',
  about: 'One draws a secret word, and the others guess.',
  icon: '✏️',
  data,
  round: { every: 'manual', name: 'Drawing {n}' },

  line: (game) => {
    const { turn, me, players } = game, end = result(game), next = nextUp(game)
    return (
      <Text as="note">
        {end ? (end.winner ? `${end.winner.name} got it: ${end.word}` : `It was: ${end.word}`)
          : turn ? (turn.id === me.id ? 'You’re drawing' : `${turn.name} is drawing`)
          : players.count > 1 && next ? (next.id === me.id ? 'Your turn to draw' : `${next.name} draws next`)
          : 'Draw and guess'}
      </Text>
    )
  },

  room: (game) => {
    const { turn, me, secret, round } = game
    const word = secret.mine[0]?.word
    return (
      <Column>
        {round.closed || result(game) ? <Finished game={game} />
          : !turn ? <Waiting game={game} />
          : turn.id !== me.id ? <Guessing game={game} drawer={turn} />
          : word === undefined ? <Choosing game={game} />
          : <Drawing game={game} word={word} />}
        {!round.closed && <Score game={game} />}
      </Column>
    )
  },
})
