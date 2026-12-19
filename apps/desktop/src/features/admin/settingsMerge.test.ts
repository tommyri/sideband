import { expect, it } from 'vitest'
import type { ReactionLimitsView } from '../../lib/generated/ReactionLimitsView'
import type { ServerSettingsView } from '../../lib/generated/ServerSettingsView'
import { limitUpdate } from './reactions/model'
import { compareLimits, compareSettings } from './settingsMerge'

const opening: ServerSettingsView = {
  fields: {
    name: 'Night Shift',
    description: 'A place for friends',
    iconId: 'original',
    publicIcon: false,
    profileSync: true,
    registrationMode: 'invite',
    serverPasswordRequired: false,
    revision: 'a',
  },
  version: '1',
  fingerprint: 'AB:CD',
  icon: 'data:image/png;base64,original',
  iconWarning: null,
}
const mine = { ...opening.fields, name: 'Friday Crew', description: 'Weekly rehearsals' }
const latest = {
  ...opening,
  fields: { ...opening.fields, name: 'Friday Games', registrationMode: 'closed', revision: 'b' },
}

it('compares only changes and requires a decision on a field edited both ways', () => {
  const review = compareSettings(opening, mine, null, latest)
  expect(review.changes).toMatchObject([
    {
      key: 'name',
      opening: 'Night Shift',
      mine: 'Friday Crew',
      server: 'Friday Games',
      source: 'conflict',
      selected: null,
    },
    { key: 'description', source: 'mine', selected: 'mine' },
    { key: 'registrationMode', source: 'server', selected: 'server' },
  ])
  expect(review.merged).toBeNull()
  const choices = review.choose('name', 'mine')
  const ready = compareSettings(opening, mine, null, latest, choices)
  expect(ready.merged).toEqual({
    fields: { ...latest.fields, name: mine.name, description: mine.description },
    icon: null,
  })
  const override = ready.choose('registrationMode', 'mine')
  expect(compareSettings(opening, mine, null, latest, override).merged?.fields).toEqual({
    ...mine,
    revision: 'b',
  })
  expect(latest.fields.name).toBe('Friday Games')
  expect(mine.revision).toBe('a')
})

it('combines identical results automatically and keeps permission to change independent toggles', () => {
  const local = { ...opening.fields, publicIcon: true, profileSync: false }
  const remote = { ...opening, fields: { ...opening.fields, publicIcon: true, revision: 'b' } }
  const review = compareSettings(opening, local, null, remote)
  expect(review.changes).toMatchObject([
    { key: 'publicIcon', source: 'combined' },
    { key: 'profileSync', source: 'mine', selected: 'mine' },
  ])
  expect(review.merged?.fields).toEqual({ ...local, revision: 'b' })
  const override = review.choose('profileSync', 'server')
  expect(compareSettings(opening, local, null, remote, override).merged?.fields).toEqual(
    remote.fields,
  )
})

it('keeps staged icon bytes or explicit removal when resolving a different remote replacement', () => {
  const remote = {
    ...latest,
    icon: 'data:image/png;base64,server',
    fields: { ...latest.fields, iconId: 'server' },
  }
  const staged = { data: 'mine', preview: 'data:image/png;base64,mine', uploadedId: 'ready' }
  const review = compareSettings(opening, opening.fields, staged, remote)
  expect(review.merged).toBeNull()
  expect(review.changes.find((change) => change.key === 'iconId')).toMatchObject({
    mine: { preview: staged.preview },
    server: { preview: remote.icon },
  })
  const chosen = review.choose('iconId', 'mine')
  const retained = compareSettings(opening, opening.fields, staged, remote, chosen)
  expect(retained.merged?.icon).toBe(staged)
  expect(retained.merged?.fields.iconId).toBe('ready')
  const removed = { ...opening.fields, iconId: null }
  const updated = compareSettings(opening, removed, null, remote, chosen)
  expect(updated.merged).toBeNull()
  expect(
    compareSettings(opening, removed, null, remote, updated.choose('iconId', 'mine')).merged,
  ).toEqual({
    fields: { ...remote.fields, iconId: null },
    icon: null,
  })
  const same = compareSettings(
    opening,
    opening.fields,
    { data: 'server', preview: remote.icon },
    remote,
  )
  expect(same.merged).toEqual({ fields: remote.fields, icon: null })
})

it('stages a retained original icon for re-upload, without reusing another owner’s attachment', () => {
  const remote = { ...latest, icon: null, fields: { ...latest.fields, iconId: null } }
  const review = compareSettings(opening, opening.fields, null, remote)
  const choices = review.choose('iconId', 'mine')
  const result = compareSettings(opening, opening.fields, null, remote, choices)
  expect(result.merged?.icon).toEqual({ data: 'original', preview: opening.icon })
  expect(result.merged?.fields.iconId).toBeNull()
  const missing = compareSettings({ ...opening, icon: null }, opening.fields, null, remote)
  expect(missing.changes.find((change) => change.key === 'iconId')?.source).toBe('unavailable')
})

const limits: ReactionLimitsView = {
  limits: { emojiPerMessage: 20, perMember: 5 },
  ceilings: { emojiPerMessage: 100, perMember: 50 },
  revision: '1',
}
const newer = { ...limits, revision: '2', limits: { emojiPerMessage: 24, perMember: 4 } }

it('rebases selected reaction edits without saving and resets decisions on the next revision', () => {
  const local = { emojiPerMessage: '40' }
  const review = compareLimits(limits, local, newer)
  expect(review.changes).toMatchObject([
    { key: 'emojiPerMessage', selected: null },
    { key: 'perMember', selected: 'server' },
  ])
  const choices = review.choose('emojiPerMessage', 'mine')
  const { merged } = compareLimits(limits, local, newer, choices)
  expect(merged).toEqual({ view: newer, drafts: local })
  expect(limitUpdate('s', merged!.view, merged!.drafts)).toEqual({
    serverId: 's',
    emojiPerMessage: 40,
    expectedRevision: '2',
  })
  expect(compareLimits(limits, local, { ...newer, revision: '3' }, choices).merged).toBeNull()
})

it('preserves invalid raw text for validation and combines equivalent numbers', () => {
  const local = { emojiPerMessage: ' 024 ', perMember: '4x ' }
  const review = compareLimits(limits, local, newer)
  expect(review.changes).toMatchObject([
    { key: 'emojiPerMessage', source: 'combined' },
    { key: 'perMember', source: 'conflict' },
  ])
  const mine = review.choose('perMember', 'mine')
  expect(compareLimits(limits, local, newer, mine).merged?.drafts).toEqual({ perMember: '4x ' })
})

it('keeps registration and protection together when two administrators disagree', () => {
  const first = { ...opening, fields: { ...opening.fields, registrationMode: 'open' } }
  const protect = { ...first.fields, serverPasswordRequired: true }
  const remote = {
    ...first,
    fields: { ...first.fields, registrationMode: 'closed', revision: 'c' },
  }
  const review = compareSettings(first, protect, null, remote)
  expect(review.merged).toBeNull()
  const choose = (side: 'mine' | 'server') =>
    compareSettings(first, protect, null, remote, review.choose('registrationMode', side)).merged
      ?.fields
  expect(choose('mine')).toEqual({ ...protect, revision: 'c' })
  expect(choose('server')).toEqual(remote.fields)
})
