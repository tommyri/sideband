import { expect, it } from 'vitest'
import type { StatsReview } from '../../../lib/generated/StatsReview'
import { dateWords } from '../words'
import { hoursOf, scenesOf, spanOf, tell, traits } from './story'

const hour = 60 * 60_000
const words = dateWords(
  new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit', hourCycle: 'h23' }),
)
const member = (name: string) => ({ server: 'night', id: name, name })
const review = (
  summary: Partial<StatsReview['summary']> = {},
  rest: Partial<StatsReview> = {},
): StatsReview => ({
  period: '2027-H1',
  year: null,
  firstMonth: '2027-01',
  lastMonth: '2027-06',
  voiceFrom: null,
  missed: false,
  night: null,
  traits: [],
  summary: {
    current: false,
    towers: Array.from({ length: 6 }, (_, i) => ({ friends: i * hour, alone: 0, messages: 0 })),
    friends: 0,
    alone: 0,
    days: 1,
    friendsBefore: null,
    people: [],
    week: Array.from({ length: 7 }, () => Array<number>(24).fill(0)),
    talked: 0,
    heard: 0,
    night: null,
    fullest: null,
    streak: null,
    speech: null,
    home: null,
    lastOut: 0,
    firstIn: 0,
    messages: 0,
    words: 0,
    replies: 0,
    files: 0,
    links: 0,
    gifs: 0,
    messageDays: 0,
    messagesBefore: null,
    emoji: [],
    loved: [],
    fan: null,
    cheered: null,
    replyBuddy: null,
    shared: 0,
    mostViewers: 0,
    watched: 0,
    watchedDays: 0,
    favourite: null,
    ...summary,
  },
  ...rest,
})
const lines = (...args: Parameters<typeof tell>) => tell(...args).lines.filter(Boolean)

it('leaves out scenes without enough, and the review with too few', () => {
  const chat = { messages: 60, emoji: [{ text: '🔥', server: null, count: 10 }] }
  expect(scenesOf(review(chat))).toEqual([])
  const wordsmith = [{ kind: 'wordsmith' as const, amount: 600, of: 0 }]
  expect(scenesOf(review(chat, { traits: wordsmith }))).toEqual([
    'cover',
    'chat',
    'emoji',
    'you',
    'end',
  ])
  const voice = {
    friends: 3 * hour,
    people: [{ member: member('Mina'), together: hour, pair: 0 }],
    home: { name: 'Green Room', server: 'Night Shift', time: 2 * hour },
  }
  expect(scenesOf(review(voice))).toEqual(['cover', 'time', 'people', 'week', 'room', 'end'])
})

it('is shorter for someone who was new', () => {
  expect(spanOf(review(), words)).toEqual({
    range: 'January to June',
    title: 'first half\nof 2027',
    end: 'That was your first half',
  })
  const from = (firstMonth: string) => spanOf(review({}, { firstMonth }), words)
  expect(from('2027-05')).toMatchObject({
    range: 'May and June',
    title: 'first\ntwo months',
    end: 'Those were your first two months',
  })
  expect(from('2027-02').title).toBe('first\nfive months')
  expect(from('2027-06')).toMatchObject({ range: 'June', title: 'first\nmonth' })
  const late = review({}, { voiceFrom: '2027-05-08' })
  expect(hoursOf(late)).toEqual([
    { month: '2027-5', time: 4 * hour },
    { month: '2027-6', time: 5 * hour },
  ])
})

it('only says what it knows', () => {
  const people = [{ member: member('Mina'), together: 90 * 60_000, pair: 0 }]
  expect(lines('people', review({ people }), words)).toEqual(['1 h 30 min together'])
  const home = { name: 'Green Room', server: 'Night Shift', time: hour }
  const fullest = { amount: 14, day: '2027-01-01', lastDay: null, until: null, room: 'Lounge' }
  expect(lines('room', review({ home, fullest }), words)).toEqual(['In Green Room, on Night Shift'])
  expect(
    lines('room', review({ home, fullest: { ...fullest, room: 'Green Room' } }), words),
  ).toEqual(['In Green Room, on Night Shift', 'At most 14 people at once, on Friday 1 January'])
  const night = (names: string[], others: number) =>
    lines(
      'night',
      review({}, { night: { from: 0, until: 60, people: names.map(member), others } }),
      words,
    )
  expect(night(['Mina'], 0)).toEqual(['With Mina'])
  expect(night(['Mina', 'Owen'], 0)).toEqual(['With Mina and Owen'])
  expect(night(['Mina', 'Owen', 'Jules'], 1)).toEqual(['With Mina, Owen, Jules and 1 other'])
  expect(tell('shares', review({ shared: 2 * hour }), words)).toMatchObject({
    headline: '2 h\nshared',
  })
  const week = Array.from({ length: 7 }, () => Array<number>(24).fill(hour))
  expect(tell('week', review({ week }), words).headline).toBe('All week\nlong')
})

it('gives the numbers behind what someone is', () => {
  expect(traits.lastOut.why({ kind: 'lastOut', amount: 37, of: 124 })).toEqual([
    'You turned off the lights 37 times,',
    'on 3 of every 10 evenings',
  ])
  expect(traits.host.why({ kind: 'host', amount: 30, of: 30 })[1]).toBe('on almost every evening')
  expect(traits.nightOwl.why({ kind: 'nightOwl', amount: 30 * hour, of: 100 * hour })).toEqual([
    '30 h with friends after midnight,',
    '30% of all of it',
  ])
  expect(traits.wordsmith.why({ kind: 'wordsmith', amount: 1200, of: 0 })).toEqual([
    'You wrote 1,200 messages,',
    'without a word in voice',
  ])
})
