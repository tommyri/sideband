import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { RoleManager } from './RoleManager'
import { has, toggle, setOverride, overrideValue, permissions } from './roles'
import { invokeBridge } from '../../lib/tauri'
import { receiveChatEvent } from '../chat/api'
import type { ServerView } from '../../lib/generated/ServerView'
import type { RoleSnapshot } from '../../lib/generated/RoleSnapshot'
vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
vi.mock('../voice/store', () => ({ refreshVoice: vi.fn(async () => {}) }))
const data: RoleSnapshot = {
  administrator: false,
  manageRoles: true,
  manageChannels: true,
  supportsV2: true,
  createPosition: 9,
  roles: [
    {
      id: 'manager',
      name: 'Manager',
      color: null,
      permissions: '12',
      position: 10,
      isDefault: false,
      editable: false,
    },
    {
      id: 'helper',
      name: 'Helper',
      color: 0x123456,
      permissions: '1024',
      position: 2,
      isDefault: false,
      editable: true,
    },
    {
      id: 'everyone',
      name: '@everyone',
      color: null,
      permissions: '512',
      position: 0,
      isDefault: true,
      editable: true,
    },
  ],
  members: [
    { id: 'own', name: 'Owner', roleIds: ['manager'], editable: false },
    { id: 'guest', name: 'Guest', roleIds: [], editable: true },
  ],
}
const view: ServerView = {
  ownUserId: 'own',
  canModerateMembers: false,
  canManageServer: false,
  canManageRoles: true,
  canManageChannels: true,
  canManageWebhooks: false,
  canViewAuditLog: false,
  canCreateInvites: false,
  canManageInvites: false,
  channels: [
    {
      id: 'chat',
      name: 'chat',
      kind: 2,
      parentId: null,
      profile: 'Voice',
      position: 0,
      slowModeSeconds: 0,
      userLimit: null,
      canJoin: false,
      canSpeak: false,
      unread: false,
      mentions: 0,
    },
  ],
  directMessages: [],
  moreDirectMessages: false,
  members: [],
  participants: [],
  activeVoice: null,
}
let current: RoleSnapshot
beforeEach(() => {
  current = structuredClone(data)
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true
  }
  HTMLDialogElement.prototype.close = function () {
    this.open = false
  }
  vi.mocked(invokeBridge)
    .mockReset()
    .mockImplementation(async (command) =>
      command === 'role_admin_snapshot'
        ? structuredClone(current)
        : command === 'role_overrides'
          ? [{ roleId: 'helper', allow: '1099511627776', deny: '1024' }]
          : undefined,
    )
})
afterEach(cleanup)
const mount = () => render(<RoleManager server="server" view={view} connected close={() => {}} />)
const ready = async () => {
  await screen.findByText('Helper')
  await waitFor(() => expect(screen.getByRole('button', { name: 'Create role' })).toBeEnabled())
}
it('keeps full-width masks and normalizes tri-state bits without losing other overrides', () => {
  const high = (1n << 60n).toString()
  expect(has(toggle(high, 14, true), 60)).toBe(true)
  expect(has(toggle(high, 14, true), 14)).toBe(true)
  const both = { roleId: 'r', allow: '1024', deny: (1024n | (1n << 60n)).toString() }
  expect(overrideValue(both, 10)).toBe('allow')
  const inherited = setOverride(both, 10, 'inherit')
  expect(inherited.allow).toBe('0')
  expect(inherited.deny).toBe(high)
  expect(permissions[14][2]).toContain('Connect and View channel')
})
it('protects hierarchy, default role deletion and administrator grants', async () => {
  mount()
  await ready()
  expect(screen.getByRole('button', { name: 'Edit Manager' })).toBeDisabled()
  expect(screen.getByRole('button', { name: 'Delete @everyone' })).toBeDisabled()
  expect(screen.getByRole('button', { name: 'Move Helper up' })).toBeDisabled()
  fireEvent.click(screen.getByRole('button', { name: 'Edit Helper' }))
  expect(screen.getByRole('checkbox', { name: /^Administrator/ })).toBeDisabled()
  fireEvent.click(screen.getByRole('checkbox', { name: 'Use default color' }))
  fireEvent.click(screen.getByRole('button', { name: 'Save role' }))
  await screen.findByText('Permissions saved.')
  expect(invokeBridge).toHaveBeenCalledWith('role_admin_action', {
    serverId: 'server',
    action: {
      kind: 'edit',
      role: 'helper',
      fields: { name: 'Helper', color: null, permissions: '1024' },
    },
  })
})
it('preserves drafts on server denial and blocks observed concurrent role edits', async () => {
  mount()
  await ready()
  fireEvent.click(screen.getByRole('button', { name: 'Edit Helper' }))
  fireEvent.change(screen.getByLabelText('Name'), { target: { value: 'Draft' } })
  vi.mocked(invokeBridge).mockImplementation(async (command) => {
    if (command === 'role_admin_action') throw new Error('Permission denied')
    return structuredClone(current)
  })
  fireEvent.click(screen.getByRole('button', { name: 'Save role' }))
  await screen.findByText('Permission denied')
  expect(screen.getByLabelText('Name')).toHaveValue('Draft')
  current.roles[1]!.name = 'Changed remotely'
  act(() =>
    receiveChatEvent({ serverId: 'server', occurredAtMs: 1, event: { kind: 'membersChanged' } }),
  )
  await screen.findByText(/This role changed on the server/)
  expect(screen.getByRole('button', { name: 'Save role' })).toBeDisabled()
})
it('starts Moderator with Kick alone and preserves editable drafts until Save', async () => {
  current.administrator = true
  mount()
  await ready()
  fireEvent.click(screen.getByRole('button', { name: 'Create role' }))
  fireEvent.change(screen.getByLabelText('Name'), { target: { value: 'Audio crew' } })
  fireEvent.click(screen.getByRole('radio', { name: 'Moderator' }))
  expect(screen.getByLabelText('Name')).toHaveValue('Moderator')
  expect(screen.getByRole('checkbox', { name: /^Kick members/ })).toBeChecked()
  expect(screen.getAllByRole('checkbox', { checked: true })).toHaveLength(2) // plus default color
  fireEvent.click(screen.getByRole('checkbox', { name: /^Ban members/ }))
  fireEvent.change(screen.getByLabelText('Name'), { target: { value: 'Stage mods' } })
  fireEvent.click(screen.getByRole('radio', { name: 'Custom' }))
  expect(screen.getByLabelText('Name')).toHaveValue('Audio crew')
  fireEvent.click(screen.getByRole('radio', { name: 'Moderator' }))
  expect(screen.getByLabelText('Name')).toHaveValue('Stage mods')
  expect(invokeBridge).not.toHaveBeenCalledWith('role_admin_action', expect.anything())
  fireEvent.click(screen.getByRole('button', { name: 'Save role' }))
  await screen.findByText('Permissions saved.')
  expect(invokeBridge).toHaveBeenCalledWith('role_admin_action', {
    serverId: 'server',
    action: { kind: 'create', fields: { name: 'Stage mods', permissions: '96', color: null } },
  })
})
it('requires permission to grant Kick and rechecks a draft when that permission is revoked', async () => {
  current.roles[0]!.permissions = '44'
  mount()
  await ready()
  fireEvent.click(screen.getByRole('button', { name: 'Create role' }))
  fireEvent.click(screen.getByRole('radio', { name: 'Moderator' }))
  expect(screen.getByRole('checkbox', { name: /^Ban members/ })).toBeDisabled()
  current.roles[0]!.permissions = '12'
  act(() =>
    receiveChatEvent({ serverId: 'server', occurredAtMs: 2, event: { kind: 'membersChanged' } }),
  )
  await waitFor(() => expect(screen.getByRole('radio', { name: 'Custom' })).toBeEnabled())
  expect(screen.getByRole('radio', { name: 'Moderator' })).toBeDisabled()
  expect(screen.getByRole('button', { name: 'Save role' })).toBeDisabled()
  fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
  expect(invokeBridge).not.toHaveBeenCalledWith('role_admin_action', expect.anything())
})
it('assigns editable roles and keeps everyone implicit', async () => {
  current.roles[0]!.permissions = '1036'
  mount()
  await ready()
  fireEvent.click(screen.getByRole('button', { name: 'Member roles' }))
  expect(screen.getByRole('button', { name: 'Assign roles to Owner' })).toBeDisabled()
  fireEvent.click(screen.getByRole('button', { name: 'Assign roles to Guest' }))
  expect(screen.getByRole('checkbox', { name: /everyone, always/ })).toBeChecked()
  expect(screen.getByRole('checkbox', { name: 'Manager (protected)' })).toBeDisabled()
  fireEvent.click(screen.getByRole('checkbox', { name: 'Helper' }))
  current.members[1]!.roleIds = ['helper']
  fireEvent.click(screen.getByRole('button', { name: 'Save assignments' }))
  await screen.findByText('Roles saved for Guest.')
  expect(invokeBridge).toHaveBeenCalledWith('role_admin_action', {
    serverId: 'server',
    action: { kind: 'assign', member: 'guest', roles: ['helper'] },
  })
})
it('loads saved overrides and preserves unshown bits when saving', async () => {
  mount()
  await ready()
  fireEvent.click(screen.getByRole('button', { name: 'Channel overrides' }))
  fireEvent.change(screen.getByLabelText('Channel'), { target: { value: 'chat' } })
  fireEvent.change(screen.getByLabelText('Role'), { target: { value: 'helper' } })
  await waitFor(() => expect(screen.getByLabelText('Send messages')).toHaveValue('deny'))
  fireEvent.change(screen.getByLabelText('Send messages'), { target: { value: 'allow' } })
  fireEvent.click(screen.getByRole('button', { name: 'Save overrides' }))
  await screen.findByText('Permissions saved.')
  expect(invokeBridge).toHaveBeenCalledWith('role_admin_action', {
    serverId: 'server',
    action: {
      kind: 'override',
      channel: 'chat',
      role: 'helper',
      allow: '1099511628800',
      deny: '0',
    },
  })
})
it('never edits inherited defaults after a failed override read', async () => {
  mount()
  await ready()
  vi.mocked(invokeBridge).mockImplementation(async (command) => {
    if (command === 'role_overrides') throw new Error('Read denied')
    return structuredClone(current)
  })
  fireEvent.click(screen.getByRole('button', { name: 'Channel overrides' }))
  fireEvent.change(screen.getByLabelText('Channel'), { target: { value: 'chat' } })
  fireEvent.change(screen.getByLabelText('Role'), { target: { value: 'helper' } })
  await screen.findByText('Read denied')
  expect(screen.getByRole('button', { name: 'Save overrides' })).toBeDisabled()
})
it('requires typed deletion confirmation and sends atomic moves', async () => {
  mount()
  await ready()
  fireEvent.click(screen.getByRole('button', { name: 'Move Helper down' }))
  await screen.findByText('Permissions saved.')
  expect(invokeBridge).toHaveBeenCalledWith('role_admin_action', {
    serverId: 'server',
    action: { kind: 'move', role: 'helper', before: null },
  })
  await waitFor(() => expect(screen.getByRole('button', { name: 'Delete Helper' })).toBeEnabled())
  fireEvent.click(screen.getByRole('button', { name: 'Delete Helper' }))
  expect(screen.getByRole('button', { name: 'Delete role permanently' })).toBeDisabled()
  fireEvent.change(screen.getByLabelText('Type the role name to confirm'), {
    target: { value: 'Helper' },
  })
  fireEvent.click(screen.getByRole('button', { name: 'Delete role permanently' }))
  await screen.findByText('Permissions saved.')
  expect(invokeBridge).toHaveBeenCalledWith('role_admin_action', {
    serverId: 'server',
    action: { kind: 'delete', role: 'helper' },
  })
})
it('discards editors on disconnect and disables mutation entry points', async () => {
  const rendered = mount()
  await ready()
  fireEvent.click(screen.getByRole('button', { name: 'Edit Helper' }))
  rendered.rerender(<RoleManager server="server" view={view} connected={false} close={() => {}} />)
  expect(screen.queryByRole('button', { name: 'Save role' })).not.toBeInTheDocument()
  expect(screen.getByRole('button', { name: 'Refresh' })).toBeDisabled()
})
it('saves Time out members independently of voice mute', async () => {
  current.administrator = true
  mount()
  await ready()
  fireEvent.click(screen.getByRole('button', { name: 'Create role' }))
  fireEvent.change(screen.getByLabelText('Name'), { target: { value: 'Chat moderator' } })
  const moderation = within(screen.getByRole('group', { name: 'Moderation' }))
  fireEvent.click(moderation.getByRole('checkbox', { name: /^Time out members/ }))
  expect(moderation.getByRole('checkbox', { name: /^Mute members/ })).not.toBeChecked()
  fireEvent.click(screen.getByRole('button', { name: 'Save role' }))
  await screen.findByText('Permissions saved.')
  expect(invokeBridge).toHaveBeenCalledWith('role_admin_action', {
    serverId: 'server',
    action: {
      kind: 'create',
      fields: { name: 'Chat moderator', color: null, permissions: (1n << 23n).toString() },
    },
  })
})
it('leaves out the emoji and reaction rows on a server without those features', async () => {
  current.administrator = true
  mount()
  await ready()
  fireEvent.click(screen.getByRole('button', { name: 'Create role' }))
  expect(screen.getByRole('checkbox', { name: /^Stream/ })).toBeInTheDocument()
  for (const name of [/^Create emoji/, /^Manage emoji/, /^Add reactions/])
    expect(screen.queryByRole('checkbox', { name })).toBeNull()
  current.supportsCustomEmoji = true
  act(() => receiveChatEvent({ serverId: 'server', occurredAtMs: 1, event: { kind: 'resynced' } }))
  await screen.findByRole('checkbox', { name: /^Manage emoji/ })
  expect(screen.queryByRole('checkbox', { name: /^Add reactions/ })).toBeNull()
})
it('offers Create emoji and Manage emoji under Server and Add reactions under Text and voice', async () => {
  current.administrator = true
  current.supportsCustomEmoji = true
  current.supportsReactions = true
  mount()
  await ready()
  fireEvent.click(screen.getByRole('button', { name: 'Create role' }))
  const names = (group: string) =>
    within(screen.getByRole('group', { name: group }))
      .getAllByRole('checkbox')
      .map((box) => box.closest('label')!.querySelector('span')!.firstChild!.textContent)
  expect(names('Server').slice(-2)).toEqual(['Create emoji', 'Manage emoji'])
  expect(names('Text and voice').slice(-2)).toEqual(['Stream', 'Add reactions'])
  expect(screen.getByRole('checkbox', { name: /^Create emoji/ })).toHaveAccessibleName(
    'Create emojiAdd custom emoji and remove the ones you added.',
  )
  expect(screen.getByRole('checkbox', { name: /^Manage emoji/ })).toHaveAccessibleName(
    'Manage emojiRemove any custom emoji and change emoji limits.',
  )
  expect(screen.getByRole('checkbox', { name: /^Add reactions/ })).toHaveAccessibleName(
    'Add reactionsReact to messages; also requires View channel.',
  )
  fireEvent.change(screen.getByLabelText('Name'), { target: { value: 'Emoji crew' } })
  for (const name of [/^Create emoji/, /^Manage emoji/, /^Add reactions/])
    fireEvent.click(screen.getByRole('checkbox', { name }))
  fireEvent.click(screen.getByRole('button', { name: 'Save role' }))
  await screen.findByText('Permissions saved.')
  expect(invokeBridge).toHaveBeenCalledWith('role_admin_action', {
    serverId: 'server',
    action: {
      kind: 'create',
      fields: {
        name: 'Emoji crew',
        color: null,
        permissions: ((1n << 20n) | (1n << 21n) | (1n << 22n)).toString(),
      },
    },
  })
})

