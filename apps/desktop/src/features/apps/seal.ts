// Who can see what someone shares in an app (#243). Sideband writes this from the
// rules that the server keeps, so an app can't promise something else. The words
// are approved: "Sealed data in apps · #243" in the FigCraft workspace.
import type { AppRoundView } from '../../lib/generated/AppRoundView'
import type { ListRules } from './file'

export interface Seal {
  first: string
  second: string
  /** Until when it is sealed, step by step. Only for something that opens later. */
  steps?: { when: string; who: string; detail: string }[]
}

/** The day and time something happens, as in "tomorrow at 06:00". */
function moment(
  at: number,
  now: number,
  clock: Intl.DateTimeFormat,
  day: { format(at: Date): string },
) {
  const midnight = (time: number) => new Date(time).setHours(0, 0, 0, 0)
  const days = Math.round((midnight(at) - midnight(now)) / 86_400_000)
  const time = clock.format(at)
  if (days <= 0) return `today at ${time}`
  return days === 1 ? `tomorrow at ${time}` : `${day.format(new Date(at))} at ${time}`
}

export function sealOf({
  rules: { see, one = 'entry' },
  round,
  app,
  added,
  changing,
  weekly,
  now,
  time,
}: {
  rules: ListRules
  round: AppRoundView | null
  app: string
  /** The others who have added theirs, by name. `null` when nobody may know. */
  added: string[] | null
  changing: boolean
  /** A round lasts a week, not a day. */
  weekly: boolean
  now: number
  time: { clock: Intl.DateTimeFormat; weekday: { format(at: Date): string } }
}): Seal {
  if (changing && (see === 'everyone' || (see === 'added' && added?.length)))
    return {
      first: `Others have already seen your ${one}`,
      second: 'They’ll see that you changed it, and when',
    }
  if (see === 'owner')
    return {
      first: 'Only you can see it',
      second: 'Moderators and the server’s owner can’t open it in Sideband',
    }
  if (see === 'everyone' || !round)
    return { first: `Everyone who can use ${app} can see it`, second: 'As soon as you share it' }
  const closes = time.clock.format(round.closes)
  const nobody = { when: 'Now', who: 'Only you', detail: 'Nobody else can see it yet' }
  const last = {
    when: closes,
    who: `Everyone who can use ${app}`,
    detail: `When the ${one} closes`,
  }
  const opens = `Opens for everyone ${moment(round.closes, now, time.clock, time.weekday)}`
  if (see === 'closed')
    return { first: 'Nobody else can see it yet', second: opens, steps: [nobody, last] }
  return {
    first: 'Only people who have added theirs can see it',
    second: opens,
    steps: [
      !added
        ? { when: 'Now', who: 'Those who are in', detail: 'They’ve added theirs' }
        : added.length
          ? { when: 'Now', who: names(added), detail: 'They’ve added theirs' }
          : { when: 'Now', who: 'Nobody yet', detail: 'You’re the first' },
      {
        when: weekly ? 'This week' : 'Today',
        who: 'Anyone who adds theirs',
        detail: 'As soon as they do',
      },
      last,
    ],
  }
}

/** "Mina, Owen and Jules", or "Mina, Owen and 4 others". */
export function names(all: string[]): string {
  const [shown, more] = all.length > 4 ? [all.slice(0, 2), all.length - 2] : [all, 0]
  if (more) return `${shown.join(', ')} and ${more} others`
  return shown.length < 2 ? shown.join('') : `${shown.slice(0, -1).join(', ')} and ${shown.at(-1)}`
}
