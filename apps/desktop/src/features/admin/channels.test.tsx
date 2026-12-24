import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { ChannelManager } from './ChannelManager'
import { channelOutcome, validFields } from './channels'
import { channelDrop } from './channelDrop'
import { invokeBridge } from '../../lib/tauri'
import { receiveChatEvent } from '../chat/api'
import type { ServerView } from '../../lib/generated/ServerView'
import type { ChannelAdminSnapshot } from '../../lib/generated/ChannelAdminSnapshot'
import { accessChanged, memberEvent, scoped } from './testEvents'
vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
vi.mock('../voice/store', () => ({ refreshVoice: vi.fn(async () => {}) }))
const category = {
  id: 'category',
  name: 'General',
  kind: 1,
  topic: '',
  parentId: null,
  position: 0,
  profile: 1,
  bitrate: null,
  slowModeSeconds: 0,
  userLimit: null,
}
const text = {
  ...category,
  id: 'text',
  name: 'chat',
  kind: 2,
  parentId: 'category',
  position: 0,
  topic: 'Old topic',
}
const voice = {
  ...category,
  id: 'voice',
  name: 'Lounge',
  kind: 3,
  parentId: 'category',
  position: 1,
}
const snapshot: ChannelAdminSnapshot = {
  channels: [category, text, voice],
  profiles: [
    { id: 1, name: 'Voice', minBitrate: 48000, maxBitrate: 96000, defaultBitrate: 80000 },
    { id: 2, name: 'Music', minBitrate: 96000, maxBitrate: 192000, defaultBitrate: 128000 },
    { id: 3, name: 'Low latency', minBitrate: 64000, maxBitrate: 64000, defaultBitrate: 64000 },
  ],
}
const view: ServerView = {
  ownUserId: 'own',
  canModerateMembers: false,
  canManageServer: false,
  canManageRoles: false,
  canManageChannels: true,
  canManageWebhooks: false,
  canViewAuditLog: false,
  canCreateInvites: false,
  canManageInvites: false,
  channels: [],
  directMessages: [],
  moreDirectMessages: false,
  members: [],
  participants: [],
  activeVoice: null,
}
beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true
  }
  HTMLDialogElement.prototype.close = function () {
    this.open = false
  }
  vi.mocked(invokeBridge)
    .mockReset()
    .mockImplementation(async (command) =>
      command === 'channel_admin_snapshot' ? structuredClone(snapshot) : undefined,
    )
})
afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
})
const mount = () =>
  render(<ChannelManager server="server" view={view} connected close={() => {}} />)
const row = (name: string) =>
  screen.getAllByRole('row').find((r) => within(r).queryByText(name, { exact: true }))!
