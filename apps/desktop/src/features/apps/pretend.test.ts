import { expect, test } from 'vitest'
import type { Data, Raw } from './check'
import type { AppFile, ListRules, Rules } from './file'
import { ME, openRound, pretend } from './pretend'

const NOW = Date.UTC(2026, 11, 29, 18, 0)
const app = (data: Record<string, ListRules>, round?: Rules['round']) =>
  pretend({ rules: { name: 'Krillion', data, round } } as AppFile, NOW)
interface List {
  all: (Raw & { id: string; by: string })[]
  mine: Raw[]
  count: number | null
  who: string[] | null
  waiting: string[] | null
}
const list = ({ data }: { data: Raw }, name: string) => data[name] as unknown as List
const daily = { every: 'day', at: '10:00', in: 'Europe/Oslo' } as const

test('friends have taken part, and Max hasn’t yet', () => {
  const world = app(
    {
      dives: {
        list: {
          score: { number: 'Score', min: 10, max: 20 },
          rounds: {
            rows: 'Rounds',
            count: 4,
            once: 'depth',
            of: { depth: { pick: 'Depth', choices: ['a', 'b', 'c', 'd'] } },
          },
        },
        see: 'added',
        shows: 'who',
        each: 1,
      },
    },
    daily,
  )
  const dives = list(world, 'dives')
  expect(dives.all.map(({ by }) => by)).toEqual(['pretend-robin', 'pretend-kim', 'pretend-sam', ME])
  expect(dives).toMatchObject({ count: 4, waiting: ['pretend-max'] })
  expect(dives.mine).toHaveLength(1)
  for (const { score, rounds } of dives.all) {
    expect(score).toBeGreaterThanOrEqual(10)
    expect(score).toBeLessThanOrEqual(20)
    expect(new Set((rounds as Raw[]).map(({ depth }) => depth)).size).toBe(4)
  }
})

test('what is sealed or someone else’s doesn’t show', () => {
  const world = app(
    {
      sealed: { list: { a: { text: 'Answer' } }, see: 'closed' },
      own: { list: { a: { text: 'Note' } }, see: 'owner', shows: 'count' },
    },
    daily,
  )
  expect(list(world, 'sealed')).toMatchObject({ count: null, who: null })
  expect(list(world, 'own')).toMatchObject({ count: 8, who: null })
  for (const name of ['sealed', 'own'])
    expect(list(world, name).all.every(({ by }) => by === ME)).toBe(true)
})

test('an entry points at one in a list that comes later', () => {
  const world = app({
    votes: { list: { for: { entry: 'Place', list: 'places' } }, see: 'everyone' },
    places: { list: { name: { text: 'Name' } }, see: 'everyone' },
  })
  const places = list(world, 'places').all.map(({ id }) => id)
  for (const vote of list(world, 'votes').all) expect(places).toContain(vote.for)
})

test('a press changes what is there, by the rules', () => {
  const world = app({
    games: {
      list: { name: { text: 'Game' }, done: { yes: 'Played', starts: false } },
      see: 'everyone',
      change: { done: 'anyone', name: 'owner' },
      each: 3,
    },
  })
  const other = list(world, 'games').all[0]!.id
  world.change([{ add: 'games', item: { name: 'Chess' } }])
  expect(list(world, 'games').all.at(-1)).toMatchObject({ name: 'Chess', done: false, by: ME })
  world.change([{ change: 'games', id: other, to: { done: true } }])
  expect(list(world, 'games').all[0]).toMatchObject({ done: true })
  const before = world.data
  const wrongs: Data[] = [
    [{ add: 'games', item: { name: 'One too many' } }],
    [{ change: 'games', id: other, to: { name: 'Mine now' } }],
    [{ change: 'games', id: 'gone', to: { done: true } }],
    // All of it or nothing.
    [
      { change: 'games', id: other, to: { done: false } },
      { remove: 'nothing', id: other },
    ],
  ]
  for (const wrong of wrongs) expect(() => world.change(wrong)).toThrow()
  expect(world.data).toEqual(before)
  world.change([{ remove: 'games', id: other }])
  expect(list(world, 'games').all.some(({ id }) => id === other)).toBe(false)
})

test('the round that is open is in the time zone of the rules', () => {
  expect(openRound(daily, NOW)).toEqual({
    day: '2026-12-29',
    opens: Date.UTC(2026, 11, 29, 9),
    closes: Date.UTC(2026, 11, 30, 9),
    open: true,
  })
  expect(openRound(daily, Date.UTC(2026, 11, 29, 8, 59))).toMatchObject({ day: '2026-12-28' })
  expect(openRound({ ...daily, every: 'week', on: 'friday' }, NOW)).toMatchObject({
    day: '2026-12-25',
    closes: Date.UTC(2027, 0, 1, 9),
  })
})
