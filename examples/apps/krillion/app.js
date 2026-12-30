// The daily dive in Krillion (https://krillion.io), shared without spoiling it.
// Everyone types in their own dive, and only then sees how deep the others went
// and what they answered. When the day closes, it opens for everyone.
//
// Nothing in here is made by Krillion. docs/plan/notes/app-data.md and
// app-views.md say what every name means.

/** Dive 1. A new one starts at midnight in New York. */
const START = Date.parse('2026-07-16')
const number = (round) => (Date.parse(round.day) - START) / 86400000 + 1
const total = ({ prompts }) => prompts.reduce((sum, { points }) => sum + points, 0)
const metres = (points) => `${(points * 10).toLocaleString('en')} m`
const time = (at) =>
  new Date(at).toLocaleTimeString('en-GB', {
    hour: '2-digit',
    minute: '2-digit',
  })
const same = (a, b) => !!a && !!b && a.trim().toLowerCase() === b.trim().toLowerCase()

// The sea -------------------------------------------------------------------

const SKY = ['#7db9cf', '#9bc9d3', '#b9d9d6', '#dadeca', '#fbe3bd']
const WATER = ['#3f9ea6', '#3392a0', '#277f93', '#216f88', '#1b607d', '#195471', '#174866']
const DEEP = ['#143c59', '#12324d', '#0f2a43', '#0d2238', '#0b1d30', '#0a1828']
const [SURFACE, FLOOR, BOTTOM] = [170, 640, 770]
/** From the left edge to the first diver, and how much room each gets. */
const [LEFT, LANE] = [84, 124]
/** What a rarer answer looks like, from this many points. */
const RARE = [
  [100, '#ffcf70'],
  [85, '#b79bff'],
  [30, '#4fd0e8'],
  [0, '#c4d2dc'],
]
const color = (points) => RARE.find(([from]) => points >= from)[1]

/** How long the deepest dive takes when it shows for the first time. */
const SINK_MS = 2800

/** The top of a wave, and everything below it. It goes on past both edges. */
const swell = (y, phase, height) => {
  let path = `M-1600 ${y}`
  for (let i = 0; i < 48; i++) path += `q30 ${Math.sin(i + phase) * height * 2} 60 0t60 0`
  return path + 'V1700H-1600Z'
}

const sea = (wide) => [
  { box: [5000, 1000], x: -1600, y: -900, fill: SKY[0] },
  SKY.map((fill, i) => ({
    box: [5000, 60],
    x: -1600,
    y: (i * SURFACE) / 5,
    fill,
  })),
  { circle: 37, x: wide * 0.61, y: 104, fill: '#ffdf9f' },
  {
    path: 'M-1600 140L0 138L100 109L224 148L335 135L470 178L-1600 178Z',
    fill: '#6f9fae',
  },
  [...WATER, ...DEEP].map((fill, i, all) => ({
    path: swell(SURFACE + ((BOTTOM - SURFACE) * i) / all.length, i * 1.7, i ? 5 : 2.5),
    fill,
  })),
  [
    [0.16, 60],
    [0.44, 96],
    [0.71, 70],
  ].map(([x, spread]) => ({
    path: `M0 0H26L${26 - spread} 310H${-40 - spread}Z`,
    x: wide * x,
    y: SURFACE + 5,
    fill: '#d8fff2',
    fade: 0.06,
  })),
  { path: swell(BOTTOM - 60, 2, 9), fill: '#0e2236' },
  [0.04, 0.13, 0.29, 0.42, 0.58, 0.71, 0.83, 0.96].map((x, i) => ({
    path: 'M0 0q8 -12 0 -24t0 -24t0 -24',
    x: wide * x,
    y: BOTTOM - 12,
    size: 0.7 + (i % 3) * 0.25,
    line: '#123a42',
    thick: 6,
  })),
  { path: swell(BOTTOM - 26, 0.6, 5), fill: '#081320' },
  [
    [0.08, 610],
    [0.18, 540],
    [0.3, 655],
    [0.38, 575],
    [0.5, 630],
    [0.62, 560],
    [0.68, 668],
    [0.81, 605],
    [0.9, 650],
    [0.95, 545],
  ].map(([x, y]) => ({
    path: 'M0 2L4 0L9 1L13 5L12 8L10 5L5 4Z',
    x: wide * x,
    y,
    fill: '#f29a86',
    fade: 0.45,
  })),
]

