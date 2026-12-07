// The emoji picker's data (#99): sections in order, search, the grid's
// rows and keyboard moves, skin tones and what a choice inserts. Pure, so the
// picker component and its tests share it.
import { catalog, type CatalogEmoji } from '../../chat/rich-model'
import type { EmojiView } from '../api'

/** Columns in the 352 px picker: eight 40 px cells between 16 px insets. */
export const COLUMNS = 8

/**
 * The standard tabs and their sections, in the catalog's category order. The
 * approved frames draw Activities before Travel and places; the task follows
 * the catalog, so swapping those two lines restores the drawn order. People &
 * Body has no tab of its own: it is a second section under the first tab.
 */
const standardTabs: { label: string; icon: string; categories: [string, string][] }[] = [
  {
    label: 'Smileys and people',
    icon: '😀',
    categories: [
      ['Smileys & Emotion', 'Smileys and people'],
      ['People & Body', 'People and body'],
    ],
  },
  {
    label: 'Animals and nature',
    icon: '🐻',
    categories: [['Animals & Nature', 'Animals and nature']],
  },
  { label: 'Food and drink', icon: '🍔', categories: [['Food & Drink', 'Food and drink']] },
  {
    label: 'Travel and places',
    icon: '🚗',
    categories: [['Travel & Places', 'Travel and places']],
  },
  { label: 'Activities', icon: '⚽', categories: [['Activities', 'Activities']] },
  { label: 'Objects', icon: '💡', categories: [['Objects', 'Objects']] },
  { label: 'Symbols', icon: '🔣', categories: [['Symbols', 'Symbols']] },
  { label: 'Flags', icon: '🏁', categories: [['Flags', 'Flags']] },
]
export const standardCategoryOrder = standardTabs.flatMap((tab) => tab.categories.map(([c]) => c))

/** 0 is no skin tone; 1 to 5 are light to dark, as in the catalog's `skins`. */
export type SkinTone = 0 | 1 | 2 | 3 | 4 | 5
export const skinToneNames = [
  'No skin tone',
  'Light',
  'Medium-light',
  'Medium',
  'Medium-dark',
  'Dark',
]

export type StandardItem = {
  kind: 'standard'
  key: string
  entry: CatalogEmoji
  /** The emoji with the tone applied. */
  emoji: string
  /** The shortcode the footer shows. */
  name: string
}
export type CustomItem = { kind: 'custom'; key: string; emoji: EmojiView; name: string }
export type PickerItem = StandardItem | CustomItem

export type Section = {
  id: string
  /** The tab that leads to this section. */
  tab: string
  title: string
  items: PickerItem[]
  /** Shown instead of a grid when there are no items. */
  empty?: string
}
export type Tab = { id: string; label: string; icon: string | null }

/**
 * The shortcode the picker shows for a standard emoji: its catalog name, or
 * for names without a letter (`+1`, `100`) the first alias that has one, so
 * 👍 shows as `:thumbsup:` as drawn.
 */
export function displayName(entry: CatalogEmoji): string {
  if (/[a-z]/.test(entry.name)) return entry.name
  return entry.aliases.find((alias) => /[a-z]/.test(alias)) ?? entry.name
}

/** The emoji with `tone`; two-person emoji get the same tone for both. */
export function withTone(entry: CatalogEmoji, tone: SkinTone): string {
  if (!tone || !entry.skins) return entry.emoji
  return (
    (entry.skins.length === 25 ? entry.skins[(tone - 1) * 6] : entry.skins[tone - 1]) ?? entry.emoji
  )
}

/**
 * Accessible name of a standard emoji. The catalog has shortcodes, not
 * Unicode names, so `thumbsup` reads as “thumbsup, medium skin tone”.
 */
export function spokenName(item: StandardItem, tone: SkinTone): string {
  const words = item.name.replace(/[_-]/g, ' ')
  return tone && item.entry.skins
    ? `${words}, ${skinToneNames[tone]!.toLowerCase()} skin tone`
    : words
}

const standardItem = (entry: CatalogEmoji, tone: SkinTone): StandardItem => ({
  kind: 'standard',
  key: `s:${entry.name}`,
  entry,
  emoji: withTone(entry, tone),
  name: displayName(entry),
})
const customItem = (emoji: EmojiView): CustomItem => ({
  kind: 'custom',
  key: `c:${emoji.name}`,
  emoji,
  name: emoji.name,
})

