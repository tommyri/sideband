import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { RoleManager } from './RoleManager'
import { has, toggle, setOverride, overrideValue, permissions, roleOutcome } from './roles'
import { invokeBridge } from '../../lib/tauri'
import type { MemberView } from '../../lib/generated/MemberView'
import { receiveChatEvent } from '../chat/api'
import type { ServerView } from '../../lib/generated/ServerView'
import type { RoleSnapshot } from '../../lib/generated/RoleSnapshot'
import { accessChanged, guest, memberEvent, scoped } from './testEvents'
vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
vi.mock('../voice/store', () => ({ refreshVoice: vi.fn(async () => {}), useVoiceStore: vi.fn() }))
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
afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
})
const mount = () => render(<RoleManager server="server" view={view} connected close={() => {}} />)
const ready = async () => {
  await screen.findByText('Guest')
  press('Roles')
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
  press('Edit Manager')
  expect(screen.getByText('You can’t edit this role')).toBeVisible()
  press('Edit @everyone')
  expect(screen.getByRole('button', { name: 'Delete @everyone' })).toBeDisabled()
  press('Edit Helper')
  expect(screen.getByRole('button', { name: 'Move Helper up' })).toBeDisabled()
  expect(screen.getByRole('checkbox', { name: /^Administrator/ })).toBeDisabled()
  fireEvent.click(screen.getByRole('checkbox', { name: 'Use default color' }))
  fireEvent.click(screen.getByRole('button', { name: 'Save changes' }))
  await screen.findByText('Permissions saved.')
  expect(invokeBridge).toHaveBeenCalledWith('role_admin_action', {
    serverId: 'server',
    action: {
      kind: 'edit',
      role: 'helper',
      expected: { name: 'Helper', color: 0x123456, permissions: '1024' },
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
  fireEvent.click(screen.getByRole('button', { name: 'Save changes' }))
  await screen.findByText(/Permission denied/)
  expect(screen.getByLabelText('Name')).toHaveValue('Draft')
  current.roles[1]!.name = 'Changed remotely'
  act(() =>
    receiveChatEvent({ serverId: 'server', occurredAtMs: 1, event: { kind: 'membersChanged' } }),
  )
  await screen.findByText(/This role changed on the server/)
  expect(screen.queryByRole('button', { name: 'Save changes' })).toBeNull()
  expect(screen.getByRole('button', { name: 'Reload roles' })).toBeEnabled()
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
  fireEvent.click(screen.getByRole('button', { name: 'Members' }))
  press('Assign roles to Owner')
  expect(screen.getByText('Protected member')).toBeVisible()
  fireEvent.click(screen.getByRole('button', { name: 'Assign roles to Guest' }))
  expect(screen.getByRole('checkbox', { name: /everyone, always/ })).toBeChecked()
  expect(screen.getByRole('checkbox', { name: 'Manager (protected)' })).toBeDisabled()
  fireEvent.click(screen.getByRole('checkbox', { name: 'Helper' }))
  current.members[1]!.roleIds = ['helper']
  fireEvent.click(screen.getByRole('button', { name: 'Save changes' }))
  await screen.findByText('Roles saved for Guest.')
  expect(invokeBridge).toHaveBeenCalledWith('role_admin_action', {
    serverId: 'server',
    action: { kind: 'assign', expected: [], member: 'guest', roles: ['helper'] },
  })
})
it('loads saved overrides and preserves unshown bits when saving', async () => {
  mount()
  await ready()
  press('Channels')
  press('#chat')
  const send = within(await screen.findByRole('group', { name: 'Send messages' }))
  expect(send.getByRole('radio', { name: 'Deny' })).toBeChecked()
  fireEvent.click(send.getByRole('radio', { name: 'Allow' }))
  press('Save changes')
  await screen.findByText(/Saved. Helper/)
  expect(invokeBridge).toHaveBeenCalledWith('role_admin_action', {
    serverId: 'server',
    action: {
      kind: 'override',
      expected: { allow: '1099511627776', deny: '1024' },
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
  press('Channels')
  press('#chat')
  await screen.findByText('Read denied')
  expect(screen.queryByRole('button', { name: 'Save changes' })).toBeNull()
  expect(screen.queryByRole('radio')).toBeNull()
})
it('requires typed deletion confirmation and sends atomic moves', async () => {
  mount()
  await ready()
  press('Edit Helper')
  press('Move Helper down')
  await screen.findByText('Permissions saved.')
  expect(invokeBridge).toHaveBeenCalledWith('role_admin_action', {
    serverId: 'server',
    action: { kind: 'move', role: 'helper', before: null },
  })
  await waitFor(() => expect(screen.getByRole('button', { name: 'Delete Helper' })).toBeEnabled())
  fireEvent.click(screen.getByRole('button', { name: 'Delete Helper' }))
  expect(screen.getByLabelText('Type the role name to confirm')).toHaveFocus()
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
const show = (connected: boolean, rights = view) => (
  <RoleManager server="server" view={rights} connected={connected} close={() => {}} />
)
const writes = () =>
  vi.mocked(invokeBridge).mock.calls.filter(([command]) => command === 'role_admin_action')
async function editHelper() {
  const app = mount()
  await ready()
  fireEvent.click(screen.getByRole('button', { name: 'Edit Helper' }))
  fireEvent.change(screen.getByLabelText('Name'), { target: { value: 'Host' } })
  return app
}
it('keeps a draft read-only while offline and reads the roles again before saving', async () => {
  const app = await editHelper()
  vi.mocked(invokeBridge).mockClear()
  app.rerender(show(false))
  const name = screen.getByLabelText('Name')
  expect(name).toHaveValue('Host')
  expect(name).toHaveAttribute('readonly')
  expect(name).toBeEnabled()
  for (const label of ['Save changes', 'Cancel', 'Members', 'Create role', 'Edit Manager'])
    expect(screen.getByRole('button', { name: label })).toBeDisabled()
  expect(screen.getByRole('checkbox', { name: /^Kick members/ })).toBeDisabled()
  expect(screen.getByLabelText('Search roles')).toBeDisabled()
  expect(invokeBridge).not.toHaveBeenCalled()

  let answer!: (data: RoleSnapshot) => void
  vi.mocked(invokeBridge).mockReturnValueOnce(new Promise((done) => (answer = done)))
  app.rerender(show(true))
  expect(screen.getByRole('button', { name: 'Save changes' })).toBeDisabled()
  await act(async () => answer(structuredClone(current)))
  expect(screen.getByLabelText('Name')).toHaveValue('Host')
  expect(screen.getByLabelText('Name')).not.toHaveAttribute('readonly')
  expect(writes()).toEqual([])
  fireEvent.click(screen.getByRole('button', { name: 'Save changes' }))
  await screen.findByText('Permissions saved.')
  expect(writes()).toHaveLength(1)
})
it('asks to reload a role that changed while offline', async () => {
  const app = await editHelper()
  app.rerender(show(false))
  current.roles[1]!.permissions = '3072'
  app.rerender(show(true))
  expect(await screen.findByRole('alert')).toHaveTextContent(
    'This role changed on the server. Reload before saving.',
  )
  expect(screen.queryByRole('button', { name: 'Save changes' })).toBeNull()
  expect(screen.getByRole('button', { name: 'Create role' })).toBeDisabled()
  fireEvent.click(screen.getByRole('button', { name: 'Reload roles' }))
  fireEvent.click(screen.getByRole('button', { name: 'Discard' }))
  await waitFor(() => expect(screen.getByLabelText('Name')).toHaveValue('Helper'))
  expect(writes()).toEqual([])
})
it('drops a draft with the permission, also when that is found after reconnecting', async () => {
  const app = await editHelper()
  app.rerender(show(false))
  app.rerender(show(true, { ...view, canManageRoles: false }))
  expect(screen.queryByDisplayValue('Host')).toBeNull()
  app.rerender(show(true))
  await waitFor(() => expect(screen.getByRole('button', { name: 'Roles' })).toBeEnabled())
  expect(screen.queryByDisplayValue('Host')).toBeNull()
})
/** Saves the draft, loses the connection before the answer, and reconnects. */
async function interruptSave(server: () => void) {
  const app = await editHelper()
  let answer!: () => void
  const normal = vi.mocked(invokeBridge).getMockImplementation()!
  vi.mocked(invokeBridge).mockImplementation((command, args) =>
    command === 'role_admin_action'
      ? new Promise((done) => (answer = () => done(undefined)))
      : normal(command, args),
  )
  fireEvent.click(screen.getByRole('button', { name: 'Save changes' }))
  app.rerender(show(false))
  expect(screen.getByRole('alert')).toHaveTextContent(
    'The connection dropped while saving. Your changes may have been saved. Sideband checks when you’re back online.',
  )
  expect(screen.getByLabelText('Name')).toHaveValue('Host')
  // An answer from before the drop proves nothing about the server now.
  await act(async () => answer())
  expect(screen.queryByText('Permissions saved.')).toBeNull()
  server()
  app.rerender(show(true))
  expect(screen.queryByText('Permissions saved.')).toBeNull()
  return app
}
it('says an interrupted save was made only when the server has it', async () => {
  await interruptSave(() => {
    current.roles[1]!.name = 'Host'
  })
  await screen.findByText('Permissions saved.')
  expect(screen.getByRole('button', { name: 'Back to roles' })).toBeEnabled()
  expect(writes()).toHaveLength(1)
})
it('keeps the draft of an interrupted save that was not made, without sending it again', async () => {
  await interruptSave(() => {})
  await waitFor(() =>
    expect(screen.getByRole('alert')).toHaveTextContent(
      /^Couldn’t save. Your changes are still here.$/,
    ),
  )
  expect(screen.getByLabelText('Name')).toHaveValue('Host')
  expect(writes()).toHaveLength(1)
  fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
  expect(writes()).toHaveLength(2)
})
it('does not claim an interrupted save when someone else changed the role', async () => {
  await interruptSave(() => {
    current.roles[1]!.name = 'Assistant'
  })
  await waitFor(() =>
    expect(screen.getByRole('alert')).toHaveTextContent('This role changed on the server.'),
  )
  expect(screen.queryByText('Permissions saved.')).toBeNull()
})
it('compares every kind of lost change with the roles the server has now', () => {
  const after = (change: (next: RoleSnapshot) => void) => {
    const next = structuredClone(data)
    change(next)
    return next
  }
  const host = { name: 'Host', color: null, permissions: '32' }
  const helper = { name: 'Helper', color: 0x123456, permissions: '1024' }
  const create = { kind: 'create' as const, fields: host }
  expect(roleOutcome(create, data, data)).toBe('unsaved')
  const created = after((d) => d.roles.push({ ...d.roles[1]!, ...host, id: 'new' }))
  expect(roleOutcome(create, data, created)).toBe('saved')
  const edit = { kind: 'edit' as const, role: 'helper', fields: host, expected: helper }
  expect(roleOutcome(edit, data, data)).toBe('unsaved')
  expect(
    roleOutcome(
      edit,
      data,
      after((d) => Object.assign(d.roles[1]!, host)),
    ),
  ).toBe('saved')
  expect(
    roleOutcome(
      edit,
      data,
      after((d) => d.roles.splice(1, 1)),
    ),
  ).toBe('changed')
  const remove = { kind: 'delete' as const, role: 'helper' }
  expect(roleOutcome(remove, data, data)).toBe('unsaved')
  expect(
    roleOutcome(
      remove,
      data,
      after((d) => d.roles.splice(1, 1)),
    ),
  ).toBe('saved')
  const move = { kind: 'move' as const, role: 'helper', before: 'manager' }
  expect(roleOutcome(move, data, data)).toBe('unsaved')
  expect(
    roleOutcome(
      move,
      data,
      after((d) => d.roles.unshift(d.roles.splice(1, 1)[0]!)),
    ),
  ).toBe('saved')
  expect(
    roleOutcome(
      { ...move, before: null },
      data,
      after((d) => d.roles.reverse()),
    ),
  ).toBe('changed')
  // Someone added or deleted another role meanwhile.
  const added = { ...data.roles[1]!, id: 'added' }
  const up = (d: RoleSnapshot) => d.roles.unshift(d.roles.splice(1, 1)[0]!)
  expect(
    roleOutcome(
      move,
      data,
      after((d) => (up(d), d.roles.splice(1, 0, added))),
    ),
  ).toBe('saved')
  expect(
    roleOutcome(
      move,
      data,
      after((d) => d.roles.splice(1, 0, added)),
    ),
  ).toBe('unsaved')
  const four = after((d) => d.roles.splice(2, 0, added))
  const without = (id: string, from: RoleSnapshot) => ({
    ...from,
    roles: from.roles.filter((r) => r.id !== id),
  })
  expect(roleOutcome(move, four, without('added', after(up)))).toBe('saved')
  expect(roleOutcome(move, four, without('added', data))).toBe('unsaved')
  // Nothing that is left shows whether it was moved past the deleted role.
  expect(roleOutcome(move, data, without('manager', data))).toBe('unsaved')
  const assign = { kind: 'assign' as const, member: 'guest', roles: ['helper'], expected: [] }
  expect(roleOutcome(assign, data, data)).toBe('unsaved')
  expect(
    roleOutcome(
      assign,
      data,
      after((d) => d.members[1]!.roleIds.push('helper')),
    ),
  ).toBe('saved')
  expect(
    roleOutcome(
      assign,
      data,
      after((d) => d.members[1]!.roleIds.push('manager')),
    ),
  ).toBe('changed')
  const override = {
    kind: 'override' as const,
    channel: 'chat',
    role: 'helper',
    allow: '1024',
    deny: '0',
    expected: { allow: '0', deny: '0' },
  }
  const row = { roleId: 'helper', allow: '1024', deny: '0' }
  expect(roleOutcome(override, data, data, [])).toBe('unsaved')
  expect(roleOutcome(override, data, data, [row])).toBe('saved')
  expect(roleOutcome(override, data, data, [{ ...row, deny: '512' }])).toBe('changed')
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
  expect(screen.getByText(/kick, time out, delete and pin/i)).toBeInTheDocument()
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
  press('Members')
  press('Assign roles to Guest')
  const toggleMod = () => fireEvent.click(screen.getByRole('checkbox', { name: 'Mod' }))
  for (const saved of [false, true]) {
    vi.mocked(invokeBridge).mockResolvedValueOnce({
      server: '8390576',
      channels: { chat: '0', hidden: '512' },
      current: { chat: '0' },
      reasons: {
        chat: {
          administrator: false,
          inviteRequired: false,
          rules: [{ roleId: 'helper', allow: '0', deny: '512' }],
        },
      },
    })
    if (!saved) toggleMod()
    press('Check access')
    expect(await screen.findByText(/Helper denies/)).toBeVisible()
    expect(screen.queryByRole('option', { name: 'hidden' })).toBeNull()
    expect(invokeBridge).toHaveBeenCalledWith('role_access', {
      serverId: 'server',
      member: 'guest',
      roles: ['helper', 'mod'],
    })
    press('Back to Guest')
    if (!saved) {
      current.members[1]!.roleIds = ['helper', 'mod']
      press('Save changes')
      await screen.findByText('Roles saved for Guest.')
      await waitFor(() =>
        expect(screen.getByRole('button', { name: 'Check access' })).toBeEnabled(),
      )
    }
  }
  toggleMod()
  current.members[1]!.roleIds = ['helper']
  press('Save changes')
  await screen.findByText('Roles saved for Guest.')
  expect(invokeBridge).toHaveBeenCalledWith('role_admin_action', {
    serverId: 'server',
    action: { kind: 'assign', expected: ['helper', 'mod'], member: 'guest', roles: ['helper'] },
  })
})
it('blocks saving a changed grant and excludes unauthorized roles', async () => {
  current.roles.splice(2, 0, mod)
  current.roles[0]!.permissions = '1036'
  mount()
  await ready()
  expect(screen.queryByRole('button', { name: 'Create Mod' })).toBeNull()
  press('Members')
  press('Assign roles to Guest')
  expect(screen.getByRole('checkbox', { name: 'Mod (protected)' })).toBeDisabled()
  fireEvent.click(screen.getByRole('checkbox', { name: 'Helper' }))
  current.roles[1]!.permissions = '1'
  act(() =>
    receiveChatEvent({ serverId: 'server', occurredAtMs: 1, event: { kind: 'membersChanged' } }),
  )
  await screen.findByText(/Roles changed/)
  expect(screen.queryByRole('button', { name: 'Save changes' })).toBeNull()
  expect(screen.getByRole('button', { name: 'Reload roles' })).toBeEnabled()
})

it('starts with Members, searches usernames and protects a pending grant when switching targets', async () => {
  current.administrator = true
  current.members[1]!.name = 'Owen (@searider)'
  mount()
  const search = await screen.findByRole('searchbox', { name: 'Search members' })
  fireEvent.change(search, { target: { value: '@sea' } })
  expect(screen.queryByRole('button', { name: 'Assign roles to Owner' })).toBeNull()
  press('Assign roles to Owen')
  fireEvent.click(screen.getByRole('checkbox', { name: 'Helper' }))
  press('Roles')
  expect(screen.getByRole('dialog', { name: /Discard changes to Owen/ })).toBeVisible()
  press('Keep editing')
  expect(screen.getByRole('checkbox', { name: 'Helper' })).toBeChecked()
  press('Channels')
  press('Discard')
  expect(screen.getByRole('searchbox', { name: 'Search channels' })).toHaveValue('')
  expect(invokeBridge).not.toHaveBeenCalledWith('role_admin_action', expect.anything())
})

it('previews an exception for assigned members without writing and blocks a stale override', async () => {
  current.members[1]!.roleIds = ['helper']
  mount()
  await ready()
  press('Channels')
  press('#chat')
  const send = within(await screen.findByRole('group', { name: 'Send messages' }))
  fireEvent.click(send.getByRole('radio', { name: 'Allow' }))
  fireEvent.change(screen.getByLabelText('Role'), { target: { value: 'everyone' } })
  press('Keep editing')
  expect(screen.getByLabelText('Role')).toHaveValue('helper')
  press('Check access')
  expect(screen.queryByRole('button', { name: 'Check Owner' })).toBeNull()
  vi.mocked(invokeBridge).mockResolvedValueOnce({
    server: '1536',
    channels: { chat: '1536' },
    current: { chat: '512' },
    reasons: {
      chat: {
        inviteRequired: false,
        administrator: false,
        rules: [
          { roleId: 'everyone', allow: '0', deny: '1024' },
          { roleId: 'helper', allow: '1024', deny: '0' },
        ],
      },
    },
  })
  press('Check Guest')
  expect(await screen.findByText('Can’t post → Can post')).toBeVisible()
  expect(screen.getByText(/Helper allows .* It takes priority over @everyone/)).toBeVisible()
  expect(invokeBridge).toHaveBeenCalledWith('role_access', {
    serverId: 'server',
    member: 'guest',
    roles: ['helper'],
    proposed: {
      roleId: 'helper',
      channel: 'chat',
      allow: '1099511628800',
      deny: '0',
    },
  })
  press('Back to #chat')
  vi.mocked(invokeBridge).mockResolvedValueOnce(structuredClone(current)).mockResolvedValueOnce([])
  act(() =>
    receiveChatEvent({ serverId: 'server', occurredAtMs: 1, event: { kind: 'channelsChanged' } }),
  )
  await screen.findByText(/Another admin changed #chat/)
  expect(screen.queryByRole('button', { name: 'Save changes' })).toBeNull()
  expect(
    within(screen.getByRole('group', { name: 'Send messages' })).getByRole('radio', {
      name: 'Allow',
    }),
  ).toBeChecked()
  press('Reload exceptions')
  press('Discard')
  await screen.findByRole('button', { name: 'Done' })
  expect(invokeBridge).not.toHaveBeenCalledWith('role_admin_action', expect.anything())
})

it('displays the invitation requirement instead of blaming the member’s roles', async () => {
  current.administrator = true
  const room = { ...view.channels[0]!, kind: 3, id: 'private', name: 'Briefing', inviteOnly: true }
  render(
    <RoleManager server="server" view={{ ...view, channels: [room] }} connected close={() => {}} />,
  )
  await screen.findByText('Guest')
  press('Assign roles to Guest')
  vi.mocked(invokeBridge).mockResolvedValueOnce({
    server: '1536',
    channels: { private: '0' },
    current: { private: '0' },
    reasons: { private: { inviteRequired: true, administrator: false, rules: [] } },
  })
  press('Check access')
  expect(await screen.findByText('Guest needs an invitation')).toBeVisible()
  expect(screen.getByText(/Room settings → Access/)).toBeVisible()
  expect(screen.queryByText(/No role grants/)).toBeNull()
})

it('blocks a stale write refused by the server even before a fresh snapshot arrives', async () => {
  current.administrator = true
  mount()
  await ready()
  press('Edit Helper')
  fireEvent.change(screen.getByLabelText('Name'), { target: { value: 'Crew' } })
  vi.mocked(invokeBridge).mockRejectedValueOnce({ code: 'stale_role', message: 'Conflict' })
  press('Save changes')
  await screen.findByRole('button', { name: 'Reload roles' })
  expect(screen.getByLabelText('Name')).toHaveValue('Crew')
  expect(screen.queryByRole('button', { name: 'Save changes' })).toBeNull()
  press('Reload roles')
  press('Discard')
  await waitFor(() => expect(screen.getByLabelText('Name')).toHaveValue('Helper'))
})

it('keeps channel-only administration scoped to visible channels', async () => {
  current.manageRoles = false
  render(
    <RoleManager
      server="server"
      view={{ ...view, canManageRoles: false }}
      connected
      close={() => {}}
    />,
  )
  await screen.findByRole('searchbox', { name: 'Search channels' })
  press('Members')
  expect(screen.getByText('Manage roles permission is required.')).toBeVisible()
  expect(screen.queryByText('Owner')).toBeNull()
  press('Channels')
  press('#chat')
  await screen.findByRole('group', { name: 'View channel' })
  expect(screen.queryByRole('group', { name: 'Connect' })).toBeNull()
})

it('returns to the selected member without losing the previous search or keyboard focus', async () => {
  render(
    <RoleManager
      server="server"
      view={{ ...view, canManageChannels: false }}
      connected
      close={() => {}}
    />,
  )
  const search = await screen.findByRole('searchbox', { name: 'Search members' })
  fireEvent.change(search, { target: { value: 'Gue' } })
  const row = screen.getByRole('button', { name: 'Assign roles to Guest' })
  fireEvent.click(row)
  vi.mocked(invokeBridge).mockResolvedValueOnce({
    server: '512',
    channels: { chat: '512' },
    current: { chat: '512' },
    reasons: { chat: { inviteRequired: false, administrator: false, rules: [] } },
  })
  press('Check access')
  expect(await screen.findByText('Can view')).toBeVisible()
  expect(screen.getByLabelText('Channel')).toHaveFocus()
  press('Back to Guest')
  expect(screen.getByRole('button', { name: 'Check access' })).toHaveFocus()
  press('Done')
  expect(row).toHaveFocus()
  expect(search).toHaveValue('Gue')
})

it('refreshes a clean selection and lets a failed assignment be retried without losing the draft', async () => {
  current.administrator = true
  mount()
  await screen.findByText('Guest')
  press('Assign roles to Guest')
  current.members[1]!.roleIds = ['helper']
  act(() =>
    receiveChatEvent({ serverId: 'server', occurredAtMs: 1, event: { kind: 'membersChanged' } }),
  )
  await waitFor(() => expect(screen.getByRole('checkbox', { name: 'Helper' })).toBeChecked())
  fireEvent.click(screen.getByRole('checkbox', { name: 'Helper' }))
  vi.mocked(invokeBridge).mockRejectedValueOnce(new Error('Network unavailable'))
  press('Save changes')
  expect(await screen.findByRole('alert')).toHaveTextContent('Network unavailable')
  expect(screen.getByRole('checkbox', { name: 'Helper' })).not.toBeChecked()
  current.members[1]!.roleIds = []
  press('Try again')
  await screen.findByText('Roles saved for Guest.')
  expect(
    vi.mocked(invokeBridge).mock.calls.filter(([command]) => command === 'role_admin_action'),
  ).toHaveLength(2)
})

it('removes inaccessible channel details immediately', async () => {
  const app = mount()
  await screen.findByText('Guest')
  press('Channels')
  press('#chat')
  await screen.findByRole('group', { name: 'Send messages' })
  app.rerender(
    <RoleManager server="server" view={{ ...view, channels: [] }} connected close={() => {}} />,
  )
  expect(screen.queryByRole('group', { name: 'Send messages' })).toBeNull()
  expect(screen.getByRole('alert')).toHaveTextContent('no longer available')
  expect(screen.queryByText('#chat')).toBeNull()
})

const calls = (name: string) =>
  vi.mocked(invokeBridge).mock.calls.filter(([command]) => command === name).length
const withMembers = (...members: MemberView[]) => (
  <RoleManager server="server" view={{ ...view, members }} connected close={() => {}} />
)

it('leaves an open editor alone on status and profile changes, but shows the new name', async () => {
  scoped()
  current.members[1]!.roleIds = ['helper']
  const app = render(withMembers(guest))
  await screen.findByText('guest')
  press('Roles')
  press('Edit Helper')
  fireEvent.change(screen.getByLabelText('Name'), { target: { value: 'Draft' } })
  const reads = calls('role_admin_snapshot')
  await memberEvent()
  app.rerender(withMembers({ ...guest, presence: 'online', displayName: 'Robin' }))
  expect(calls('role_admin_snapshot')).toBe(reads)
  expect(screen.getByLabelText('Name')).toHaveValue('Draft')
  expect(screen.getByLabelText('Name')).toBeEnabled()
  expect(screen.getByText('Members · Robin (@guest)')).toBeVisible()
})
it('updates the member counts after a role change and when someone joins', async () => {
  scoped()
  const app = render(withMembers(guest))
  await screen.findByText('guest')
  press('Roles')
  const helper = () => screen.getByRole('button', { name: 'Edit Helper' })
  expect(helper()).toHaveTextContent('Unassigned')
  current.members[1]!.roleIds = ['helper']
  await accessChanged()
  expect(helper()).toHaveTextContent('1 member')
  current.members.push({ id: 'new', name: 'New', roleIds: ['helper'], editable: true })
  app.rerender(withMembers(guest, { ...guest, id: 'new', username: 'new' }))
  await waitFor(() => expect(helper()).toHaveTextContent('2 members'))
})
it('keeps a draft usable during a background refresh and in place after a failed one', async () => {
  scoped()
  mount()
  await ready()
  press('Edit Helper')
  const name = () => screen.getByLabelText('Name')
  fireEvent.change(name(), { target: { value: 'Draft' } })
  let finish!: (value: RoleSnapshot) => void
  vi.mocked(invokeBridge).mockReturnValueOnce(new Promise((done) => (finish = done)))
  await accessChanged()
  expect(name()).toBeEnabled()
  await act(async () => finish(structuredClone(current)))
  expect(screen.getByRole('button', { name: 'Save changes' })).toBeEnabled()
  vi.mocked(invokeBridge).mockRejectedValueOnce({ code: 'timeout', message: 'Timed out' })
  await accessChanged()
  expect(screen.getByRole('alert')).toHaveTextContent('Timed out')
  expect(name()).toHaveValue('Draft')
  press('Refresh')
  await waitFor(() => expect(screen.getByRole('button', { name: 'Save changes' })).toBeEnabled())
  expect(name()).toHaveValue('Draft')
})
it('does not repeat an access check or an exception read when a member changes profile', async () => {
  scoped()
  const app = render(withMembers(guest))
  await screen.findByText('guest')
  press('Channels')
  press('#chat')
  await screen.findByRole('group', { name: 'Send messages' })
  expect(calls('role_overrides')).toBe(1)
  app.rerender(withMembers({ ...guest, displayName: 'Robin' }))
  expect(screen.getByRole('radio', { name: 'Deny', checked: true })).toBeEnabled()
  press('Members')
  press('Assign roles to Robin')
  press('Check access')
  await waitFor(() => expect(calls('role_access')).toBe(1))
  app.rerender(withMembers({ ...guest, displayName: 'Rowan' }))
  await memberEvent()
  expect(calls('role_overrides')).toBe(1)
  expect(calls('role_access')).toBe(1)
})
it('removes everything at once when both permissions are lost', async () => {
  const app = mount()
  await ready()
  press('Edit Helper')
  app.rerender(
    <RoleManager
      server="server"
      view={{ ...view, canManageRoles: false, canManageChannels: false }}
      connected
      close={() => {}}
    />,
  )
  expect(screen.queryByText('Helper')).toBeNull()
  expect(screen.queryByLabelText('Name')).toBeNull()
})
