import { beforeEach, describe, expect, it } from 'vitest'
import { catalog } from '../../chat/rich-model'
import type { EmojiView } from '../api'
import {
  COLUMNS,
  browse,
  choice,
  displayName,
  insertAt,
  layout,
  move,
  noResults,
  search,
  searchSections,
  spokenName,
  standardCategoryOrder,
  withTone,
  type StandardItem,
} from './model'
import {
  RECENT_LIMIT,
  defaultSkinTone,
  recentEmoji,
  rememberEmoji,
  setDefaultSkinTone,
} from './preferences'

export const customEmoji = (
  name: string,
  createdBy = 'mina',
  extra: Partial<EmojiView> = {},
): EmojiView => ({
  id: `id-${name}`,
  name,
  attachmentId: `a-${name}`,
  createdBy,
  createdAt: Date.UTC(2026, 11, 3),
  mime: 'image/png',
  size: 1000,
  width: 64,
  height: 64,
  animated: false,
  src: `sideband-emoji://localhost/s/a-${name}`,
  stillSrc: `sideband-emoji://localhost/s/a-${name}/still`,
  ...extra,
})
const entry = (name: string) => catalog.emoji.find((e) => e.name === name)!

describe('sections', () => {
  const custom = ['tapeloop', 'nightshift', 'mic_drop'].map((name) => customEmoji(name))

  it('puts the server first, then recently used, then the standard categories in catalog order', () => {
    const { tabs, sections } = browse({
      serverName: 'Night Shift',
      custom,
      canAdd: true,
      recents: ['s:+1', 'c:tapeloop', 's:no_such_emoji', 'c:gone'],
      tone: 0,
    })
    expect(sections.map((s) => s.title)).toEqual([
      'Night Shift',
      'Recently used',
      'Smileys and people',
      'People and body',
      'Animals and nature',
      'Food and drink',
      'Travel and places',
      'Activities',
      'Objects',
      'Symbols',
      'Flags',
    ])
    expect(standardCategoryOrder).toEqual(catalog.categories)
    expect(tabs.map((t) => t.label)).toEqual([
      'Night Shift',
      'Recently used',
      'Smileys and people',
      'Animals and nature',
      'Food and drink',
      'Travel and places',
      'Activities',
      'Objects',
      'Symbols',
      'Flags',
    ])
    // People & Body is a second section under the first standard tab.
    expect(sections[3]!.tab).toBe('Smileys and people')
    expect(sections[0]!.items.map((i) => i.name)).toEqual(['tapeloop', 'nightshift', 'mic_drop'])
    // Unknown and removed recents are dropped.
    expect(sections[1]!.items.map((i) => i.key)).toEqual(['r:s:+1', 'r:c:tapeloop'])
    const total = sections.slice(2).reduce((sum, s) => sum + s.items.length, 0)
    expect(total).toBe(catalog.emoji.length)
  })

  it('shows standard emoji only on a server without custom emoji', () => {
    const { tabs, sections } = browse({
      serverName: 'Night Shift',
      custom: null,
      canAdd: true,
      recents: [],
      tone: 0,
    })
    expect(tabs[0]!.label).toBe('Smileys and people')
    expect(sections.some((s) => s.id === 'custom' || s.id === 'recent')).toBe(false)
  })

  it('invites the first emoji only to members who can add one', () => {
    const input = { serverName: 'Night Shift', custom: [], recents: [], tone: 0 as const }
    expect(browse({ ...input, canAdd: true }).sections[0]!.empty).toBe(
      'Night Shift has no custom emoji yet. Add the first one with Add emoji.',
    )
    expect(browse({ ...input, canAdd: false }).sections[0]!.id).not.toBe('custom')
  })

  it('handles a thousand custom emoji and the full catalog quickly', () => {
    const many = Array.from({ length: 1000 }, (_, i) => customEmoji(`emoji${i}`))
    const started = performance.now()
    const { sections } = browse({
      serverName: 'N',
      custom: many,
      canAdd: true,
      recents: [],
      tone: 3,
    })
    const grid = layout(sections)
    search('ta', many, 3)
    expect(grid.items.length).toBe(1000 + catalog.emoji.length)
    expect(performance.now() - started).toBeLessThan(500)
  })
})

describe('search', () => {
  const custom = [customEmoji('mic_drop', 'alex'), customEmoji('tapeloop')]

  it('matches names, aliases and keywords, custom emoji first', () => {
    const found = search('mic', custom, 0)
    expect(found.custom.map((i) => i.name)).toEqual(['mic_drop'])
    expect(found.standard.slice(0, 5).map((i) => i.name)).toContain('microphone')
    expect(search('thumbsup', null, 0).standard[0]!.emoji).toBe('👍')
    expect(search(':thumbsup:', null, 0).standard[0]!.emoji).toBe('👍')
    expect(search('popper', null, 0).standard.map((i) => i.emoji)).toContain('🎉')
    expect(search('TAPE', custom, 0).custom.map((i) => i.name)).toEqual(['tapeloop'])
  })

  it('ranks a whole name before a partial one', () => {
    const names = search('fire', null, 0).standard.map((i) => i.name)
    expect(names[0]).toBe('fire')
  })

  it('names the sections of a search', () => {
    expect(searchSections('mic', 'Night Shift', custom, 0).map((s) => s.title)).toEqual([
      'Night Shift',
      'Standard emoji',
    ])
  })

  it('suggests a shorter word when nothing matches', () => {
    expect(search('bassline', custom, 0)).toEqual({ custom: [], standard: [] })
    expect(noResults('tapeloopy', custom)).toBe(
      'No emoji match “tapeloopy”. Try a shorter word, such as “tapeloop”.',
    )
    expect(noResults('qqqqzz', custom)).toBe('No emoji match “qqqqzz”.')
  })
})