const press = (name: string) => fireEvent.click(screen.getByRole('button', { name }))
const mod = { ...data.roles[1]!, id: 'mod', name: 'Mod', permissions: '8389040', position: 1 }
it('previews the optional Mod grants and creates no assignments', async () => {
  current.administrator = true
  mount()
  await ready()
  press('Create Mod')
  expect(screen.getByText(/Move peers or lower/)).toBeInTheDocument()
  expect(screen.getByText(/No bans/)).toBeInTheDocument()
  press('Cancel')
  expect(invokeBridge).not.toHaveBeenCalledWith('role_admin_action', expect.anything())
  press('Create Mod')
  current.roles.splice(2, 0, mod)
  press('Create Mod')
  await screen.findByText('Mod created. No members assigned.')
  expect(invokeBridge).toHaveBeenCalledWith('role_admin_action', {
    serverId: 'server',
    action: { kind: 'create', fields: { name: 'Mod', permissions: '8389040', color: null } },
  })
  expect(screen.queryByRole('button', { name: 'Create Mod' })).toBeNull()
})
it('preserves a custom Mod added during review', async () => {
  current.administrator = true
  mount()
  await ready()
  press('Create Mod')
  current.roles.splice(2, 0, { ...mod, name: 'MOD', permissions: '32' })
  act(() =>
    receiveChatEvent({ serverId: 'server', occurredAtMs: 1, event: { kind: 'membersChanged' } }),
  )
  await waitFor(() => expect(screen.getByRole('button', { name: 'Create Mod' })).toBeDisabled())
  press('Cancel')
  expect(screen.getByText(/A role named Mod already exists/)).toBeVisible()
  expect(screen.queryByRole('button', { name: 'Review Mod' })).toBeNull()
  expect(screen.queryByRole('button', { name: 'Create Mod' })).toBeNull()
  expect(invokeBridge).not.toHaveBeenCalledWith('role_admin_action', expect.anything())
})
it('checks proposed and saved access with channel overrides and retains unrelated grants on removal', async () => {
  current.administrator = true
  current.roles.splice(2, 0, mod)
  current.members[1]!.roleIds = ['helper']
  mount()
  await ready()
  press('Review Mod')
  press('Member roles')
  press('Assign roles to Guest')
  const toggleMod = () => fireEvent.click(screen.getByRole('checkbox', { name: 'Mod' }))
  toggleMod()
  for (const saved of [false, true]) {
    vi.mocked(invokeBridge).mockResolvedValueOnce({
      server: '8390576',
      channels: { chat: '0', hidden: '512' },
    })
    press('Check access')
    expect(await screen.findByText(/Hidden by channel permissions/)).toBeVisible()
    expect(screen.queryByText(/hidden/i, { selector: 'dt' })).toBeNull()
    expect(invokeBridge).toHaveBeenCalledWith('role_access', {
      serverId: 'server',
      member: 'guest',
      roles: ['helper', 'mod'],
    })
    press('Back to Guest')
    if (!saved) {
      current.members[1]!.roleIds = ['helper', 'mod']
      press('Save assignments')
      await screen.findByText('Roles saved for Guest.')
      await waitFor(() =>
        expect(screen.getByRole('button', { name: 'Check access' })).toBeEnabled(),
      )
    }
  }
  toggleMod()
  current.members[1]!.roleIds = ['helper']
  press('Save assignments')
  await screen.findByText('Roles saved for Guest.')
  expect(invokeBridge).toHaveBeenCalledWith('role_admin_action', {
    serverId: 'server',
    action: { kind: 'assign', member: 'guest', roles: ['helper'] },
  })
})
it('blocks saving a changed grant and excludes unauthorized roles', async () => {
  current.roles.splice(2, 0, mod)
  current.roles[0]!.permissions = '1036'
  mount()
  await ready()
  expect(screen.queryByRole('button', { name: 'Create Mod' })).toBeNull()
  press('Member roles')
  press('Assign roles to Guest')
  expect(screen.getByRole('checkbox', { name: 'Mod (protected)' })).toBeDisabled()
  fireEvent.click(screen.getByRole('checkbox', { name: 'Helper' }))
  current.roles[1]!.permissions = '1'
  act(() =>
    receiveChatEvent({ serverId: 'server', occurredAtMs: 1, event: { kind: 'membersChanged' } }),
  )
  await screen.findByText(/Assignments changed/)
  expect(screen.getByRole('button', { name: 'Save assignments' })).toBeDisabled()
})
