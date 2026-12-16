import { expect, it } from 'vitest'
import fixtures from '../../../../../crates/ss-core/data/emoji-references.json'
import type { CustomEmoji } from '../emoji/useEmojiSet'
import { draftEmoji } from './draftEmoji'

const tape = { id: 'one', image: 'sideband-emoji://server/tape' } as CustomEmoji
const catalog = { byName: new Map([['tapeloop', tape]]) }

it.each(fixtures)('agrees with server emoji positions in $body', ({ body, starts }) => {
  const images = draftEmoji(body, [], catalog)
  expect(images.map((image) => image.start)).toEqual(starts)
  for (const { start, end, image } of images) {
    expect(body.slice(start, end).toLowerCase()).toBe(':tapeloop:')
    expect(image).toBe(tape.image)
  }
})

it('preserves unbound and removed identities even after a name is reused', () => {
  const text = ':tapeloop: :tapeloop: :tapeloop:'
  const refs = [
    { start: 0, length: 10, emojiId: null },
    { start: 11, length: 10, emojiId: 'old' },
    { start: 22, length: 10, emojiId: tape.id },
  ]
  expect(draftEmoji(text, refs, catalog)).toEqual([{ start: 22, end: 32, image: tape.image }])
  expect(draftEmoji(text, refs, { byName: new Map() })).toEqual([])
})

it('keeps attachments, pasted URLs, code, unknown and standard names literal', () => {
  const text = [
    '![alt :tapeloop:](https://example.org/:tapeloop:)',
    ':unknown: :thumbsup: `:tapeloop:`',
    '```js',
    ':tapeloop:',
    '```',
  ].join('\n')
  expect(draftEmoji(text, [], catalog)).toEqual([])
})
