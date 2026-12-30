// The forms of an app (#246). The app lists the fields, and Sideband draws them,
// checks what is typed and says who can see it. The app hears nothing until the
// member shares it, except in its own check, which can't send anything anywhere.
// docs/plan/notes/app-data.md#forms is for authors.
import { field, isRaw, line, type Data, type Raw } from './check'
import type { Field, ListRules, Rules } from './file'

export interface Form {
  /** The list it adds to or changes. */
  list: string
  adds: boolean
  rules: ListRules
  title: string
  says: string
  send: string
  /** The heading when it changes something that is there. */
  fix: string
  asks: [string, Field][]
  /** The app looks at what is typed. */
  checks: boolean
  /** What to paste, when the app can read it from pictures. */
  pictures: string
}

/** What is in the fields: text as typed, a switch, or rows of those. */
export type Typed = Record<string, string | boolean | Row[]>
export type Row = Record<string, string | boolean>

const PARTS = [
  'adds',
  'changes',
  'title',
  'says',
  'asks',
  'send',
  'fix',
  'check',
  'reads',
  'pictures',
]
const MAX_NUMBER = Number.MAX_SAFE_INTEGER
export const MAX_ROWS = 50

/** A form that is safe to draw. `raw` comes from the app's code, and `rules` from its file. */
export function readForm(raw: Data, rules: Rules | undefined, name: string): Form {
  const at = `forms.${name}`
  if (!isRaw(raw)) throw new Error(`${at} must be a form.`)
  const extra = Object.keys(raw).find((part) => !PARTS.includes(part))
  if (extra) throw new Error(`${at} can’t have “${extra}”.`)
  const adds = field(raw, 'adds')
  const list = adds ?? field(raw, 'changes')
  if ((adds === null) === (field(raw, 'changes') === null) || typeof list !== 'string')
    throw new Error(`${at} needs a list, in either adds or changes.`)
  const data = rules?.data ?? {}
  if (!Object.hasOwn(data, list)) throw new Error(`${at}: there is no list called ${list}.`)
  const fields = data[list]!.list
  const names = field(raw, 'asks') ?? Object.keys(fields)
  if (!Array.isArray(names) || !names.length)
    throw new Error(`${at}.asks must be a list of fields.`)
  const asks = names.map((name): [string, Field] => {
    if (typeof name !== 'string' || !Object.hasOwn(fields, name))
      throw new Error(`${at}.asks: there is no such field in ${list}.`)
    return [name, fields[name]!]
  })
  if (new Set(names).size < names.length) throw new Error(`${at}.asks has a field twice.`)
  const missing = Object.entries(fields).find(
    ([name, { optional, starts }]) =>
      adds !== null && !optional && starts === undefined && !names.includes(name),
  )
  if (missing) throw new Error(`${at}.asks needs ${missing[0]}, because it must be filled in.`)
  const title = line(raw, 'title', at, 60)
  if (!title) throw new Error(`${at} needs a title.`)
  return {
    list,
    adds: adds !== null,
    rules: data[list]!,
    title,
    says: line(raw, 'says', at, 200),
    send: line(raw, 'send', at, 40) || 'Share',
    fix: line(raw, 'fix', at, 60) || title,
    asks,
    checks: field(raw, 'check') === true,
    pictures:
      field(raw, 'reads') === true ? line(raw, 'pictures', at, 60) || 'Paste a picture' : '',
  }
}

const emptyRow = (of: Record<string, Field>, row: Raw = {}): Row =>
  Object.fromEntries(Object.entries(of).map(([name, field]) => [name, shown(field, row[name])]))

const shown = (field: Field, value: Data | undefined): string | boolean => {
  const now = value ?? field.starts ?? null
  return field.yes !== undefined ? now === true : now === null ? '' : String(now)
}

