import { expect, it } from 'vitest'
import { timeFormats } from '../display/time'
import { windowSize } from './skyline'
import { busiest, dateWords, duration, nonStop, pages, shortDuration } from './words'

const hour = 60 * 60_000
const words = dateWords(timeFormats('24-hour').clock)

it('writes times like a person would', () => {
  expect(duration(400 * 60_000)).toBe('6 h 40 min')
  expect(duration(51 * hour)).toBe('51 h')
  expect(duration(1204 * hour + 60_000)).toBe('1,204 h 1 min')
  // Never "1 h 60 min".
  expect(duration(2 * hour - 1000)).toBe('2 h')
  expect(duration(1000)).toBe('1 min')
  expect(shortDuration(252_000)).toBe('4 min 12 s')
  expect(shortDuration(42_000)).toBe('42 s')
  expect(shortDuration(120_000)).toBe('2 min')
})

it('compares with days and books', () => {
  expect(nonStop(23 * hour)).toBeNull()
  expect(nonStop(24 * hour)).toBe('1 day without a break')
  expect(nonStop(354.7 * hour)).toBe('Almost 15 days without a break')
  expect(nonStop(30 * hour)).toBe('More than 1 day without a break')
  expect(pages(9870)).toBe('About 20 pages of a book')
  expect(pages(200)).toBeNull()
})

it('writes dates in English with the chosen clock', () => {
  expect(words.weekday('2027-10-16')).toBe('Saturday 16 October')
  expect(words.range('2027-10-12', '2027-10-21')).toBe('12–21 October')
  expect(words.range('2027-02-28', '2027-03-03')).toMatch(/^28 February\s–\s3 March$/)
  expect(words.shortMonth('2027-9')).toBe('Sep')
  expect([words.time(220), words.hour(24)]).toEqual(['03:40', '00'])
  const american = dateWords(timeFormats('12-hour').clock)
  expect(american.weekday('2027-10-16')).toBe('Saturday, October 16')
  expect(american.hour(21)).toMatch(/^9\sPM$/)
  // Other languages keep the sentence in English.
  const norwegian = dateWords(new Intl.DateTimeFormat('nb-NO', { timeStyle: 'short' }))
  expect(norwegian.monthYear('2027-10')).toBe('October 2027')
})

it('finds the busiest part of the week', () => {
  const week = (busy: [number, number, number][]) => {
    const rows = Array.from({ length: 7 }, () => Array<number>(24).fill(0))
    for (const [day, at, amount] of busy) rows[day]![at - 6] = amount
    return rows
  }
  expect(busiest(week([]), words)).toBeNull()
  expect(busiest(week([[4, 21, 5]]), words)).toBe('Mostly Friday, 19 to 22')
  const weekend = week([
    [4, 21, 5],
    [4, 23, 5],
    [5, 22, 9],
    [0, 10, 3],
  ])
  expect(busiest(weekend, words)).toBe('Mostly Friday and Saturday, 21 to 00')
  const evenly = week([0, 1, 2, 3].map((day) => [day, 20, 1]))
  expect(busiest(evenly, words)).toBe('Mostly 18 to 21')
})

it('fits the tallest tower', () => {
  const min = 60_000
  expect(windowSize(400 * min, 2, true)).toBe(15 * min)
  expect(windowSize(9 * hour, 2, true)).toBe(30 * min)
  expect(windowSize(51 * hour, 4, true)).toBe(hour)
  expect(windowSize(744 * hour, 4, true)).toBe(24 * hour)
  expect(windowSize(78, 2, false)).toBe(4)
  expect(windowSize(3, 2, false)).toBe(1)
  expect(windowSize(12_000, 4, false)).toBe(400)
})
