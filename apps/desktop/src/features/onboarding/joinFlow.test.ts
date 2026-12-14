import { describe, expect, it, vi } from 'vitest'
import { createJoinFlow, recoveryIntent } from './joinFlow'

const target = { host: 'friends.example', port: 5781, httpsPort: 8443 }
const probe = {
  name: 'Friends',
  registrationMode: 'invite',
  trusted: true,
  publicCertificate: true,
  previousFingerprint: null,
  fingerprint: 'ab'.repeat(32),
  hasPublicIcon: false,
  capabilities: ['profileSignIn'],
}
const primary = { id: 'primary', name: 'Jules', username: 'river', photo: null }
const studio = { ...primary, id: 'studio', name: 'Studio', username: 'desk' }
const choices = {
  profiles: [primary, studio],
  unavailable: false,
  unavailableName: null,
  conflict: false,
  defaultId: null,
  revision: 'a',
}

describe('join transitions', () => {
  it.each([
    ['new', null, 'profile'],
    ['returning', 'Jules', 'address'],
  ] as const)('starts a %s profile at the correct step', (_, name, step) => {
    const flow = createJoinFlow(null, null)
    flow.send({ type: 'profileRead', saved: false, name })
    expect(flow.state.getState().step).toBe(step)
  })

  it('completes a restore without going through profile creation or a backup reminder', () => {
    const flow = createJoinFlow(null, null)
    flow.send({ type: 'profileRead', saved: false, name: null })
    flow.send({ type: 'restored', name: 'Jules' })
    expect(flow.state.getState()).toMatchObject({ step: 'address', localProfile: 'Jules' })
  })

  it.each([null, 'cd'.repeat(32)])(
    'requires review before signing in with previous pin %s',
    (previousFingerprint) => {
      const flow = createJoinFlow(null, null)
      flow.send({
        type: 'found',
        destination: { target, probe: { ...probe, trusted: false, previousFingerprint } },
      })
      expect(flow.state.getState().step).toBe('trust')
      flow.send({ type: 'back' })
      expect(flow.state.getState().step).toBe('address')
      expect(flow.state.getState().destination).toBeUndefined()
    },
  )

  it.each([
    ['server_1', 'declined'],
    ['membership_changed', 'declined'],
    ['membership_missing', 'missing'],
    ['profile_missing', 'missing'],
    ['profile_choice_changed', 'pick'],
    ['profile_key_missing', null],
    ['profile_locked', null],
    ['profile_unavailable', null],
    ['server_4', null],
  ])('routes %s independently of credential and invitation failures', (code, expected) => {
    expect(recoveryIntent(code ?? undefined)).toBe(expected)
  })

  it.each(['missing', 'declined'] as const)(
    'offers a visit without overwriting a %s default',
    (reason) => {
      const flow = createJoinFlow(null, null)
      flow.send({ type: 'found', destination: { target, probe, choices } })
      flow.send({ type: 'remember', checked: true })
      flow.send({ type: 'recover', reason, profile: primary })
      flow.send({ type: 'alternatives' })
      expect(flow.state.getState()).toMatchObject({
        alternative: reason,
        remember: false,
        recovery: null,
        failedId: 'primary',
      })
      flow.send({ type: 'back' })
      expect(flow.state.getState()).toMatchObject({ alternative: null, recovery: reason })
    },
  )

  it.each([
    'read',
    'create',
    'discover',
    'domain',
    'choices',
    'trust',
    'reconnect',
    'connect',
  ] as const)('a stale %s completion cannot advance or release its replacement', async (kind) => {
    for (const rejects of [false, true]) {
      const flow = createJoinFlow(null, null)
      const stale = vi.fn()
      const pending = flow.run(
        kind,
        () => (rejects ? Promise.reject(new Error('late')) : Promise.resolve('late')),
        stale,
        stale,
      )
      flow.cancel()
      const current = flow.begin(kind)
      await pending
      expect(stale).not.toHaveBeenCalled()
      expect(flow.state.getState().operation).toBe(current)
      expect(flow.begin(kind)).toBeNull()
      expect(flow.finish(current!)).toBe(true)
    }
  })
  it.each(['restore', 'join', 'backup'] as const)(
    'ignores a cancelled %s sheet after reopening',
    (kind) => {
      const flow = createJoinFlow(null, null)
      const old = flow.begin(kind)!
      flow.cancel()
      const replacement = flow.begin(kind)!
      expect(flow.finish(old)).toBe(false)
      expect(flow.finish(replacement)).toBe(true)
    },
  )
})
