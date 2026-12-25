// The made-up October 2027 from the approved design of Your stats.
const min = 60_000
const server = 'night'
const member = (id, name) => ({ server, id, name })
const mina = member('mina', 'Mina')
const owen = member('owen', 'Owen')
const jules = member('jules-b', 'Jules')
const time = (hours, minutes = 0) => (hours * 60 + minutes) * min

const october = {
  1: 185, 2: 240, 3: 60, 5: 95, 6: 50, 8: 210, 9: 145, 12: 75, 13: 45, 14: 90, 15: 265, 16: 400,
  17: 80, 18: 35, 19: 110, 20: 65, 21: 55, 23: 190, 26: 40, 29: 150, 30: 205,
} // prettier-ignore
const november = {
  2: 18, 3: 9, 5: 31, 6: 44, 7: 52, 8: 12, 10: 22, 11: 8, 13: 61, 14: 78, 15: 20, 17: 15, 18: 26,
  20: 49, 21: 66, 22: 11, 24: 19, 25: 7, 27: 38, 28: 26,
} // prettier-ignore

/** Rows are days from Monday, hours from 06:00. */
function week(days, year, month, chat) {
  const rows = Array.from({ length: 7 }, () => Array(24).fill(0))
  for (const [day, value] of Object.entries(days)) {
    const row = (new Date(year, month - 1, day).getDay() + 6) % 7
    let hour = row === 6 ? 15 : value < 60 ? 19 + (day % 3) : row === 4 || row === 5 ? 21 : 20
    for (let left = chat ? value * 2.2 : value; left > 0; left -= 60, hour++)
      rows[row][(hour - 6) % 24] += chat ? Math.min(60, left) : Math.min(60, left) * min
  }
  return rows
}
const moment = (amount, day, more) => ({
  amount,
  day,
  lastDay: null,
  until: null,
  room: null,
  ...more,
})
/** A message in the room chat of the browser tests. */
const loved = (name, date, reactions) => ({
  server,
  channel: '01J00000000000000000000001',
  id: '01J123456789ABCDEFGHJKMNPR',
  name,
  direct: false,
  at: new Date(date).getTime(),
  reactions,
})
const none = {
  current: false,
  friends: 0,
  alone: 0,
  days: 0,
  friendsBefore: null,
  people: [],
  talked: 0,
  heard: 0,
  night: null,
  fullest: null,
  streak: null,
  speech: null,
  home: null,
  lastOut: 0,
  firstIn: 0,
  messagesBefore: null,
  emoji: [],
  loved: [],
  shared: 0,
  mostViewers: 0,
  watched: 0,
  watchedDays: 0,
  favourite: null,
}
const others = (count) =>
  Array.from({ length: count }, (_, i) => ({
    member: member('other-' + i, 'Guest ' + (i + 1)),
    together: time(5) - i * 10 * min,
    pair: 0,
  }))
