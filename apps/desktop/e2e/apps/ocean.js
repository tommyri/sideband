// A day of Krillion: everyone dives as deep as their answers were rare. It
// travels when a new score comes in.
const WATER = [
  '#3f9ea6',
  '#3392a0',
  '#277f93',
  '#216f88',
  '#1b607d',
  '#195471',
  '#174866',
  '#143c59',
  '#12324d',
  '#0f2a43',
  '#0d2238',
  '#0b1d30',
  '#0a1828',
]
const SKY = ['#7db9cf', '#9bc9d3', '#b9d9d6', '#dadeca', '#fbe3bd']
const RARE = { 10: '#c4d2dc', 30: '#4fd0e8', 85: '#b79bff', 100: '#ffcf70' }
/** How often someone can dive in a day. */
const ROUNDS = 9
const [WIDE, SURFACE, FLOOR, BOTTOM] = [1118, 160, 640, 760]
/** The top of a wave, and everything below it. */
const swell = (y, phase, height) => {
  let path = `M-800 ${y}`
  for (let i = 0; i < 32; i++) path += `q21 ${Math.sin(i + phase) * height * 2} 42 0t42 0`
  return path + 'V1500H-800Z'
}
const kelp = [40, 118, 310, 452, 640, 790, 915, 1070]
const krill = [
  [90, 610],
  [205, 540],
  [330, 655],
  [420, 575],
  [560, 630],
  [690, 560],
  [760, 668],
  [905, 605],
  [1010, 650],
  [1066, 545],
]

app({
  view: ({ dives, me, where }) => {
    const step = (WIDE - 126) / dives.length
    const divers = dives.map(({ id, name, rounds }, i) => {
      const score = rounds.reduce((sum, { points }) => sum + points, 0)
      return { id, name: id === me ? 'You' : name, rounds, score, x: 78 + step * (i + 0.5) }
    })
    if (where === 'line') return { text: `${divers.length} have dived today` }
    // The sea is as deep as the deepest dive, so everyone stays in the picture.
    const deepest = Math.max(500, ...divers.map(({ score }) => Math.ceil(score / 100) * 100))
    const depth = (points) => SURFACE + 14 + ((FLOOR - SURFACE - 14) * points) / deepest
    const marks = [0, 1, 2, 3, 4].map((i) => i * (deepest > 500 ? 200 : 100))
    const scene = {
      title: 'Today’s dive',
      says: divers.map(({ name, score }) => `${name}, ${score * 10} metres`).join('. ') + '.',
      shows: [0, 0, WIDE, BOTTOM],
      color: '#0a1828',
      scene: [
        { box: [2800, 700], x: -800, y: -600, fill: SKY[0] },
        SKY.map((fill, i) => ({ box: [2800, 60], x: -800, y: (i * SURFACE) / 5, fill })),
        { circle: 37, x: WIDE * 0.61, y: 96, fill: '#ffdf9f' },
        { path: 'M-800 128L0 128L100 99L224 138L335 125L470 166L-800 166Z', fill: '#6f9fae' },
        WATER.map((fill, i) => ({
          path: swell(SURFACE + ((BOTTOM - SURFACE) * i) / WATER.length, i * 1.7, i ? 5 : 2.5),
          fill,
        })),
        [
          [0.16, 60],
          [0.44, 96],
          [0.71, 70],
        ].map(([x, spread]) => ({
          path: `M0 0H26L${26 - spread} 310H${-40 - spread}Z`,
          x: WIDE * x,
          y: SURFACE + 5,
          fill: '#d8fff2',
          fade: 0.06,
        })),
        { path: swell(BOTTOM - 60, 2, 9), fill: '#0e2236' },
        kelp.map((x, i) => ({
          path: 'M0 0q8 -12 0 -24t0 -24t0 -24',
          x,
          y: BOTTOM - 12,
          size: 0.7 + (i % 3) * 0.25,
          line: '#123a42',
          thick: 6,
        })),
        { path: swell(BOTTOM - 26, 0.6, 5), fill: '#081320' },
        krill.map(([x, y]) => ({
          path: 'M0 2L4 0L9 1L13 5L12 8L10 5L5 4Z',
          x,
          y,
          fill: '#f29a86',
          fade: 0.45,
        })),
        marks
          .filter((mark) => mark < deepest)
          .flatMap((mark) => [
            { box: [WIDE - 70, 1], x: 70, y: depth(mark), fill: '#f2f5f6', fade: 0.09 },
            {
              label: `${(mark * 10).toLocaleString('en')} m`,
              x: 62,
              y: depth(mark),
              as: 'note',
              align: 'right',
            },
          ]),
        divers.map(({ id, rounds, x }) => {
          let total = 0
          const own = id === me
          return [
            own && {
              box: [step - 10, 900],
              x: x - step / 2 + 5,
              y: SURFACE + 8,
              round: 10,
              fill: '#f2f5f6',
              fade: 0.07,
            },
            { box: [14, 9], x: x - 7, y: SURFACE - 8, round: 4, fill: own ? '#ff766d' : '#f2f5f6' },
            rounds.map(({ answer, points }, i) => {
              const from = depth(total)
              total += points
              return (
                points > 0 && {
                  id: `${id} ${i}`,
                  box: [7, depth(total) - from - 2],
                  x: x - 3.5,
                  y: from + 1,
                  round: 3.5,
                  fill: RARE[points],
                  says: answer,
                  more: `Round ${i + 1}, ${points} points`,
                  moves: 'enter',
                }
              )
            }),
          ]
        }),
        divers.flatMap(({ id, score, x }) => [
          {
            person: id,
            id,
            x,
            y: depth(score) + 28,
            wide: 48,
            more: `${score * 10} metres`,
            moves: 'travel',
          },
        ]),
      ].flat(3),
    }
    const best = divers.reduce((a, b) => (b.score > a.score ? b : a))
    const words = `${best.name} dived deepest: ${best.score * 10} metres.`
    const mine = dives.find(({ id }) => id === me)
    const dive = mine?.rounds.length < ROUNDS && {
      button: 'Dive deeper',
      does: 'dive',
      main: true,
    }
    if (where === 'room') return [{ row: [{ text: words, as: 'note' }, dive] }, scene]
    return [
      scene,
      {
        row: [
          {
            column: [
              { text: 'Today’s dive', as: 'title' },
              { text: words, as: 'note' },
            ],
          },
          dive,
        ],
      },
    ]
  },
  actions: {
    dive: ({ dives, me }) => [
      {
        set: 'dives',
        to: dives.map((dive) =>
          dive.id === me && dive.rounds.length < ROUNDS
            ? { ...dive, rounds: [...dive.rounds, { answer: 'Wryneck', points: 85 }] }
            : dive,
        ),
      },
    ],
  },
})