/** Everyone in a lane of their own: as deep as they went, or still at the surface. */
const depths = ({ dives, me, round }, waiting, sealed) => {
  const divers = [
    ...(sealed ? dives.who.map((by) => ({ by })) : dives.all),
    ...waiting.map((by) => ({ by, waits: true })),
  ]
  const wide = Math.max(700, LEFT + LANE * divers.length + 40)
  const lane = (wide - LEFT - 40) / Math.max(1, divers.length)
  // As deep as the deepest dive, so that everyone stays in the picture.
  const deepest = Math.max(300, ...dives.all.map((dive) => Math.ceil(total(dive) / 100) * 100))
  const depth = (points) => SURFACE + 14 + ((FLOOR - SURFACE - 14) * points) / deepest
  // Everyone sinks as fast, so the deepest comes last. Later on, nobody waits.
  const sink = (points) => (round.open ? (SINK_MS * points) / deepest : 0)
  const marks = [0, 1, 2, 3, 4, 5, 6, 7].map((i) => i * (deepest > 400 ? 200 : 100))
  const scale = marks
    .filter((mark) => mark <= deepest)
    .map((mark) => [
      {
        box: [5000, 1],
        x: LEFT - 8,
        y: depth(mark),
        fill: '#f2f5f6',
        fade: 0.09,
      },
      {
        label: metres(mark),
        x: LEFT - 16,
        y: depth(mark),
        as: 'note',
        align: 'right',
      },
    ])
  const people = divers.map(({ by, waits, id, changed, prompts }, i) => {
    const x = LEFT + lane * (i + 0.5)
    const own = by === me
    const above = (label, y, as) => ({ label, x, y, as })
    if (sealed || waits) {
      const says = !waits ? 'Dived' : round.open ? 'Not yet' : 'Missed'
      return [
        !waits && {
          box: [1.5, 190],
          x: x - 0.75,
          y: SURFACE,
          fill: '#f2f5f6',
          fade: 0.45,
        },
        above(says, SURFACE - 62, 'note'),
        { person: by, id: by, x, y: SURFACE - 6, wide: 48, more: says, moves: 'travel' },
      ]
    }
    let sum = 0
    const score = total({ prompts })
    return [
      own && {
        box: [lane - 10, 1500],
        x: x - lane / 2 + 5,
        y: SURFACE + 8,
        round: 10,
        fill: '#f2f5f6',
        fade: 0.07,
      },
      {
        box: [14, 9],
        x: x - 7,
        y: SURFACE - 8,
        round: 4,
        fill: own ? '#ff766d' : '#f2f5f6',
      },
      {
        // Not before they are there, or it would tell how deep they go.
        id: `${id} rope`,
        moves: 'enter',
        waits: sink(score),
        box: [1.5, depth(score) - SURFACE],
        x: x - 0.75,
        y: SURFACE,
        fill: '#f2f5f6',
        fade: 0.5,
      },
      // One stretch for each round, as long as its points.
      prompts.map(({ answer, points }, i) => {
        const from = depth(sum)
        sum += points
        return (
          points > 0 && {
            id: `${id} ${i}`,
            box: [7, Math.max(2, depth(sum) - from - 2)],
            x: x - 3.5,
            y: from + 1,
            round: 3.5,
            fill: color(points),
            says: answer || 'No answer typed in',
            more: `Round ${i + 1}, ${points} points. Reply`,
            about: { list: 'dives', id, row: i },
            moves: 'enter',
            waits: sink(sum),
            takes: 250,
          }
        )
      }),
      {
        ...above(`${score}`, SURFACE - 34, 'strong'),
        id: `${id} score`,
        moves: 'enter',
        waits: sink(score),
      },
      changed && above(`Changed ${time(changed)}`, SURFACE - 58, 'note'),
      {
        person: by,
        id: by,
        x,
        y: depth(score) + 28,
        wide: 48,
        more: metres(score),
        moves: 'travel',
        takes: sink(score),
      },
    ]
  })
  const key = [...RARE].reverse().map(([from, fill], i) => [
    { box: [5, 14], x: 24 + i * 62, y: BOTTOM - 32, round: 2.5, fill },
    {
      label: from === 100 ? '100' : `${from || 1}+`,
      x: 36 + i * 62,
      y: BOTTOM - 25,
      as: 'note',
      align: 'left',
    },
  ])
  const words = !dives.who.length
    ? ['Nobody has dived yet', 'Be the first. The others see your dive when they’ve added theirs.']
    : [
        dives.who.length === 1
          ? 'One friend is already down there'
          : `${dives.who.length} friends are already down there`,
        'Add your dive to see how deep they went and what they answered.',
      ]
  const murk = [0, 1, 2, 3, 4, 5, 6].map((i) => ({
    path: swell(SURFACE + 90 + i * 20, i * 2.1, 6),
    fill: '#0a1828',
    fade: 0.42,
  }))
  return {
    title: `Dive ${number(round)}`,
    says: sealed
      ? words.join('. ')
      : dives.all.length
        ? `The sea, with everyone at the depth they reached. The deepest is ${metres(Math.max(...dives.all.map(total)))}.`
        : 'The sea, with nobody in it.',
    shows: [0, 0, wide, BOTTOM],
    color: '#0a1828',
    scene: [
      ...sea(wide),
      ...(sealed
        ? [
            murk,
            { label: words[0], x: wide / 2, y: 430, as: 'title' },
            { label: words[1], x: wide / 2, y: 466 },
          ]
        : [scale, key]),
      ...people,
    ].flat(4),
  }
}