const month = {
  ...none,
  current: true,
  towers: Array.from({ length: 31 }, (_, i) => ({
    friends: (october[i + 1] ?? 0) * min,
    alone: i === 15 ? 20 * min : 0,
    messages: 3,
  })),
  friends: time(46, 30),
  alone: time(3, 10),
  days: 21,
  friendsBefore: time(41, 10),
  people: [
    { member: mina, together: time(31, 5), pair: time(6, 20) },
    { member: owen, together: time(24, 40), pair: time(2, 15) },
    { member: jules, together: time(17, 15), pair: time(1, 50) },
    { member: member('freya', 'Freya'), together: time(9, 20), pair: 0 },
    { member: member('ravi', 'Ravi'), together: time(6, 45), pair: time(0, 35) },
    ...others(9),
  ],
  week: week(october, 2027, 10),
  talked: time(9, 35),
  heard: time(15, 40),
  night: moment(time(6, 40), '2027-10-16', { until: 220 }),
  fullest: moment(9, '2027-10-15', { room: 'Green Room' }),
  streak: moment(10, '2027-10-12', { lastDay: '2027-10-21' }),
  speech: moment(252_000, '2027-10-19', { room: 'Green Room' }),
  home: { name: 'Green Room', server: 'Night Shift', time: time(31, 20) },
  lastOut: 7,
  firstIn: 4,
  messages: 1284,
  words: 9870,
  replies: 212,
  files: 12,
  links: 30,
  gifs: 9,
  messageDays: 27,
  emoji: ['🔥', '😂', '👍', '🎉'].map((text, i) => ({
    text,
    server: null,
    count: [84, 41, 30, 12][i],
  })),
  // The first one is gone.
  loved: [
    { ...loved('general', '2027-10-20T12:00', 14), id: 'gone' },
    loved('general', '2027-10-12T12:00', 11),
  ],
  fan: { member: mina, amount: 46 },
  cheered: { member: owen, amount: 39 },
  replyBuddy: { member: jules, amount: 58 },
  shared: time(5, 20),
  mostViewers: 6,
  watched: time(12, 45),
  watchedDays: 11,
  favourite: { member: mina, amount: time(8, 10) },
}
const year = {
  ...month,
  towers: [38, 44, 51, 36, 29, 22, 14, 33, 41, 46.7, 0, 0].map((hours) => ({
    friends: hours * 60 * min,
    alone: 0,
    messages: 100,
  })),
  friends: time(354, 40),
  alone: time(22, 50),
  days: 214,
  friendsBefore: null,
}
const early = {
  ...none,
  towers: Array.from({ length: 30 }, (_, i) => ({
    friends: 0,
    alone: 0,
    messages: november[i + 1] ?? 0,
  })),
  week: week(november, 2026, 11, true),
  messages: 612,
  words: 4310,
  replies: 96,
  files: 11,
  links: 40,
  gifs: 7,
  messageDays: 20,
  messagesBefore: 541,
  loved: [loved('music', '2026-11-14T12:00', 7)],
  fan: { member: mina, amount: 19 },
  cheered: { member: owen, amount: 14 },
  replyBuddy: { member: jules, amount: 41 },
}
const page = (period, summary) => ({
  recording: true,
  missed: false,
  months: ['2026-11', '2027-09', '2027-10'],
  period,
  summary,
  voiceFrom: '2026-12-25',
  textFrom: null,
})

/** What `stats_page` answers for each period. The last month comes first. */
export const statsPages = {
  '2027-10': page('2027-10', month),
  '2027-09': page('2027-09', { ...month, current: false }),
  '2026-11': page('2026-11', early),
  2027: page('2027', year),
  2026: page('2026', { ...early, towers: early.towers.slice(0, 12) }),
}
export const noStats = {
  '': { ...page(null, null), months: [], voiceFrom: null },
}

/** January to June 2027 from the approved design of the half-year review. */
const evenings = [
  { 18: 1, 20: 1 },
  { 19: 2, 20: 3, 21: 1 },
  { 19: 1, 20: 2, 21: 1 },
  { 18: 1, 20: 2, 21: 2, 22: 1 },
  { 20: 2, 21: 4, 22: 4, 23: 4, 24: 3, 25: 1 },
  { 15: 1, 20: 3, 21: 4, 22: 4, 23: 4, 24: 3, 25: 2, 26: 1 },
  { 14: 1, 15: 2, 16: 1, 19: 1 },
]
export const review = {
  period: '2027-H1',
  year: null,
  firstMonth: '2027-01',
  lastMonth: '2027-06',
  voiceFrom: null,
  missed: false,
  night: { from: 1215, until: 260, people: [mina, owen, jules], others: 5 },
  traits: [
    { kind: 'lastOut', amount: 37, of: 124 },
    { kind: 'nightOwl', amount: time(58), of: time(220) },
  ],
  summary: {
    ...year,
    current: false,
    towers: year.towers.slice(0, 6),
    friends: time(220),
    days: 128,
    people: [
      { member: mina, together: time(128, 40), pair: time(31) },
      { member: owen, together: time(97, 5), pair: time(9) },
      { member: jules, together: time(74, 15), pair: time(6) },
      { member: member('freya', 'Freya'), together: time(41, 20), pair: 0 },
      { member: member('ravi', 'Ravi'), together: time(27, 30), pair: 0 },
      ...others(15),
    ],
    week: evenings.map((hours) =>
      Array.from({ length: 24 }, (_, hour) => time(hours[hour + 6] ?? 0)),
    ),
    night: moment(time(7, 55), '2027-03-13', { until: 260 }),
    fullest: moment(14, '2027-01-01', { room: 'Green Room' }),
    streak: moment(23, '2027-02-20', { lastDay: '2027-03-14' }),
    home: { name: 'Green Room', server: 'Night Shift', time: time(138) },
    lastOut: 37,
    messages: 7180,
    words: 43_800,
    loved: [loved('general', '2027-05-14T12:00', 17)],
    emoji: ['🔥', '😂', '👍', '🎉'].map((text, i) => ({
      text,
      server: null,
      count: [412, 236, 171, 58][i],
    })),
    fan: { member: mina, amount: 240 },
    cheered: { member: owen, amount: 210 },
    replyBuddy: { member: jules, amount: 301 },
    shared: time(27),
    mostViewers: 11,
    watched: time(72),
    watchedDays: 40,
    favourite: { member: mina, amount: time(44, 10) },
  },
}

