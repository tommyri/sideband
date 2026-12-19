import { describe, expect, it } from 'vitest'
import type { ServerView } from '../../lib/generated/ServerView'
import { adminTools } from './adminPermissions'

const member: ServerView = {
  ownUserId: 'mina',
  channels: [],
  directMessages: [],
  moreDirectMessages: false,
  members: [],
  participants: [],
  activeVoice: null,
  canModerateMembers: false,
  canManageServer: false,
  canManageRoles: false,
  canManageChannels: false,
  canManageWebhooks: false,
  canViewAuditLog: false,
  canCreateInvites: false,
  canManageInvites: false,
}

describe('server administration destinations', () => {
  it('keeps channel and emoji creation separate from administration', () => {
    expect(adminTools()).toEqual([])
    expect(adminTools({ ...member, canCreateChannels: true, canCreateEmoji: true })).toEqual([])
  })

  it.each([
    ['canCreateInvites', ['invites']],
    ['canManageInvites', ['invites']],
    ['canModerateMembers', ['members']],
    ['canManageRoles', ['roles']],
    ['canManageChannels', ['channels', 'roles']],
    ['canManageEmoji', ['emoji']],
    ['canManageServer', ['server', 'storage', 'welcome']],
    ['canManageWebhooks', ['webhooks']],
    ['canViewAuditLog', ['audit']],
  ] as const)('limits %s to its own destinations', (permission, expected) => {
    const tools = adminTools({ ...member, [permission]: true })
    expect(tools.map(({ tool }) => tool).sort()).toEqual(expected)
  })

  it('shares the Roles entry with channel overrides and drops revoked access', () => {
    const admin = { ...member, canManageRoles: true, canManageChannels: true }
    expect(
      adminTools(admin)
        .map(({ tool }) => tool)
        .sort(),
    ).toEqual(['channels', 'roles'])
    expect(adminTools({ ...admin, canManageChannels: false }).map(({ tool }) => tool)).toEqual([
      'roles',
    ])
    expect(adminTools(member)).toEqual([])
  })
})
