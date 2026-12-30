// What an app may show. An app returns a list of parts, in the same format as
// a card from a bot (docs/plan/notes/card-format.md), and may nest them
// freely. A scene is one of the parts: see scene-format.ts. Everything here
// comes from code we don't trust. docs/plan/notes/app-views.md is for authors.
import type { CardText } from '../../lib/generated/CardText'
import {
  action,
  field,
  isRaw,
  kindOf,
  line,
  oneLine,
  text,
  type Data,
  type Press,
  type Talks,
  type Raw,
} from './check'
import { checkScene, color, type Scene } from './scene-format'

/** A part that is safe to draw. */
export type AppPart =
  /** `dot` is the colour of a dot before it. */
  | { kind: 'text'; text: string; style: CardText; dot?: string }
  | { kind: 'link'; label: string; link: string }
  | { kind: 'action'; label: string; main: boolean; action: Press }
  /** `marked` makes a cell in a table stand out, and `talks` is what a reply to it is about. */
  | { kind: 'row' | 'column'; parts: AppPart[]; marked?: boolean; talks?: Talks }
  | { kind: 'scene'; scene: Scene }
  | PersonPart
  | {
      kind: 'tabs'
      tabs: { label: string; parts: AppPart[] }[]
      start: AppPart[]
      end: AppPart[]
    }
  | EarlierPart
  | TablePart
/** `known` is what to call someone Sideband doesn't know. */
export type PersonPart = { kind: 'person'; user: string; known: string }
/** The name of the round that shows, with a way to those before it. */
export type EarlierPart = { kind: 'earlier'; name: string; says: string }
export type TablePart = {
  kind: 'table'
  title: string
  says: string
  /** The names of the columns. Without them it is a plain list. */
  columns: (string | PersonPart)[]
  /** All rows are equally long. */
  rows: Cell[][]
  /** The columns that hold nothing but numbers. */
  numbers: boolean[]
}
export type Cell =
  | null
  | { kind: 'plain'; text: string }
  | Extract<AppPart, { kind: 'text' | 'action' | 'link' | 'person' }>
  /** Texts below each other. */
  | { kind: 'row' | 'column'; parts: AppPart[]; marked?: boolean; talks?: Talks }

/** What stands below the app's name in the channel list. */
export interface Line {
  text: string
  /** The app is waiting for something from this member. */
  waits: boolean
}

const MAX_PARTS = 5000
const MAX_DEPTH = 40
const MAX_LABEL = 40
const MAX_TITLE = 60
const MAX_SAYS = 500
const MAX_TABS = 8
const MAX_COLUMNS = 8
const MAX_ROWS = 200

const STYLES: Record<string, CardText> = { title: 'title', note: 'note', strong: 'strong' }
const FIELDS: Record<string, string[]> = {
  text: ['text', 'as', 'dot', 'fallback'],
  button: ['button', 'link', 'does', 'with', 'form', 'id', 'about', 'opens', 'main', 'fallback'],
  row: ['row', 'fallback'],
  column: ['column', 'marked', 'about', 'fallback'],
  scene: ['scene', 'title', 'says', 'shows', 'color', 'fallback'],
  person: ['person', 'fallback'],
  tabs: ['tabs', 'start', 'end', 'fallback'],
  earlier: ['earlier', 'says', 'fallback'],
  table: ['table', 'title', 'says', 'columns', 'fallback'],
}
const IN_TABLES = ['text', 'button', 'person', 'column']
/** The kinds for an error message. */
const ALL_KINDS = 'text, button, row, column, person, table, tabs, earlier or scene'