it('validates names, Unicode counts, topics and voice limits', () => {
  const fields = { name: ' Music ', topic: '', profile: 2, bitrate: 128000, userLimit: null }
  expect(validFields(fields, 3, snapshot.profiles).name).toBe('Music')
  expect(validFields({ ...fields, name: '😀'.repeat(64) }, 3, snapshot.profiles).name).toHaveLength(
    128,
  )
  for (const change of [
    { name: '' },
    { name: 'a'.repeat(65) },
    { topic: 'a'.repeat(1025) },
    { bitrate: 95000 },
    { userLimit: 100 },
    { userLimit: 1.5 },
  ])
    expect(() => validFields({ ...fields, ...change }, 3, snapshot.profiles)).toThrow()
})
it('creates voice channels using the selected category and profile constraints', async () => {
  mount()
  await screen.findByText('Lounge')
  fireEvent.click(screen.getByRole('button', { name: 'New channel' }))
  fireEvent.change(screen.getByLabelText('Name'), { target: { value: 'Music room' } })
  fireEvent.change(screen.getByLabelText('Type'), { target: { value: '3' } })
  fireEvent.change(screen.getByLabelText('Category'), { target: { value: 'category' } })
  fireEvent.change(screen.getByLabelText('Voice profile'), { target: { value: '2' } })
  expect(screen.getByLabelText('Bitrate')).toHaveAttribute('min', '96000')
  expect(screen.getByLabelText('Bitrate')).toHaveAttribute('max', '192000')
  fireEvent.click(screen.getByRole('checkbox', { name: /Use profile default/ }))
  fireEvent.change(screen.getByLabelText('Bitrate'), { target: { value: '144000' } })
  fireEvent.change(screen.getByLabelText(/User limit/), { target: { value: '8' } })
  fireEvent.click(screen.getByRole('button', { name: 'Create channel' }))
  await screen.findByText('Channel created.')
  expect(invokeBridge).toHaveBeenCalledWith('channel_admin_action', {
    serverId: 'server',
    action: {
      kind: 'create',
      channelKind: 3,
      parentId: 'category',
      fields: { name: 'Music room', topic: '', profile: 2, bitrate: 144000, userLimit: 8 },
    },
  })
})
it('prevents nested categories and keeps form contents after a save denial', async () => {
  mount()
  await screen.findByText('Lounge')
  fireEvent.click(screen.getByRole('button', { name: 'New channel' }))
  fireEvent.change(screen.getByLabelText('Type'), { target: { value: '1' } })
  expect(screen.queryByLabelText('Category')).not.toBeInTheDocument()
  fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
  fireEvent.click(within(row('chat')).getByRole('button', { name: 'Edit' }))
  fireEvent.change(screen.getByLabelText('Name'), { target: { value: 'renamed' } })
  fireEvent.change(screen.getByLabelText('Topic'), { target: { value: '' } })
  vi.mocked(invokeBridge).mockRejectedValueOnce({ message: 'Permission denied' })
  fireEvent.click(screen.getByRole('button', { name: 'Save changes' }))
  await screen.findByText(/Permission denied/)
  expect(screen.getByLabelText('Name')).toHaveValue('renamed')
  expect(invokeBridge).toHaveBeenLastCalledWith('channel_admin_action', {
    serverId: 'server',
    action: expect.objectContaining({
      kind: 'edit',
      channel: 'text',
      fields: expect.objectContaining({ topic: '' }),
    }),
  })
})
it('creates a top-level category directly with the selected type', async () => {
  mount()
  await screen.findByText('Lounge')
  fireEvent.click(screen.getByRole('button', { name: 'New category' }))
  expect(screen.getByLabelText('Type')).toHaveValue('1')
  expect(screen.queryByLabelText('Category')).toBeNull()
  fireEvent.change(screen.getByLabelText('Name'), { target: { value: 'Weekend' } })
  fireEvent.click(screen.getByRole('button', { name: 'Create category' }))
  await screen.findByText('Category created.')
  expect(invokeBridge).toHaveBeenCalledWith('channel_admin_action', {
    serverId: 'server',
    action: expect.objectContaining({
      kind: 'create',
      channelKind: 1,
      parentId: null,
      fields: expect.objectContaining({ name: 'Weekend' }),
    }),
  })
})

