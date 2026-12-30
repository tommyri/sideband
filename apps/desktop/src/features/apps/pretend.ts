// Pretend friends for trying an app before it's installed (#87). Everything
// here is made from the app's rules, stays on this computer and is forgotten.
// It follows the same rules as the server, as far as an app would notice.
import type { AppEntryView } from '../../lib/generated/AppEntryView'
import type { Data, Raw } from './check'
import type { AppFile, Field, ListRules, Rules, Who } from './file'
import { viewData, wantedChanges, type Known } from './shared'

export const ME = 'pretend-you'
const FRIENDS = ['Robin', 'Kim', 'Sam', 'Max']
const id = (name: string) => `pretend-${name.toLowerCase()}`
/** Max never takes part, so that an app can show who is missing. */
const TAKES_PART = [...FRIENDS.slice(0, 3).map(id), ME]
export const FRIENDS_HERE = [
  ...FRIENDS.map((name) => ({ id: id(name), name })),
  { id: ME, name: 'You' },
].map(({ id, name }) => ({
  id,
  displayName: name,
  username: name.toLowerCase(),
  deleted: false,
}))

const HOUR = 3_600_000
const DAY = 24 * HOUR
const DAYS = ['sunday', 'monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday']
/** Entries that each of them has in a list with room for more. */
const EACH = 2

/** The same numbers each time, so that nothing jumps when someone tries again. */
function numbers(seed: number) {
  let state = seed
  return () => {
    state = (state * 1_103_515_245 + 12_345) % 2_147_483_648
    return state / 2_147_483_648
  }
}

/** The round that is open now. Good enough while clocks change. */
export function openRound(round: NonNullable<Rules['round']>, now: number): Known['round'] {
  const parts = Object.fromEntries(
    new Intl.DateTimeFormat('en-CA', {
      timeZone: round.in,
      dateStyle: 'short',
      timeStyle: 'medium',
      hourCycle: 'h23',
    })
      .formatToParts(now)
      .map(({ type, value }) => [type, Number(value)]),
  )
  const today = Date.UTC(parts.year!, parts.month! - 1, parts.day)
  const [hour, minute] = round.at.split(':').map(Number)
  const clock = today + parts.hour! * HOUR + parts.minute! * 60_000 + parts.second! * 1000
  let start = today + hour! * HOUR + minute! * 60_000
  let length = DAY
  if (round.every === 'week') {
    start -= ((new Date(today).getUTCDay() - DAYS.indexOf(round.on ?? 'monday') + 7) % 7) * DAY
    length = 7 * DAY
  }
  if (start > clock) start -= length
  const opens = now - (now % 1000) - (clock - start)
  return {
    day: new Date(start).toISOString().slice(0, 10),
    opens,
    closes: opens + length,
    open: true,
  }
}

type Lists = Record<string, AppEntryView[]>

/** `nth` is for a field that can't have the same value twice. */
function madeUp(field: Field, at: number, random: () => number, lists: Lists, nth?: number): Data {
  const some = <T>(all: T[]) => all[(nth ?? Math.floor(random() * all.length)) % all.length]
  if (field.text !== undefined) {
    const label = field.text.trim()
    const text = /[?.!:]$/.test(label) || label.length > 20 ? 'Example' : label
    return [...`${text} ${at + 1}`].slice(0, field.max ?? 200).join('')
  }
  if (field.number !== undefined) {
    const min = field.min ?? Math.min(0, field.max ?? 0)
    const max = field.max ?? min + 20
    const value = nth === undefined ? min + random() * (max - min) : Math.min(max, min + nth)
    return Number(value.toFixed(field.decimals ?? 0))
  }
  if (field.yes !== undefined) return at % 2 ? random() < 0.5 : (field.starts ?? false)
  if (field.pick !== undefined) return some(field.choices ?? []) ?? null
  if (field.day !== undefined) {
    const days = nth ?? Math.floor(random() * 14)
    return new Date(Date.now() + days * DAY).toISOString().slice(0, 10)
  }
  if (field.person !== undefined) return some(TAKES_PART)!
  if (field.entry !== undefined) return some(lists[field.list ?? ''] ?? [])?.id ?? null
  return Array.from({ length: field.count ?? 3 + Math.floor(random() * 5) }, (_, row) =>
    item(field.of ?? {}, row, random, lists, field.once, row),
  )
}

function item(
  fields: Record<string, Field>,
  at: number,
  random: () => number,
  lists: Lists,
  once?: string,
  nth?: number,
): Raw {
  return Object.fromEntries(
    Object.entries(fields).map(([name, field]) => [
      name,
      madeUp(field, at, random, lists, name === once ? nth : undefined),
    ]),
  )
}

