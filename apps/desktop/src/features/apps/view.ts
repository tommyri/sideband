// What an app may show. An app returns a list of parts, in the same format as
// a card from a bot (docs/plan/notes/card-format.md), and may nest them
// freely. Everything here comes from code we don't trust.
import type { CardText } from '../../lib/generated/CardText'

/** Plain data: what goes into an app and what comes out. */
export type Data = null | boolean | number | string | Data[] | { [name: string]: Data }

/** A part that is safe to draw. */
export type AppPart =
  | { kind: 'text'; text: string; style: CardText }
  | { kind: 'link'; label: string; link: string }
  /** Pressing it sends `action` back to the app, with `value`. */
  | { kind: 'action'; label: string; action: string; value: Data }
  | { kind: 'row' | 'column'; parts: AppPart[] }

const MAX_PARTS = 5000
const MAX_DEPTH = 40
const MAX_LABEL = 40
const MAX_ACTION = 100

const STYLES: Record<string, CardText> = { title: 'title', note: 'note', strong: 'strong' }
const FIELDS: Record<string, string[]> = {
  text: ['text', 'as', 'fallback'],
  button: ['button', 'link', 'does', 'with', 'fallback'],
  row: ['row', 'fallback'],
  column: ['column', 'fallback'],
}
/** New lines, and characters that turn the direction of the text around. */
const HIDDEN = /[\p{Cc}\p{Zl}\p{Zp}\p{Bidi_Control}]/u

type Raw = { [name: string]: Data }

/** The parts to draw. Throws, saying where, if one of them isn't allowed. */
export function checkView(view: Data): AppPart[] {
  let count = 0

  const list = (parts: Data | undefined, at: string, depth: number): AppPart[] => {
    if (!Array.isArray(parts)) throw new Error(`${at} must be a list of parts.`)
    if (depth > MAX_DEPTH) throw new Error(`${at} is nested too deep.`)
    return parts.flatMap((part, index) => {
      // `ready && { text: … }` is false when there is nothing to show.
      if (part === null || typeof part === 'boolean') return []
      if (++count > MAX_PARTS) throw new Error('The view has too many parts.')
      return one(part, `${at}[${index}]`, depth) ?? []
    })
  }

  const one = (part: Data, at: string, depth: number): AppPart | undefined => {
    if (typeof part !== 'object' || part === null || Array.isArray(part))
      throw new Error(`${at} must be a part, such as { text: 'Hello' }.`)
    const kinds = Object.keys(FIELDS).filter((name) => Object.hasOwn(part, name))
    const kind = kinds.length === 1 ? kinds[0]! : ''
    const extra = Object.keys(part).find((name) => !FIELDS[kind]?.includes(name))
    const style = text(part, 'as', at)
    if (!kind || extra || (style && !Object.hasOwn(STYLES, style))) {
      const fallback = text(part, 'fallback', at)
      if (fallback) return { kind: 'text', text: fallback, style: 'body' }
      if (!kind) throw new Error(`${at} must be one text, button, row or column.`)
      throw new Error(extra ? `${at} can’t have “${extra}”.` : `${at}.as can’t be “${style}”.`)
    }
    if (kind === 'text') {
      const shown = text(part, 'text', at)
      return shown.trim()
        ? { kind, text: shown, style: (style && STYLES[style]) || 'body' }
        : undefined
    }
    if (kind === 'button') return button(part, at)
    if (kind !== 'row' && kind !== 'column') return undefined
    const parts = list(part[kind], `${at}.${kind}`, depth + 1)
    return parts.length ? { kind, parts } : undefined
  }

  return list(view, 'view', 0)
}

function text(part: Raw, name: string, at: string): string {
  const value = Object.hasOwn(part, name) ? part[name] : null
  if (value === null || value === undefined) return ''
  if (typeof value === 'number') return String(value)
  if (typeof value !== 'string') throw new Error(`${at}.${name} must be text.`)
  return value
}

function button(part: Raw, at: string): AppPart | undefined {
  const label = text(part, 'button', at).normalize('NFC').trim()
  if (!label) return undefined
  if (HIDDEN.test(label)) throw new Error(`${at}.button must be one line of plain text.`)
  if ([...label].length > MAX_LABEL)
    throw new Error(`${at}.button can have ${MAX_LABEL} characters.`)
  const link = text(part, 'link', at)
  const action = text(part, 'does', at)
  if (!link === !action) throw new Error(`${at} needs either a link or something it does.`)
  if (link) return { kind: 'link', label, link: address(link, at) }
  if (action.length > MAX_ACTION) throw new Error(`${at}.does is too long.`)
  return { kind: 'action', label, action, value: Object.hasOwn(part, 'with') ? part.with! : null }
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