it('keeps the keyboard Move dialog for entering the exact destination and position', async () => {
  mount()
  await screen.findByText('Lounge')
  expect(screen.queryByRole('button', { name: 'Move Lounge up' })).toBeNull()
  fireEvent.click(within(row('Lounge')).getByRole('button', { name: 'Move' }))
  fireEvent.change(screen.getByLabelText('Category'), { target: { value: '' } })
  fireEvent.change(screen.getByRole('spinbutton'), { target: { value: '8' } })
  fireEvent.click(screen.getByRole('button', { name: 'Move channel' }))
  await waitFor(() =>
    expect(invokeBridge).toHaveBeenCalledWith('channel_admin_action', {
      serverId: 'server',
      action: { kind: 'move', channel: 'voice', parentId: null, position: 7 },
    }),
  )
})
it('requires typed confirmation for category cascade deletion and retains it on denial', async () => {
  mount()
  await screen.findByText('Lounge')
  fireEvent.click(within(row('Category')).getByRole('button', { name: 'Delete' }))
  const confirm = within(screen.getByRole('alertdialog'))
  expect(confirm.getByText(/including channels hidden from you/)).toBeInTheDocument()
  expect(confirm.getByRole('button', { name: 'Confirm delete' })).toBeDisabled()
  fireEvent.change(confirm.getByLabelText('Type General to confirm'), {
    target: { value: 'General' },
  })
  vi.mocked(invokeBridge).mockRejectedValueOnce({ message: 'Deletion denied' })
  fireEvent.click(confirm.getByRole('button', { name: 'Confirm delete' }))
  await screen.findByText(/Deletion denied/)
  expect(confirm.getByRole('button', { name: 'Confirm delete' })).toBeEnabled()
  expect(screen.getByText('Lounge')).toBeInTheDocument()
})
it('does not overwrite an edit when another admin changes the same settings', async () => {
  mount()
  await screen.findByText('Lounge')
  fireEvent.click(within(row('chat')).getByRole('button', { name: 'Edit' }))
  fireEvent.change(screen.getByLabelText('Name'), { target: { value: 'my draft' } })
  vi.mocked(invokeBridge).mockResolvedValue({
    ...snapshot,
    channels: [category, { ...text, topic: 'Changed remotely' }, voice],
  })
  act(() =>
    receiveChatEvent({ serverId: 'server', occurredAtMs: 0, event: { kind: 'channelsChanged' } }),
  )
  await screen.findByText(/This channel changed or was removed/)
  expect(screen.getByLabelText('Name')).toHaveValue('my draft')
  expect(screen.getByRole('button', { name: 'Save changes' })).toBeDisabled()
})
it('does not load without permission and keeps a draft, read-only, while offline', async () => {
  const result = render(
    <ChannelManager
      server="server"
      view={{ ...view, canManageChannels: false }}
      connected
      close={() => {}}
    />,
  )
  expect(invokeBridge).not.toHaveBeenCalled()
  expect(screen.getByRole('button', { name: 'New channel' })).toBeDisabled()
  result.rerender(<ChannelManager server="server" view={view} connected close={() => {}} />)
  await screen.findByText('Lounge')
  fireEvent.click(screen.getByRole('button', { name: 'New channel' }))
  fireEvent.change(screen.getByLabelText('Name'), { target: { value: 'draft' } })
  result.rerender(<ChannelManager server="server" view={view} connected={false} close={() => {}} />)
  expect(screen.getByLabelText('Name')).toHaveValue('draft')
  expect(screen.getByLabelText('Name')).toHaveAttribute('readonly')
  for (const name of ['New channel', 'Refresh', 'Cancel', 'Create channel'])
    expect(screen.getByRole('button', { name })).toBeDisabled()
  result.rerender(<ChannelManager server="server" view={view} connected close={() => {}} />)
  // Not before the channels have been read again.
  expect(screen.getByRole('button', { name: 'Create channel' })).toBeDisabled()
  await waitFor(() => expect(screen.getByRole('button', { name: 'Create channel' })).toBeEnabled())
  expect(screen.getByLabelText('Name')).toHaveValue('draft')
  expect(actionCalls()).toHaveLength(0)
  result.rerender(
    <ChannelManager
      server="server"
      view={{ ...view, canManageChannels: false }}
      connected
      close={() => {}}
    />,
  )
  expect(screen.queryByDisplayValue('draft')).not.toBeInTheDocument()
})

it.each([
  [
    'shows that an interrupted change was made',
    [
      ...snapshot.channels,
      {
        ...snapshot.channels[0]!,
        id: 'new',
        name: 'draft',
        kind: 2,
        topic: '',
        parentId: null,
        position: 9,
      },
    ],
    'Channel created.',
  ],
  [
    'keeps the draft when an interrupted change was not made',
    snapshot.channels,
    'Couldn’t save. Your changes are still here.',
  ],
])('%s', async (_, channels, text) => {
  let list = snapshot.channels
  vi.mocked(invokeBridge).mockImplementation(async (command) =>
    command === 'channel_admin_snapshot'
      ? { ...structuredClone(snapshot), channels: list }
      : command === 'channel_admin_action'
        ? new Promise(() => {})
        : undefined,
  )
  const show = (connected: boolean) => (
    <ChannelManager server="server" view={view} connected={connected} close={() => {}} />
  )
  const ui = render(show(true))
  await screen.findByText('Lounge')
  fireEvent.click(screen.getByRole('button', { name: 'New channel' }))
  fireEvent.change(screen.getByLabelText('Name'), { target: { value: 'draft' } })
  fireEvent.click(screen.getByRole('button', { name: 'Create channel' }))
  ui.rerender(show(false))
  expect(screen.getByRole('alert')).toHaveTextContent(
    'The connection dropped while saving. Your changes may have been saved.',
  )
  list = channels
  ui.rerender(show(true))
  await screen.findByText(text)
  expect(!!screen.queryByLabelText('Name')).toBe(channels === snapshot.channels)
  expect(actionCalls()).toHaveLength(1)
})

const weekend = { ...category, id: 'weekend', name: 'Weekend', position: 4 }
const grouped = { ...snapshot, channels: [...snapshot.channels, weekend] }
const actionCalls = () =>
  vi.mocked(invokeBridge).mock.calls.filter(([name]) => name === 'channel_admin_action')
