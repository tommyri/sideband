// The file an app comes in (#87). The server has checked it before anyone gets
// here, so this only picks it apart. docs/plan/notes/app-file.md
import type { Data, Raw } from './check'
import type { Place } from './installed'

export interface Field {
  text?: string
  number?: string
  yes?: string
  pick?: string
  day?: string
  person?: string
  entry?: string
  rows?: string
  max?: number
  lines?: boolean
  min?: number
  decimals?: number
  choices?: string[]
  /** The list that an `entry` is in. */
  list?: string
  of?: Record<string, Field>
  /** What one row is called. */
  one?: string
  count?: number
  once?: string
  optional?: boolean
  starts?: Data
}

export interface ListRules {
  list: Record<string, Field>
  see: 'everyone' | 'owner' | 'added' | 'closed'
  shows?: 'count' | 'who'
  add?: 'anyone' | 'manager'
  change?: Who | Record<string, Who>
  remove?: Who | 'nobody'
  each?: number
  once?: string
  lasts?: 'round' | 'always'
  /** What one entry is called. */
  one?: string
}
export type Who = 'owner' | 'anyone' | 'manager'

/** What an app says about its data. The server keeps to it, whatever the code does. */
export interface Rules {
  name: string
  round?: { every: 'day' | 'week'; on?: string; at: string; in: string }
  data?: Record<string, ListRules>
  /** The chat beside it, behind the seal of the list it follows. */
  chat?: { name: string; follows: string }
  /** One message in chat for each round, when it is done. */
  post?: { says: string; about: string }
}

export interface AppFile {
  name: string
  version: string
  author: string
  places: Place[]
  code: string
  rules: Rules
  /** The addresses of its pictures. */
  icon?: string
  picture?: string
}

/** What the first bytes of each kind of picture look like in base64. */
const KINDS = { iVBOR: 'png', '/9j/': 'jpeg', UklGR: 'webp' }

function address(picture: unknown): string | undefined {
  if (typeof picture !== 'string' || !/^[\w+/=]+$/.test(picture)) return undefined
  const kind = Object.entries(KINDS).find(([start]) => picture.startsWith(start))
  return kind && `data:image/${kind[1]};base64,${picture}`
}

/** Fails if it isn't an app at all. */
export function readApp(text: string): AppFile {
  const app = JSON.parse((JSON.parse(text) as { app: string }).app) as Raw & {
    rules: Rules & Raw
  }
  const { rules, version, author, places, code } = app
  if (typeof rules.name !== 'string' || typeof code !== 'string' || !Array.isArray(places))
    throw new Error('This isn’t an app.')
  return {
    name: rules.name,
    version: String(version),
    author: String(author),
    places: places as Place[],
    code,
    rules,
    icon: address(app.icon),
    picture: address(app.picture),
  }
}
