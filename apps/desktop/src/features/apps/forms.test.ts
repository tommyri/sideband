import { expect, it } from 'vitest'
import type { Data } from './check'
import type { Rules } from './file'
import { asText, randomId, readForm, readFound, readTyped, readVerdict, startsWith } from './forms'

const rules = {
  name: 'Krillion',
  data: {
    dives: {
      list: {
        dive: { number: 'Dive', min: 1 },
        prompts: {
          rows: 'Rounds',
          one: 'Round',
          count: 2,
          of: {
            answer: { text: 'Answer', max: 5, optional: true },
            points: { number: 'Points', min: 0, max: 100 },
          },
        },
      },
      see: 'added',
    },
    jobs: {
      list: {
        what: { text: 'What' },
        done: { yes: 'Done' },
        hours: { number: 'Hours', decimals: 1, optional: true },
        items: { rows: 'Items', once: 'name', of: { name: { text: 'Name' } } },
      },
      see: 'everyone',
    },
  },
} as unknown as Rules
const read = (form: Data) => readForm(form, rules, 'form')
const why = (form: Data) => {
  try {
    read(form)
  } catch (error) {
    return (error as Error).message
  }
  return 'accepted'
}

it('reads a form, with what the author left out', () => {
  const form = read({ adds: 'dives', title: 'Add', check: true })
  expect(form).toMatchObject({ list: 'dives', adds: true, send: 'Share', fix: 'Add', checks: true })
  expect(form.asks.map(([name]) => name)).toEqual(['dive', 'prompts'])
  expect(read({ changes: 'jobs', title: 'Done?', asks: ['done'] })).toMatchObject({ adds: false })
})

it('says what is wrong with a form', () => {
  expect(why(null)).toBe('forms.form must be a form.')
  expect(why({ adds: 'dives', big: 1 })).toBe('forms.form can’t have “big”.')
  expect(why({ title: 'A' })).toBe('forms.form needs a list, in either adds or changes.')
  expect(why({ adds: 'toString', title: 'A' })).toBe(
    'forms.form: there is no list called toString.',
  )
  expect(why({ adds: 'dives' })).toBe('forms.form needs a title.')
  expect(why({ adds: 'dives', title: 'A', asks: ['dive', 'x'] })).toBe(
    'forms.form.asks: there is no such field in dives.',
  )
  expect(why({ adds: 'dives', title: 'A', asks: ['dive'] })).toBe(
    'forms.form.asks needs prompts, because it must be filled in.',
  )
})

it('reads what is typed, and says what is wrong where it is', () => {
  const { asks } = read({ adds: 'dives', title: 'A' })
  const empty = startsWith(asks)
  expect(empty).toEqual({
    dive: '',
    prompts: [
      { answer: '', points: '' },
      { answer: '', points: '' },
    ],
  })
  expect(readTyped(asks, empty).problems).toEqual([
    { at: 'dive', says: 'Dive must be filled in.', empty: true },
    { at: 'prompts.0.points', says: 'Round 1: Points must be filled in.', empty: true },
    { at: 'prompts.1.points', says: 'Round 2: Points must be filled in.', empty: true },
  ])
  const typed = {
    dive: ' 168 ',
    prompts: [
      { answer: ' Shrek ', points: '30' },
      { answer: '', points: '0' },
    ],
  }
  const item = {
    dive: 168,
    prompts: [
      { answer: 'Shrek', points: 30 },
      { answer: null, points: 0 },
    ],
  }
  expect(readTyped(asks, typed)).toEqual({ item, problems: [] })
  // Fixing starts with what is there.
  expect(startsWith(asks, item)).toEqual({
    dive: '168',
    prompts: [
      { answer: 'Shrek', points: '30' },
      { answer: '', points: '0' },
    ],
  })
  expect(asText(asks, typed)).toBe(
    'Dive: 168\nRounds:\n1. Answer: Shrek, Points: 30\n2. Answer: , Points: 0',
  )
  const wrong = {
    dive: '0',
    prompts: [
      { answer: 'Fiona!', points: '101' },
      { answer: '👋👋👋👋👋', points: '1.5' },
    ],
  }
  expect(readTyped(asks, wrong).problems.map(({ says }) => says)).toEqual([
    'Dive must be at least 1.',
    'Round 1: Answer can have 5 characters.',
    'Round 1: Points must be from 0 to 100.',
    'Round 2: Points must be a whole number.',
  ])
})

it('reads switches, decimals and rows that can’t repeat', () => {
  const { asks } = read({ adds: 'jobs', title: 'A' })
  expect(startsWith(asks)).toEqual({ what: '', done: false, hours: '', items: [{ name: '' }] })
  const typed = { what: 'Cook', done: true, hours: '1,5', items: [{ name: 'a' }, { name: 'a' }] }
  expect(readTyped(asks, typed)).toEqual({
    item: { ...typed, hours: 1.5 },
    problems: [{ at: 'items.1.name', says: 'Items 2: the same as one above.', empty: false }],
  })
  const says = (more: object) => readTyped(asks, { ...typed, items: [], ...more }).problems[0]!.says
  expect(says({})).toBe('Add at least one to Items.')
  expect(says({ hours: '1.55' })).toBe('Hours can have 1 decimal.')
  expect(says({ hours: '1e3' })).toBe('Hours must be a number.')
})

it('reads what an app says about it', () => {
  expect(readVerdict(null)).toBeNull()
  expect(readVerdict('Wrong')).toEqual({ good: false, says: 'Wrong' })
  expect(readVerdict({ good: 'Fine' })).toEqual({ good: true, says: 'Fine' })
  expect(() => readVerdict(true)).toThrow('A check must return')
})

it('makes ids as the server writes them', () => {
  const ids = Array.from({ length: 50 }, randomId)
  expect(new Set(ids).size).toBe(50)
  for (const id of ids) expect(id).toMatch(/^[0-7][0-9A-HJKMNP-TV-Z]{25}$/)
})

it('fills in what an app found in pictures', () => {
  const form = read({ adds: 'dives', title: 'A', reads: true })
  expect(form.pictures).toBe('Paste a picture')
  expect(read({ adds: 'dives', title: 'A', reads: false, pictures: 'No' }).pictures).toBe('')
  const typed = {
    dive: '7',
    prompts: [
      { answer: 'Old', points: '1' },
      { answer: 'Kept', points: '2' },
    ],
  }
  const found = (answer: Data) => readFound(answer, form.asks, typed)
  expect(found({ fill: { prompts: [{ answer: '', points: 30 }] }, keep: 175 })).toEqual({
    typed: {
      dive: '7',
      prompts: [
        { answer: '', points: '30' },
        { answer: 'Kept', points: '2' },
      ],
    },
    says: '',
    bad: false,
    kept: 175,
  })
  // What it couldn't use changes nothing.
  expect(found({ fill: { dive: [1], prompts: 'x', other: 1 } }).typed).toEqual(typed)
  expect(found('Wrong day')).toEqual({ typed, says: 'Wrong day', bad: true, kept: null })
  expect(found(null)).toEqual({ typed, says: '', bad: false, kept: null })
  expect(() => found({ fills: {} })).toThrow('reads must return')
  expect(() => found({ fill: 1 })).toThrow('reads must return')

  const jobs = read({ adds: 'jobs', title: 'A' })
  const items = [{ name: 'a' }, { name: 'b' }]
  expect(
    readFound({ fill: { items, done: true } }, jobs.asks, startsWith(jobs.asks)).typed,
  ).toEqual({ what: '', done: true, hours: '', items })
})