function drag(name: string) {
  const dataTransfer = { setData: vi.fn() }
  const handle = screen.getByTitle('Drag ' + name)
  fireEvent.dragStart(handle, { dataTransfer })
  return { dataTransfer }
}

it('uses server positions for large moves over hidden siblings and avoids duplicate moves', () => {
  const last = { ...voice, position: 7 }
  const middle = { ...text, id: 'middle', position: 3 }
  const channels = [category, text, middle, last, weekend]
  expect(channelDrop(channels, text, last, 0.9)?.action.position).toBe(7)
  expect(channelDrop(channels, text, last, 0.1)?.action.position).toBe(6)
  expect(channelDrop(channels, last, text, 0.1)?.action.position).toBe(0)
  expect(channelDrop(channels, last, text, 0.9)?.action.position).toBe(1)
  expect(channelDrop(channels, last, weekend, 0.1)?.action).toMatchObject({
    parentId: null,
    position: 4,
  })
  expect(channelDrop(channels, last, weekend, 0.9)?.action).toMatchObject({
    parentId: null,
    position: 5,
  })
  expect(channelDrop(channels, category, last, 0.8)).toBeNull()
  expect(channelDrop(channels, weekend, text, 0.8)).toBeNull()
  expect(channelDrop(channels, text, text, 0.8)).toBeNull()
  expect(channelDrop(snapshot.channels, text, voice, 0.1)).toBeNull()
  expect(channelDrop(channels, text, middle, 0.1)).toBeNull()
  expect(channelDrop(channels, last, middle, 0.9)).toBeNull()
})

it('distinguishes a category drop from moving a room past the group in server order', () => {
  const outside = { ...voice, id: 'outside', parentId: null, position: 4 }
  const rows = [category, text, voice, outside]
  expect(channelDrop(rows, outside, category, 0.5)).toMatchObject({
    edge: 'into',
    marker: category.id,
    action: { channel: outside.id, parentId: category.id, position: 0 },
  })
  const next = { ...text, id: 'top-level', parentId: null, position: 3 }
  const after = channelDrop([...rows.slice(0, -1), next, outside], outside, category, 0.9)
  expect(after).toMatchObject({
    edge: 'after',
    marker: voice.id,
    action: { channel: outside.id, parentId: null, position: 1 },
  })
  // With only hidden siblings in between, this would be a no-op in the list.
  expect(channelDrop(rows, outside, category, 0.9)).toBeNull()
})

it('drops a channel in an empty category in one move and leaves server order on rejection', async () => {
  vi.mocked(invokeBridge)
    .mockResolvedValueOnce(grouped)
    .mockRejectedValueOnce({ message: 'Move denied' })
    .mockResolvedValueOnce(grouped)
  mount()
  await screen.findByText('Weekend')
  const event = drag('Lounge')
  fireEvent.dragOver(row('Weekend'), event)
  expect(row('Weekend')).toHaveAttribute('data-drop', 'into')
  expect(screen.getByRole('status')).toHaveTextContent('Move Lounge into Weekend')
  expect(actionCalls()).toHaveLength(0)
  fireEvent.drop(row('Weekend'), event)
  await screen.findByText(/Move denied/)
  expect(actionCalls()).toEqual([
    [
      'channel_admin_action',
      {
        serverId: 'server',
        action: { kind: 'move', channel: 'voice', parentId: 'weekend', position: 0 },
      },
    ],
  ])
  expect(within(row('Lounge')).getByText('General')).toBeInTheDocument()
})

it('moves a category past an entire group without targeting a child or nesting categories', async () => {
  const extra = { ...text, id: 'extra', name: 'Extra', parentId: null, position: 2 }
  vi.mocked(invokeBridge).mockResolvedValueOnce({
    ...snapshot,
    channels: [...snapshot.channels, extra, weekend],
  })
  mount()
  await screen.findByText('Weekend')
  const event = drag('Weekend')
  fireEvent.dragOver(row('chat'), event)
  expect(row('chat')).not.toHaveAttribute('data-drop')
  fireEvent.dragOver(row('Category'), event)
  expect(row('Lounge')).toHaveAttribute('data-drop', 'after')
  fireEvent.drop(row('Category'), event)
  await screen.findByText('Category moved.')
  expect(actionCalls()).toEqual([
    [
      'channel_admin_action',
      {
        serverId: 'server',
        action: { kind: 'move', channel: 'weekend', parentId: null, position: 1 },
      },
    ],
  ])
})

