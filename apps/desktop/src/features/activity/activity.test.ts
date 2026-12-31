import { expect, it } from 'vitest'
import type { MemberView } from '../../lib/generated/MemberView'
import { clearsAt, played, playingToo } from './text'

it('ends today in the night, also after midnight', () => {
  const at = (day: number, hour: number) => new Date(2026, 11, day, hour, 30).getTime()
  const end = (day: number) => new Date(2026, 11, day, 4).getTime()
  expect(clearsAt('today', at(30, 21))).toBe(end(31))
  expect(clearsAt('today', at(31, 2))).toBe(end(31))
  expect(clearsAt('halfHour', 1000)).toBe(1000 + 30 * 60_000)
  expect(clearsAt('never')).toBeNull()
})

it('says how long a game has been open', () => {
  const minutes = (n: number) => played(0, n * 60_000)
  expect([-5, 0.5, 42, 60, 125].map(minutes)).toEqual(['', '', '42 min', '1 h', '2 h 5 min'])
})

it('names the others in the same game, you first', () => {
  const member = (id: string, activity: string, gameSince?: number) =>
    ({ id, username: id, displayName: '', activity, gameSince }) as MemberView
  const mina = member('mina', 'Hades II', 1)
  const too = (...others: MemberView[]) => playingToo(mina, [mina, ...others], 'me')
  expect(too(member('owen', 'Celeste', 1), member('sol', 'Hades II'))).toBe('')
  expect(too(member('owen', 'Hades II', 1))).toBe('owen is playing it too')
  expect(too(member('me', 'Hades II', 1))).toBe('You are playing it too')
  expect(too(member('owen', 'Hades II', 1), member('me', 'Hades II', 1))).toBe(
    'You and owen are playing it too',
  )
  const many = ['a', 'b', 'c', 'd'].map((id) => member(id, 'Hades II', 1))
  expect(too(...many)).toBe('a, b and 2 others are playing it too')
})