// The card in chat ----------------------------------------------------------

/** Room for this many side by side in the card. */
const FACES = 8

const card = (data, sealed) => {
  const { round, dives } = data
  const top = dives.all.slice().sort((a, b) => total(b) - total(a))
  const some = sealed ? dives.who.slice(0, FACES).map((by) => ({ by })) : top.slice(0, FACES)
  const lane = 440 / Math.max(1, some.length)
  const deepest = sealed ? 1 : Math.max(100, total(top[0]))
  const depth = (points) => 34 + (96 * points) / deepest
  const bands = [...WATER, ...DEEP.slice(0, 4)]
  const scene = {
    title: `Dive ${number(round)}`,
    says: sealed
      ? 'The sea, with everyone who has dived at the surface.'
      : 'How deep everyone went.',
    shows: [0, 0, 520, 176],
    color: SKY[1],
    scene: [
      { box: [5000, 200], x: -1600, y: -170, fill: SKY[1] },
      ...bands.map((fill, i) => ({
        path: swell(30 + (146 * i) / bands.length, i * 1.7, i ? 2 : 1.5),
        fill,
      })),
      ...some.map(({ by, prompts }, i) => {
        const x = 40 + lane * (i + 0.5)
        if (sealed) return { person: by, id: by, x, y: 30, wide: 34, more: 'Dived' }
        let sum = 0
        const score = total({ prompts })
        return [
          prompts.map(({ points }) => {
            const from = depth(sum)
            sum += points
            return (
              points > 0 && {
                box: [5, Math.max(1.5, depth(sum) - from - 1.5)],
                x: x - 2.5,
                y: from,
                round: 2.5,
                fill: color(points),
              }
            )
          }),
          { person: by, id: by, x, y: depth(score) + 8, wide: 34, more: metres(score) },
        ]
      }),
    ].flat(3),
  }
  const count = dives.who.length
  const title = !round.open
    ? `Dive ${number(round)} has closed`
    : dives.waiting.length
      ? `${count} of ${count + dives.waiting.length} are in for dive ${number(round)}`
      : `Everyone${sealed ? ' else is' : '’s'} in for dive ${number(round)}`
  const best = sealed ? [] : top.filter((dive) => total(dive) === total(top[0]))
  const lucky = top.flatMap(({ by, prompts }) =>
    prompts.flatMap(({ points }, i) => (points === 100 ? [{ by, n: i + 1 }] : [])),
  )
  return [
    scene,
    { text: title, as: 'title' },
    sealed && { text: 'Add your dive to see how deep they went.', as: 'note' },
    best.length === 1 && {
      row: [{ person: best[0].by }, { text: `went deepest: ${metres(total(best[0]))}` }],
    },
    best.length > 1 && { text: `${best.length} went equally deep: ${metres(total(best[0]))}` },
    ...lucky
      .slice(0, 2)
      .map(({ by, n }) => ({ row: [{ person: by }, { text: `got a krillion in round ${n}` }] })),
    { button: 'Open dive', opens: 'room' },
  ]
}

// The catch -----------------------------------------------------------------

const ROUNDS = [0, 1, 2, 3, 4, 5, 6]
/** The most people beside each other. The rest come in a table below. */
const BESIDE = 7

