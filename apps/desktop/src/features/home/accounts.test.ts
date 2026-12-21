import { expect, it } from 'vitest'
import type { ServerSummary } from '../../lib/bindings'
import { account } from './accounts'

const member = { profileId: 'primary', userId: 'first', name: 'Tommy', username: 'riska' }
const studio = { profileId: 'studio', userId: 'second', name: 'Studio', username: 'studio' }
const server: ServerSummary = {
  id: 'play.example:443',
  label: 'Friday Games',
  host: 'play.example',
  port: 443,
  httpsPort: 443,
  status: { kind: 'connected' },
  connectedProfileId: member.profileId,
  unread: 0,
}
const selection = { revision: '1', defaultId: null, memberships: [member] }

it('uses a sole membership without writing a default', () => {
  expect(account({ ...server, profileSelection: selection })).toMatchObject({
    current: member,
    preferred: member,
    single: true,
  })
  expect(selection.defaultId).toBeNull()
})

it.each([
  [{ conflict: true }, 'Resolve conflict'],
  [{ unavailable: true }, 'Unavailable'],
  [{ defaultId: studio.profileId }, 'Unavailable'],
] as const)('keeps a single remaining account explicit for %o', (state, prompt) => {
  expect(account({ ...server, profileSelection: { ...selection, ...state } })).toMatchObject({
    current: member,
    preferred: undefined,
    single: false,
    prompt,
  })
})

it('keeps the active account independent from the default and one-time choices', () => {
  const both = { ...selection, memberships: [member, studio] }
  expect(account({ ...server, profileSelection: both })).toMatchObject({
    current: member,
    preferred: undefined,
    prompt: 'Ask each time',
  })
  expect(account({ ...server, profileSelection: { ...both, defaultId: 'studio' } })).toMatchObject({
    current: member,
    preferred: studio,
    single: false,
  })
})
