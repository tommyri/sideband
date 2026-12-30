import { expect, it } from 'vitest'
import type { ListRules } from './file'
import { names, sealOf } from './seal'

const at = (day: number, hour: number) => new Date(2026, 11, day, hour).getTime()
const seal = (see: string, more: Partial<Parameters<typeof sealOf>[0]> = {}) =>
  sealOf({
    rules: { see, one: 'dive', list: {} } as unknown as ListRules,
    round: { day: '2026-12-30', opens: at(30, 6), closes: at(31, 6), open: true },
    app: 'Krillion',
    added: ['Mina', 'Owen'],
    changing: false,
    weekly: false,
    now: at(30, 12),
    time: {
      clock: new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit' }),
      weekday: new Intl.DateTimeFormat('en', { weekday: 'long' }),
    },
    ...more,
  })

it('says who can see it, from the rules', () => {
  expect(seal('added')).toMatchObject({
    first: 'Only people who have added theirs can see it',
    second: 'Opens for everyone tomorrow at 06:00',
    steps: [{ who: 'Mina and Owen' }, { when: 'Today' }, { when: '06:00' }],
  })
  expect(seal('added', { added: [] }).steps![0]!.who).toBe('Nobody yet')
  expect(seal('added', { added: null }).steps![0]!.who).toBe('Those who are in')
  expect(seal('added', { now: at(31, 1) }).second).toBe('Opens for everyone today at 06:00')
  expect(seal('added', { now: at(28, 1), weekly: true })).toMatchObject({
    second: 'Opens for everyone Thursday at 06:00',
    steps: [{}, { when: 'This week' }, {}],
  })
  expect(seal('closed').steps).toHaveLength(2)
  expect(seal('owner')).toMatchObject({ first: 'Only you can see it' })
  expect(seal('everyone').first).toBe('Everyone who can use Krillion can see it')
})

it('says that others have seen what changes, only when they can have', () => {
  const changed = { first: 'Others have already seen your dive' }
  expect(seal('added', { changing: true })).toMatchObject(changed)
  expect(seal('everyone', { changing: true })).toMatchObject(changed)
  expect(seal('added', { changing: true, added: [] })).not.toMatchObject(changed)
  expect(seal('closed', { changing: true })).not.toMatchObject(changed)
})

it('writes names as a sentence', () => {
  expect(names(['Mina'])).toBe('Mina')
  expect(names(['Mina', 'Owen', 'Alex'])).toBe('Mina, Owen and Alex')
  expect(names(['Mina', 'Owen', 'Alex', 'Noah', 'Kim'])).toBe('Mina, Owen and 3 others')
})