const byName = new Map(catalog.emoji.map((entry) => [entry.name, entry]))

export type Recent = string // `s:<catalog name>` or `c:<custom name>`

export type PickerInput = {
  serverName: string
  /** Null on a server without the `custom-emoji` feature. */
  custom: EmojiView[] | null
  /** Whether the custom section may say “Add the first one with Add emoji.” */
  canAdd: boolean
  recents: Recent[]
  tone: SkinTone
}

/** Tabs and sections when not searching. */
export function browse({ serverName, custom, canAdd, recents, tone }: PickerInput) {
  const sections: Section[] = []
  const tabs: Tab[] = []
  if (custom && (custom.length || canAdd)) {
    tabs.push({ id: 'custom', label: serverName, icon: null })
    sections.push({
      id: 'custom',
      tab: 'custom',
      title: serverName,
      items: custom.map(customItem),
      empty: custom.length
        ? undefined
        : `${serverName} has no custom emoji yet. Add the first one with Add emoji.`,
    })
  }
  const customByName = new Map(custom?.map((emoji) => [emoji.name, emoji]))
  const recent = recents.flatMap((key): PickerItem[] => {
    const name = key.slice(2)
    if (key.startsWith('c:')) {
      const emoji = customByName.get(name)
      return emoji ? [{ ...customItem(emoji), key: `r:${key}` }] : []
    }
    const entry = byName.get(name)
    return entry ? [{ ...standardItem(entry, tone), key: `r:${key}` }] : []
  })
  if (recent.length) {
    tabs.push({ id: 'recent', label: 'Recently used', icon: null })
    sections.push({ id: 'recent', tab: 'recent', title: 'Recently used', items: recent })
  }
  const byCategory = new Map<string, CatalogEmoji[]>()
  for (const entry of catalog.emoji) {
    const list = byCategory.get(entry.category) ?? []
    list.push(entry)
    byCategory.set(entry.category, list)
  }
  for (const tab of standardTabs) {
    tabs.push({ id: tab.label, label: tab.label, icon: tab.icon })
    for (const [category, title] of tab.categories)
      sections.push({
        id: category,
        tab: tab.label,
        title,
        items: (byCategory.get(category) ?? []).map((entry) => standardItem(entry, tone)),
      })
  }
  return { tabs, sections }
}

// Lowercase search text per catalog entry, built once.
const searchable = catalog.emoji.map((entry) => ({
  entry,
  names: [entry.name, ...entry.aliases],
  keywords: entry.keywords,
}))

/**
 * How well `words` match: 0 a whole shortcode, 1 the start of one or of a
 * word in one, 2 inside one, 3 the start of a keyword; null when a word
 * matches nothing.
 */
function rank(words: string[], names: string[], keywords: string[]): number | null {
  let worst = 0
  for (const word of words) {
    let best: number | null = null
    for (const name of names) {
      const score =
        name === word
          ? 0
          : name.startsWith(word) || name.split(/[_\-+]/).some((part) => part.startsWith(word))
            ? 1
            : name.includes(word)
              ? 2
              : null
      if (score !== null && (best === null || score < best)) best = score
    }
    if (best === null && keywords.some((keyword) => keyword.startsWith(word))) best = 3
    if (best === null) return null
    worst = Math.max(worst, best)
  }
  return worst
}

export const searchWords = (query: string) =>
  query
    .trim()
    .toLowerCase()
    .replace(/^:+|:+$/g, '')
    .split(/\s+/)
    .filter(Boolean)

/**
 * Custom emoji match by name, standard emoji by name, alias and keyword.
 * Custom emoji come first, each group by rank and then in its usual order.
 */
export function search(query: string, custom: EmojiView[] | null, tone: SkinTone) {
  const words = searchWords(query)
  if (!words.length) return { custom: [], standard: [] }
  const order = <T>(list: { item: T; score: number }[]) =>
    list
      .map((value, index) => ({ ...value, index }))
      .sort((a, b) => a.score - b.score || a.index - b.index)
      .map(({ item }) => item)
  const customMatches = order(
    (custom ?? []).flatMap((emoji) => {
      const score = rank(words, [emoji.name], [])
      return score === null ? [] : [{ item: customItem(emoji), score }]
    }),
  )
  const standardMatches = order(
    searchable.flatMap(({ entry, names, keywords }) => {
      const score = rank(words, names, keywords)
      return score === null ? [] : [{ item: standardItem(entry, tone), score }]
    }),
  )
  return { custom: customMatches, standard: standardMatches }
}

