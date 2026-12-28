// What an app may show. An app returns a list of parts, in the same format as
// a card from a bot (docs/plan/notes/card-format.md), and may nest them
// freely. A scene is one of the parts: see scene.ts. Everything here comes from
// code we don't trust.
import type { CardText } from '../../lib/generated/CardText'
import { action, field, isRaw, kindOf, line, text, type Action, type Data, type Raw } from './check'
import { checkScene, type Scene } from './scene-format'

/** A part that is safe to draw. */
export type AppPart =
  | { kind: 'text'; text: string; style: CardText }
  | { kind: 'link'; label: string; link: string }
  | { kind: 'action'; label: string; main: boolean; action: Action }
  | { kind: 'row' | 'column'; parts: AppPart[] }
  | { kind: 'scene'; scene: Scene }

const MAX_PARTS = 5000
const MAX_DEPTH = 40
const MAX_LABEL = 40

const STYLES: Record<string, CardText> = { title: 'title', note: 'note', strong: 'strong' }
const FIELDS: Record<string, string[]> = {
  text: ['text', 'as', 'fallback'],
  button: ['button', 'link', 'does', 'with', 'main', 'fallback'],
  row: ['row', 'fallback'],
  column: ['column', 'fallback'],
  scene: ['scene', 'title', 'says', 'shows', 'color', 'fallback'],
}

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
      if (!kind) throw new Error(`${at} must be one text, button, row, column or scene.`)
      throw new Error(extra ? `${at} can’t have “${extra}”.` : `${at}.as can’t be “${style}”.`)
    }
    switch (kind) {
      case 'text': {
        const shown = text(part, 'text', at)
        return shown.trim()
          ? { kind, text: shown, style: (style && STYLES[style]) || 'body' }
          : undefined
      }
      case 'button':
        return button(part, at)
      case 'scene':
        return { kind, scene: checkScene(part, at, add) }
      case 'row':
      case 'column': {
        const parts = list(field(part, kind), `${at}.${kind}`, depth + 1)
        return parts.length ? { kind, parts } : undefined
      }
    }
  }

  return list(view, 'view', 0)
}

function button(part: Raw, at: string): AppPart | undefined {
  const label = line(part, 'button', at, MAX_LABEL)
  if (!label) return undefined
  const link = text(part, 'link', at)
  const does = action(part, at)
  if (!link === !does) throw new Error(`${at} needs either a link or something it does.`)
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
