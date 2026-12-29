// Pip, an owl that gets hungry. Drawn from a description, with nothing but
// shapes: there is no picture file. Pip stands on 0, 0.
const HUNGRY_AFTER = 4 * 60 * 60 * 1000
const oval = (x, y, w, h, fill, more) => ({
  path: `M${-w} 0A${w} ${h} 0 1 1 ${w} 0A${w} ${h} 0 1 1 ${-w} 0Z`,
  x,
  y,
  fill,
  ...more,
})
/** The lower half of an oval, for hills and feathers. */
const bowl = (x, y, w, h, fill) => ({ path: `M${-w} 0A${w} ${h} 0 0 0 ${w} 0Z`, x, y, fill })
const both = (draw) => [-1, 1].flatMap(draw)

function owl(happy) {
  return [
    oval(0, 2, 92, 11, '#1f1a33', { fade: 0.35 }),
    both((side) => [
      [-15, 0, 15].map((toe) => ({ circle: 8, x: side * 34 + toe, y: -4, fill: '#f2a65a' })),
      { path: `M${side * 78} -226L${side * 26} -196L${side * 72} -158Z`, fill: '#5d4d95' },
    ]),
    oval(0, -106, 94, 104, '#7d6bb8'),
    oval(0, -72, 62, 64, '#cfc3ee'),
    [4, 3, 4, 3].map((count, row) =>
      Array.from({ length: count }, (_, i) =>
        bowl((i - (count - 1) / 2) * 25, -94 + row * 20, 9, 8, '#a996d8'),
      ),
    ),
    both((side) => [oval(side * 84, -92, 24, 62, '#5d4d95', { turn: side * -11 })]),
    both((side) => [{ circle: 43, x: side * 35, y: -148, fill: '#e9e2fb' }]),
    both((side) =>
      happy
        ? [
            { path: 'M-19 0A19 19 0 0 1 19 0', x: side * 35, y: -138, line: '#2a2342', thick: 6 },
            oval(side * 62, -122, 11, 7, '#f2a0b0'),
          ]
        : [
            { circle: 28, x: side * 35, y: -148, fill: '#ffcf70' },
            { circle: 18, x: side * 35 + 3, y: -144, fill: '#2a2342' },
            { circle: 5, x: side * 35 + 9, y: -139, fill: '#ffffff' },
            {
              path: 'M-30 0A30 30 0 0 1 30 0Z',
              x: side * 35,
              y: -148,
              turn: side * 9,
              fill: '#b3a3dd',
            },
          ],
    ),
    { path: 'M-12 -130L12 -130L0 -108Z', fill: '#f2a65a' },
  ].flat(3)
}

