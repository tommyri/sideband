import type { ReactionLimitsView } from '../../lib/generated/ReactionLimitsView'
import type { ServerSettingsFields } from '../../lib/generated/ServerSettingsFields'
import type { ServerSettingsView } from '../../lib/generated/ServerSettingsView'
import type { SettingsFieldChangeView } from '../../lib/generated/SettingsFieldChangeView'
import {
  parseLimit,
  reactionLimitFields,
  type Drafts,
  type ReactionLimitKey,
} from './reactions/model'
import {
  fieldValue,
  limitFields,
  parseLimit as parseEmojiLimit,
  type LimitKey,
} from './emoji/model'
import type { EmojiLimitsView } from '../emoji/api'

export type StagedIcon = { data: string; preview: string; uploadedId?: string }
export type SettingsKey = Exclude<keyof ServerSettingsFields, 'revision'>
export type Side = 'mine' | 'server'
type Icon = { id: string | null; preview: string | null }
type Value = string | boolean | Icon

export type Change<K> = {
  key: K
  opening: Value
  mine: Value
  server: Value
  source: Side | 'conflict' | 'combined' | 'unavailable'
  selected: Side | null
  remote: boolean
  editor?: SettingsFieldChangeView
}

export type Choices<K extends string> = {
  revision: string
  picks: Partial<Record<K, { mine: Value; side: Side }>>
}

export type Comparison<K extends string, T> = {
  changes: Change<K>[]
  choose: (key: K, side: Side) => Choices<K>
  merged: T | null
}

function sameIcon(a: Icon, b: Icon) {
  if (a.id && a.id === b.id) return true
  if (a.preview && a.preview === b.preview) return true
  return !a.id && !b.id && !a.preview && !b.preview
}

function unchanged(a: Value, b: Value) {
  return typeof a === 'object' && typeof b === 'object' ? sameIcon(a, b) : a === b
}

/** Compare one independently saved resource. A decision belongs to the exact
 * draft value and server revision the administrator reviewed. */
export function comparison<K extends string>(
  revision: string,
  editors?: SettingsFieldChangeView[],
  choices?: Choices<K>,
) {
  const picks: Choices<K>['picks'] = choices && choices.revision === revision ? choices.picks : {}
  const changes: Change<K>[] = []
  function field<T extends Value>(
    key: K,
    opening: T,
    mine: T,
    server: T,
    same: (a: T, b: T) => boolean = unchanged,
    available = true,
  ): T {
    const local = !same(opening, mine)
    const remote = !same(opening, server)
    if (!local && !remote) return server
    let source: Change<K>['source']
    if (same(mine, server)) source = 'combined'
    else if (!available) source = 'unavailable'
    else if (local && remote) source = 'conflict'
    else source = local ? 'mine' : 'server'
    const pick = picks[key]
    let selected: Side | null
    if (source === 'combined' || source === 'unavailable') selected = 'server'
    else if (pick && unchanged(pick.mine, mine)) selected = pick.side
    else selected = source === 'conflict' ? null : source
    // A change to another field must never be credited to the last saver.
    const editor = remote ? editors?.find((change) => change.field === key) : undefined
    changes.push({ key, opening, mine, server, source, selected, remote, editor })
    return selected === 'mine' ? mine : server
  }
  function choose(key: K, side: Side): Choices<K> {
    const row = changes.find((item) => item.key === key)
    if (!row || row.source === 'combined' || row.source === 'unavailable')
      return { revision, picks }
    return { revision, picks: { ...picks, [key]: { mine: row.mine, side } } }
  }
  function finish<T>(draft: T): Comparison<K, T> {
    return { changes, choose, merged: changes.some((row) => row.selected === null) ? null : draft }
  }
  return { field, finish }
}

// Mode and protection are a single admission decision. Combining another
// admin's Closed mode with a local password would produce an invalid draft.
function registration(fields: ServerSettingsFields) {
  return fields.serverPasswordRequired ? 'protected' : fields.registrationMode
}