/** Lists that others point into come first. */
function inOrder(data: Record<string, ListRules>): string[] {
  const done = new Set<string>()
  const visit = (name: string, above: string[]) => {
    if (done.has(name) || above.includes(name)) return
    const fields = Object.values(data[name]?.list ?? {})
    for (const field of [...fields, ...fields.flatMap(({ of }) => Object.values(of ?? {}))])
      if (field.entry !== undefined && field.list) visit(field.list, [...above, name])
    done.add(name)
  }
  Object.keys(data).forEach((name) => visit(name, []))
  return [...done]
}

const mayAct = (who: Who | 'nobody' | undefined, entry: AppEntryView) =>
  who === 'anyone' || who === 'manager' || (who === 'owner' && entry.by === ME)

export interface Pretend {
  data: Raw
  /** Does what a press led to, or fails as the server would. */
  change: (changes: Data) => void
}

/** A server that only this app and the pretend friends are on. */
export function pretend({ rules }: AppFile, now = Date.now()): Pretend {
  const data = rules.data ?? {}
  const round = rules.round ? openRound(rules.round, now) : null
  const lists: Lists = {}
  let made = 0
  const nextId = () => `pretend-${++made}`
  for (const name of inOrder(data)) {
    const { list, each = 100, once } = data[name]!
    const random = numbers(name.length + 7)
    const entries: AppEntryView[] = []
    for (let turn = 0; turn < Math.min(each, EACH); turn++)
      for (const by of TAKES_PART) {
        const at = entries.length
        const time = now - (EACH * TAKES_PART.length - at) * 5 * 60_000
        entries.push({
          id: nextId(),
          by,
          at: Math.max(time, round?.opens ?? 0),
          changed: null,
          item: item(list, at, random, lists, once, turn),
        })
      }
    lists[name] = entries
  }

  const known = (): Known => ({
    manager: true,
    round,
    chat: null,
    lists: Object.fromEntries(
      Object.entries(data).map(([name, { see, shows, lasts }]) => {
        const all = lists[name]!
        const mine = all.filter(({ by }) => by === ME)
        const sees = see === 'everyone' || (see === 'added' && mine.length > 0)
        const who = [...new Set(all.map(({ by }) => by))].sort()
        const everyone = FRIENDS_HERE.map(({ id }) => id).sort()
        return [
          name,
          {
            entries: sees ? all : mine,
            facts: {
              count: sees || shows ? all.length : null,
              who: sees || shows === 'who' ? who : null,
              waiting:
                shows === 'who' && round && lasts !== 'always'
                  ? everyone.filter((id) => !who.includes(id))
                  : null,
            },
          },
        ]
      }),
    ),
  })

  const app: Pretend = {
    data: viewData(rules, known(), ME),
    change(changes) {
      const before = { ...lists }
      try {
        for (const change of wantedChanges(changes)) {
          const list = data[change.list]
          const entries = lists[change.list]
          if (!list || !entries) throw new Error(`There is no list called ${change.list}.`)
          if (change.kind === 'add') {
            if (entries.filter(({ by }) => by === ME).length >= (list.each ?? 100))
              throw new Error('You can’t add more.')
            const fields = Object.entries(list.list).map(([name, field]) => {
              const value = change.item[name] ?? field.starts ?? null
              if (value === null && !field.optional) throw new Error(`${name} is missing.`)
              return [name, value]
            })
            const item = Object.fromEntries(fields) as Raw
            const added = { id: nextId(), by: ME, at: Date.now(), changed: null, item }
            lists[change.list] = [...entries, added]
            continue
          }
          const entry = entries.find(({ id }) => id === change.id)
          if (!entry) throw new Error('It’s gone.')
          if (change.kind === 'remove') {
            const sealed = list.see === 'added' || list.see === 'closed'
            if (sealed || list.remove === 'nobody') throw new Error('It can’t be removed.')
            lists[change.list] = entries.filter((one) => one !== entry)
            continue
          }
          for (const name of Object.keys(change.to)) {
            const who = typeof list.change === 'object' ? list.change[name] : list.change
            if (!mayAct(who, entry)) throw new Error(`You can’t change ${name}.`)
          }
          const changed = {
            ...entry,
            changed: list.see === 'closed' ? null : Date.now(),
            item: { ...entry.item, ...change.to },
          }
          lists[change.list] = entries.map((one) => (one === entry ? changed : one))
        }
      } catch (error) {
        Object.assign(lists, before)
        throw error
      }
      app.data = viewData(rules, known(), ME)
    },
  }
  return app
}