function room(top, high) {
  const [wx, wy, r] = high ? [-178, -280, 74] : [-170, -198, 58]
  const [sx, sy] = [104, high ? -244 : -176]
  const books = ['#e68b78', '#4fb3a5', '#ffcf70', '#8fb7e8', '#d38ab8']
  const wide = 1400
  return [
    Array.from({ length: 19 }, (_, i) => ({
      box: [74, 1000],
      x: -wide / 2 + i * 148,
      y: -1048,
      fill: '#443b69',
    })),
    { circle: r + 9, x: wx, y: wy, fill: '#a9795f' },
    { circle: r, x: wx, y: wy, fill: '#1b2350' },
    { circle: r * 0.27, x: wx + r * 0.32, y: wy - r * 0.3, fill: '#ffe9b8' },
    { circle: r * 0.22, x: wx + r * 0.21, y: wy - r * 0.36, fill: '#1b2350' },
    [
      [-0.6, -0.2],
      [-0.4, -0.12],
      [-0.13, -0.18],
      [-0.25, -0.05],
      [0.12, -0.42],
      [0.2, -0.15],
      [0.66, -0.12],
    ].map(([x, y]) => ({ circle: 2, x: wx + x * r, y: wy + y * r, fill: '#f4f0ff', fade: 0.85 })),
    {
      path: `M${-0.97 * r} ${0.25 * r}A${r} ${r} 0 0 0 ${0.97 * r} ${0.25 * r}Z`,
      x: wx,
      y: wy,
      fill: '#2d3b6e',
    },
    {
      path: `M${-0.83 * r} ${0.56 * r}A${r} ${r} 0 0 0 ${0.83 * r} ${0.56 * r}Z`,
      x: wx,
      y: wy,
      fill: '#24305c',
    },
    { box: [5, 2 * r], x: wx - 2.5, y: wy - r, fill: '#a9795f' },
    { box: [2 * r, 5], x: wx - r, y: wy - 2.5, fill: '#a9795f' },
    { box: [164, 8], x: sx, y: sy, fill: '#a9795f' },
    books.map((fill, i) => {
      const [w, h] = [
        [14, 46],
        [18, 54],
        [12, 42],
        [16, 50],
        [13, 45],
      ][i]
      return { box: [w, h], x: sx + [10, 26, 46, 60, 78][i], y: sy - h, fill }
    }),
    [-40, -14, 14, 40].map((turn) => ({
      path: 'M0 0C-12 -14 -10 -38 0 -44C10 -38 12 -14 0 0Z',
      x: sx + 130,
      y: sy - 22,
      turn,
      fill: '#6fc49a',
    })),
    { path: 'M-15 -24L15 -24L11 0L-11 0Z', x: sx + 130, y: sy, fill: '#e68b78' },
    Array.from({ length: 24 }, (_, i) => {
      const x = -768 + i * 64
      const y = top + (i % 2 ? 39 : 24)
      return [
        {
          path: `M${x} ${y - 8}Q${x + 32} ${i % 2 ? y - 12 : y + 6} ${x + 64} ${i % 2 ? y - 23 : y + 7}`,
          line: '#241f3b',
          thick: 1.6,
        },
        { circle: 15, x, y, fill: '#ffcf70', fade: 0.16 },
        { circle: 5, x, y, fill: ['#ffdf9f', '#ffb59f', '#bfe8dc'][i % 3] },
      ]
    }),
    { box: [2 * wide, 9], x: -wide, y: -57, fill: '#56486f' },
    { box: [2 * wide, 700], x: -wide, y: -48, fill: '#7a5560' },
    [1, 2, 3, 4, 5].map((i) => ({
      box: [2 * wide, 2],
      x: -wide,
      y: -48 + i * 28,
      fill: '#8a626a',
      fade: 0.7,
    })),
    oval(0, 6, 208, 36, '#4b7f9a'),
    oval(0, 6, 184, 29, '#72a9bd'),
    oval(0, 6, 162, 23, '#4b7f9a'),
  ].flat(2)
}

function dish(full, x) {
  const berries = [
    [-22, -31, 11],
    [0, -36, 12],
    [22, -31, 11],
    [-10, -44, 10],
    [12, -46, 10],
  ]
  return {
    id: 'bowl',
    x,
    y: 26,
    says: 'Berry bowl',
    more: full ? 'Full of berries' : 'Feed Pip',
    does: full ? null : 'feed',
    group: [
      full &&
        berries.flatMap(([x, y, r]) => [
          { circle: r, x, y, fill: '#e0607e' },
          { circle: r * 0.28, x: x - 3, y: y - 3, fill: '#ffb3c0' },
        ]),
      { path: 'M-44 -27L44 -27L29 0L-29 0Z', fill: '#4fb3a5' },
      oval(0, -27, 45, 6, '#7fd6c6'),
      !full && oval(0, -27, 38, 3.6, '#23495a'),
    ].flat(),
  }
}

/** Where people stand. After the first four, in two rows on each side. */
const SPOTS = [
  [-272, -26],
  [-196, 12],
  [240, -34],
  [316, 0],
]
const spot = (i, all) => {
  if (all <= SPOTS.length) return SPOTS[i]
  const [side, row, column] = [i % 2 ? 1 : -1, Math.floor(i / 2) % 2, Math.floor(i / 4)]
  return [side * (162 + column * 41), (row ? 15 : -51) + (column % 2 ? 4 : 0)]
}