/** The parts to draw. Throws, saying where, if one of them isn't allowed. */
export function checkView(view: Data): AppPart[] {
  let count = 0
  const add = () => {
    if (++count > MAX_PARTS) throw new Error('The view has too many parts.')
  }

  const list = (parts: Data, at: string, depth: number): AppPart[] => {
    if (!Array.isArray(parts)) throw new Error(`${at} must be a list of parts.`)
    if (depth > MAX_DEPTH) throw new Error(`${at} is nested too deep.`)
    return parts.flatMap((part, index) => {
      // `ready && { text: … }` is false when there is nothing to show.
      if (part === null || typeof part === 'boolean') return []
      add()
      return one(part, `${at}[${index}]`, depth) ?? []
    })
  }

  const one = (part: Data, at: string, depth: number): AppPart | undefined => {
    if (!isRaw(part)) throw new Error(`${at} must be a part, such as { text: 'Hello' }.`)
    const kind = kindOf(part, FIELDS)
    const extra = Object.keys(part).find((name) => !FIELDS[kind]?.includes(name))
    const style = text(part, 'as', at)
    if (!kind || extra || (style && !Object.hasOwn(STYLES, style))) {
      const fallback = text(part, 'fallback', at)
      if (fallback) return { kind: 'text', text: fallback, style: 'body' }
      if (!kind) throw new Error(`${at} must be one ${ALL_KINDS}.`)
      throw new Error(extra ? `${at} can’t have “${extra}”.` : `${at}.as can’t be “${style}”.`)
    }
    switch (kind) {
      case 'text': {
        const shown = text(part, 'text', at)
        const dot = color(part, 'dot', at)
        return shown.trim()
          ? { kind, text: shown, style: (style && STYLES[style]) || 'body', ...(dot && { dot }) }
          : undefined
      }
      case 'button':
        return button(part, at)
      case 'scene':
        return { kind, scene: checkScene(part, at, add) }
      case 'row':
      case 'column': {
        const parts = list(field(part, kind), `${at}.${kind}`, depth + 1)
        const marked = field(part, 'marked') ?? false
        if (typeof marked !== 'boolean') throw new Error(`${at}.marked must be true or false.`)
        const talks = action(part, at) as Talks | undefined
        return parts.length
          ? { kind, parts, ...(marked && { marked }), ...(talks && { talks }) }
          : undefined
      }
      case 'person': {
        const user = text(part, 'person', at)
        return user ? { kind, user, known: line(part, 'fallback', at, 80) } : undefined
      }
      case 'earlier': {
        const name = line(part, 'earlier', at, MAX_LABEL)
        return name ? { kind, name, says: line(part, 'says', at, MAX_LABEL) } : undefined
      }
      case 'tabs':
        return tabs(part, at, depth)
      case 'table':
        return table(part, at, depth)
    }
  }

  const tabs = (part: Raw, at: string, depth: number): AppPart | undefined => {
    const given = field(part, 'tabs')
    if (!Array.isArray(given)) throw new Error(`${at}.tabs must be a list of tabs.`)
    if (given.length > MAX_TABS) throw new Error(`${at}.tabs can have ${MAX_TABS} tabs.`)
    const seen = new Set<string>()
    const all = given.flatMap((tab, index) => {
      if (tab === null || typeof tab === 'boolean') return []
      const place = `${at}.tabs[${index}]`
      if (!isRaw(tab))
        throw new Error(`${place} must be a tab, such as { tab: 'Diary', parts: [] }.`)
      const extra = Object.keys(tab).find((name) => name !== 'tab' && name !== 'parts')
      if (extra) throw new Error(`${place} can’t have “${extra}”.`)
      const label = line(tab, 'tab', place, MAX_LABEL)
      if (!label) throw new Error(`${place} needs a name in tab.`)
      if (seen.has(label)) throw new Error(`${place} has the same name as another tab.`)
      seen.add(label)
      return [{ label, parts: list(field(tab, 'parts') ?? [], `${place}.parts`, depth + 1) }]
    })
    if (!all.length) return undefined
    const beside = (name: 'start' | 'end') =>
      list(field(part, name) ?? [], `${at}.${name}`, depth + 1)
    return { kind: 'tabs', tabs: all, start: beside('start'), end: beside('end') }
  }

  const table = (part: Raw, at: string, depth: number): AppPart => {
    const title = line(part, 'title', at, MAX_TITLE)
    if (!title) throw new Error(`${at} needs a title.`)
    const names = field(part, 'columns') ?? []
    if (!Array.isArray(names)) throw new Error(`${at}.columns must be a list of names.`)
    const columns = names.map((name, i) => {
      const place = `${at}.columns[${i}]`
      if (!isRaw(name)) return line(names as unknown as Raw, `${i}`, `${at}.columns`, MAX_LABEL)
      const person = one(name, place, depth)
      if (person?.kind !== 'person') throw new Error(`${place} must be a name or a person.`)
      return person
    })
    const given = field(part, 'table')
    if (!Array.isArray(given)) throw new Error(`${at}.table must be a list of rows.`)
    if (given.length > MAX_ROWS) throw new Error(`${at}.table can have ${MAX_ROWS} rows.`)
    const rows = given.flatMap((row, y) => {
      if (row === null || typeof row === 'boolean') return []
      const place = `${at}.table[${y}]`
      if (!Array.isArray(row)) throw new Error(`${place} must be a list, with one value a column.`)
      if (columns.length && row.length > columns.length)
        throw new Error(`${place} has more values than there are columns.`)
      return [row.map((value, x) => cell(value, `${place}[${x}]`, depth))]
    })
    const wide = Math.max(columns.length, ...rows.map((row) => row.length))
    if (wide > MAX_COLUMNS) throw new Error(`${at} can have ${MAX_COLUMNS} columns.`)
    const each = Array.from({ length: wide }, (_, x) => x)
    const cells = rows.map((row) => each.map((x) => row[x]?.shown ?? null))
    return {
      kind: 'table',
      title,
      says: line(part, 'says', at, MAX_SAYS),
      columns,
      rows: cells,
      numbers: each.map(
        (x) =>
          rows.some((row) => row[x]?.number) &&
          rows.every((row) => !row[x]?.shown || row[x]!.number),
      ),
    }
  }

  const cell = (value: Data, at: string, depth: number): { shown: Cell; number: boolean } => {
    add()
    const number = typeof value === 'number'
    if (value === null || typeof value === 'boolean' || value === '')
      return { shown: null, number: false }
    if (number || typeof value === 'string')
      return { shown: { kind: 'plain', text: String(value) }, number }
    const kind = isRaw(value) && kindOf(value, FIELDS)
    if (kind && !IN_TABLES.includes(kind)) {
      const words = text(value, 'fallback', at)
      if (!words) throw new Error(`${at} can only be a value, a text, a button or a person.`)
      return { shown: { kind: 'plain', text: words }, number: false }
    }
    const shown = (one(value, at, depth) as Cell | undefined) ?? null
    if (shown?.kind === 'column' && shown.parts.some((part) => part.kind !== 'text'))
      throw new Error(`${at}.column can only have texts.`)
    return { shown, number: false }
  }

  return list(view, 'view', 0)
}