describe('keyboard in the grid', () => {
  // Three custom emoji, then ten recents, then the catalog.
  const custom = ['a1', 'b2', 'c3'].map((name) => customEmoji(name))
  const recents = catalog.emoji.slice(0, 10).map((e) => `s:${e.name}`)
  const grid = layout(browse({ serverName: 'N', custom, canAdd: true, recents, tone: 0 }).sections)

  it('moves one emoji at a time across section headings', () => {
    expect(move(grid, 2, 'ArrowRight')).toBe(3)
    expect(move(grid, 3, 'ArrowLeft')).toBe(2)
    expect(move(grid, 0, 'ArrowLeft')).toBe(0)
  })

  it('moves down and up by row, keeping the column where it can', () => {
    // From the custom row (3 items) down into the first recents row.
    expect(move(grid, 1, 'ArrowDown')).toBe(4)
    // From the second recents row (2 items), up keeps column 1.
    expect(move(grid, 3 + COLUMNS + 1, 'ArrowUp')).toBe(3 + 1)
    // Down from column 7 into a row of two clamps to its last item.
    expect(move(grid, 3 + 7, 'ArrowDown')).toBe(3 + COLUMNS + 1)
    // Up from a recents row into the short custom row clamps too.
    expect(move(grid, 3 + 6, 'ArrowUp')).toBe(2)
  })

  it('goes to the ends of a row and between sections', () => {
    expect(move(grid, 4, 'Home')).toBe(3)
    expect(move(grid, 4, 'End')).toBe(3 + COLUMNS - 1)
    expect(move(grid, 1, 'PageDown')).toBe(3)
    expect(move(grid, 3, 'PageDown')).toBe(13)
    expect(move(grid, 14, 'PageUp')).toBe(13)
    expect(move(grid, 13, 'PageUp')).toBe(3)
    expect(move(grid, 1, 'x')).toBeNull()
  })
})

describe('skin tones', () => {
  it('applies a tone to one- and two-person emoji', () => {
    expect(withTone(entry('+1'), 3)).toBe('👍🏽')
    expect(withTone(entry('+1'), 0)).toBe('👍')
    expect(withTone(entry('grinning'), 3)).toBe('😀')
    expect(withTone(entry('handshake'), 5)).toBe('🤝🏿')
  })

  it('shows and reads a name with letters', () => {
    expect(displayName(entry('+1'))).toBe('thumbsup')
    const item = browse({
      serverName: 'N',
      custom: null,
      canAdd: false,
      recents: ['s:+1'],
      tone: 3,
    }).sections[0]!.items[0] as StandardItem
    expect(item.emoji).toBe('👍🏽')
    expect(spokenName(item, 3)).toBe('thumbsup, medium skin tone')
  })

  it('keeps the default per member on this device', () => {
    localStorage.clear()
    expect(defaultSkinTone('s', 'me')).toBe(0)
    setDefaultSkinTone('s', 'me', 4)
    expect(defaultSkinTone('s', 'me')).toBe(4)
    expect(defaultSkinTone('s', 'other')).toBe(0)
    localStorage.setItem('sideband.emoji.skin-tone.s/me', '"dark"')
    expect(defaultSkinTone('s', 'me')).toBe(0)
  })
})

describe('recently used', () => {
  beforeEach(() => localStorage.clear())

  it('keeps the newest first, once each, per server', () => {
    rememberEmoji('s', 'me', 's:+1')
    rememberEmoji('s', 'me', 'c:tapeloop')
    rememberEmoji('s', 'me', 's:+1')
    rememberEmoji('t', 'me', 's:fire')
    expect(recentEmoji('s', 'me')).toEqual(['s:+1', 'c:tapeloop'])
    expect(recentEmoji('t', 'me')).toEqual(['s:fire'])
  })

  it('keeps two rows', () => {
    for (let i = 0; i < 30; i++) rememberEmoji('s', 'me', `c:e${i}`)
    expect(recentEmoji('s', 'me')).toHaveLength(RECENT_LIMIT)
    expect(recentEmoji('s', 'me')[0]).toBe('c:e29')
  })
})

describe('inserting', () => {
  const thumbs = browse({
    serverName: 'N',
    custom: null,
    canAdd: false,
    recents: ['s:+1'],
    tone: 0,
  }).sections[0]!.items[0]!
  const tape = {
    kind: 'custom' as const,
    key: 'c:tapeloop',
    name: 'tapeloop',
    emoji: customEmoji('tapeloop'),
  }

  it('puts a standard emoji’s character at the caret, with a chosen tone', () => {
    expect(insertAt('Soundcheck at 8', 10, 10, choice(thumbs, 2))).toEqual({
      value: 'Soundcheck👍🏼 at 8',
      caret: 10 + '👍🏼'.length,
    })
  })

  it('separates a custom emoji from words so it renders', () => {
    expect(insertAt('at 8', 4, 4, choice(tape, 0))).toEqual({
      value: 'at 8 :tapeloop: ',
      caret: 16,
    })
    expect(insertAt('at  now', 3, 3, choice(tape, 0)).value).toBe('at :tapeloop: now')
    expect(insertAt('ab', 1, 1, choice(tape, 0)).value).toBe('a :tapeloop: b')
  })

  it('replaces the selection', () => {
    expect(insertAt('a word here', 2, 6, choice(thumbs, 0)).value).toBe('a 👍 here')
  })
})
