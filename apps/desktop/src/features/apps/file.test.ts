import { expect, test } from 'vitest'
import { readApp } from './file'

const file = (more = {}) =>
  JSON.stringify({
    sideband: 1,
    app: JSON.stringify({
      version: '1.0',
      author: 'Mina',
      rules: { name: 'Krillion' },
      places: ['room'],
      code: 'app({})',
      ...more,
    }),
  })

test('a file becomes an app with addresses for its pictures', () => {
  expect(readApp(file({ icon: 'iVBORw0KGgo=', picture: '/9j/4AAQ' }))).toEqual({
    name: 'Krillion',
    version: '1.0',
    author: 'Mina',
    places: ['room'],
    code: 'app({})',
    rules: { name: 'Krillion' },
    icon: 'data:image/png;base64,iVBORw0KGgo=',
    picture: 'data:image/jpeg;base64,/9j/4AAQ',
  })
})

test('nothing but a picture gets an address', () => {
  for (const icon of ['PHN2Zz4=', 'iVBOR" onerror="', 7, 'https://example.com/a.png'])
    expect(readApp(file({ icon })).icon).toBeUndefined()
})

test('something else fails', () => {
  for (const text of ['', '{}', 'null', JSON.stringify({ app: '{}' }), file({ code: 1 })])
    expect(() => readApp(text)).toThrow()
})
