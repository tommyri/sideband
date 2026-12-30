// What an app can and can't do, in words (#87). Sideband writes this from the
// rules in the file, which the server keeps to. The author can't change it.
import type { ListRules, Rules } from '../../apps/file'

export interface Power {
  title: string
  text: string
}

export const POSTS = 'Post in one channel'
/** The server waits when the post would tell something. */
const closesFirst = (list?: ListRules) => list?.see === 'closed' || list?.shows !== 'who'

export function can({ data, post }: Rules): Power[] {
  const lists = Object.values(data ?? {})
  const powers: Power[] = []
  if (post)
    powers.push({
      title: POSTS,
      text: closesFirst(data?.[post.about])
        ? 'When the round closes.'
        : 'When everyone’s in or the round closes.',
    })
  if (lists.some(({ see }) => see === 'added' || see === 'closed'))
    powers.push({
      title: 'Keep answers sealed',
      text: 'Nobody reads them early, not even admins.',
    })
  if (lists.some(({ see }) => see === 'everyone'))
    powers.push({
      title: 'Share what members add',
      text: 'With everyone who can use it.',
    })
  if (lists.some(({ see }) => see === 'owner'))
    powers.push({
      title: 'Keep things for one member',
      text: 'Only the one who added them sees them.',
    })
  if (!lists.length)
    powers.push({ title: 'Show its own room', text: 'It keeps nothing that members do.' })
  return powers
}

export const CANT: Power[] = [
  {
    title: 'Read chat, voice or files',
    text: 'It only gets what members add in it, and their names.',
  },
  { title: 'Use the internet', text: 'It can’t send anything out of Sideband.' },
]

/** What the new version asks for that the old one didn't. */
export function asksAnew(old: Rules, now: Rules): Power[] {
  const had = new Set(can(old).map(({ title }) => title))
  return can(now).filter(({ title }) => !had.has(title))
}
