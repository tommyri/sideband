import { expect, it } from 'vitest'
import { trackEmoji } from './emojiBindings'

it('keeps the original occurrence when an identical selection is inserted on either side', () => {
  const before = ':party:'
  const old = { start: 0, length: 7, emojiId: 'A' }
  const after = ':party: :party:'
  const catalog = new Map()
  expect(trackEmoji(before, after, 8, [old], catalog, { start: 0, id: 'B' })).toEqual([
    { ...old, emojiId: 'B' },
    { ...old, start: 8 },
  ])
  expect(trackEmoji(before, after, 15, [old], catalog, { start: 8, id: 'B' })).toEqual([
    old,
    { ...old, start: 8, emojiId: 'B' },
  ])
  expect(trackEmoji(after, before, 0, [old, { ...old, start: 8, emojiId: 'B' }], catalog)).toEqual([
    { ...old, emojiId: 'B' },
  ])
})

it('moves protected references with the source, including non-BMP characters', () => {
  const before = ':party:'
  const old = { start: 0, length: 7, emojiId: null }
  expect(trackEmoji(before, '🎉 ' + before, 3, [old], new Map())).toEqual([{ ...old, start: 3 }])
  expect(trackEmoji(before, ':part:', 5, [old], new Map())).toEqual([])
})

it('keeps mixed references when a formatting action wraps both at once', () => {
  const before = ':party: :party:'
  const refs = [
    { start: 0, length: 7, emojiId: 'A' },
    { start: 8, length: 7, emojiId: null },
  ]
  expect(trackEmoji(before, '**' + before + '**', 17, refs, new Map())).toEqual(
    refs.map((r) => ({ ...r, start: r.start + 2 })),
  )
})
