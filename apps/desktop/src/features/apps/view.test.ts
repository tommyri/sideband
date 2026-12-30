import { expect, it } from 'vitest'
import type { Data } from './check'
import { checkLine, checkView } from './view'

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
    'view[0] must be one text, button, row, column, person, table, tabs, earlier or scene.',
    [{ picture: 'https://a.example/p.png' }],
  ],
  [
    'view[0] must be one text, button, row, column, person, table, tabs, earlier or scene.',
    [{ text: 'Hi', row: [] }],
  ],
  [
    'view[0] must be one text, button, row, column, person, table, tabs, earlier or scene.',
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

it('reads people, tabs and tables', () => {
  expect(
    checkView([
      { person: 'mina' },
      {
        tabs: [
          { tab: 'Attic', parts: [{ text: 'Pip' }] },
          false,
          { tab: ' Diary ', parts: [null] },
        ],
        end: [{ button: 'Feed', does: 'feed' }],
      },
      {
        title: 'Latest',
        says: 'This month.',
        columns: ['Who', 'What', 'Berries'],
        table: [[{ person: 'gone', fallback: 'Theo' }, 'Dinner', 4], false, ['Owen', null]],
      },
    ]),
  ).toEqual([
    { kind: 'person', user: 'mina', known: '' },
    {
      kind: 'tabs',
      tabs: [
        { label: 'Attic', parts: [{ kind: 'text', text: 'Pip', style: 'body' }] },
        { label: 'Diary', parts: [] },
      ],
      start: [],
      end: [{ kind: 'action', label: 'Feed', main: false, action: { name: 'feed', value: null } }],
    },
    {
      kind: 'table',
      title: 'Latest',
      says: 'This month.',
      columns: ['Who', 'What', 'Berries'],
      rows: [
        [
          { kind: 'person', user: 'gone', known: 'Theo' },
          { kind: 'plain', text: 'Dinner' },
          { kind: 'plain', text: '4' },
        ],
        [{ kind: 'plain', text: 'Owen' }, null, null],
      ],
      numbers: [false, false, true],
    },
  ])
})

it('says what is wrong with tabs and tables', () => {
  expect(why([{ tabs: 'Attic' }])).toBe('view[0].tabs must be a list of tabs.')
  expect(why([{ tabs: [{ parts: [] }] }])).toBe('view[0].tabs[0] needs a name in tab.')
  expect(why([{ tabs: [{ tab: 'A' }, { tab: 'A' }] }])).toBe(
    'view[0].tabs[1] has the same name as another tab.',
  )
  expect(why([{ tabs: [{ tab: 'A', parts: [{ text: 1, big: true }] }] }])).toBe(
    'view[0].tabs[0].parts[0] can’t have “big”.',
  )
  expect(why([{ tabs: Array(9).fill({ tab: 'A' }) }])).toBe('view[0].tabs can have 8 tabs.')
  expect(why([{ table: [] }])).toBe('view[0] needs a title.')
  const table = (rows: Data, columns: Data = null) =>
    why([{ title: 'Points', table: rows, columns }])
  expect(table('no')).toBe('view[0].table must be a list of rows.')
  expect(table(['no'])).toBe('view[0].table[0] must be a list, with one value a column.')
  expect(table([[1, 2]], ['One'])).toBe('view[0].table[0] has more values than there are columns.')
  expect(table([[{ row: [] }]])).toBe(
    'view[0].table[0][0] can only be a value, a text, a button or a person.',
  )
  expect(table([[{ row: [], fallback: 'Words' }]])).toBe('accepted')
  expect(table(Array(201).fill([1]))).toBe('view[0].table can have 200 rows.')
  expect(table([Array(9).fill(1)])).toBe('view[0] can have 8 columns.')
})

it('reads one short line for the channel list', () => {
  expect(checkLine([{ text: 'Hungry', waits: true }])).toEqual({ text: 'Hungry', waits: true })
  expect(checkLine({ text: 'Four\n\u202elines' })).toEqual({ text: 'Four lines', waits: false })
  expect(checkLine([false])).toBeNull()
  expect(checkLine(null)).toBeNull()
  // Words often come from members, so long ones are cut and don't stop the app.
  const { text } = checkLine({ text: '👋'.repeat(60) })!
  expect([...text]).toHaveLength(40)
  expect(text.endsWith('👋…')).toBe(true)
  expect(() => checkLine([{ text: 'a' }, { text: 'b' }])).toThrow('a view is one text')
  expect(() => checkLine([{ button: 'Feed', does: 'feed' }])).toThrow('a view is one text')
  expect(() => checkLine({ text: 'a', as: 'title' })).toThrow('can’t have “as”')
})

it('reads forms, days and people above columns', () => {
  expect(
    checkView([
      { button: 'Fix', form: 'dive', id: 'a' },
      { start: [{ earlier: 'Dive 168', says: '2 of 4' }], tabs: [{ tab: 'Depth' }] },
      {
        title: 'Catch',
        columns: ['Round', { person: 'mina' }],
        table: [
          [
            '1',
            {
              column: [
                { text: 'Shrek', as: 'strong' },
                { text: 30, as: 'note' },
              ],
            },
          ],
        ],
      },
    ]),
  ).toMatchObject([
    { kind: 'action', label: 'Fix', action: { form: 'dive', id: 'a' } },
    { kind: 'tabs', start: [{ kind: 'earlier', name: 'Dive 168', says: '2 of 4' }] },
    {
      columns: ['Round', { user: 'mina' }],
      rows: [[{}, { kind: 'column', parts: [{ text: 'Shrek' }, { text: '30' }] }]],
    },
  ])
  expect(why([{ button: 'Fix', form: 'dive', does: 'fix' }])).not.toBe('accepted')
})

it('reads a dot before a text and a cell that stands out', () => {
  const column = { column: [{ text: '85', dot: '#b79bff' }], marked: true }
  expect(checkView([{ title: 'Catch', table: [[column]] }])).toMatchObject([
    { rows: [[{ kind: 'column', marked: true, parts: [{ text: '85', dot: '#b79bff' }] }]] },
  ])
  expect(why([{ text: 'a', dot: 'red' }])).toBe('view[0].dot must be a colour such as #ffcf70.')
  expect(why([{ column: [], marked: 1 }])).toBe('view[0].marked must be true or false.')
})

it('a press can start a reply about something in the app', () => {
  const about = { list: 'dives', id: 'd1', row: 2 }
  expect(checkView([{ button: 'Reply', about }])).toEqual([
    { kind: 'action', label: 'Reply', main: false, action: { about } },
  ])
  expect(
    checkView([{ column: [{ text: 'Pavlova' }], about: { list: 'dives', id: 'd1' } }]),
  ).toEqual([
    {
      kind: 'column',
      parts: [{ kind: 'text', text: 'Pavlova', style: 'body' }],
      talks: { about: { list: 'dives', id: 'd1', row: null } },
    },
  ])
  for (const [wrong, says] of [
    [{ about: 'dives' }, 'must be { list, id }'],
    [{ about: { list: 'dives' } }, 'needs a list and an id'],
    [{ about: { ...about, row: -1 } }, 'must be a number from 0'],
    [{ about: { ...about, who: 'mina' } }, 'can’t have “who”'],
    [{ about, does: 'press' }, 'both does and about'],
  ] as const)
    expect(() => checkView([{ button: 'Reply', ...wrong }])).toThrow(says)
})

it('a button can open the room of the app', () => {
  expect(checkView([{ button: 'Open dive', opens: 'room' }])).toEqual([
    { kind: 'action', label: 'Open dive', main: false, action: { opens: 'room' } },
  ])
  expect(() => checkView([{ button: 'Open', opens: 'chat' }])).toThrow('can only be')
  expect(() => checkView([{ button: 'Open', opens: 'room', does: 'press' }])).toThrow(
    'either a link or something it does',
  )
})
