import type { MemberView } from '../../lib/generated/MemberView'

type Doing = Pick<MemberView, 'activity' | 'gameSince'>

export const activityText = ({ activity, gameSince }: Doing) =>
  gameSince === undefined ? activity : `Playing ${activity}`

/** When an activity clears, in the order of the menu. */
export const clearing = {
  halfHour: '30 minutes',
  hour: '1 hour',
  fourHours: '4 hours',
  today: 'Today',
  never: 'Until I clear it',
} as const
export type Clears = keyof typeof clearing

/** Hour of the night when "Today" ends, so a late evening stays one day. */
const DAY_ENDS = 4

/** The moment it clears, Unix milliseconds. `null` when only the member clears it. */
export function clearsAt(clears: Clears, now = Date.now()): number | null {
  const minutes = { halfHour: 30, hour: 60, fourHours: 240 }
  if (clears === 'never') return null
  if (clears !== 'today') return now + minutes[clears] * 60_000
  const end = new Date(now)
  if (end.getHours() >= DAY_ENDS) end.setDate(end.getDate() + 1)
  return end.setHours(DAY_ENDS, 0, 0, 0)
}

/** `42 min` or `1 h 5 min`. Empty in the first minute. */
export function played(since: number, now: number) {
  const minutes = Math.floor((now - since) / 60_000)
  if (minutes < 1) return ''
  const hours = Math.floor(minutes / 60)
  const rest = minutes % 60
  return [hours && `${hours} h`, rest && `${rest} min`].filter(Boolean).join(' ')
}

/** `A`, `A and B` or `A, B and C`. */
export const listed = (names: string[]) =>
  names.length < 2 ? (names[0] ?? '') : `${names.slice(0, -1).join(', ')} and ${names.at(-1)}`

/** Who else plays the same game: `Owen is playing it too`. */
export function playingToo(member: MemberView, members: MemberView[], own: string) {
  if (member.gameSince === undefined) return ''
  const others = members.filter(
    (m) => m.id !== member.id && m.gameSince !== undefined && m.activity === member.activity,
  )
  if (!others.length) return ''
  const names = others
    .sort((a, b) => Number(b.id === own) - Number(a.id === own))
    .map((m) => (m.id === own ? 'You' : m.displayName || m.username))
  const shown = names.length > 3 ? [...names.slice(0, 2), `${names.length - 2} others`] : names
  return `${listed(shown)} ${names.length > 1 || names[0] === 'You' ? 'are' : 'is'} playing it too`
}
