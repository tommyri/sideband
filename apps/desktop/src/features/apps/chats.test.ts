import { expect, test } from 'vitest'
import { quoteOf } from './chats'
import type { Raw } from './check'
import type { Rules } from './file'

const rules: Rules = {
  name: 'Krillion',
  data: {
    dives: {
      list: {
        prompts: {
          rows: 'Rounds',
          one: 'Round',
          of: { answer: { text: 'Answer' }, points: { number: 'Points' } },
        },
      },
      see: 'added',
      one: 'dive',
    },
    tips: { list: { tip: { text: 'Tip' }, worth: { number: 'Worth' } }, see: 'everyone' },
  },
}
const data: Raw = {
  dives: {
    all: [
      {
        id: 'd1',
        by: 'mina',
        prompts: [
          { answer: 'Pavlova', points: 30 },
          { answer: '', points: 0 },
        ],
      },
    ],
  },
  tips: { all: [{ id: 't1', by: 'owen', tip: 'Birds', worth: null }] },
}
const quote = (list: string, id: string, row: number | null = null) =>
  quoteOf(rules, data, { list, id, row })

test('a message quotes what it is about in the words of the app', () => {
  expect(quote('dives', 'd1', 0)).toEqual({
    by: 'mina',
    what: 'Round 1',
    says: 'Pavlova',
    value: '30',
  })
  expect(quote('dives', 'd1', 1)).toEqual({ by: 'mina', what: 'Round 2', says: '', value: '0' })
  expect(quote('dives', 'd1')).toEqual({ by: 'mina', what: 'Dive', says: '', value: '' })
  expect(quote('tips', 't1')).toEqual({ by: 'owen', what: 'Entry', says: 'Birds', value: '' })
})

test('what is gone, or was never there, isn’t quoted', () => {
  for (const [list, id, row] of [
    ['dives', 'd2', 0],
    ['dives', 'd1', 7],
    ['guesses', 'd1', 0],
    ['tips', 't1', 0],
    ['toString', 'd1', 0],
  ] as const)
    expect(quote(list, id, row)).toBeNull()
})
