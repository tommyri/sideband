import type { StatsReview } from '../../../lib/generated/StatsReview'
import type { StatsTrait } from '../../../lib/generated/StatsTrait'
import type { StatsTraitKind } from '../../../lib/generated/StatsTraitKind'
import { windowSize } from '../skyline'
import {
  busiestPart,
  dateOf,
  duration,
  least,
  nameOf,
  nonStop,
  number,
  pages,
  days,
  times,
  type DateWords,
} from '../words'

/** The scenes in order: one night, from dusk to sunrise. */
export const order = [
  'cover',
  'time',
  'people',
  'week',
  'night',
  'room',
  'chat',
  'emoji',
  'shares',
  'you',
  'end',
] as const
export type Scene = (typeof order)[number]

export const HOUR = 60 * 60_000
/** With fewer scenes between the first and the last, there is no review. */
export const FEWEST = 3

/** Whether there is enough for a scene to be worth it. */
export function worth({ summary, night, traits }: StatsReview): Record<Scene, boolean> {
  const { friends, people, home, messages, emoji, watched, shared } = summary
  return {
    cover: true,
    time: friends >= 3 * HOUR,
    people: (people[0]?.together ?? 0) >= HOUR,
    week: friends >= 3 * HOUR,
    night: !!night && (summary.night?.amount ?? 0) >= HOUR,
    room: (home?.time ?? 0) >= HOUR,
    chat: messages >= 50,
    emoji: (emoji[0]?.count ?? 0) >= 10,
    shares: Math.max(watched, shared) >= HOUR,
    you: traits.length > 0,
    end: true,
  }
}

/** The scenes that this member gets. None when there is too little to tell. */
export function scenesOf(review: StatsReview): Scene[] {
  const enough = worth(review)
  const scenes = order.filter((scene) => enough[scene])
  return scenes.length - 2 >= FEWEST ? scenes : []
}

/** Time with friends in each month, from the first one with voice. */
export function hoursOf({ summary, firstMonth, voiceFrom }: StatsReview) {
  const first = dateOf(voiceFrom ?? firstMonth).getMonth()
  return summary.towers.slice(first).map((tower, i) => ({
    month: `${firstMonth.slice(0, 4)}-${first + i + 1}`,
    time: tower.friends,
  }))
}
/** What one lit window in the towers stands for. */
export const unitOf = (review: StatsReview) =>
  windowSize(Math.max(...hoursOf(review).map(({ time }) => time)), 4, true)

/** Months in words, for someone who was new. */
export const counts = 'no one two three four five six seven eight nine ten eleven'.split(' ')

/** What the review covers. It is shorter for someone who was new. */
export function spanOf({ firstMonth, lastMonth }: StatsReview, words: DateWords) {
  const months = dateOf(lastMonth).getMonth() - dateOf(firstMonth).getMonth() + 1
  const [first, last] = [words.month(firstMonth), words.month(lastMonth)]
  const range = months === 1 ? last : `${first} ${months === 2 ? 'and' : 'to'} ${last}`
  if (months >= 6)
    return {
      range,
      title: `first half\nof ${lastMonth.slice(0, 4)}`,
      end: 'That was your first half',
    }
  if (months === 1) return { range, title: 'first\nmonth', end: 'That was your first month' }
  const title = `first\n${counts[months]} months`
  return { range, title, end: `Those were your first ${counts[months]} months` }
}

/** Long times in whole hours. The minutes only matter for short ones. */
export const round = (ms: number) =>
  ms >= 24 * HOUR ? `${number(Math.round(ms / HOUR))} h` : duration(ms)

export const percent = (amount: number, of: number) => `${Math.round((100 * amount) / of)}%`
/** Such as "3 of every 10 evenings". */
export function ofTen(amount: number, of: number, what: string) {
  const count = Math.round((10 * amount) / of)
  return count >= 10 ? `almost every ${what}` : `${count} of every 10 ${what}s`
}

type Trait = { name: string; also: string; why: (trait: StatsTrait) => string[] }
export const traits: Record<StatsTraitKind, Trait> = {
  nightOwl: {
    name: 'Night owl',
    also: 'Also a bit of a night owl',
    why: ({ amount, of }) => [
      `${round(amount)} with friends after midnight,`,
      `${percent(amount, of)} of all of it`,
    ],
  },
  earlyBird: {
    name: 'Early bird',
    also: 'Also a bit of an early bird',
    why: ({ amount, of }) => [
      `${round(amount)} with friends before noon,`,
      `${percent(amount, of)} of all of it`,
    ],
  },
  host: {
    name: 'Host',
    also: 'Also a good host',
    why: ({ amount, of }) => [
      `You were the first to arrive ${times(amount)},`,
      `on ${ofTen(amount, of, 'evening')}`,
    ],
  },
  lastOut: {
    name: 'Last one out',
    also: 'Also often the last one out',
    why: ({ amount, of }) => [
      `You turned off the lights ${times(amount)},`,
      `on ${ofTen(amount, of, 'evening')}`,
    ],
  },
  storyteller: {
    name: 'Storyteller',
    also: 'Also a bit of a storyteller',
    why: ({ amount, of }) => [
      `You did ${percent(amount, of)} of the talking,`,
      `${round(amount)} in all`,
    ],
  },
  listener: {
    name: 'Listener',
    also: 'Also a good listener',
    why: ({ amount, of }) => [
      `You did ${percent(amount, of)} of the talking,`,
      `and heard ${round(of - amount)} of everyone else`,
    ],
  },
  showrunner: {
    name: 'Showrunner',
    also: 'Also a bit of a showrunner',
    why: ({ amount, of }) => [
      `You shared your screen for ${round(amount)},`,
      `with ${round(of)} with friends in all`,
    ],
  },
  regular: {
    name: 'Regular',
    also: 'Also a regular',
    why: ({ amount, of }) => [
      `You were there on ${days(amount)},`,
      `${ofTen(amount, of, 'day')} since you began`,
    ],
  },
  wordsmith: {
    name: 'Wordsmith',
    also: 'Also a bit of a wordsmith',
    why: ({ amount, of }) => [
      `You wrote ${number(amount)} messages,`,
      of >= least ? `and were in voice for ${round(of)}` : 'without a word in voice',
    ],
  },
}

