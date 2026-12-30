import { expect, test } from 'vitest'
import type { ListRules } from '../../apps/file'
import { asksAnew, can } from './powers'
import { nameIn, whyNot } from './problems'
import { sameChoices, sameRoles, takesAway, whoCanUse } from './words'

const rules = (...sees: ListRules['see'][]) => ({
  name: 'Krillion',
  data: Object.fromEntries(sees.map((see, i) => [`list${i}`, { list: {}, see }])),
})
const titles = (all: { title: string }[]) => all.map(({ title }) => title)

test('what an app can do comes from its rules', () => {
  expect(titles(can(rules('added', 'closed')))).toEqual(['Keep answers sealed'])
  expect(titles(can(rules('owner', 'everyone')))).toEqual([
    'Share what members add',
    'Keep things for one member',
  ])
  const post = { says: 'Open', about: 'list0' }
  const [posts] = can({ ...rules('added'), post })
  expect(posts).toEqual({ title: 'Post in one channel', text: 'When the round closes.' })
  const shown = { list0: { list: {}, see: 'added' as const, shows: 'who' as const } }
  expect(can({ name: 'Krillion', data: shown, post })[0]!.text).toMatch('everyone’s in or')
  expect(titles(can({ name: 'Clock' }))).toEqual(['Show its own room'])
})

test('another channel is another choice', () => {
  const choices = { roles: null, channel: 'general' }
  expect(sameChoices(choices, { ...choices })).toBe(true)
  expect(sameChoices(choices, { ...choices, channel: null })).toBe(false)
  expect(sameChoices(choices, { ...choices, roles: [] })).toBe(false)
})

test('an update tells what is new', () => {
  expect(asksAnew(rules('added'), rules('added', 'closed'))).toEqual([])
  expect(titles(asksAnew(rules('added'), rules('added', 'everyone')))).toEqual([
    'Share what members add',
  ])
})

test('who can use it, in words', () => {
  const known = [
    { id: 'a', name: 'Admin' },
    { id: 'm', name: 'Mod' },
    { id: 'g', name: 'Game night' },
  ]
  expect(whoCanUse(null, known)).toBe('Everyone can use it')
  expect(whoCanUse(['g', 'm'], known)).toBe('Mod and Game night can use it')
  expect(whoCanUse(['new'], known)).toBe('Certain roles can use it')
  expect(whoCanUse([], known)).toBe('Nobody can use it')
})

test('whether a choice is another one, and whether someone loses the app', () => {
  expect(sameRoles(['a', 'b'], ['b', 'a'])).toBe(true)
  expect(sameRoles(null, [])).toBe(false)
  expect(takesAway(null, ['a'])).toBe(true)
  expect(takesAway(['a'], ['a', 'b'])).toBe(false)
  expect(takesAway(['a'], ['b'])).toBe(true)
  expect(takesAway(['a'], null)).toBe(false)
})

test('a file that can’t be used says why', () => {
  expect(whyNot({ code: 'app_changed', message: 'x' })).toMatch('Ask for a new copy')
  expect(whyNot({ code: 'app_mistake', message: 'app.code is missing' })).toMatch(
    'app.code is missing',
  )
  expect(whyNot({ code: 'strange', message: 'The server is full.' })).toBe('The server is full.')
  const app = JSON.stringify({ app: JSON.stringify({ rules: { name: 'Krillion' } }) })
  expect(nameIn(app, 'file.sideband')).toBe('Krillion')
  for (const other of ['', '{}', 'null', '{"app":"null"}'])
    expect(nameIn(other, 'holiday.jpg')).toBe('holiday.jpg')
})
