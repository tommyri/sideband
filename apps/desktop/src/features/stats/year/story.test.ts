import { expect, it } from 'vitest'
import { yearReview } from '../../../../e2e/stats-fixture.mjs'
import type { StatsReview } from '../../../lib/generated/StatsReview'
import type { StatsYear } from '../../../lib/generated/StatsYear'
import { dateWords } from '../words'
import { describe as describePoster, posterOf, start } from './poster'
import { mostMonth, scenesOf, spanOf, tell, thenOf, ticketFacts, type YearReview } from './story'

const hour = 60 * 60_000
const words = dateWords(
  new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit', hourCycle: 'h23' }),
)
const whole = yearReview as YearReview
const review = (
  summary: Partial<StatsReview['summary']> = {},
  rest: Partial<StatsReview> = {},
  year: Partial<StatsYear> = {},
): YearReview => ({
  ...whole,
  ...rest,
  summary: { ...whole.summary, ...summary },
  year: { ...whole.year, ...year },
})
const lines = (...args: Parameters<typeof tell>) => tell(...args).lines.filter(Boolean)

it('needs ten days for the days and an hour of talk for talking', () => {
  expect(scenesOf(whole)).toHaveLength(12)
  const scenes = scenesOf(review({ days: 9, talked: hour - 1 }))
  expect(scenes).not.toContain('days')
  expect(scenes).not.toContain('talk')
  expect(scenes).toContain('rooms')
})

it('has nothing to show with fewer than three scenes in between', () => {
  const little = review(
    {
      friends: hour,
      days: 2,
      people: [],
      night: null,
      home: null,
      talked: 0,
      emoji: [],
      watched: 0,
      shared: 0,
    },
    { night: null, traits: [] },
  )
  expect(scenesOf(little)).toEqual([])
})

it('names the months of someone who was new', () => {
  const from = (firstMonth: string, current = false) =>
    spanOf(review({ current }, { firstMonth }), words)
  expect(from('2027-01')).toEqual({
    range: 'January to December',
    title: '2027',
    end: 'That was your 2027',
  })
  expect(from('2027-10')).toMatchObject({
    range: 'October to December',
    title: 'first\nthree months',
  })
  expect(from('2027-11').range).toBe('November and December')
  expect(from('2027-12')).toMatchObject({ range: 'December', end: 'That was your first month' })
  expect(from('2027-10', true).range).toBe('October until today')
})

it('compares only with more time than the year before', () => {
  const { friends } = whole.summary
  expect(lines('time', whole, words)[0]).toBe('18 days without a break')
  expect(lines('time', review({ friendsBefore: friends - 38 * hour }), words)[0]).toBe(
    '38 h more than the year before',
  )
  expect(lines('time', review({ friendsBefore: friends + hour }), words)[0]).toBe(
    '18 days without a break',
  )
  expect(mostMonth(review({ towers: [{ friends: hour, alone: 0, messages: 0 }] }))).toBeNull()
})

it('counts the months with the first friend', () => {
  expect(lines('people', whole, words)[1]).toBe('Most with you in 7 of 12 months')
  const [mina, owen, jules] = whole.summary.people
  expect(thenOf(review({ people: [mina!, owen!, jules!] }))).toBe(
    'Then Owen, 203 h, and Jules, 155 h.',
  )
  expect(thenOf(review({ people: [mina!] }))).toBeNull()
})

it('mentions July only when it said something else', () => {
  const july = (kind: 'nightOwl' | 'lastOut') =>
    ({ ...whole, traits: [{ kind, amount: 1, of: 2 }] }) as StatsReview
  expect(lines('you', whole, words, july('nightOwl'))).toContain('In July it said Night owl')
  expect(lines('you', whole, words, july('lastOut')).join()).not.toContain('July')
  expect(lines('you', whole, words, null).join()).not.toContain('July')
  expect(ticketFacts(whole, words)).toEqual([
    ['Lights out', '82 times'],
    ['Latest', '05:35'],
    ['Also', 'Night owl'],
  ])
})

it('puts names of others on the picture only when asked', () => {
  const text = describePoster(posterOf(whole, 'Alex', start))
  expect(text).toContain('Alex’s 2027')
  for (const name of ['Mina', 'Owen', 'Green Room', 'Night Shift']) expect(text).not.toContain(name)
  const all = posterOf(whole, 'Alex', { me: false, friends: true, rooms: true })
  expect(all.title).toBe('2027')
  expect(all.facts.slice(0, 2)).toEqual([
    ['Most with', 'Mina'],
    ['Home room', 'Green Room'],
  ])
})

it('leaves out what is not there from the picture', () => {
  const chat = review(
    { friends: 0, people: [], night: null, home: null },
    { night: null, traits: [] },
  )
  expect(posterOf(chat, 'Alex', { me: true, friends: true, rooms: true })).toEqual({
    title: 'Alex’s 2027',
    loud: '14,620',
    under: 'messages',
    facts: [],
  })
})
