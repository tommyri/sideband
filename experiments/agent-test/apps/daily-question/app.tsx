import { app, Button, Column, Form, list, member, Members, number, Row, submitted, Tabs, Text, text, type Look } from 'sideband'
import { STARTERS } from './questions'

const day = () => number({ min: 1 })
const question = () => text({ max: 160 })

const data = {
  // One answer each, every day. The server sends you the others' once you have answered.
  // Nobody can change an answer, so nobody can look first and then fix theirs.
  answers: list({ words: text({ max: 500 }) }, {
    perMember: 1,
    see: { owner: true, everyone: submitted('answers') },
    shows: 'who',
    change: 'nobody', remove: 'nobody',
  }),
  // The group's own questions. `day` is when it was added: it can be picked from the day after,
  // so that a new one never replaces the question people are answering now.
  questions: list({ words: question(), day: day() }, { change: 'nobody', lasts: 'forever' }),
  // What was asked, written down by the first to answer that day.
  asked: list({ words: question(), by: member(), day: day() }, {
    once: 'day', limit: 5000, change: 'nobody', remove: 'nobody', lasts: 'forever',
  }),
  // Each member's latest days in a row. One line each, so it never fills up.
  streaks: list({ from: day(), to: day(), best: number({ min: 1 }) }, {
    perMember: 1, remove: 'nobody', lasts: 'forever',
  }),
}

type All = Look<typeof data>

const same = (words: string) => words.trim().toLowerCase()
const days = (n: number) => `${n} ${n === 1 ? 'day' : 'days'}`

/** A number that looks random, but is the same on everyone's computer. */
function chance(words: string) {
  let h = 2166136261
  for (let i = 0; i < words.length; i++) h = Math.imul(h ^ words.charCodeAt(i), 16777619)
  h = Math.imul(h ^ (h >>> 16), 0x85ebca6b)
  h = Math.imul(h ^ (h >>> 13), 0xc2b2ae35)
  return (h ^ (h >>> 16)) >>> 0
}

/**
 * The question for a day. Everyone works out the same one, so nobody has to press anything.
 * The group's own that haven't been asked come first, then ours, then the one asked longest ago.
 * Each question draws its own number, so taking one out of the pile doesn't change who wins.
 */
function questionFor(n: number, { asked, questions }: Pick<All, 'asked' | 'questions'>) {
  const written = asked.all.find((a) => a.day === n)
  if (written) return { words: written.words, by: written.by }

  const last = new Map<string, number>()
  for (const a of asked.all) if (a.day < n) last.set(same(a.words), Math.max(a.day, last.get(same(a.words)) ?? 0))
  const pile = [
    ...questions.all.filter((q) => q.day < n && q.owner).map((q) => ({ words: q.words, by: q.owner, own: 1 })),
    ...STARTERS.map((words) => ({ words, by: null, own: 0 })),
  ].map((q) => {
    const before = last.get(same(q.words)) ?? 0
    return { ...q, before, own: before ? 0 : q.own, draw: chance(`${n} ${same(q.words)}`) }
  })
  return pile.sort((a, b) => a.before - b.before || b.own - a.own || b.draw - a.draw)[0]
}

/** Saves the answer, what was asked, and the streak. All of it, or nothing. */
function answer(words: string, look: All) {
  const { keep, round, asked, streaks } = look
  const today = round.number
  keep.add('answers', { words: words.trim() })
  if (!asked.all.some((a) => a.day === today)) {
    const { words, by } = questionFor(today, look)
    keep.add('asked', { words, by, day: today })
  }
  const mine = streaks.mine[0]
  if (!mine) return keep.add('streaks', { from: today, to: today, best: 1 })
  const from = mine.to === today - 1 ? mine.from : today
  keep.edit('streaks', mine.id, { from, to: today, best: Math.max(mine.best, today - from + 1) })
}

/** Everyone's days in a row, longest first. A streak lives until a whole day is missed. */
function standings({ streaks, members, round }: All) {
  return members.map((who) => {
    const s = streaks.all.find((x) => x.owner?.id === who.id)
    const alive = !!s && s.to >= round.today - 1
    return { who, now: alive ? s.to - s.from + 1 : 0, best: s?.best ?? 0, waiting: alive && s.to < round.today }
  }).sort((a, b) => b.now - a.now || b.best - a.best)
}

