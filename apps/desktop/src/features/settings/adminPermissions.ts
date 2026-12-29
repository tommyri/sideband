import type { ServerView } from '../../lib/generated/ServerView'

const destinations = [
  {
    tool: 'server',
    label: 'Server settings',
    description: 'Edit server details and registration.',
    permissions: ['canManageServer'],
  },
  {
    tool: 'welcome',
    label: 'Welcome page',
    description: 'Edit what members see when they connect.',
    permissions: ['canManageServer'],
  },
  {
    tool: 'roles',
    label: 'Roles and permissions',
    description: 'Choose which tools each role can use.',
    permissions: ['canManageRoles', 'canManageChannels'],
  },
  {
    tool: 'channels',
    label: 'Manage channels',
    description: 'Organize channels and categories.',
    permissions: ['canManageChannels'],
  },
  {
    tool: 'members',
    label: 'Members',
    description: 'Review members and take moderation actions.',
    permissions: ['canModerateMembers'],
  },
  {
    tool: 'invites',
    label: 'Invites',
    description: 'Create invitations for new members.',
    permissions: ['canCreateInvites', 'canManageInvites'],
  },
  {
    tool: 'emoji',
    label: 'Emoji',
    description: 'Remove custom emoji and change emoji limits.',
    permissions: ['canManageEmoji'],
  },
  {
    tool: 'storage',
    label: 'Storage',
    description: 'Review uploads, clean up files and set retention.',
    permissions: ['canManageServer'],
  },
  {
    tool: 'apps',
    label: 'Apps',
    description: 'Install, set up, update and remove apps.',
    permissions: ['canManageApps'],
  },
  {
    tool: 'webhooks',
    label: 'Webhooks',
    description: 'Manage incoming webhooks for channels.',
    permissions: ['canManageWebhooks'],
  },
  {
    tool: 'audit',
    label: 'Audit log',
    description: 'Review changes made on this server.',
    permissions: ['canViewAuditLog'],
  },
] as const

export type AdminTool = (typeof destinations)[number]['tool']

export function adminTools(view?: ServerView) {
  return view ? destinations.filter(({ permissions }) => permissions.some((key) => view[key])) : []
}
