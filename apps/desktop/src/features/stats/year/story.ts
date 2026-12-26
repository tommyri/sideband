import type { StatsReview } from '../../../lib/generated/StatsReview'
import type { StatsTrait } from '../../../lib/generated/StatsTrait'
import type { StatsTraitKind } from '../../../lib/generated/StatsTraitKind'
import type { StatsYear } from '../../../lib/generated/StatsYear'
import {
  counts,
  hoursOf,
  FEWEST,
  HOUR,
  ofTen,
  percent,
  round,
  tell as tellHalf,
  traits,
  worth,
  type Told,
} from '../review/story'
import { windowSize } from '../skyline'
import {
  dateOf,
  days,
  least,
  nameOf,
  nonStop,
  number,
  shortDuration,
  times,
  type DateWords,
} from '../words'

/** The scenes in order: one train ride, from snow to New Year. */
export const order = [
  'cover',
  'time',
  'people',
  'days',
  'night',
  'rooms',
  'talk',
  'chat',
  'emoji',
  'shares',
  'you',
  'end',
] as const
export type Scene = (typeof order)[number]
export type YearReview = StatsReview & { year: StatsYear }

/** The scenes that this member gets. None when there is too little to tell. */
export function scenesOf(review: StatsReview): Scene[] {
  const { summary } = review
  const { room, ...half } = worth(review)
  const enough = { ...half, days: summary.days >= 10, rooms: room, talk: summary.talked >= HOUR }
  const scenes = order.filter((scene) => enough[scene])
  return scenes.length - 2 >= FEWEST ? scenes : []
}

/** What the review covers. It is shorter for someone who was new. */
export function spanOf({ firstMonth, lastMonth, summary }: StatsReview, words: DateWords) {
  const year = lastMonth.slice(0, 4)
  const first = words.month(firstMonth)
  const last = words.month(lastMonth)
  const months = 12 - dateOf(firstMonth).getMonth()
  const range = summary.current
    ? `${first} until today`
    : months === 1
      ? last
      : `${first} ${months === 2 ? 'and' : 'to'} ${last}`
  if (months === 12) return { range, title: year, end: `That was your ${year}` }
  if (months === 1) return { range, title: 'first\nmonth', end: 'That was your first month' }
  const title = `first\n${counts[months]} months`
  return { range, title, end: `Those were your first ${counts[months]} months` }
}

/** The month with the most time, if there is more than one. */
export function mostMonth({ summary }: StatsReview) {
  const hours = summary.towers.map((tower) => tower.friends)
  if (hours.filter((time) => time >= least).length < 2) return null
  return hours.indexOf(Math.max(...hours))
}
/** The windows of one month's carriage. */
export const PANES = { columns: 3, rows: 5 }
/** What one lit window in it stands for. */
export const unitOf = (review: StatsReview) =>
  windowSize(Math.max(...hoursOf(review).map(({ time }) => time)), PANES.columns, true, PANES.rows)
export const monthOf = ({ lastMonth }: StatsReview, month: number) =>
  `${lastMonth.slice(0, 4)}-${month + 1}`

/** How long the ticket's own number was, for each thing a member can be. */
const facts: Record<StatsTraitKind, (trait: StatsTrait) => [string, string]> = {
  nightOwl: ({ amount }) => ['After midnight', round(amount)],
  earlyBird: ({ amount }) => ['Before noon', round(amount)],
  host: ({ amount }) => ['First to arrive', times(amount)],
  lastOut: ({ amount }) => ['Lights out', times(amount)],
  storyteller: ({ amount, of }) => ['Of the talking', percent(amount, of)],
  listener: ({ amount, of }) => ['Listened', round(of - amount)],
  showrunner: ({ amount }) => ['Shared', round(amount)],
  regular: ({ amount }) => ['There on', days(amount)],
  wordsmith: ({ amount }) => ['Messages', number(amount)],
}

/** What stands at the bottom of the ticket. */
export function ticketFacts({ traits: [first, second], year }: YearReview, words: DateWords) {
  const lines: [string, string][] = []
  if (first) lines.push(facts[first.kind](first))
  if (year.latest !== null) lines.push(['Latest', words.time(year.latest)])
  if (second) lines.push(['Also', traits[second.kind].name])
  return lines
}

