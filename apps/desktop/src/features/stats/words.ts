import { useMemo } from 'react'
import type { StatsMember } from '../../lib/generated/StatsMember'
import { useTime } from '../display/time'

const MINUTE = 60_000
/** Shorter times are not worth a mention. */
export const least = MINUTE

const plural = (count: number, one: string, more = one + 's') =>
  `${number(count)} ${count === 1 ? one : more}`
export const number = (count: number) => count.toLocaleString('en-US')
export const days = (count: number) => plural(count, 'day')
export const times = (count: number) => plural(count, 'time')
export const reactions = (count: number) => plural(count, 'reaction')
export const replies = (count: number) => plural(count, 'reply', 'replies')

/** The size of one window in a tower of time, such as "15 minutes". */
export const windowTime = (ms: number) =>
  ms < 60 * MINUTE ? `${ms / MINUTE} minutes` : plural(Math.round(ms / 60 / MINUTE), 'hour')
export const nameOf = (member: StatsMember) => member.name || 'Unknown member'

export function duration(ms: number) {
  const total = Math.max(1, Math.round(ms / MINUTE))
  const hours = Math.floor(total / 60)
  const minutes = total % 60
  if (!hours) return `${minutes} min`
  return `${number(hours)} h` + (minutes ? ` ${minutes} min` : '')
}

/** With seconds, for one turn to speak. */
export function shortDuration(ms: number) {
  const seconds = Math.round(ms / 1000)
  if (seconds >= 60 * 60) return duration(ms)
  if (seconds < 60) return `${seconds} s`
  return `${Math.floor(seconds / 60)} min` + (seconds % 60 ? ` ${seconds % 60} s` : '')
}

/** A long time in whole days, such as "Almost 15 days without a break". */
export function nonStop(ms: number) {
  const exact = ms / (24 * 60 * MINUTE)
  if (exact < 1) return null
  const near = Math.round(exact)
  const words =
    Math.abs(exact - near) < 0.05
      ? days(near)
      : exact % 1 >= 0.75
        ? `Almost ${days(near)}`
        : `More than ${days(Math.floor(exact))}`
  return `${words} without a break`
}

/** About 500 words fill a page. */
export function pages(words: number) {
  const count = Math.round(words / 500)
  return count ? `About ${plural(count, 'page')} of a book` : null
}

/** The start of a day, month or year such as `2027-10-16`, in local time. */
export function dateOf(text: string) {
  const [year = 0, month = 1, day = 1] = text.split('-').map(Number)
  return new Date(year, month - 1, day)
}

/** Dates in English sentences, in the order and clock the member uses. */
export function dateWords(clock: Intl.DateTimeFormat) {
  const { locale, hourCycle } = clock.resolvedOptions()
  const english = locale.startsWith('en') ? locale : 'en-GB'
  const format = (options: Intl.DateTimeFormatOptions) => new Intl.DateTimeFormat(english, options)
  const long = { day: 'numeric', month: 'long' } as const
  const day = format(long)
  const shortDay = format({ day: 'numeric', month: 'short' })
  const weekday = format({ weekday: 'long', ...long })
  const full = format({ ...long, year: 'numeric' })
  const month = format({ month: 'long' })
  const monthYear = format({ month: 'long', year: 'numeric' })
  // British English has "Sept".
  const short = new Intl.DateTimeFormat('en-US', { month: 'short' })
  const twelve = hourCycle === 'h12' || hourCycle === 'h11'
  const hours = new Intl.DateTimeFormat('en-US', { hour: 'numeric', hour12: true })
  return {
    day: (at: string | number) => day.format(typeof at === 'string' ? dateOf(at) : at),
    shortDay: (at: number) => shortDay.format(at),
    weekday: (at: string) => weekday.format(dateOf(at)).replace(/^(\w+day), (?=\d)/, '$1 '),
    full: (at: string) => full.format(dateOf(at)),
    month: (at: string) => month.format(dateOf(at)),
    monthYear: (at: string) => monthYear.format(dateOf(at)),
    shortMonth: (at: string) => short.format(dateOf(at)),
    range: (from: string, to: string) =>
      // Close up two days of one month.
      day.formatRange(dateOf(from), dateOf(to)).replace(/(\d)\s*–\s*(?=\d)/, '$1–'),
    /** `minutes` after midnight. */
    time: (minutes: number) => clock.format(new Date(2000, 0, 1, 0, minutes)),
    hour: (hour: number) =>
      twelve ? hours.format(new Date(2000, 0, 1, hour % 24)) : String(hour % 24).padStart(2, '0'),
  }
}
export type DateWords = ReturnType<typeof dateWords>

export function useDateWords() {
  const { clock } = useTime()
  return useMemo(() => dateWords(clock), [clock])
}

const weekdays = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday']
/** Hours in the part of a day that stands out. */
const STRETCH = 3

/** The days and the hour when most of it begins. Rows are days from Monday with
 * hours from 06:00. */
export function busiestPart(week: number[][]) {
  const totals = week.map((day) => day.reduce((sum, hour) => sum + hour, 0))
  const most = Math.max(...totals)
  if (!most) return null
  const busy = totals.flatMap((total, day) => (total >= most * 0.6 ? [day] : []))
  let start = 0
  let best = -1
  for (let from = 0; from <= 24 - STRETCH; from++) {
    const sum = busy.reduce(
      (total, day) =>
        total + week[day]!.slice(from, from + STRETCH).reduce((all, hour) => all + hour, 0),
      0,
    )
    if (sum > best) [start, best] = [from, sum]
  }
  return { days: busy.map((day) => weekdays[day]!), from: start + 6, to: start + 6 + STRETCH }
}

/** When most of it happens, in a few words. */
export function busiest(week: number[][], words: DateWords) {
  const part = busiestPart(week)
  if (!part) return null
  const hours = `${words.hour(part.from)} to ${words.hour(part.to)}`
  if (part.days.length > 2) return `Mostly ${hours}`
  return `Mostly ${part.days.join(' and ')}, ${hours}`
}