const catches = ({ dives, me, round }) => {
  const mine = dives.mine[0]
  // In more than one table, your own comes first.
  const order =
    dives.all.length > BESIDE && mine
      ? [mine, ...dives.all.filter(({ by }) => by !== me)]
      : dives.all
  const tables = []
  /** The most points in each round. Nothing stands out when everyone got the same. */
  const best = ROUNDS.map((n) => {
    const all = dives.all.map(({ prompts }) => prompts[n].points)
    return new Set(all).size > 1 ? Math.max(...all) : Infinity
  })
  for (let i = 0; i < order.length; i += BESIDE) tables.push(order.slice(i, i + BESIDE))
  return tables.map((some, i) => ({
    title: i ? 'More of the catch' : `The catch in dive ${number(round)}`,
    says: i ? '' : 'What everyone answered, round by round.',
    columns: ['Round', ...some.map(({ by }) => ({ person: by }))],
    table: [
      [
        'Score',
        ...some.map((dive) => ({
          column: [
            { text: total(dive), as: 'strong' },
            { text: metres(total(dive)), as: 'note' },
            dive.changed && {
              text: `Changed ${time(dive.changed)}`,
              as: 'note',
            },
          ],
        })),
      ],
      ...ROUNDS.map((n) => [
        `${n + 1}`,
        ...some.map(({ id, by, prompts }) => {
          const { answer, points } = prompts[n]
          const says = [
            points,
            points === 100 ? 'One in a krillion' : points === best[n] && 'Best',
            by !== me && mine && same(answer, mine.prompts[n].answer) && 'Same as you',
          ]
          return {
            marked: points === best[n],
            about: { list: 'dives', id, row: n },
            column: [
              { text: answer || 'No answer', as: answer ? 'strong' : 'note' },
              {
                text: says.filter((part) => part !== false && part !== undefined).join(' · '),
                as: 'note',
                dot: points > 0 ? color(points) : '',
              },
            ],
          }
        }),
      ]),
    ],
  }))
}

// The screenshots ------------------------------------------------------------

/** The line below a result, such as "-3,700m". The marks at the right are the sea's own. */
const DEPTH = /^[-–−]?\s?(\d{1,2}[,. ]?\d{3}|\d{2,3})\s?m$/i
const OTHERS = /other players/i