const clock = (at) => new Date(at).toTimeString().slice(0, 5)
const DAY = 24 * 60 * 60 * 1000
const dayOf = (at, now) => {
  const days = Math.round(
    (new Date(now).setHours(0, 0, 0, 0) - new Date(at).setHours(0, 0, 0, 0)) / DAY,
  )
  return ['Today', 'Yesterday'][days] ?? new Date(at).toLocaleDateString('en', { weekday: 'long' })
}
/** Everything that happened, for the room. */
const diary = (log, now) => ({
  title: 'Latest',
  says: 'What everyone did with Pip.',
  columns: ['When', 'Who', 'What', 'Berries'],
  table: log.map(({ at, who, what, berries }) => [
    { text: `${dayOf(at, now)} ${clock(at)}`, as: 'note' },
    { person: who },
    what,
    berries,
  ]),
})
/** What happened today, for beside chat. */
const today = (log, now) => {
  const rows = log.filter(({ at }) => dayOf(at, now) === 'Today')
  return (
    rows.length > 0 && {
      title: 'Today',
      table: rows.map(({ at, who, what, berries }) => [
        { person: who },
        berries ? 'Fed Pip' : what,
        clock(at),
      ]),
    }
  )
}

app({
  view: ({ where, now, fed, by, note, members, log }) => {
    const happy = now - fed < HUNGRY_AFTER
    if (where === 'line') return { text: happy ? 'Full and happy' : 'Hungry', waits: !happy }
    const people = where === 'room' ? members : []
    const time = clock(fed)
    const status = happy ? note || `Fed at ${time} by ${by}.` : `Nobody has fed Pip since ${time}.`
    const shows = {
      room: [-350, -385, 700, 449],
      card: [-498, -251, 996, 315],
      beside: [-224, -320, 449, 384],
    }[where]
    const scene = {
      title: 'Pip’s attic',
      says: happy ? 'Pip is full and happy.' : 'Pip is hungry and the bowl is empty.',
      shows,
      color: '#3b335c',
      scene: [
        ...room(shows[1], where !== 'card'),
        ...owl(happy),
        dish(happy, people.length > 4 ? 88 : 150),
        ...people.map(({ id }, i) => {
          const [x, y] = spot(i, people.length)
          return { person: id, id, x, y, wide: people.length > 4 ? 28 : 38, moves: 'enter' }
        }),
      ],
    }
    const title = { text: happy ? 'Pip is full and happy' : 'Pip is hungry', as: 'title' }
    const feed = { button: 'Feed Pip', does: 'feed', main: !happy }
    const play = { button: 'Play', does: 'play' }
    const words = { text: status, as: 'note' }
    if (where === 'room')
      return [
        {
          tabs: [
            { tab: 'Attic', parts: [scene] },
            { tab: 'Diary', parts: [diary(log, now)] },
          ],
          end: [words, feed, play],
        },
      ]
    if (where === 'card') return [scene, { row: [{ column: [title, words] }, !happy && feed] }]
    return [scene, title, words, { row: [feed, play] }, today(log, now)]
  },
  actions: {
    feed: ({ now, fed, me, log }) =>
      now - fed < HUNGRY_AFTER
        ? [{ set: 'note', to: 'Pip was just fed, and is full.' }]
        : [
            { set: 'fed', to: now },
            { set: 'by', to: me },
            { set: 'note', to: 'You fed Pip just now.' },
            { set: 'log', to: [{ at: now, who: me, what: 'Dinner', berries: 5 }, ...log] },
          ],
    play: ({ now, me, log }) => [
      { set: 'log', to: [{ at: now, who: me, what: 'Played with a ball' }, ...log] },
    ],
  },
})