/** Sections for a search, or none when nothing matches. */
export function searchSections(
  query: string,
  serverName: string,
  custom: EmojiView[] | null,
  tone: SkinTone,
): Section[] {
  const found = search(query, custom, tone)
  const sections: Section[] = []
  if (found.custom.length)
    sections.push({ id: 'custom', tab: 'custom', title: serverName, items: found.custom })
  if (found.standard.length)
    sections.push({ id: 'standard', tab: '', title: 'Standard emoji', items: found.standard })
  return sections
}

/**
 * The longest start of the query, at least two letters, that finds
 * something: “bassline” suggests “bass”. Null when none does.
 */
/** Longest text Search can type: past any shortcode or keyword. */
export const SEARCH_MAX_LENGTH = 64

/** The longest shortcode or keyword; a longer word matches nothing. */
const longestTerm = searchable.reduce(
  (longest, { names, keywords }) =>
    Math.max(longest, ...names.map((n) => n.length), ...keywords.map((k) => k.length)),
  32, // the longest custom emoji name
)

/**
 * The longest shorter form of `query` that finds something, for the
 * no-results line. Forms with a word longer than any shortcode or keyword
 * are skipped without searching, so a long query costs a few searches.
 */
export function shorterQuery(query: string, custom: EmojiView[] | null): string | null {
  const word = searchWords(query).join(' ').slice(0, SEARCH_MAX_LENGTH)
  for (let length = word.length - 1; length >= 2; length--) {
    const candidate = word.slice(0, length).trim()
    if (candidate.length < 2) break
    if (candidate.split(' ').some((part) => part.length > longestTerm)) continue
    const found = search(candidate, custom, 0)
    if (found.custom.length || found.standard.length) return candidate
  }
  return null
}

export function noResults(query: string, custom: EmojiView[] | null) {
  const typed = query.trim()
  const shorter = shorterQuery(typed, custom)
  return shorter
    ? `No emoji match “${typed}”. Try a shorter word, such as “${shorter}”.`
    : `No emoji match “${typed}”.`
}

// ---- Grid layout ----

/** Heights in px, as drawn: a 34 px heading, 40 px rows, 10 px after a section. */
export const HEADING = 34
export const ROW = 40
export const SECTION_GAP = 10
export const EMPTY_TEXT = 48

export type GridRow =
  | { kind: 'heading'; section: number; top: number; height: number }
  | { kind: 'empty'; section: number; top: number; height: number; text: string }
  | {
      kind: 'cells'
      section: number
      top: number
      height: number
      start: number
      items: PickerItem[]
    }

/** Rows of the grid with their offsets, and each item's flat index. */
export function layout(sections: Section[]) {
  const rows: GridRow[] = []
  const items: PickerItem[] = []
  const sectionStarts: number[] = []
  let top = 0
  sections.forEach((section, index) => {
    sectionStarts.push(items.length)
    rows.push({ kind: 'heading', section: index, top, height: HEADING })
    top += HEADING
    if (!section.items.length && section.empty) {
      rows.push({ kind: 'empty', section: index, top, height: EMPTY_TEXT, text: section.empty })
      top += EMPTY_TEXT
    }
    for (let start = 0; start < section.items.length; start += COLUMNS) {
      const slice = section.items.slice(start, start + COLUMNS)
      rows.push({
        kind: 'cells',
        section: index,
        top,
        height: ROW,
        start: items.length,
        items: slice,
      })
      items.push(...slice)
      top += ROW
    }
    top += SECTION_GAP
  })
  return { rows, items, sectionStarts, height: top }
}

export type Layout = ReturnType<typeof layout>