it('cancels a drag on Escape, an external drop, or when its channel is deleted without closing the manager', async () => {
  vi.mocked(invokeBridge).mockResolvedValueOnce(grouped)
  const close = vi.fn()
  render(<ChannelManager server="server" view={view} connected close={close} />)
  await screen.findByText('Weekend')
  const event = drag('Lounge')
  fireEvent.dragOver(row('Weekend'), event)
  fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Escape' })
  expect(row('Weekend')).not.toHaveAttribute('data-drop')
  fireEvent.drop(row('Weekend'), event)
  drag('Weekend')
  expect(row('Weekend')).toHaveAttribute('data-moving', 'true')
  act(() =>
    receiveChatEvent({ serverId: 'server', occurredAtMs: 0, event: { kind: 'channelsChanged' } }),
  )
  await waitFor(() => expect(screen.queryByText('Weekend')).toBeNull())
  expect(screen.getByRole('status')).not.toHaveTextContent('Esc to cancel')
  fireEvent.drop(row('Lounge'), event)
  expect(actionCalls()).toHaveLength(0)
  expect(close).not.toHaveBeenCalled()
})

const snapshotCalls = () =>
  vi.mocked(invokeBridge).mock.calls.filter(([name]) => name === 'channel_admin_snapshot').length

it('continues a drag through a status change and a background refresh', async () => {
  scoped()
  vi.mocked(invokeBridge).mockResolvedValueOnce(grouped)
  mount()
  await screen.findByText('Weekend')
  const event = drag('Lounge')
  fireEvent.dragOver(row('Weekend'), event)
  await memberEvent()
  expect(snapshotCalls()).toBe(1)
  expect(row('Weekend')).toHaveAttribute('data-drop', 'into')
  // Another admin renames a channel: only a changed list is read again.
  vi.mocked(invokeBridge).mockResolvedValueOnce({
    ...grouped,
    channels: [category, { ...text, name: 'talk' }, voice, weekend],
  })
  await accessChanged()
  expect(screen.getByText('talk')).toBeInTheDocument()
  expect(row('Lounge')).toHaveAttribute('data-moving', 'true')
  vi.mocked(invokeBridge).mockRejectedValueOnce({ code: 'timeout', message: 'Timed out' })
  await accessChanged()
  expect(row('Lounge')).toHaveAttribute('data-moving', 'true')
  fireEvent.dragOver(row('Weekend'), event)
  fireEvent.drop(row('Weekend'), event)
  await screen.findByText('Channel moved.')
  expect(actionCalls()[0]![1]).toMatchObject({
    action: { kind: 'move', channel: 'voice', parentId: 'weekend', position: 0 },
  })
})
it('keeps an open editor through a failed refresh and still reports a real conflict', async () => {
  scoped()
  mount()
  await screen.findByText('Lounge')
  fireEvent.click(within(row('chat')).getByRole('button', { name: 'Edit' }))
  fireEvent.change(screen.getByLabelText('Name'), { target: { value: 'my draft' } })
  await memberEvent()
  expect(snapshotCalls()).toBe(1)
  vi.mocked(invokeBridge).mockRejectedValueOnce({ code: 'timeout', message: 'Timed out' })
  await accessChanged()
  expect(screen.getByRole('alert')).toHaveTextContent('Timed out')
  expect(screen.getByLabelText('Name')).toHaveValue('my draft')
  expect(screen.getByRole('button', { name: 'Save changes' })).toBeEnabled()
  vi.mocked(invokeBridge).mockResolvedValueOnce({ ...snapshot, channels: [category, voice] })
  await accessChanged()
  expect(screen.getByRole('alert')).toHaveTextContent('This channel changed or was removed')
  expect(screen.getByLabelText('Name')).toHaveValue('my draft')
  expect(screen.getByRole('button', { name: 'Save changes' })).toBeDisabled()
})
it.each(['refused', 'revoked'])('removes the channels and an open editor when %s', async (how) => {
  scoped()
  const app = mount()
  await screen.findByText('Lounge')
  fireEvent.click(within(row('chat')).getByRole('button', { name: 'Edit' }))
  if (how === 'refused') {
    vi.mocked(invokeBridge).mockRejectedValueOnce({ code: 'forbidden', message: 'Refused' })
    await accessChanged()
  } else
    app.rerender(
      <ChannelManager
        server="server"
        view={{ ...view, canManageChannels: false }}
        connected
        close={() => {}}
      />,
    )
  expect(screen.queryByLabelText('Name')).toBeNull()
  expect(screen.queryByRole('table')).toBeNull()
  expect(screen.getByRole('alert')).toBeInTheDocument()
})

