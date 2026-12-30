import { expect, test } from 'vitest'
import type { AppUpdateView } from '../../lib/generated/AppUpdateView'
import { learn, nothingKnown, viewData, wantedChanges } from './shared'

const entry = (id: string, by: string, at: number, score = 1) => ({
  id,
  by,
  at,
  changed: null,
  item: { score },
})
const update = (more: Partial<AppUpdateView>): AppUpdateView => ({
  watchId: 1,
  reset: false,
  more: false,
  round: null,
  manager: null,
  lists: [],
  chat: null,
  ...more,
})
const rules = {
  name: 'Krillion',
  data: { dives: { list: { score: { number: 'Score' } }, see: 'added' as const } },
}

test('updates add up, and a reset starts over', () => {
  const first = learn(
    nothingKnown(),
    update({
      reset: true,
      manager: true,
      round: { day: '2026-12-29', opens: 1, closes: 2, open: true },
      lists: [
        {
          name: 'dives',
          entries: [entry('b', 'owen', 5), entry('a', 'mina', 5), entry('c', 'jules', 2)],
          removed: [],
          facts: { count: 3, who: ['mina'], waiting: null },
        },
      ],
    }),
  )
  expect(first.lists.dives!.entries.map(({ id }) => id)).toEqual(['c', 'a', 'b'])
  const next = learn(
    first,
    update({
      lists: [{ name: 'dives', entries: [entry('a', 'mina', 5, 9)], removed: ['c'], facts: null }],
    }),
  )
  expect(next).toMatchObject({ manager: true, round: { day: '2026-12-29' } })
  expect(next.lists.dives!.facts.count).toBe(3)
  const data = viewData(rules, next, 'mina')
  const mina = { id: 'a', by: 'mina', at: 5, changed: null, score: 9 }
  expect(data).toMatchObject({ me: 'mina', manager: true, round: { open: true } })
  expect(data.dives).toMatchObject({ all: [mina, { id: 'b' }], mine: [mina], count: 3 })
  // What came first stays as it was, since something may still show it.
  expect(first.lists.dives!.entries).toHaveLength(3)
  expect(learn(next, update({ reset: true })).lists).toEqual({})
})

test('an app has all its lists before anyone adds something', () => {
  expect(viewData(rules, nothingKnown(), 'mina')).toEqual({
    me: 'mina',
    manager: false,
    dives: { all: [], mine: [], count: null, who: null, waiting: null },
  })
})

test('an item can’t pretend that someone else added it', () => {
  const known = nothingKnown()
  known.lists.dives = {
    entries: [{ ...entry('a', 'owen', 1), item: { by: 'mina', id: 'z' } }],
    facts: { count: 1, who: null, waiting: null },
  }
  expect(viewData(rules, known, 'mina').dives).toMatchObject({
    all: [{ id: 'a', by: 'owen' }],
    mine: [],
  })
})

test('what a press leads to becomes changes for the server', () => {
  expect(wantedChanges(null)).toEqual([])
  expect(
    wantedChanges([
      { add: 'dives', item: { score: 3 } },
      { change: 'dives', id: 'a', to: { score: 4 } },
      { remove: 'dives', id: 'a' },
    ]),
  ).toEqual([
    { kind: 'add', list: 'dives', item: { score: 3 } },
    { kind: 'edit', list: 'dives', id: 'a', to: { score: 4 } },
    { kind: 'remove', list: 'dives', id: 'a' },
  ])
  // Only what comes first is what a form adds.
  const add = { add: 'dives', item: {} }
  expect(wantedChanges([add, add], 'MINE')).toEqual([
    { kind: 'add', list: 'dives', item: {}, id: 'MINE' },
    { kind: 'add', list: 'dives', item: {} },
  ])
  for (const wrong of [
    { add: 'dives' },
    [{ set: 'dives', to: 1 }],
    [{ add: 'dives', remove: 'dives', id: 'a' }],
    [{ add: 'dives' }],
    [{ change: 'dives', to: {} }],
    [{ remove: 'dives' }],
    [7],
  ])
    expect(() => wantedChanges(wrong)).toThrow()
})

test('the chat is here until a reset comes without it', () => {
  const first = learn(nothingKnown(), update({ reset: true, chat: 'c1' }))
  const later = learn(first, update({ manager: true }))
  expect(later.chat).toBe('c1')
  expect(learn(later, update({ reset: true })).chat).toBeNull()
})