const Today = ({ look }: { look: All }) => {
  const { answers, round, me, keep } = look
  const { words, by } = questionFor(round.number, look)
  const answered = answers.mine.length > 0
  const others = answers.all.filter((a) => a.owner && a.owner.id !== me.id)
  return (
    <Column>
      <Text as="note">{by ? `${round.name} · a question from ${by.name}` : round.name}</Text>
      <Text as="title">{words}</Text>
      {!answered && !round.closed && (
        <Form
          key={`answer ${round.number}`}
          ask={{ words: text({ max: 500 }) }}
          labels={{ words: 'Your answer' }}
          says="You can’t change it afterwards."
          send="Answer"
          check={({ words }) => ({ ok: (words ?? '').trim() !== '', says: '' })}
          does={({ words }) => answer(words, look)}
        />
      )}
      {answers.count > 0 && (
        <Row>
          <Members of={answers.who} />
          <Text as="note">
            {`${answers.count} answered.`}
            {!answered && !round.closed && ' Answer to see what they said.'}
          </Text>
        </Row>
      )}
      {!answered && round.closed && (
        <Text as="note">{answers.count ? 'You didn’t answer this one, so the answers stay hidden from you.' : 'Nobody answered this one.'}</Text>
      )}
      {answered && [...answers.mine, ...others].map((a) => (
        <Column key={a.id}>
          <Text as="strong">{a.owner?.id === me.id ? 'You' : a.owner?.name}</Text>
          <Text>{a.words}</Text>
        </Column>
      ))}
      {answered && !others.length && <Text as="note">{round.closed ? 'Nobody else answered.' : 'You’re the first. The others’ answers turn up here.'}</Text>}
    </Column>
  )
}

const Streaks = ({ look }: { look: All }) => {
  const table = standings(look)
  const most = table[0]?.now ?? 0
  const first = table.filter((s) => s.now === most).map((s) => (s.who.id === look.me.id ? 'You' : s.who.name))
  return (
    <Column>
      <Text as="title">Most days in a row</Text>
      <Text>{most ? `${first.join(' and ')}: ${days(most)}` : 'No streaks right now. Answer today to start one.'}</Text>
      {table.filter((s) => s.best > 0).map((s) => (
        <Row key={s.who.id}>
          <Members of={[s.who]} />
          <Text as="strong">{s.who.name}</Text>
          <Text>{days(s.now)}</Text>
          <Text as="note">{`Best: ${s.best}${s.waiting ? ' · hasn’t answered today' : ''}`}</Text>
        </Row>
      ))}
    </Column>
  )
}

const Pile = ({ look }: { look: All }) => {
  const { questions, asked, round, me, keep } = look
  const now = same(questionFor(round.today, look).words)
  const done = new Set(asked.all.map((a) => same(a.words)))
  const waiting = questions.all.filter((q) => q.owner && !done.has(same(q.words)) && same(q.words) !== now)
  const mine = waiting.filter((q) => q.owner?.id === me.id)
  const others = waiting.length - mine.length
  const taken = new Set([...STARTERS, ...questions.all.map((q) => q.words)].map(same))
  return (
    <Column>
      <Text as="title">Add a question</Text>
      <Text as="note">One is picked each day, from tomorrow on. Your group’s own go before the ones that came with the app.</Text>
      <Form
        key={`question ${questions.mine.length}`}
        ask={{ words: question() }}
        labels={{ words: 'Your question' }}
        send="Add to the pile"
        check={({ words }) => taken.has(same(words ?? ''))
          ? { ok: false, says: 'That one is already in the pile.' }
          : { ok: (words ?? '').trim() !== '', says: '' }}
        does={({ words }) => keep.add('questions', { words: words.trim(), day: round.today })}
      />
      <Text as="note">
        {others ? `${others} from the others ${others === 1 ? 'is' : 'are'} waiting. What they are is a surprise.` : 'None from the others are waiting.'}
      </Text>
      {mine.length > 0 && <Text as="strong">Yours, not asked yet</Text>}
      {mine.map((q) => (
        <Row key={q.id}>
          <Text>{q.words}</Text>
          <Button does={() => keep.remove('questions', q.id)}>Take back</Button>
        </Row>
      ))}
    </Column>
  )
}

app({
  name: 'Daily question',
  about: 'A new question every day. Answer it to see what the others said.',
  icon: '💬',
  data,
  round: { every: 'day', name: 'Day {n}' },

  line: ({ answers }) => answers.mine.length
    ? <Text as="note">{`${answers.count} answered today`}</Text>
    : <Text as="note" color="coral">Today’s question is waiting</Text>,

  room: (look) => (
    <Tabs>
      {{
        Question: <Today look={look} />,
        Streaks: <Streaks look={look} />,
        'The pile': <Pile look={look} />,
      }}
    </Tabs>
  ),
})
