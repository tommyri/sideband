import { act } from '@testing-library/react'
import { vi } from 'vitest'
import type { MemberView } from '../../lib/generated/MemberView'
import { conversationChanged, revisions } from '../../lib/view-revisions'
import { receiveChatEvent } from '../chat/api'

// As the desktop delivers them: a session with a stamp announces presence and
// profile changes only through membersChanged, and permissions separately.
export const scoped = () => vi.spyOn(revisions, 'scoped').mockReturnValue(true)
export const memberEvent = () =>
  act(async () =>
    receiveChatEvent({ serverId: 'server', occurredAtMs: 0, event: { kind: 'membersChanged' } }),
  )
export const accessChanged = () => act(async () => conversationChanged('server'))
export const guest: MemberView = {
  id: 'guest',
  username: 'guest',
  displayName: '',
  roleName: 'Members',
  roleColor: null,
  rolePosition: 0,
  presence: 'offline',
  activity: '',
  canKick: false,
  canBan: false,
  canMute: false,
  canMove: false,
  canTimeout: false,
  volume: 100,
  localMuted: false,
  bot: false,
  deleted: false,
  otherRoles: [],
}
