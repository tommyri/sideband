// What the checks of a view and of a scene share. All of it reads data from
// code we don't trust.

/** Plain data: what goes into an app and what comes out. */
export type Data = null | boolean | number | string | Data[] | { [name: string]: Data }
export type Raw = { [name: string]: Data }

/** Pressing it sends `name` back to the app, with `value`. */
export interface Action {
  name: string
  value: Data
}

/** Pressing it opens one of the app's forms, for a new entry or for one that is there. */
export interface OpensForm {
  form: string
  id: string
}

const MAX_ACTION = 100
/** New lines, and characters that turn the direction of the text around. */
const HIDDEN = /[\p{Cc}\p{Zl}\p{Zp}\p{Bidi_Control}]/u

export function field(part: Raw, name: string): Data {
  return Object.hasOwn(part, name) ? part[name]! : null
}

export function isRaw(part: Data): part is Raw {
  return typeof part === 'object' && part !== null && !Array.isArray(part)
}

export function text(part: Raw, name: string, at: string): string {
  const value = field(part, name)
  if (value === null) return ''
  if (typeof value === 'number') return String(value)
  if (typeof value !== 'string') throw new Error(`${at}.${name} must be text.`)
  return value
}

/** One line of plain text, or nothing. */
export function line(part: Raw, name: string, at: string, most: number): string {
  const value = text(part, name, at).normalize('NFC').trim()
  if (HIDDEN.test(value)) throw new Error(`${at}.${name} must be one line of plain text.`)
  if ([...value].length > most) throw new Error(`${at}.${name} can have ${most} characters.`)
  return value
}

/** The text on one line, without anything hidden. */
export function oneLine(value: string): string {
  return value.normalize('NFC').replace(new RegExp(HIDDEN, 'gu'), ' ').replace(/\s+/g, ' ').trim()
}

/** What pressing the part does, if anything. */
export function action(part: Raw, at: string): Action | undefined {
  const name = text(part, 'does', at)
  if (name.length > MAX_ACTION) throw new Error(`${at}.does is too long.`)
  return name ? { name, value: field(part, 'with') } : undefined
}

/** The one of `kinds` that this part is, or nothing. */
export function kindOf(part: Raw, kinds: Record<string, unknown>): string {
  const found = Object.keys(kinds).filter((name) => Object.hasOwn(part, name))
  return found.length === 1 ? found[0]! : ''
}
