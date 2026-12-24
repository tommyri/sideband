import type { PostNote } from '../../lib/generated/PostNote'

/** A post that shows what a card can do, in the format of card-format.md. */
export const examplePost = `{
  "content": "Season 2 of The Last Ferry is ready",
  "card": [
    {"text": "The Last Ferry", "as": "title"},
    {"text": "Season 2 · 8 episodes", "as": "note"},
    {"text": "The harbour has closed for the winter, and someone has to keep the light on."},
    {"button": "Open in Jellyfin",
     "link": "https://jellyfin.example.org/show/42"}
  ]
}`

/**
 * Where each value starts in a JSON text, by the server's name for it, such as
 * `card[2].link`. Broken JSON gives the places before the break.
 */
export function places(text: string) {
  const found = new Map<string, number>()
  let at = 0
  const space = () => {
    while (/\s/.test(text[at] ?? '')) at++
  }
  const string = () => {
    const start = at++
    while (at < text.length && text[at] !== '"') at += text[at] === '\\' ? 2 : 1
    at++
    return JSON.parse(text.slice(start, at)) as string
  }
  const list = (end: string, item: (index: number) => void) => {
    at++
    space()
    for (let index = 0; text[at] !== end; index++) {
      if (at >= text.length) throw new SyntaxError('unfinished')
      item(index)
      space()
      if (text[at] === ',') at++
      else if (text[at] !== end) throw new SyntaxError('expected a comma')
      space()
    }
    at++
  }
  const value = (path: string) => {
    space()
    if (text[at] === '{')
      list('}', () => {
        const start = at
        if (text[at] !== '"') throw new SyntaxError('expected a name')
        const name = path ? `${path}.${string()}` : string()
        found.set(name, start)
        space()
        if (text[at++] !== ':') throw new SyntaxError('expected a colon')
        value(name)
      })
    else if (text[at] === '[')
      list(']', (index) => {
        const name = `${path}[${index}]`
        found.set(name, at)
        value(name)
      })
    else if (text[at] === '"') string()
    else {
      const start = at
      while (/[^\s,[\]{}:"]/.test(text[at] ?? '')) at++
      if (at === start) throw new SyntaxError('expected a value')
    }
  }
  try {
    value('')
  } catch {
    // The server says what is wrong. The places found so far still help.
  }
  return found
}

export type Placed = { line: number | null; words: string }

const broken = /^(is not valid JSON: .*) at line (\d+) column \d+$/
const changed: Record<string, string> = {
  shortened: 'this text is shortened to fit',
  'left out, empty': 'this is empty, so it’s left out',
  'replaced by its fallback': 'this shows its fallback',
}

/** What the server says about a post, with the line it is about. */
export function placeNotes(text: string, notes: PostNote[]): Placed[] {
  const found = places(text)
  const last = text.split('\n').length
  return notes.map(({ at, note }) => {
    const json = at === 'body' && broken.exec(note)
    if (json) return { line: Math.min(Number(json[2]), last), words: `this ${json[1]}` }
    // Something missing has no place of its own, so point at what lacks it.
    let place = at
    while (place && !found.has(place)) place = place.replace(/(\.?[^.[\]]+|\[\d+\])$/, '')
    const offset = found.get(place)
    const line = offset === undefined ? null : text.slice(0, offset).split('\n').length
    const name = at.endsWith(']') ? 'this part' : at === 'body' ? 'the post' : `"${field(at)}"`
    const words = changed[note] ?? (note.startsWith('unknown') || !at ? note : `${name} ${note}`)
    return { line, words }
  })
}

const field = (at: string) => at.slice(at.lastIndexOf('.') + 1)

/** `Line 8: "link" must start with https://. 2 more.` */
export function noteText(notes: Placed[], more: string) {
  const [first] = notes
  if (!first) return ''
  const words = first.line === null ? upper(first.words) : `Line ${first.line}: ${first.words}`
  const rest = notes.length - 1
  return `${words}${/[.!?…]$/.test(words) ? '' : '.'}${rest ? ` ${rest} more ${more}${rest > 1 ? 's' : ''}.` : ''}`
}
const upper = (text: string) => text.charAt(0).toUpperCase() + text.slice(1)