/** Where an item is: its section, row in the section and column. */
function position(grid: Layout, index: number) {
  let section = 0
  for (let s = 0; s < grid.sectionStarts.length; s++)
    if (grid.sectionStarts[s]! <= index) section = s
  const offset = index - grid.sectionStarts[section]!
  return { section, row: Math.floor(offset / COLUMNS), column: offset % COLUMNS }
}
const sectionLength = (grid: Layout, section: number) =>
  (grid.sectionStarts[section + 1] ?? grid.items.length) - grid.sectionStarts[section]!

/**
 * The keyboard position after `key` (interaction plan): arrows move one
 * emoji and carry on across headings, Home and End go to the ends of the row,
 * Page Up and Page Down move one section. Null for any other key.
 */
export function move(grid: Layout, index: number, key: string): number | null {
  const count = grid.items.length
  if (!count) return null
  const here = position(grid, index)
  const rowStart = index - here.column
  const rowEnd =
    Math.min(
      rowStart + COLUMNS,
      grid.sectionStarts[here.section]! + sectionLength(grid, here.section),
    ) - 1
  switch (key) {
    case 'ArrowLeft':
      return Math.max(0, index - 1)
    case 'ArrowRight':
      return Math.min(count - 1, index + 1)
    case 'Home':
      return rowStart
    case 'End':
      return rowEnd
    case 'ArrowDown': {
      // The next row, in this section or the next one with items.
      if (rowEnd + 1 >= count) return index
      const next = position(grid, rowEnd + 1)
      const start = rowEnd + 1
      const length = Math.min(COLUMNS, sectionLength(grid, next.section) - next.row * COLUMNS)
      return start + Math.min(here.column, length - 1)
    }
    case 'ArrowUp': {
      if (rowStart === 0) return index
      const previous = position(grid, rowStart - 1)
      const start = rowStart - 1 - previous.column
      return start + Math.min(here.column, previous.column)
    }
    case 'PageDown': {
      for (let s = here.section + 1; s < grid.sectionStarts.length; s++)
        if (sectionLength(grid, s)) return grid.sectionStarts[s]!
      return count - 1
    }
    case 'PageUp': {
      if (index !== grid.sectionStarts[here.section]) return grid.sectionStarts[here.section]!
      for (let s = here.section - 1; s >= 0; s--)
        if (sectionLength(grid, s)) return grid.sectionStarts[s]!
      return 0
    }
    default:
      return null
  }
}

/** The row holding item `index`. */
export function rowOf(grid: Layout, index: number) {
  return grid.rows.find(
    (row): row is Extract<GridRow, { kind: 'cells' }> =>
      row.kind === 'cells' && index >= row.start && index < row.start + row.items.length,
  )
}

// ---- Choosing ----

/** What a choice gives back: the text it inserts and what it is. */
export type EmojiChoice =
  | { kind: 'standard'; text: string; name: string; tone: SkinTone }
  | { kind: 'custom'; text: string; name: string; emoji: EmojiView }

/**
 * A standard emoji inserts its character (with the tone), as the `:`
 * suggestions do (#78); a custom emoji inserts `:name:`.
 */
export function choice(item: PickerItem, tone: SkinTone): EmojiChoice {
  return item.kind === 'custom'
    ? { kind: 'custom', text: `:${item.name}:`, name: item.name, emoji: item.emoji }
    : { kind: 'standard', text: withTone(item.entry, tone), name: item.entry.name, tone }
}

export const recentKey = (item: PickerItem): Recent =>
  item.kind === 'custom' ? `c:${item.name}` : `s:${item.entry.name}`

const attached = /[\p{L}\p{N}_:]/u

/**
 * `value` with `chosen` replacing `start`–`end`, and the caret after it. A
 * custom `:name:` gets a space on each side that would otherwise touch a
 * letter, number, `_` or colon, since it only renders apart from them, and a
 * space after it at the end of the text, as the `:` suggestions add.
 */
export function insertAt(value: string, start: number, end: number, chosen: EmojiChoice) {
  let text = chosen.text
  if (chosen.kind === 'custom') {
    const before = value.slice(0, start).match(/.$/u)?.[0]
    const after = value.slice(end).match(/^./u)?.[0]
    if (before && attached.test(before)) text = ` ${text}`
    if (after === undefined || attached.test(after)) text = `${text} `
  }
  return { value: value.slice(0, start) + text + value.slice(end), caret: start + text.length }
}
