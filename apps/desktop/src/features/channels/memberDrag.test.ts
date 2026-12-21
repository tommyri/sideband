import { describe, expect, it } from 'vitest'
import { dropVerdict, memberDrag, moveFailure } from './memberDrag'
import type { ChannelView } from '../../lib/generated/ChannelView'
import type { MemberView } from '../../lib/generated/MemberView'

const member: MemberView = {
  id: 'mina',
  username: 'mina',
  displayName: 'Mina',
  otherRoles: [],
  roleName: 'Members',
  roleColor: null,
  rolePosition: 0,
  presence: 'online',
  activity: '',
  canKick: false,
  canBan: false,
  canTimeout: false,
  canMute: false,
  canMove: true,
  volume: 100,
  localMuted: false,
  bot: false,
  deleted: false,
}
const seated = {
  userId: 'mina',
  connectionId: 'c',
  channelId: 'lobby',
  muted: false,
  deafened: false,
  serverMuted: false,
}
const room = (id: string, extra: Partial<ChannelView> = {}): ChannelView => ({
  id,
  parentId: null,
  name: id,
  kind: 3,
  profile: 'voice',
  position: 0,
  slowModeSeconds: 0,
  userLimit: null,
  canJoin: true,
  canSpeak: true,
  unread: false,
  mentions: 0,
  ...extra,
})

describe('member drag', () => {
  it('drags a member you may move only while they are in a voice room', () => {
    expect(memberDrag('s', member, seated, 'own', null)).toEqual({
      server: 's',
      user: 'mina',
      name: 'Mina',
      self: false,
      from: 'lobby',
    })
    expect(memberDrag('s', member, undefined, 'own', null)).toBeNull()
    expect(memberDrag('s', { ...member, canMove: false }, seated, 'own', null)).toBeNull()
  })

  it('drags your own seat from this app, whatever canMove says', () => {
    const own = { ...member, id: 'own', canMove: false }
    const seat = { ...seated, userId: 'own' }
    expect(memberDrag('s', own, seat, 'own', 'lobby')?.self).toBe(true)
    // Your seat on another device, or none here: joining would start from here.
    expect(memberDrag('s', own, seat, 'own', 'stage')).toBeNull()
    expect(memberDrag('s', own, seat, 'own', null)).toBeNull()
  })

  it('takes drops only on other voice rooms you could enter', () => {
    const drag = memberDrag('s', member, seated, 'own', null)!
    expect(dropVerdict(drag, room('stage'), true)).toEqual({ allowed: true })
    expect(dropVerdict(drag, room('chat', { kind: 2 }), true)).toBeNull()
    expect(dropVerdict(drag, room('lobby'), true)).toEqual({
      allowed: false,
      reason: 'Mina is here',
    })
    expect(dropVerdict(drag, room('stage'), false)).toMatchObject({ allowed: false })
    // A move bypasses Connect; the server decides whether Mina may see the room.
    expect(dropVerdict(drag, room('locked', { canJoin: false }), true)).toEqual({
      allowed: true,
    })
    const self = { ...drag, self: true }
    expect(dropVerdict(self, room('locked', { canJoin: false }), true)).toEqual({
      allowed: false,
      reason: 'You can’t join this room',
    })
  })

  it('explains a refused move', () => {
    const fail = (message: string, code = 'server_2') =>
      moveFailure({ code, message }, 'Mina', 'Stage')
    expect(fail('cannot move a higher role')).toBe(
      'Could not move Mina to Stage. Mina has a higher role than yours. You can move members whose highest role is at your level or below.',
    )
    expect(fail('cannot move an administrator')).toMatch(/Only an administrator/)
    expect(fail('missing move members')).toMatch(/Move members permission/)
    expect(fail('missing view channel')).toBe('Could not move Mina to Stage. Mina can’t see Stage.')
    expect(fail('not in a voice channel', 'server_4')).toMatch(/no longer in a voice room/)
    expect(fail('cannot act on that member')).toMatch(/below yours/)
    expect(fail('track id space exhausted', 'server_4')).toBe(
      'Could not move Mina to Stage. Track id space exhausted.',
    )
    expect(moveFailure({ code: 'disconnected' }, 'Mina', 'Stage')).toMatch(/disconnected/)
  })
})