const manager = (connected: boolean) => (
  <ChannelManager server="server" view={view} connected={connected} close={() => {}} />
)
it.each([
  ['New channel', 'Create channel', 'Cancel'],
  ['Edit', 'Save changes', 'Cancel'],
  ['Move', 'Move channel', 'Cancel'],
])(
  'can always leave %s after reconnecting, and reads again by itself',
  async (open, save, leave) => {
    const ui = render(manager(true))
    await screen.findByText('Lounge')
    const scope = open === 'New channel' ? screen : within(row('Lounge'))
    fireEvent.click(scope.getByRole('button', { name: open }))
    ui.rerender(manager(false))
    vi.useFakeTimers()
    try {
      vi.mocked(invokeBridge).mockRejectedValueOnce({ code: 'timeout', message: 'Timed out' })
      ui.rerender(manager(true))
      await act(async () => {})
      expect(screen.getByRole('button', { name: save })).toBeDisabled()
      expect(screen.getByRole('button', { name: leave })).toBeEnabled()
      await act(async () => vi.advanceTimersByTime(5000))
      expect(screen.getByRole('button', { name: save })).toBeEnabled()
    } finally {
      vi.useRealTimers()
    }
    fireEvent.click(screen.getByRole('button', { name: leave }))
    expect(screen.queryByRole('button', { name: save })).toBeNull()
  },
)

it('does not undo a move made by someone else while offline', async () => {
  let list = snapshot.channels
  vi.mocked(invokeBridge).mockImplementation(async (command) =>
    command === 'channel_admin_snapshot' ? { ...snapshot, channels: list } : undefined,
  )
  const ui = render(manager(true))
  await screen.findByText('Lounge')
  fireEvent.click(within(row('Lounge')).getByRole('button', { name: 'Move' }))
  ui.rerender(manager(false))
  list = [category, text, { ...voice, parentId: null, position: 1 }]
  ui.rerender(manager(true))
  await screen.findByText(/^This channel changed or was removed on the server/)
  expect(screen.getByRole('button', { name: 'Move channel' })).toBeDisabled()
  fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
  fireEvent.click(within(row('Lounge')).getByRole('button', { name: 'Move' }))
  expect(screen.getByLabelText('Category')).toHaveValue('')
  expect(screen.getByRole('button', { name: 'Move channel' })).toBeEnabled()
  expect(actionCalls()).toHaveLength(0)
})

it('tells an unsent move past the end from one that was made', () => {
  const at = (...positions: [string, number][]) => ({
    ...snapshot,
    channels: positions.map(([id, position]) => ({ ...text, id, position })),
  })
  const before = at(['a', 0], ['b', 1])
  const end = (channel: string) => ({
    kind: 'move' as const,
    channel,
    parentId: 'category',
    position: 9,
  })
  // Hidden channels may follow the last one shown.
  expect(channelOutcome(end('b'), before, before)).toBe(false)
  expect(channelOutcome(end('b'), before, at(['a', 0], ['b', 3]))).toBe(true)
  expect(channelOutcome(end('a'), before, before)).toBe(false)
  expect(channelOutcome(end('a'), before, at(['b', 0], ['a', 1]))).toBe(true)
  // Another channel was deleted above it, or added below it.
  expect(channelOutcome(end('b'), before, at(['b', 0]))).toBe(false)
  expect(channelOutcome(end('b'), before, at(['a', 0], ['b', 1], ['c', 2]))).toBe(false)
  const exact = { ...end('b'), position: 0 }
  expect(channelOutcome(exact, before, at(['b', 0], ['a', 1]))).toBe(true)
  expect(channelOutcome(exact, before, before)).toBe(false)
  const root = { ...end('b'), parentId: null }
  const moved = {
    ...before,
    channels: [before.channels[0]!, { ...before.channels[1]!, parentId: null, position: 4 }],
  }
  expect(channelOutcome(root, before, moved)).toBe(true)
})