/** The dive number and the score, if they are in the picture. */
const readResult = (lines) => {
  const dive = lines.map(({ text }) => /dive\s*#\s*(\d+)/i.exec(text)).find(Boolean)
  if (!dive && !lines.some(({ text }) => /better than|deeper/i.test(text))) return {}
  const below = lines.find(({ text, x }) => x < 0.6 && DEPTH.test(text))
  const metres = below && Number(DEPTH.exec(below.text)[1].replace(/\D/g, ''))
  return {
    dive: dive && Number(dive[1]),
    score: metres > 0 && metres % 10 === 0 && metres <= 7000 ? metres / 10 : null,
  }
}

/** The answers under "The catch": a question, then the answer with its points. */
const readCatch = (lines) => {
  // Small letters on waves: NAME can come out as NANE.
  const asks = lines.filter(({ text }) => /^[NM]A[NM]E /.test(text))
  if (!asks.length) return []
  const gaps = asks.slice(1).map(({ y }, i) => y - asks[i].y)
  const apart = gaps.length ? gaps.slice().sort((a, b) => a - b)[gaps.length >> 1] : 1
  // Digits at the left say which round it is, when the picture starts further down.
  const left = asks[0].x
  const near = (line, ask) =>
    line.y > ask.y && line.y < Math.min(ask.y + apart, asks[asks.indexOf(ask) + 1]?.y ?? 1)
  // A question that couldn't be read leaves a larger gap.
  const place = (ask) =>
    gaps
      .slice(0, asks.indexOf(ask))
      .reduce((at, gap) => at + Math.max(1, Math.round(gap / apart)), 0)
  const from = asks.flatMap((ask) =>
    lines
      .filter((line) => near(line, ask) && line.x < left - 0.05 && /^[1-7]$/.test(line.text))
      .map(({ text }) => Number(text) - 1 - place(ask)),
  )
  const first = from.length && from.every((at) => at === from[0]) ? Math.max(0, from[0]) : 0
  const rounds = []
  for (const ask of asks) {
    const inside = lines.filter((line) => near(line, ask))
    const answer = inside.find(
      ({ text, x }) => Math.abs(x - left) < 0.03 && /[\p{L}\d]/u.test(text) && !OTHERS.test(text),
    )
    const points = inside
      .filter(({ text, x }) => x > left + 0.3 && /^\d{1,3}(\s*\D)?$/.test(text))
      .sort((a, b) => b.x - a.x)[0]
    const none = !answer || /^no answer/i.test(answer.text)
    rounds[first + place(ask)] = {
      answer: none ? '' : answer.text.slice(0, 60),
      // Without an answer it's 0. Otherwise they have to look.
      points: points ? parseInt(points.text, 10) : none ? 0 : '',
    }
  }
  return ROUNDS.map((n) => rounds[n] ?? null)
}

const readDive = (pictures, { round }) => {
  const results = pictures.map(readResult)
  const dive = results.map(({ dive }) => dive).find(Boolean)
  const score = results.map(({ score }) => score).find(Boolean) ?? null
  if (dive && dive !== number(round)) return `That’s dive ${dive}. Today’s is ${number(round)}.`
  const prompts = pictures.map(readCatch).find((rounds) => rounds.length) ?? []
  const count = prompts.filter(Boolean).length
  if (!count) {
    if (!dive && score === null) return 'That doesn’t look like a dive in Krillion.'
    return { keep: score, says: 'Now paste the one with your answers.' }
  }
  return {
    fill: { prompts },
    keep: score,
    says: count < ROUNDS.length ? `Found ${count} of 7 rounds. Type in the rest.` : '',
  }
}

const checkDive = (dive, data, score) => {
  const sum = total(dive)
  if (score === null || score === undefined)
    return { good: `That makes ${sum} points, ${metres(sum)} down` }
  if (score === sum)
    return { good: `The rounds match your score: ${sum} points, ${metres(sum)} down` }
  return `The rounds make ${sum} points, but your screenshot says ${score}. Fix a round, or remove the picture.`
}

app({
  format: 1,
  name: 'Krillion',
  round: { every: 'day', at: '00:00', in: 'America/New_York' },
  data: {
    dives: {
      list: {
        prompts: {
          rows: 'Rounds',
          one: 'Round',
          count: 7,
          of: {
            answer: { text: 'Answer', max: 60, optional: true },
            points: { number: 'Points', min: 0, max: 100 },
          },
        },
      },
      each: 1,
      see: 'added',
      shows: 'who',
      change: 'owner',
      one: 'dive',
    },
  },
  // Behind the same seal as the dives.
  chat: { name: 'Answers', follows: 'dives' },
  // Once a day, when everyone is in or the day has closed.
  post: { says: 'Today’s dive is open', about: 'dives' },
  forms: {
    dive: {
      adds: 'dives',
      title: 'Add your dive',
      says: 'Type your answers and what each was worth.',
      send: 'Share dive',
      fix: 'Fix your dive',
      pictures: 'Paste your two screenshots from Krillion.',
      reads: readDive,
      check: checkDive,
    },
  },
  view: (data) => {
    const { where, me, round, dives } = data
    const [mine] = dives.mine
    const sealed = round.open && !mine
    // Someone new isn't waited for by the others, but can always dive.
    const waiting = sealed ? [me, ...dives.waiting.filter((by) => by !== me)] : dives.waiting
    const all = dives.who.length + waiting.length
    if (where === 'line') {
      if (!dives.who.length) return { text: 'Nobody has dived yet', waits: sealed }
      if (!waiting.length) return { text: 'Everyone’s in' }
      return { text: `${dives.who.length} of ${all} dived`, waits: sealed }
    }
    const count = `${dives.who.length} of ${all}`
    const name = {
      earlier: `Dive ${number(round)}`,
      says: round.open
        ? `${count} have dived`
        : all
          ? `Closed · ${count} dived`
          : 'Closed · Nobody dived',
    }
    // The message comes when someone has dived.
    if (where === 'card')
      return dives.who.length ? card(data, sealed) : [{ text: 'Nobody dived', as: 'title' }]
    const play = { button: 'Play Krillion', link: 'https://krillion.io' }
    const sceneNow = depths(data, waiting, sealed)
    const add = { button: 'Add my dive', form: 'dive', main: true }
    // The same part as below, so that everyone sinks from here when it opens.
    if (sealed)
      return [{ start: [name], tabs: [{ tab: 'Depth', parts: [sceneNow] }], end: [play, add] }]
    if (!dives.all.length) return [{ row: [name] }, sceneNow]
    return [
      {
        start: [name],
        tabs: [
          { tab: 'Depth', parts: [sceneNow] },
          { tab: 'Catch', parts: catches(data) },
        ],
        end: [
          round.open && { button: 'Fix my dive', form: 'dive', id: mine.id },
          round.open && play,
        ],
      },
    ]
  },
})
