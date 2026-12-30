// What the checks of a view and of a scene share. All of it reads data from
// code we don't trust.
import type { BridgeAbout } from '../../lib/generated/BridgeAbout'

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

/** Pressing it opens the chat beside the app, with this above the message. */
export interface Talks {
  about: BridgeAbout
}

/** Pressing it goes to the app's own room. */
export interface Opens {
  opens: 'room'
}

/** What a press can do. */
export type Press = Action | OpensForm | Talks | Opens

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
export function action(part: Raw, at: string): Action | Talks | undefined {
  const about = field(part, 'about')
  if (about !== null && about !== false) {
    if (field(part, 'does') !== null) throw new Error(`${at} can’t have both does and about.`)
    if (!isRaw(about)) throw new Error(`${at}.about must be { list, id }.`)
    const extra = Object.keys(about).find((name) => !['list', 'id', 'row'].includes(name))
    if (extra) throw new Error(`${at}.about can’t have “${extra}”.`)
    const [list, id] = [text(about, 'list', `${at}.about`), text(about, 'id', `${at}.about`)]
    const row = field(about, 'row')
    if (!list || !id) throw new Error(`${at}.about needs a list and an id.`)
    if (row !== null && !(Number.isInteger(row) && (row as number) >= 0))
      throw new Error(`${at}.about.row must be a number from 0.`)
    return { about: { list, id, row: row as number | null } }
  }
  const name = text(part, 'does', at)
  if (name.length > MAX_ACTION) throw new Error(`${at}.does is too long.`)
  return name ? { name, value: field(part, 'with') } : undefined
}

/** The one of `kinds` that this part is, or nothing. */
export function kindOf(part: Raw, kinds: Record<string, unknown>): string {
  const found = Object.keys(kinds).filter((name) => Object.hasOwn(part, name))
  return found.length === 1 ? found[0]! : ''
}