/** The day with the most time, and where it is in the year. */
export function biggestDay({ days }: StatsYear) {
  const time = Math.max(...days)
  return { time, index: days.indexOf(time) }
}

/** Those who were there after the first, for beside the buttons. */
export function thenOf({ summary }: StatsReview) {
  const [, second, third, ...rest] = summary.people
  if (!second) return null
  const name = (friend: typeof second) => `${nameOf(friend.member)}, ${round(friend.together)}`
  return (
    `Then ${name(second)}` +
    (third ? `, and ${name(third)}` : '') +
    '.' +
    (rest.length ? ` ${number(rest.length)} more came by.` : '')
  )
}

function shareOf(talked: number, heard: number) {
  const share = talked / Math.max(1, talked + heard)
  if (share < 0.05) return `${percent(talked, talked + heard)} of all talk was yours`
  const text = ofTen(talked, talked + heard, 'minute')
  const few = /^[1a]/.test(text)
  return `${text[0]!.toUpperCase()}${text.slice(1)} of talk ${few ? 'was' : 'were'} yours`
}

/** What each scene says. The emoji itself is not in the headline. */
export function tell(
  scene: Scene,
  review: YearReview,
  words: DateWords,
  half?: StatsReview | null,
): Told {
  const { summary, year } = review
  const { people, friends, friendsBefore, home, fullest, speech } = summary
  switch (scene) {
    case 'cover': {
      const { title, range } = spanOf(review, words)
      return {
        kicker: 'Year in review',
        headline: `Your ${title}`,
        lines: [
          `${range}, across all your servers.`,
          summary.current
            ? 'Still counting. The last days are added by New Year.'
            : 'Only you can see this.',
        ],
      }
    }
    case 'time': {
      const more = friendsBefore === null ? 0 : friends - friendsBefore
      const most = mostMonth(review)
      return {
        kicker: 'Time with friends',
        headline: round(friends),
        lines: [
          more >= HOUR ? `${round(more)} more than the year before` : nonStop(friends),
          most !== null && `Most of it in ${words.month(monthOf(review, most))}`,
        ],
      }
    }
    case 'people': {
      const [first] = people
      const months = year.people.filter((member) => member)
      const { server, id } = first?.member ?? {}
      const own = months.filter((member) => member?.server === server && member?.id === id)
      return {
        kicker: 'Your people',
        headline: first ? nameOf(first.member) : '',
        lines: [
          `${round(first?.together ?? 0)} together` +
            (first && first.pair >= least ? `, ${round(first.pair)} just the two of you` : ''),
          months.length > 1 &&
            own.length > 0 &&
            `Most with you in ${own.length} of ${months.length} months`,
        ],
      }
    }
    case 'days':
      return {
        kicker: 'Your days',
        headline: days(summary.days),
        lines: ['With friends. Every star is one of them.'],
      }
    case 'rooms':
      return {
        kicker: 'Your home station',
        headline: home?.name ?? '',
        lines: [
          round(home?.time ?? 0) + (home?.server ? ` on ${home.server}` : ''),
          // Only when that was in this room.
          fullest &&
            fullest.room === home?.name &&
            `At most ${number(fullest.amount)} people at once, on ${words.day(fullest.day)}`,
        ],
      }
    case 'talk':
      return {
        kicker: 'You talked for',
        headline: round(summary.talked),
        lines: [
          shareOf(summary.talked, summary.heard),
          speech &&
            `Longest without a pause: ${shortDuration(speech.amount)}` +
              (speech.room ? `, in ${speech.room}` : ''),
        ],
      }
    case 'you': {
      const [first] = review.traits
      const [earlier] = half?.traits ?? []
      return {
        kicker: 'Your ticket says',
        headline: first ? traits[first.kind].name : '',
        lines: [
          ...(first ? traits[first.kind].why(first) : []),
          earlier && earlier.kind !== first?.kind && `In July it said ${traits[earlier.kind].name}`,
        ],
      }
    }
    case 'end':
      return {
        kicker: summary.current ? 'Almost there' : `Next stop, ${Number(review.period) + 1}`,
        headline: spanOf(review, words).end,
        lines: [],
      }
    // The same words as in July.
    default:
      return tellHalf(scene, review, words)
  }
}