/**
 * What the app says in the channel list, or nothing. Words that are too long
 * are cut, because they often come from what members wrote.
 */
export function checkLine(view: Data): Line | null {
  const [part, ...more] = (Array.isArray(view) ? view : [view]).filter(
    (part) => part !== null && typeof part !== 'boolean',
  )
  if (part === undefined) return null
  if (more.length || !isRaw(part) || !Object.hasOwn(part, 'text'))
    throw new Error('In the channel list, a view is one text, such as { text: "Hungry" }.')
  const extra = Object.keys(part).find((name) => name !== 'text' && name !== 'waits')
  if (extra) throw new Error(`In the channel list, a text can’t have “${extra}”.`)
  const waits = field(part, 'waits') ?? false
  if (typeof waits !== 'boolean') throw new Error('view.waits must be true or false.')
  const words = [...oneLine(text(part, 'text', 'view'))]
  const shown =
    words.length > MAX_LABEL ? `${words.slice(0, MAX_LABEL - 1).join('')}…` : words.join('')
  return shown || waits ? { text: shown, waits } : null
}

function button(part: Raw, at: string): AppPart | undefined {
  const label = line(part, 'button', at, MAX_LABEL)
  if (!label) return undefined
  const link = text(part, 'link', at)
  const form = line(part, 'form', at, MAX_LABEL)
  const id = text(part, 'id', at)
  if (id && !form) throw new Error(`${at}.id is only for a form.`)
  const opens = text(part, 'opens', at)
  if (opens && opens !== 'room') throw new Error(`${at}.opens can only be 'room'.`)
  const acts = action(part, at)
  if ([link, form, opens, acts].filter(Boolean).length !== 1)
    throw new Error(`${at} needs either a link or something it does.`)
  const does: Press | undefined = opens ? { opens: 'room' } : form ? { form, id } : acts
  if (!does) return { kind: 'link', label, link: address(link, at) }
  const main = field(part, 'main') ?? false
  if (typeof main !== 'boolean') throw new Error(`${at}.main must be true or false.`)
  return { kind: 'action', label, main, action: does }
}

function address(link: string, at: string): string {
  let url: URL | undefined
  try {
    url = new URL(link)
  } catch {
    // Refused below.
  }
  if (url?.protocol !== 'https:' || url.username || url.password)
    throw new Error(`${at}.link must be an address that starts with https://.`)
  return url.href
}