/** The whole of 2027 from the approved design of the year in review. */
const freya = member('freya', 'Freya')
const monthHours = [38, 44, 51, 36, 29, 22, 14, 33, 41, 46.7, 44, 33.3]
const DAY = 86_400_000
function starDays() {
  const all = Array.from({ length: 365 }, (_, i) => {
    const at = Date.UTC(2027, 0, 1 + i)
    const date = new Date(at)
    const number = at / DAY + 719_163
    const party = [5, 6].includes(date.getUTCDay())
    const streak = at >= Date.UTC(2027, 2, 2) && at <= Date.UTC(2027, 2, 24)
    const summer = [5, 6].includes(date.getUTCMonth()) ? 0.25 : 0
    const biggest = at === Date.UTC(2027, 10, 27)
    return {
      i,
      biggest,
      rank: biggest || streak ? -1 : ((number * 7919) % 1000) / (party ? 1613 : 1000) + summer,
      much: Math.min(1, ((number * 31) % 7) / 7 + (party ? 0.5 : 0)),
    }
  })
  const days = Array(365).fill(0)
  for (const { i, much, biggest } of all.toSorted((a, b) => a.rank - b.rank).slice(0, 259))
    days[i] = biggest ? time(9, 5) : Math.max(5 * min, much * time(5))
  return days
}
const room = (name, server, hours) => ({ name, server, time: time(hours) })
const rooms = [
  room('Green Room', 'Night Shift', 290),
  room('Backstage', 'Night Shift', 74),
  room('Lobby', 'Friday Games', 41),
  room('Study hall', 'Norwegian CS', 27),
]
export const yearReview = {
  period: '2027',
  firstMonth: '2027-01',
  lastMonth: '2027-12',
  voiceFrom: null,
  missed: false,
  night: { from: 1190, until: 270, people: [mina, owen, jules], others: 6 },
  traits: [
    { kind: 'lastOut', amount: 82, of: 259 },
    { kind: 'nightOwl', amount: time(112), of: time(432) },
  ],
  year: {
    people: [mina, mina, mina, owen, mina, jules, freya, mina, owen, mina, mina, owen],
    days: starDays(),
    rooms,
    talk: monthHours.map((hours) => ({
      own: Math.round((hours * time(107)) / 432),
      heard: Math.round((hours * time(154)) / 432),
    })),
    latest: 335,
  },
  summary: {
    ...review.summary,
    towers: monthHours.map((hours) => ({ friends: hours * 60 * min, alone: 0, messages: 100 })),
    friends: time(432),
    days: 259,
    people: [
      { member: mina, together: time(268), pair: time(46) },
      { member: owen, together: time(203), pair: time(17) },
      { member: jules, together: time(155), pair: time(14) },
      { member: freya, together: time(88), pair: time(3) },
      ...others(30),
    ],
    talked: time(107),
    heard: time(154),
    night: moment(time(8, 40), '2027-11-27', { until: 270 }),
    streak: moment(23, '2027-03-02', { lastDay: '2027-03-24' }),
    speech: moment(363_000, '2027-02-18', { room: 'Backstage' }),
    home: rooms[0],
    lastOut: 82,
    messages: 14_620,
    words: 113_000,
    loved: [loved('music', '2027-08-06T12:00', 19)],
    emoji: ['🔥', '😂', '👍', '🎉'].map((text, i) => ({
      text,
      server: null,
      count: [861, 474, 349, 171][i],
    })),
    fan: { member: mina, amount: 486 },
    cheered: { member: owen, amount: 431 },
    replyBuddy: { member: jules, amount: 634 },
    shared: time(59),
    mostViewers: 11,
    watched: time(148),
    watchedDays: 110,
    favourite: { member: mina, amount: time(90) },
  },
}
