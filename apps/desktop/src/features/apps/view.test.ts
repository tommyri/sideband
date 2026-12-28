import { expect, it } from 'vitest'
import type { Data } from './check'
import { checkView } from './view'

const why = (view: Data) => {
  try {
    checkView(view)
  } catch (error) {
    return (error as Error).message
  }
  return 'accepted'
}

it('reads every part, and nests rows and columns freely', () => {
  expect(
    checkView([
      { text: 'Friday dinner', as: 'title' },
      { text: 3 },
      {
        row: [
          { column: [{ text: 'Votes', as: 'note' }, { row: [{ text: 'Four', as: 'strong' }] }] },
          { button: ' Tacos ', does: 'vote', with: { dish: 'tacos' } },
          { button: 'Leave', does: 'leave', main: true },
          { button: 'Recipe', link: 'https://food.example/ø' },
        ],
      },
    ]),
  ).toEqual([
    { kind: 'text', text: 'Friday dinner', style: 'title' },
    { kind: 'text', text: '3', style: 'body' },
    {
      kind: 'row',
      parts: [
        {
          kind: 'column',
          parts: [
            { kind: 'text', text: 'Votes', style: 'note' },
            { kind: 'row', parts: [{ kind: 'text', text: 'Four', style: 'strong' }] },
          ],
        },
        {
          kind: 'action',
          label: 'Tacos',
          main: false,
          action: { name: 'vote', value: { dish: 'tacos' } },
        },
        { kind: 'action', label: 'Leave', main: true, action: { name: 'leave', value: null } },
        { kind: 'link', label: 'Recipe', link: 'https://food.example/%C3%B8' },
      ],
    },
  ])
})

it('leaves out what is empty', () => {
  expect(
    checkView([
      null,
      false,
      true,
      { text: ' ' },
      { text: null },
      { button: '', does: 'x' },
      { row: [{ column: [] }, false] },
    ]),
  ).toEqual([])
})

it('shows the fallback of a part it doesn’t know', () => {
  const poll = { poll: ['a', 'b'], fallback: 'a or b?' }
  expect(checkView([poll, { text: 'Hi', as: 'huge', fallback: 'Hi' }])).toEqual([
    { kind: 'text', text: 'a or b?', style: 'body' },
    { kind: 'text', text: 'Hi', style: 'body' },
  ])
})

it.each<[string, Data]>([
  ['view must be a list of parts.', { text: 'Hi' }],
  ["view[0] must be a part, such as { text: 'Hello' }.", ['Hi']],
  [
    'view[0] must be one text, button, row, column or scene.',
    [{ picture: 'https://a.example/p.png' }],
  ],
  ['view[0] must be one text, button, row, column or scene.', [{ text: 'Hi', row: [] }]],
  [
    'view[0] must be one text, button, row, column or scene.',
    [JSON.parse('{"__proto__":{"text":"Hi"}}')],
  ],
  ['view[0] can’t have “style”.', [{ text: 'Hi', style: 'position:fixed' }]],
  ['view[0].as can’t be “constructor”.', [{ text: 'Hi', as: 'constructor' }]],
  ['view[0].text must be text.', [{ text: ['Hi'] }]],
  ['view[1].row[0].row must be a list of parts.', [null, { row: [{ row: 'Hi' }] }]],
  ['view[0].button must be one line of plain text.', [{ button: 'Pay\u202e', does: 'x' }]],
  ['view[0].button can have 40 characters.', [{ button: 'x'.repeat(41), does: 'x' }]],
  ['view[0] needs either a link or something it does.', [{ button: 'Go' }]],
  [
    'view[0] needs either a link or something it does.',
    [{ button: 'Go', does: 'x', link: 'https://a.example' }],
  ],
  ...['javascript:alert(1)', 'http://a.example', 'https://a:b@a.example', 'file:///etc', '/x'].map(
    (link): [string, Data] => [
      'view[0].link must be an address that starts with https://.',
      [{ button: 'Go', link }],
    ],
  ),
])('refuses: %s', (message, view) => expect(why(view)).toBe(message))

it('refuses a view with too many parts or too many levels', () => {
  expect(why(Array.from({ length: 5001 }, () => ({ text: 'x' })))).toBe(
    'The view has too many parts.',
  )
  let deep: Data = [{ text: 'x' }]
  for (let i = 0; i < 41; i++) deep = [{ row: deep }]
  expect(why(deep)).toMatch(/is nested too deep\.$/)
})