export function compareSettings(
  opening: ServerSettingsView,
  local: ServerSettingsFields,
  staged: StagedIcon | null,
  latest: ServerSettingsView,
  choices?: Choices<SettingsKey>,
) {
  const base = opening.fields
  const next = latest.fields
  const editors = latest.fieldChanges
    ?.filter(
      (change) =>
        change.field !== 'registrationMode' || base.registrationMode !== next.registrationMode,
    )
    .map((change) =>
      change.field === 'serverPasswordRequired' && base.registrationMode === next.registrationMode
        ? { ...change, field: 'registrationMode' }
        : change,
    )
  const { field, finish } = comparison(next.revision, editors, choices)
  const name = field('name', base.name, local.name, next.name)
  const description = field('description', base.description, local.description, next.description)
  const original = { id: base.iconId, preview: opening.icon }
  const mine = staged
    ? { id: staged.uploadedId ?? null, preview: staged.preview }
    : { id: local.iconId, preview: local.iconId === base.iconId ? opening.icon : null }
  const remote = { id: next.iconId, preview: latest.icon }
  // When replacing another admin's icon, the server accepts only our own
  // uploads. Stage a retained preview for the next Save, never during review.
  const icon = field('iconId', original, mine, remote, sameIcon, !mine.id || !!mine.preview)
  let retained: StagedIcon | null = null
  if (icon === mine && mine.preview) {
    retained = staged ?? {
      preview: mine.preview,
      data: mine.preview.slice(mine.preview.indexOf(',') + 1),
    }
  }
  const publicIcon = field('publicIcon', base.publicIcon, local.publicIcon, next.publicIcon)
  const profileSync = field('profileSync', base.profileSync, local.profileSync, next.profileSync)
  const mode = field(
    'registrationMode',
    registration(base),
    registration(local),
    registration(next),
  )
  return finish({
    fields: {
      name,
      description,
      iconId: retained ? (retained.uploadedId ?? null) : icon.id,
      publicIcon,
      profileSync,
      registrationMode: mode === 'protected' ? 'open' : mode,
      serverPasswordRequired: mode === 'protected',
      revision: next.revision,
    },
    icon: retained,
  })
}

function equalLimits(a: string, b: string) {
  const parsed = parseLimit(a)
  return a === b || (parsed !== null && parsed === parseLimit(b))
}

export function compareLimits(
  opening: ReactionLimitsView,
  local: Drafts,
  latest: ReactionLimitsView,
  choices?: Choices<ReactionLimitKey>,
) {
  const { field, finish } = comparison(latest.revision, latest.fieldChanges, choices)
  const drafts: Drafts = {}
  for (const { key } of reactionLimitFields) {
    const original = String(opening.limits[key])
    const remote = String(latest.limits[key])
    const selected = field(key, original, local[key] ?? original, remote, equalLimits)
    if (selected !== remote) drafts[key] = selected
  }
  return finish({ view: latest, drafts })
}

/** Emoji limits carry no revision or editor. The values stand in for one. */
export function compareEmojiLimits(
  opening: EmojiLimitsView,
  local: Partial<Record<LimitKey, string>>,
  latest: EmojiLimitsView,
  choices?: Choices<LimitKey>,
) {
  const revision = limitFields.map(({ key }) => latest[key]).join()
  const { field: compare, finish } = comparison(revision, undefined, choices)
  const drafts: Partial<Record<LimitKey, string>> = {}
  for (const field of limitFields) {
    const original = fieldValue(field, opening)
    const remote = fieldValue(field, latest)
    const same = (a: string, b: string) => {
      const value = parseEmojiLimit(field, a)
      return a === b || (value !== null && value === parseEmojiLimit(field, b))
    }
    const selected = compare(field.key, original, local[field.key] ?? original, remote, same)
    if (selected !== remote) drafts[field.key] = selected
  }
  return finish(drafts)
}