/** What the fields start with: an entry that is there, or nothing. */
export function startsWith(asks: Form['asks'], item: Raw = {}): Typed {
  return Object.fromEntries(
    asks.map(([name, field]) => {
      if (field.rows === undefined) return [name, shown(field, item[name])]
      const rows = Array.isArray(item[name]) ? (item[name] as Raw[]) : []
      const count = field.count ?? Math.max(rows.length, field.optional ? 0 : 1)
      return [name, Array.from({ length: count }, (_, at) => emptyRow(field.of ?? {}, rows[at]))]
    }),
  )
}

export const newRow = (field: Field): Row => emptyRow(field.of ?? {})

/** Something that can't be sent as it is. `at` is the field, or `rounds.3.points` in a row. */
export interface Problem {
  at: string
  says: string
  /** Nothing is wrong yet: it just isn't filled in. */
  empty: boolean
}

/** What was typed, as the server wants it, and what is wrong with it. */
export function readTyped(asks: Form['asks'], typed: Typed): { item: Raw; problems: Problem[] } {
  const problems: Problem[] = []
  const item: Raw = {}
  for (const [name, field] of asks) {
    const value = typed[name]
    if (field.rows === undefined) {
      item[name] = one(field, value as string | boolean, name, '', problems)
      continue
    }
    const rows = value as Row[]
    if (!rows.length && !field.optional)
      problems.push({ at: name, says: `Add at least one to ${field.rows}.`, empty: true })
    const of = Object.entries(field.of ?? {})
    const label = field.one ?? field.rows
    const made = rows.map((row, i) =>
      Object.fromEntries(
        of.map(([inner, field]) => [
          inner,
          one(field, row[inner]!, `${name}.${i}.${inner}`, `${label} ${i + 1}: `, problems),
        ]),
      ),
    )
    const { once } = field
    if (once) {
      const seen = new Set<Data>()
      made.forEach((row, i) => {
        const value = row[once] ?? null
        if (value !== null && seen.has(value))
          problems.push({
            at: `${name}.${i}.${once}`,
            says: `${label} ${i + 1}: the same as one above.`,
            empty: false,
          })
        seen.add(value)
      })
    }
    item[name] = made.length ? made : null
  }
  return { item, problems }
}

function one(
  field: Field,
  value: string | boolean,
  at: string,
  before: string,
  problems: Problem[],
): Data {
  if (typeof value === 'boolean') return value
  const label = labelOf(field)
  const wrong = (says: string, empty = false) => {
    problems.push({ at, says: before + says, empty })
    return null
  }
  const text = value.trim()
  if (!text) {
    if (field.optional || field.starts !== undefined) return null
    const chosen = [field.pick, field.person, field.entry, field.day].some((x) => x !== undefined)
    return wrong(chosen ? `Choose something for ${label}.` : `${label} must be filled in.`, true)
  }
  if (field.text !== undefined) {
    const most = field.max ?? 200
    return [...text.normalize('NFC')].length > most
      ? wrong(`${label} can have ${most} characters.`)
      : text
  }
  if (field.number === undefined) return text
  const number = /^[-−]?\d+([.,]\d+)?$/.test(text)
    ? Number(text.replace('−', '-').replace(',', '.'))
    : NaN
  if (Number.isNaN(number) || Math.abs(number) > MAX_NUMBER)
    return wrong(`${label} must be a number.`)
  const { min, max, decimals = 0 } = field
  if ((min !== undefined && number < min) || (max !== undefined && number > max)) {
    if (min === undefined) return wrong(`${label} can be at most ${max}.`)
    if (max === undefined) return wrong(`${label} must be at least ${min}.`)
    return wrong(`${label} must be from ${min} to ${max}.`)
  }
  if (Number(number.toFixed(decimals)) !== number)
    return wrong(
      decimals
        ? `${label} can have ${decimals} decimal${decimals === 1 ? '' : 's'}.`
        : `${label} must be a whole number.`,
    )
  // The server has no −0.
  return number || 0
}

