// What an app keeps, as the server tells it, and how the app gets it (#243).
// docs/plan/notes/app-data.md says what each name means.
import type { AppChangeInput } from '../../lib/generated/AppChangeInput'
import type { AppEntryView } from '../../lib/generated/AppEntryView'
import type { AppFactsView } from '../../lib/generated/AppFactsView'
import type { AppRoundView } from '../../lib/generated/AppRoundView'
import type { AppUpdateView } from '../../lib/generated/AppUpdateView'
import { field, isRaw, type Data, type Raw } from './check'
import type { Rules } from './file'

const NOTHING: AppFactsView = { count: null, who: null, waiting: null }

export interface Known {
  manager: boolean
  round: AppRoundView | null
  /** The channel of the chat beside it, when this member may read it. */
  chat: string | null
  lists: Record<string, { entries: AppEntryView[]; facts: AppFactsView }>
}
export const nothingKnown = (): Known => ({
  manager: false,
  round: null,
  chat: null,
  lists: {},
})

/** One update after another, into `known`. */
export function learn(known: Known, update: AppUpdateView): Known {
  const next = update.reset ? nothingKnown() : { ...known, lists: { ...known.lists } }
  if (update.round) next.round = update.round
  if (update.manager !== null) next.manager = update.manager
  if (update.chat) next.chat = update.chat
  for (const { name, entries, removed, facts } of update.lists) {
    const old = next.lists[name] ?? { entries: [], facts: NOTHING }
    const all = new Map(old.entries.map((entry) => [entry.id, entry]))
    removed.forEach((id) => all.delete(id))
    entries.forEach((entry) => all.set(entry.id, entry))
    next.lists[name] = {
      entries: [...all.values()].sort((a, b) => a.at - b.at || (a.id < b.id ? -1 : 1)),
      facts: facts ?? old.facts,
    }
  }
  return next
}

/** What the app gets to draw from. Sideband adds where it shows. */
export function viewData(rules: Rules, known: Known, me: string): Raw {
  const lists = Object.keys(rules.data ?? {}).map((name) => {
    const { entries, facts } = known.lists[name] ?? { entries: [], facts: NOTHING }
    const all = entries.map(({ item, ...entry }) => ({ ...(item as Raw), ...entry }))
    return [name, { all, mine: all.filter(({ by }) => by === me), ...facts }]
  })
  return {
    ...(Object.fromEntries(lists) as Raw),
    me,
    manager: known.manager,
    ...(known.round && { round: { ...known.round } }),
  }
}

const plain = (part: Data, what: string): Raw => {
  if (!isRaw(part)) throw new Error(`${what} must be an object.`)
  return part
}

/** What the app wants to change after a press. `newId` is for what is added first, by a form. */
export function wantedChanges(changes: Data, newId?: string): AppChangeInput[] {
  if (changes === null) return []
  if (!Array.isArray(changes)) throw new Error('An action must return a list of changes.')
  return changes.map((change, at) => {
    const part = plain(change, `Change ${at + 1}`)
    const list = (['add', 'change', 'remove'] as const).filter((kind) => Object.hasOwn(part, kind))
    const [kind] = list
    const name = kind && part[kind]
    const id = field(part, 'id')
    if (list.length !== 1 || typeof name !== 'string')
      throw new Error(`Change ${at + 1} must add, change or remove something in a list.`)
    if (kind === 'add') {
      const item = plain(field(part, 'item'), 'item')
      return { kind, list: name, item, ...(newId && at === 0 && { id: newId }) }
    }
    if (typeof id !== 'string') throw new Error(`Change ${at + 1} needs an id.`)
    if (kind === 'remove') return { kind, list: name, id }
    return { kind: 'edit', list: name, id, to: plain(field(part, 'to'), 'to') }
  })
}