export type Told = {
  kicker: string
  headline: string
  lines: (string | null | undefined | false)[]
}

const list = (names: string[], others: number) => {
  const all = [...names, ...(others ? [others === 1 ? '1 other' : `${number(others)} others`] : [])]
  return all.length < 2 ? all.join('') : `${all.slice(0, -1).join(', ')} and ${all.at(-1)}`
}

/** What each scene says. The emoji itself is not in the headline. */
export function tell(scene: Scene, review: StatsReview, words: DateWords): Told {
  const { summary, night } = review
  const { people, streak, home, fullest, shared, watched, mostViewers, cheered } = summary
  switch (scene) {
    case 'cover': {
      const { title, range } = spanOf(review, words)
      return {
        kicker: 'Half-year review',
        headline: `Your ${title}`,
        lines: [`${range}, across all your servers.`, 'Only you can see this.'],
      }
    }
    case 'time':
      return {
        kicker: 'Time with friends',
        headline: round(summary.friends),
        lines: [
          nonStop(summary.friends),
          `On ${days(summary.days)}` +
            (streak && streak.amount > 1 ? `, ${number(streak.amount)} of them in a row` : ''),
        ],
      }
    case 'people': {
      const [first, ...rest] = people
      const others = rest.length
      return {
        kicker: 'Your people',
        headline: first ? nameOf(first.member) : '',
        lines: [
          `${duration(first?.together ?? 0)} together`,
          !!first && first.pair >= least && `${round(first.pair)} of it just the two of you`,
          !!others && `And ${number(others)} ${others === 1 ? 'other' : 'others'} came by`,
        ],
      }
    }
    case 'week': {
      const part = busiestPart(summary.week)
      const [from, to] = [part?.from ?? 0, part?.to ?? 0].map((hour) =>
        words.time((hour % 24) * 60),
      )
      const few = !!part && part.days.length <= 2
      return {
        kicker: 'Your week',
        headline: few ? part.days.join(' and\n') : 'All week\nlong',
        lines: [`Mostly between ${from} and ${to}`],
      }
    }
    case 'night':
      return {
        kicker: 'Your longest night',
        headline: duration(summary.night?.amount ?? 0),
        lines: [
          summary.night && words.weekday(summary.night.day),
          !!night?.people.length &&
            `With ${list(
              night.people.map((member) => member.name || 'someone'),
              night.others,
            )}`,
        ],
      }
    case 'room':
      return {
        kicker: 'Your home room',
        headline: round(home?.time ?? 0),
        lines: [
          `In ${home?.name}` + (home?.server ? `, on ${home.server}` : ''),
          // Only when that was in this room.
          fullest &&
            fullest.room === home?.name &&
            `At most ${number(fullest.amount)} people at once, on ${words.weekday(fullest.day)}`,
        ],
      }
    case 'chat': {
      const about = pages(summary.words)
      return {
        kicker: 'You wrote',
        headline: `${number(summary.messages)}\nmessages`,
        lines: [
          !!summary.words &&
            `${number(summary.words)} words` + (about ? `, a${about.slice(1)}` : ''),
        ],
      }
    }
    case 'emoji':
      return {
        kicker: 'Your emoji',
        headline: times(summary.emoji[0]?.count ?? 0),
        lines: [
          cheered &&
            `You cheer most for ${cheered.member.name || 'someone'}: ${number(cheered.amount)} reactions`,
        ],
      }
    case 'shares': {
      const viewers = mostViewers ? `for up to ${number(mostViewers)} at once` : ''
      if (watched < least)
        return {
          kicker: 'Screen sharing',
          headline: `${round(shared)}\nshared`,
          lines: [viewers && viewers.replace('for', 'For')],
        }
      return {
        kicker: 'Screen sharing',
        headline: `${round(watched)}\nwatched`,
        lines:
          shared >= least
            ? [`And ${round(shared)} of your own screen` + (viewers && ','), viewers]
            : [],
      }
    }
    case 'you': {
      const [first, second] = review.traits
      return {
        kicker: 'If the city had a name for you',
        headline: first ? traits[first.kind].name : '',
        lines: [
          ...(first ? traits[first.kind].why(first) : []),
          second && traits[second.kind].also,
        ],
      }
    }
    case 'end':
      return { kicker: 'Good morning', headline: spanOf(review, words).end, lines: [] }
  }
}