export const labelOf = (field: Field): string =>
  field.text ??
  field.number ??
  field.yes ??
  field.pick ??
  field.day ??
  field.person ??
  field.entry ??
  field.rows ??
  ''

/** What someone typed, as text they can keep. */
export function asText(asks: Form['asks'], typed: Typed): string {
  const value = (value: string | boolean) =>
    typeof value === 'boolean' ? (value ? 'Yes' : 'No') : value.trim()
  return asks
    .map(([name, field]) => {
      const now = typed[name]!
      if (!Array.isArray(now)) return `${labelOf(field)}: ${value(now)}`
      const rows = now.map((row, i) => {
        const cells = Object.entries(field.of ?? {}).map(
          ([name, field]) => `${labelOf(field)}: ${value(row[name]!)}`,
        )
        return `${i + 1}. ${cells.join(', ')}`
      })
      return [`${labelOf(field)}:`, ...rows].join('\n')
    })
    .join('\n')
}

/** What the app said about what is typed. */
export type Verdict = { good: boolean; says: string } | null

export function readVerdict(answer: Data): Verdict {
  if (answer === null || answer === '') return null
  if (typeof answer === 'string') return { good: false, says: cut(answer) }
  if (isRaw(answer) && typeof answer.good === 'string' && Object.keys(answer).length === 1)
    return { good: true, says: cut(answer.good) }
  throw new Error('A check must return what is wrong as text, { good: "…" } or nothing.')
}

/** What the app found in the pictures. */
export interface Found {
  typed: Typed
  says: string
  /** It can't use them. */
  bad: boolean
  /** For its own check. Sideband doesn't look at it. */
  kept: Data
}

/** Puts what the app found into what is typed. What it didn't find stays. */
export function readFound(answer: Data, asks: Form['asks'], typed: Typed): Found {
  if (answer === null) return { typed, says: '', bad: false, kept: null }
  if (typeof answer === 'string') return { typed, says: cut(answer), bad: true, kept: null }
  const wrong = 'reads must return what is wrong as text, or { fill, says, keep }.'
  if (
    !isRaw(answer) ||
    Object.keys(answer).some((name) => !['fill', 'says', 'keep'].includes(name))
  )
    throw new Error(wrong)
  const fill = field(answer, 'fill') ?? {}
  if (!isRaw(fill)) throw new Error(wrong)
  const values = (fields: [string, Field][], from: Raw, old: Row): Row =>
    Object.fromEntries(
      fields.map(([name, inner]) => {
        const value = field(from, name)
        return [
          name,
          value === null || typeof value === 'object' ? old[name]! : shown(inner, value),
        ]
      }),
    )
  const next = asks.map(([name, inner]) => {
    const old = typed[name]!
    if (!Array.isArray(old)) return [name, values([[name, inner]], fill, { [name]: old })[name]!]
    const rows = field(fill, name)
    if (!Array.isArray(rows)) return [name, old]
    const count = inner.count ?? Math.min(MAX_ROWS, Math.max(old.length, rows.length))
    const of = Object.entries(inner.of ?? {})
    return [
      name,
      Array.from({ length: count }, (_, at) => {
        const [row, before] = [rows[at] ?? null, old[at] ?? newRow(inner)]
        return isRaw(row) ? values(of, row, before) : before
      }),
    ]
  })
  return {
    typed: Object.fromEntries(next) as Typed,
    says: cut(line(answer, 'says', 'reads', 200)),
    bad: false,
    kept: field(answer, 'keep'),
  }
}
const cut = (text: string) => line({ text }, 'text', 'check', 200)

const LETTERS = '0123456789ABCDEFGHJKMNPQRSTVWXYZ'
/** An id for something new. Random, because others see it, and written as the server writes ids. */
export function randomId(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(26))
  // 26 letters of 5 bits are 130, so the first has only 3.
  return Array.from(bytes, (byte, at) => LETTERS[byte % (at ? 32 : 8)]).join('')
}
