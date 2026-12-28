import { expect, test } from 'vitest'
import type { Data } from './check'
import { join, STILL, type Scene } from './scene-format'
import { checkView } from './view'

const GOOD = { title: 'A test', says: 'Something.', shows: [0, 0, 400, 300] }
const read = (scene: Data[], more: Record<string, Data> = {}) => {
  const [part] = checkView([{ ...GOOD, scene, ...more }])
  if (part?.kind !== 'scene') throw new Error('No scene')
  return part.scene
}
const round = (scene: Scene) =>
  scene.shapes.map(({ matrix }) => matrix.map((n) => Math.round(n * 100) / 100 + 0))
const dot = { circle: 5, fill: '#fff' }

test('reads shapes, words and people', () => {
  const scene = read([
    { circle: 10, x: 5, y: 6, fill: '#ffcf70', says: 'Sun', more: 'Warm', does: 'shine', with: 3 },
    { box: [20, 10], round: 4, line: '#12345678', thick: 2 },
    { path: 'M0 0L10,5.5e1 -3.2.5Z', fill: '#abc' },
    { label: 'Hello', x: 7, as: 'title', tall: 20, align: 'left' },
    { person: 'mina', x: 1, y: 2, fallback: 'Mina' },
    false,
    null,
  ])
  expect(scene.shapes.map(({ kind }) => kind)).toEqual(['circle', 'box', 'path'])
  expect(scene.shapes[0]!.touch).toEqual({
    says: 'Sun',
    more: 'Warm',
    action: { name: 'shine', value: 3 },
  })
  expect(scene.front).toMatchObject([
    { kind: 'label', text: 'Hello', style: 'title', tall: 20, align: 'left', color: '' },
    { kind: 'person', user: 'mina', wide: 40, known: 'Mina', more: '' },
  ])
})

test('a box turns around its middle, and a group around its own place', () => {
  expect(round(read([{ box: [20, 10], x: 5, y: 5, turn: 90, fill: '#fff' }]))).toEqual([
    [0, 1, -1, 0, 20, 0],
  ])
  const scene = read([
    { group: [dot, { person: 'mina', x: 10 }], x: 100, y: 50, size: 2, fade: 0.5, moves: 'travel' },
  ])
  expect(round(scene)).toEqual([[2, 0, 0, 2, 100, 50]])
  // People stand in front, and still go where the group goes.
  expect(scene.front[0]).toMatchObject({ fade: 0.5, moves: 'travel' })
  expect(scene.front[0]!.matrix.slice(4)).toEqual([120, 50])
  expect(join(STILL, [1, 2, 3, 4, 5, 6])).toEqual([1, 2, 3, 4, 5, 6])
})

test('keeps an app working in an older Sideband', () => {
  const scene = read([
    { blob: 3, x: 40, y: 20, fallback: 'A lamp' },
    { ...dot, glitter: true, fallback: 'A star' },
    { ...dot, moves: 'bounce' },
  ])
  expect(scene.front).toMatchObject([
    { kind: 'words', text: 'A lamp' },
    { kind: 'words', text: 'A star' },
  ])
  expect(scene.shapes[0]!.moves).toBeUndefined()
})

test.each<[string, Data[], Record<string, Data>, string]>([
  ['no title', [], { title: '' }, 'view[0] needs a title.'],
  ['no summary', [], { says: '' }, 'needs says: what the picture shows'],
  ['an empty frame', [], { shows: [0, 0, 0, 10] }, 'must have a width and a height'],
  ['a wrong frame', [], { shows: [0, 0] }, 'must be 4 numbers'],
  ['a colour by name', [{ circle: 1, fill: 'red' }], {}, 'scene[0].fill must be a colour'],
  ['a link as a colour', [{ circle: 1, fill: 'url(#a)' }], {}, 'must be a colour'],
  ['no colour', [{ circle: 1 }], {}, 'needs a fill or a line'],
  ['a path with something else', [{ path: 'M0 0"/>', fill: '#fff' }], {}, 'must be an SVG path'],
  ['an unknown field', [{ ...dot, onclick: 'x' }], {}, 'can’t have “onclick”'],
  ['an unknown part', [{ blob: 1 }], {}, 'must be one circle, box, path'],
  ['two kinds', [{ circle: 1, box: [1, 1], fill: '#fff' }], {}, 'scene[0]'],
  ['a number that is too large', [{ ...dot, x: 100001 }], {}, 'x must be a number'],
  ['less than nothing', [{ circle: -1, fill: '#fff' }], {}, 'can’t be less than 0'],
  ['a press without a name', [{ ...dot, does: 'x' }], {}, 'needs a name in says'],
  ['a detail without a name', [{ ...dot, more: 'x' }], {}, 'needs a name in says'],
  ['a person who does a secret', [{ person: 'a', does: 'x' }], {}, 'so say what in more'],
  ['a name in a name', [{ group: [{ ...dot, says: 'A' }], says: 'B' }], {}, 'inside something'],
  [
    'the same id twice',
    [
      { ...dot, id: 'a' },
      { ...dot, id: 'a' },
    ],
    {},
    'already used',
  ],
  ['hidden characters', [{ label: 'a\u202eb' }], {}, 'scene[0].label'],
])('refuses %s', (_, scene, more, message) => {
  expect(() => read(scene, more)).toThrow(message)
})

test('has limits', () => {
  const many = (count: number, part: Data) => Array.from({ length: count }, () => part)
  expect(read(many(1000, dot)).shapes).toHaveLength(1000)
  expect(() => read(many(1001, dot))).toThrow('1,000 shapes')
  expect(read(many(200, { label: 'A' })).front).toHaveLength(200)
  expect(() => read(many(201, { label: 'A' }))).toThrow('200 labels and people')
  const nest = (depth: number): Data => (depth ? { group: [nest(depth - 1)] } : dot)
  expect(read([nest(20)]).shapes).toHaveLength(1)
  expect(() => read([nest(21)])).toThrow('nested too deep')
})
