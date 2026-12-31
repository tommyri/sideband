import { useJoinAudio } from '../voice/joinAudio'
import '@testing-library/jest-dom/vitest'
import { Profiler } from 'react'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { channelAction } from '../admin/channels'
import { receiveRoomMessage } from './roomMessages'
import { ChannelWorkspace } from './ChannelWorkspace'
import { MemberRow } from './MemberRow'
import { useStreams } from '../stream/store'
import { empty, useShortcuts, type Snapshot } from '../settings/shortcuts/store'
import { VoiceDock } from '../voice/VoiceDock'
import { defaults, useAudioStore } from '../settings/audio/store'
import { forgetServerView, refreshVoice, revokeConversation, useVoiceStore } from '../voice/store'
import { usePreferences } from '../notifications/api'
import { defaults as defaultPreferences } from '../notifications/model'
import { chatAction, chatSnapshot, loadHistory } from '../chat/api'
import { navigateMessage, useChatNavigation } from '../chat/navigation'
import { useAppStore } from '../../store/app-store'
import { getServerView, joinVoice, leaveVoice, memberAction, voiceControl } from '../voice/api'
import { createChannel, disconnect, loadDmPage } from '../../lib/api'
import type { ServerView } from '../../lib/generated/ServerView'

vi.mock(import('../admin/channels'), async (original) => ({
  ...(await original()),
  channelAction: vi.fn(),
}))
vi.mock(import('../chat/api'), async (original) => ({
  ...(await original()),
  loadHistory: vi.fn(async () => []),
  chatSnapshot: vi.fn(async () => ({
    messages: [],
    start: true,
    latest: true,
    ownUserId: 'own',
    lastRead: null,
    canSend: true,
    canAttach: false,
    canManage: false,
  })),
  chatAction: vi.fn(async () => {}),
}))
vi.mock('../notifications/api', async (original) => ({
  ...(await original<typeof import('../notifications/api')>()),
  usePreferences: vi.fn(),
}))
vi.mock('../voice/api', () => ({
  getServerView: vi.fn(),
  joinVoice: vi.fn(),
  leaveVoice: vi.fn(),
  memberAction: vi.fn(),
  voiceControl: vi.fn(),
}))
vi.mock('../../lib/api', () => ({
  getSnapshot: vi.fn(async () => ({
    servers: [
      {
        id: 'server',
        label: 'Friends',
        host: 'localhost',
        port: 5781,
        httpsPort: 5781,
        unread: 0,
        status: { kind: 'connected' },
      },
    ],
  })),
  disconnect: vi.fn(),
  createChannel: vi.fn(),
  loadDmPage: vi.fn(),
}))
const member = {
  id: 'remote',
  username: 'real_account',
  displayName: 'Same nickname',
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
  canMove: false,
  volume: 100,
  localMuted: false,
  bot: false,
  deleted: false,
}
const channel = {
  id: 'voice',
  parentId: 'category',
  name: 'Studio',
  kind: 3,
  roomChat: true,
  profile: 'voice',
  position: 0,
  slowModeSeconds: 0,
  userLimit: 30,
  canJoin: true,
  canSpeak: true,
  unread: false,
  mentions: 0,
}
const active = {
  playbackSession: 'call',
  serverId: 'server',
  channelId: 'voice',
  muted: false,
  deafened: false,
  ready: true,
}
const fixture = (): ServerView => ({
  ownUserId: 'own',
  canModerateMembers: false,
  canManageServer: false,
  canManageRoles: false,
  canManageChannels: false,
  canManageWebhooks: false,
  canViewAuditLog: false,
  canCreateInvites: false,
  canManageInvites: false,
  directMessages: [],
  moreDirectMessages: false,
  channels: [{ ...channel, id: 'category', parentId: null, kind: 1, name: 'Social' }, channel],
  members: [{ ...member, id: 'own', username: 'me' }, member],
  participants: [
    {
      userId: 'remote',
      connectionId: 'conn',
      channelId: 'voice',
      muted: false,
      deafened: false,
      serverMuted: false,
    },
  ],
  activeVoice: active,
})
const talkKey = (key: string): Snapshot => ({
  preferences: { ...empty, ptt: { trigger: { key } } },
  labels: [key],
  running: true,
  suspended: false,
  capturing: false,
  mouse: true,
  captureSupported: true,
  systemBinding: false,
  permission: null,
  limitations: [],
  linux: false,
  events: [],
  error: '',
})
beforeEach(() => {
  vi.resetAllMocks()
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  )
  localStorage.clear()
  useJoinAudio.setState({ muted: false, deafened: false })
  useShortcuts.setState({ snapshot: talkKey('Space') })
  useAudioStore.setState({ preferences: { ...defaults, binding: 'Space' }, loaded: true })
  HTMLDialogElement.prototype.showModal = function () {
    this.setAttribute('open', '')
  }
  HTMLDialogElement.prototype.close = function () {
    this.removeAttribute('open')
  }
  useAppStore.setState({
    servers: [
      {
        id: 'server',
        label: 'Friends',
        host: 'localhost',
        port: 5781,
        httpsPort: 5781,
        unread: 0,
        status: { kind: 'connected' },
      },
    ],
    selectedServerId: 'server',
  })
  useVoiceStore.setState({
    views: { server: fixture() },
    active,
    speaking: {},
    stats: {},
    selected: {},
    busy: false,
    joining: null,
    failed: null,
    vacated: null,
    error: '',
    deviceNotice: '',
  })
  vi.mocked(getServerView).mockResolvedValue(fixture())
  vi.mocked(joinVoice).mockResolvedValue()
  vi.mocked(memberAction).mockResolvedValue()
  vi.mocked(voiceControl).mockResolvedValue()
})
afterEach(() => {
  cleanup()
  vi.useRealTimers()
  vi.unstubAllGlobals()
})
describe('live channels and voice', () => {
  it('resolves a message link before the room list arrives and clears it on access loss', async () => {
    const id = '01J123456789ABCDEFGHJKMNPQ'
    const view = { ...fixture(), channels: [{ ...channel, id, roomChat: true }] }
    vi.mocked(getServerView).mockResolvedValue(view)
    forgetServerView('server')
    navigateMessage(`sideband://message/server/${id}/01J123456789ABCDEFGHJKMNPR`)
    await refreshVoice('server')
    const state = useVoiceStore.getState
    expect(state().selected.server).toBe(id)
    expect(state().active).toBe(active)
    expect(useChatNavigation.getState().request?.channel).toBe(id)
    revokeConversation('server', id)
    expect(state().selected.server).not.toBe(id)
    expect(joinVoice).not.toHaveBeenCalled()
    expect(leaveVoice).not.toHaveBeenCalled()
    useChatNavigation.setState({ request: null })
  })

  it('returns to Welcome on account change or loss of chat access', async () => {
    const state = useVoiceStore.getState
    state().select('server', channel.id)
    vi.mocked(getServerView).mockResolvedValue({ ...fixture(), ownUserId: 'other' })
    await refreshVoice('server')
    expect(state().selected.server).toBe('')
    state().select('server', channel.id)
    vi.mocked(getServerView).mockResolvedValue({
      ...fixture(),
      ownUserId: 'other',
      channels: [{ ...channel, roomChat: false }],
    })
    await refreshVoice('server')
    expect(state().selected.server).toBe('')
  })

  it('lets a creator start the first channel from the server menu without full management', async () => {
    const view = { ...fixture(), channels: [], canCreateChannels: true, canManageChannels: false }
    vi.mocked(getServerView).mockResolvedValue(view)
    useVoiceStore.setState({ views: { server: view }, active: null })
    render(<ChannelWorkspace server="server" />)
    const trigger = screen.getByRole('button', { name: 'Server menu for Friends' })
    expect(screen.queryByRole('button', { name: 'Create channel' })).toBeNull()
    fireEvent.click(trigger)
    expect(screen.queryByRole('menuitem', { name: 'Manage channels' })).toBeNull()
    fireEvent.click(screen.getByRole('menuitem', { name: 'Create channel' }))
    const form = screen.getByRole('dialog', { name: 'Create channel' })
    expect(within(form).getByText('In Friends')).toBeVisible()
    fireEvent.click(within(form).getByRole('button', { name: 'Cancel' }))
    expect(trigger).toHaveFocus()
    await act(async () => {})
  })
  it('retains the form after rejection and selects the acknowledged room when its event arrives', async () => {
    const view = { ...fixture(), canManageChannels: true }
    vi.mocked(getServerView).mockResolvedValue(view)
    render(<ChannelWorkspace server="server" />)
    const add = await screen.findByRole('button', { name: 'Create channel in Social' })
    fireEvent.click(screen.getByRole('button', { name: 'Social' }))
    fireEvent.click(add)
    const form = screen.getByRole('dialog', { name: 'Create channel' })
    const name = within(form).getByLabelText('Name')
    const submit = within(form).getByRole('button', { name: 'Create' })
    expect(name).toHaveFocus()
    fireEvent.click(submit)
    expect(within(form).getByRole('alert')).toHaveTextContent('Enter a name')
    expect(createChannel).not.toHaveBeenCalled()
    // Give the new room the same name as the existing call.
    fireEvent.change(name, { target: { value: ' Studio ' } })
    fireEvent.click(within(form).getByRole('radio', { name: 'Voice' }))
    vi.mocked(createChannel).mockRejectedValueOnce({ message: 'The server is full.' })
    fireEvent.click(submit)
    await within(form).findByText('The server is full.')
    expect(name).toHaveValue(' Studio ')
    expect(within(form).getByRole('radio', { name: 'Voice' })).toBeChecked()
    let acknowledge!: (id: string) => void
    const request = new Promise<string>((resolve) => {
      acknowledge = resolve
    })
    vi.mocked(createChannel).mockReturnValueOnce(request)
    fireEvent.click(submit)
    fireEvent.submit(submit.closest('form')!)
    expect(createChannel).toHaveBeenCalledTimes(2)
    expect(createChannel).toHaveBeenLastCalledWith({
      serverId: 'server',
      parentId: 'category',
      name: 'Studio',
      kind: 3,
      topic: null,
      position: 2147483647,
    })
    await act(async () => acknowledge('new-room'))
    expect(screen.queryByRole('dialog')).toBeNull()
    vi.mocked(getServerView).mockResolvedValue({
      ...view,
      channels: [...view.channels, { ...channel, id: 'new-room' }],
    })
    await act(async () => refreshVoice('server'))
    expect(useVoiceStore.getState().selected.server).toBe('new-room')
    expect(screen.getByRole('heading', { name: 'Studio', level: 1 })).toHaveFocus()
    expect(screen.getByRole('button', { name: 'Social' })).toHaveAttribute('aria-expanded', 'true')
    expect(useVoiceStore.getState().active).toEqual(active)
    expect(joinVoice).not.toHaveBeenCalled()
  })

  it('preserves the draft and blocks stale category or permission submissions', async () => {
    const view = { ...fixture(), canManageChannels: true }
    vi.mocked(getServerView).mockResolvedValue(view)
    render(<ChannelWorkspace server="server" />)
    fireEvent.click(await screen.findByRole('button', { name: 'Create channel in Social' }))
    const form = screen.getByRole('dialog', { name: 'Create channel' })
    const name = within(form).getByLabelText('Name')
    fireEvent.change(name, { target: { value: 'set-notes' } })
    vi.mocked(getServerView).mockResolvedValue({ ...view, channels: [] })
    await act(async () => refreshVoice('server'))
    expect(within(form).getByRole('alert')).toHaveTextContent(
      'This category is no longer available.',
    )
    vi.mocked(getServerView).mockResolvedValue(fixture())
    await act(async () => refreshVoice('server'))
    expect(within(form).getByRole('alert')).toHaveTextContent('permission')
    expect(name).toHaveValue('set-notes')
    const submit = within(form).getByRole('button', { name: 'Create' })
    expect(submit).toBeDisabled()
    fireEvent.submit(submit.closest('form')!)
    expect(createChannel).not.toHaveBeenCalled()
    fireEvent.click(within(form).getByRole('button', { name: 'Cancel' }))
    expect(screen.queryByRole('button', { name: /Create channel/ })).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Direct messages' }))
    expect(screen.getByRole('button', { name: 'New direct message' })).toBeVisible()
  })

  it('leaves a deleted account out of the roster', async () => {
    const view = fixture()
    view.channels.push({ ...channel, kind: 2, id: 'text', name: 'general' })
    view.members.push({
      ...member,
      id: 'gone',
      username: 'deleted-01',
      displayName: 'Deleted member',
      deleted: true,
    })
    vi.mocked(getServerView).mockResolvedValue(view)
    useVoiceStore.setState({ views: {}, selected: {} })
    render(<ChannelWorkspace server="server" />)
    fireEvent.click(await screen.findByRole('button', { name: 'Open text channel general' }))
    fireEvent.click(screen.getByRole('button', { name: 'Members' }))
    const roster = within(screen.getByRole('complementary', { name: 'Members' }))
    expect(roster.getByRole('button', { name: /@real_account/ })).toBeVisible()
    expect(roster.queryByRole('button', { name: /deleted-01/ })).toBeNull()
    expect(roster.queryByText('Deleted member')).toBeNull()
  })
  it('returns to the same roster member after a live role change remounts their row', async () => {
    const view = fixture()
    view.channels.push({ ...channel, kind: 2, id: 'text', name: 'general' })
    vi.mocked(getServerView).mockResolvedValue(view)
    useVoiceStore.setState({ views: {}, selected: {} })
    render(<ChannelWorkspace server="server" />)
    fireEvent.click(await screen.findByRole('button', { name: 'Open text channel general' }))
    fireEvent.click(screen.getByRole('button', { name: 'Members' }))
    const roster = within(screen.getByRole('complementary', { name: 'Members' }))
    const row = roster.getByRole('button', { name: /@real_account/ })
    fireEvent.click(row)
    const quick = screen.getByRole('menu', { name: 'Same nickname actions' })
    expect(within(quick).getByRole('menuitem', { name: 'Message Same nickname' })).toHaveFocus()
    fireEvent.keyDown(quick, { key: 'Escape' })
    expect(row).toHaveFocus()
    fireEvent.click(row)
    fireEvent.click(screen.getByRole('menuitem', { name: 'View profile' }))
    const actions = screen.getByRole('dialog', { name: member.displayName })
    vi.mocked(getServerView).mockResolvedValue({
      ...view,
      participants: [],
      members: view.members.map((item) =>
        item.id === member.id
          ? {
              ...item,
              roleName: 'Moderator',
              otherRoles: ['Audio crew'],
              rolePosition: 1,
              presence: 'offline',
            }
          : item,
      ),
    })
    await act(async () => refreshVoice('server'))
    expect(row).not.toBeInTheDocument()
    expect(within(actions).getByText('Moderator, Audio crew · offline')).toBeVisible()
    expect(roster.getAllByRole('button', { name: /@real_account/ })).toHaveLength(1)
    fireEvent.click(within(actions).getByRole('button', { name: 'Close member actions' }))
    expect(roster.getByRole('heading', { name: 'Moderator — 1' })).toBeInTheDocument()
    expect(roster.getByRole('button', { name: /@real_account/ })).toHaveFocus()
  })

  it('opens the chat roster on demand, returns focus, and shows only participants in a DM', async () => {
    const view = fixture()
    view.channels.push({ ...channel, kind: 2, id: 'text', name: 'general' })
    view.directMessages = [
      {
        id: 'dm',
        name: 'Crew',
        kind: 5,
        memberIds: ['own'],
        creatorId: 'own',
        lastActivity: 0,
        mentions: 0,
        unread: false,
        unreadCount: null,
      },
    ]
    vi.mocked(getServerView).mockResolvedValue(view)
    useVoiceStore.setState({ views: {}, selected: {} })
    render(<ChannelWorkspace server="server" />)
    fireEvent.click(await screen.findByRole('button', { name: 'Open text channel general' }))
    const trigger = screen.getByRole('button', { name: 'Members' })
    expect(screen.queryByRole('complementary', { name: 'Members' })).toBeNull()
    fireEvent.click(trigger)
    const roster = screen.getByRole('complementary', { name: 'Members' })
    expect(within(roster).getByRole('button', { name: /@real_account/ })).toBeInTheDocument()
    fireEvent.keyDown(roster, { key: 'Escape' })
    expect(trigger).toHaveFocus()
    expect(trigger).toHaveAttribute('aria-expanded', 'false')
    fireEvent.click(screen.getByRole('button', { name: 'Direct messages' }))
    fireEvent.click(screen.getByRole('button', { name: 'Open group message Crew' }))
    const dmTrigger = screen.getByRole('button', { name: 'Members' })
    fireEvent.click(dmTrigger)
    const dm = within(screen.getByRole('complementary', { name: 'Members' }))
    expect(dm.getByText('@me')).toBeInTheDocument()
    expect(dm.queryByText('@real_account')).toBeNull()
    expect(dm.getByRole('button', { name: 'Rename' })).toBeInTheDocument()
    fireEvent.click(dm.getByRole('button', { name: 'Close members' }))
    expect(dmTrigger).toHaveFocus()
  })
  it('opens Welcome on a fresh connection and keeps explicit choices only during the visit', async () => {
    const general = { ...channel, kind: 2, id: 'general-id', name: 'General', unread: true }
    const view = { ...fixture(), channels: [channel, general], activeVoice: null }
    localStorage.setItem(
      'sideband.conversation.server/own',
      JSON.stringify({ kind: 'channel', id: general.id }),
    )
    useVoiceStore.setState({ selected: {}, views: {}, active: null })
    vi.mocked(getServerView).mockResolvedValue(view)
    render(<ChannelWorkspace server="server" />)
    expect(await screen.findByRole('heading', { name: 'Welcome to Friends' })).toBeVisible()
    expect(screen.queryByRole('heading', { name: 'General' })).toBeNull()
    expect(loadHistory).not.toHaveBeenCalled()
    expect(chatSnapshot).not.toHaveBeenCalled()
    expect(chatAction).not.toHaveBeenCalled()
    fireEvent.click(screen.getByRole('button', { name: 'Open text channel General' }))
    await act(async () => refreshVoice('server'))
    expect(screen.getByRole('heading', { name: 'General' })).toHaveFocus()
    await act(async () => refreshVoice('other'))
    expect(useVoiceStore.getState().selected.other).toBe('')
    await act(async () => {
      forgetServerView('server')
      await refreshVoice('server')
    })
    expect(screen.getByRole('button', { name: 'Welcome' })).toHaveAttribute('aria-current', 'page')
    expect(joinVoice).not.toHaveBeenCalled()
  })
  it('focuses Welcome, keeps it silent and drops a shortcut as soon as access is revoked', async () => {
    const general = { ...channel, id: 'text', name: 'general', kind: 2, roomChat: false }
    const view = { ...fixture(), channels: [general], activeVoice: null }
    vi.mocked(getServerView).mockResolvedValue(view)
    useVoiceStore.setState({ selected: {}, views: {}, active: null })
    render(<ChannelWorkspace server="server" />)
    const welcome = await screen.findByRole('heading', { name: 'Welcome' })
    await waitFor(() => expect(welcome).toHaveFocus())
    const shortcut = () => screen.getByRole('button', { name: 'Open #general' })
    shortcut().focus()
    await act(async () => refreshVoice('server'))
    expect(shortcut()).toHaveFocus()
    act(() => {
      // A click can arrive after a permission event but before React commits it.
      const old = shortcut()
      useVoiceStore.setState({ views: { server: { ...view, channels: [] } } })
      fireEvent.click(old)
    })
    expect(screen.queryByRole('button', { name: 'Open #general' })).toBeNull()
    await act(async () => refreshVoice('server'))
    expect(screen.getByRole('heading', { name: 'Welcome' })).toBeVisible()
    expect(chatSnapshot).not.toHaveBeenCalled()
    expect(joinVoice).not.toHaveBeenCalled()
    fireEvent.click(shortcut())
    expect(screen.getByRole('heading', { name: 'general' })).toHaveFocus()
    expect(joinVoice).not.toHaveBeenCalled()
  })
  it('does not page through old DMs to restore history on connection', async () => {
    localStorage.setItem(
      'sideband.conversation.server/own',
      JSON.stringify({ kind: 'dm', id: 'old-dm' }),
    )
    vi.mocked(getServerView).mockResolvedValue({
      ...fixture(),
      moreDirectMessages: true,
      activeVoice: null,
    })
    await refreshVoice('server')
    expect(loadDmPage).not.toHaveBeenCalled()
    expect(useVoiceStore.getState().selected.server).toBe('')
  })
  it('honors a new DM selected before its membership event without mounting unverified history', async () => {
    const dm = {
      id: 'new',
      name: '',
      kind: 4,
      memberIds: ['own', 'remote'],
      creatorId: null,
      lastActivity: 0,
      mentions: 0,
      unread: false,
      unreadCount: null,
    }
    const view = { ...fixture(), activeVoice: null }
    vi.mocked(getServerView)
      .mockResolvedValueOnce(view)
      .mockResolvedValueOnce({ ...view, directMessages: [dm] })
    useVoiceStore.getState().select('server', dm.id)
    await refreshVoice('server')
    expect(useVoiceStore.getState().selected.server).toBe('')
    await refreshVoice('server')
    expect(useVoiceStore.getState().selected.server).toBe(dm.id)
  })
  it('opens Welcome on a voice-only server and preserves an active call while browsing', async () => {
    render(<ChannelWorkspace server="server" />)
    await act(async () => {})
    expect(screen.getByRole('heading', { name: 'Welcome' })).toBeVisible()
    expect(screen.getByRole('heading', { name: 'In voice' })).toBeVisible()
    fireEvent.click(screen.getByRole('button', { name: 'Show Studio' }))
    expect(screen.getByRole('heading', { name: 'Studio' })).toHaveFocus()
    expect(screen.queryByRole('button', { name: 'Join voice' })).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Welcome' }))
    expect(screen.getByRole('heading', { name: 'Welcome' })).toHaveFocus()
    expect(joinVoice).not.toHaveBeenCalled()
    expect(leaveVoice).not.toHaveBeenCalled()
    expect(useVoiceStore.getState().active).toBe(active)
  })
  it('lets someone with no accessible rooms choose another saved server or add one', async () => {
    const view = {
      ...fixture(),
      channels: [],
      activeVoice: null,
      directMessages: [
        {
          id: 'unopened',
          name: 'Project group',
          kind: 5,
          memberIds: ['own', 'remote'],
          creatorId: 'remote',
          lastActivity: 1,
          unread: true,
          mentions: 0,
          unreadCount: null,
        },
      ],
    }
    vi.mocked(getServerView).mockResolvedValue(view)
    useVoiceStore.setState({ views: {}, active: null })
    useAppStore.setState((s) => ({
      servers: [...s.servers, { ...s.servers[0]!, id: 'work', label: 'Work' }],
    }))
    render(<ChannelWorkspace server="server" />)
    expect(
      await screen.findByRole('heading', { name: 'No channels available' }),
    ).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Direct messages' })).not.toHaveAttribute(
      'aria-current',
    )
    expect(screen.queryByRole('button', { name: 'Open group message Project group' })).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Switch server' }))
    fireEvent.click(screen.getByRole('menuitem', { name: 'Work' }))
    expect(useAppStore.getState().selectedServerId).toBe('work')
    act(() => useAppStore.setState((s) => ({ servers: s.servers.slice(0, 1) })))
    fireEvent.click(screen.getByRole('button', { name: 'Connect to another server' }))
    expect(useAppStore.getState().connectOpen).toBe(true)
  })
  it('retains account controls when idle and keeps failed joins dismissible', () => {
    const { container } = render(<VoiceDock />)
    expect(screen.getByRole('region', { name: 'Voice controls' })).toBeInTheDocument()
    act(() => useVoiceStore.setState({ active: null }))
    expect(container.querySelector('[data-in-voice]')).toBeNull()
    expect(screen.getByRole('region', { name: 'Account controls' })).toBeVisible()
    act(() => useVoiceStore.setState({ error: 'Couldn’t leave voice.' }))
    expect(screen.getByRole('alert')).toHaveTextContent('Couldn’t leave voice.')
    fireEvent.click(screen.getByRole('button', { name: 'Dismiss message' }))
    expect(container.querySelector('[data-in-voice]')).toBeNull()
    expect(screen.getByRole('region', { name: 'Account controls' })).toBeVisible()
  })
  it.each([
    ['ptt', /After joining, hold Space/],
    ['vad', /After joining, your mic transmits when you speak/],
  ] as const)(
    'shows the selected %s mode before joining and follows the native transmit indicator in the call',
    async (mode, preview) => {
      const view = { ...fixture(), activeVoice: null }
      vi.mocked(getServerView).mockResolvedValue(view)
      useVoiceStore.setState({
        active: null,
        views: { server: view },
        selected: { server: 'voice' },
      })
      useAudioStore.setState({ preferences: { ...defaults, mode, binding: 'Space' } })
      const { container } = render(
        <>
          <ChannelWorkspace server="server" />
          <VoiceDock />
        </>,
      )
      const expectQuiet = () => {
        const status = container.querySelector('.call-status')!
        expect(status).toBeEmptyDOMElement()
        expect(status).toHaveAttribute('role', 'status')
        expect(container.querySelector('.call-server')).toHaveTextContent(/./)
        expect(container.querySelector('[data-talking]')).toBeNull()
      }
      await act(async () => {})
      expect(screen.getByText(preview)).toBeInTheDocument()
      act(() => useVoiceStore.setState({ active }))
      expectQuiet()
      act(() => useVoiceStore.setState({ speaking: { server: ['own'] } }))
      expect(screen.getByText('Transmitting')).toHaveClass('sr-only')
      expect(container.querySelector('[data-talking]')).toBeVisible()
      expect(container.querySelector('.call-server')).toHaveTextContent(/./)
      act(() => useVoiceStore.setState({ speaking: { server: ['remote'] } }))
      expectQuiet()
    },
  )
  it('gives the reason transmission is blocked even if the last speaking event said otherwise', async () => {
    render(
      <>
        <ChannelWorkspace server="server" />
        <VoiceDock />
      </>,
    )
    await act(async () => {})
    act(() => {
      useAudioStore.setState({ preferences: { ...defaults, mode: 'vad' } })
      useVoiceStore.setState({ speaking: { server: ['own'] }, active: { ...active, muted: true } })
    })
    expect(screen.getByText('Muted')).toHaveAttribute('role', 'status')
    expect(screen.getByTitle('You are muted. Others cannot hear you.')).toBeInTheDocument()
    act(() => useVoiceStore.setState({ active: { ...active, muted: true, deafened: true } }))
    expect(screen.getByText('Deafened')).toHaveAttribute('role', 'status')
    const view = fixture()
    view.participants = [{ ...view.participants[0]!, userId: 'own', serverMuted: true }]
    act(() => useVoiceStore.setState({ active, views: { server: view } }))
    expect(screen.getByTitle('A moderator muted you in this channel.')).toBeInTheDocument()
    act(() =>
      useVoiceStore.setState({
        views: {
          server: {
            ...view,
            participants: [],
            channels: [{ ...channel, canSpeak: false }],
          },
        },
      }),
    )
    expect(screen.getByText('Listen only')).toHaveAttribute('role', 'status')
    act(() =>
      useAppStore.setState((s) => ({
        servers: s.servers.map((item) => ({
          ...item,
          status: { kind: 'reconnecting', attempt: 1, delayMs: 2000 },
        })),
      })),
    )
    expect(screen.getByTitle('Your microphone is off while voice reconnects.')).toBeInTheDocument()
    expect(screen.queryByText('Transmitting')).toBeNull()
  })
  it('scopes the mic status to the selected channel and never assumes PTT before settings load', async () => {
    const other = { ...channel, id: 'other', name: 'Other' }
    const view = { ...fixture(), activeVoice: null }
    view.channels.push(other)
    vi.mocked(getServerView).mockResolvedValue(view)
    useVoiceStore.setState({
      views: { server: view },
      active: null,
      selected: { server: 'other' },
      speaking: { server: ['own'] },
    })
    useAudioStore.setState({ loaded: false })
    render(<ChannelWorkspace server="server" />)
    expect(screen.getByText(/Check your talking mode in Audio settings./)).toBeInTheDocument()
    act(() => useAudioStore.setState({ loaded: true, preferences: { ...defaults, mode: 'vad' } }))
    expect(
      await screen.findByText(/After joining, your mic transmits when you speak/),
    ).toBeInTheDocument()
  })
  it('keeps Leave voice in the call dock and disconnects the server whose menu was opened', async () => {
    const view = { ...fixture(), activeVoice: { ...active, serverId: 'other' } }
    useVoiceStore.setState({ views: { server: view }, active: view.activeVoice })
    vi.mocked(getServerView).mockResolvedValue(view)
    render(
      <>
        <ChannelWorkspace server="server" />
        <VoiceDock />
      </>,
    )
    const dock = within(screen.getByRole('region', { name: 'Voice controls' }))
    expect(dock.queryByRole('button', { name: /Disconnect/ })).toBeNull()
    fireEvent.click(dock.getByRole('button', { name: 'Leave voice' }))
    await waitFor(() => expect(useVoiceStore.getState().busy).toBe(false))
    expect(leaveVoice).toHaveBeenCalledOnce()
    expect(disconnect).not.toHaveBeenCalled()
    const trigger = screen.getByRole('button', { name: 'Server menu for Friends' })
    fireEvent.keyDown(trigger, { key: 'ArrowUp' })
    expect(screen.queryByRole('menuitem', { name: 'Server settings' })).toBeNull()
    expect(screen.queryByRole('menuitem', { name: 'Create channel' })).toBeNull()
    const end = screen.getByRole('menuitem', { name: 'Disconnect from server' })
    expect(end).toHaveFocus()
    fireEvent.click(end)
    await waitFor(() => expect(disconnect).toHaveBeenCalledWith('server'))
    expect(screen.queryByRole('menu')).toBeNull()
  })
  it('shows permitted administration in the menu and skips unavailable actions during reconnection', async () => {
    const view = { ...fixture(), canManageChannels: true, canViewAuditLog: true, activeVoice: null }
    useVoiceStore.setState({ views: { server: view }, active: null })
    vi.mocked(getServerView).mockResolvedValue(view)
    render(<ChannelWorkspace server="server" />)
    await act(async () => {})
    const trigger = screen.getByRole('button', { name: 'Server menu for Friends' })
    expect(screen.queryByText('Manage channels')).toBeNull()
    fireEvent.click(trigger)
    expect(screen.getByRole('menuitem', { name: 'Server administration' })).toBeEnabled()
    expect(screen.queryByRole('menuitem', { name: 'Roles and permissions' })).toBeNull()
    expect(screen.queryByRole('menuitem', { name: 'Invite a friend' })).toBeNull()
    act(() =>
      useAppStore.setState((s) => ({
        servers: s.servers.map((item) => ({
          ...item,
          status: { kind: 'reconnecting', attempt: 1, delayMs: 2000 },
        })),
      })),
    )
    expect(screen.getByRole('menuitem', { name: 'Server administration' })).toBeDisabled()
    expect(screen.getByRole('menuitem', { name: 'Create channel' })).toBeDisabled()
    expect(screen.queryByRole('menuitem', { name: /audio|personal settings/i })).toBeNull()
    const details = screen.getByRole('menuitem', { name: 'Server details' })
    fireEvent.keyDown(details, { key: 'End' })
    const end = screen.getByRole('menuitem', { name: 'Disconnect from server' })
    expect(end).toHaveFocus()
    fireEvent.keyDown(end, { key: 'ArrowUp' })
    expect(details).toHaveFocus()
    fireEvent.keyDown(details, { key: 'Escape' })
    expect(trigger).toHaveFocus()
    expect(screen.queryByRole('menu')).toBeNull()
  })
  it('shows the member’s name for the server and renames it from the menu', async () => {
    useAppStore.setState((s) => ({
      servers: s.servers.map((item) => ({ ...item, localName: 'Tuesday crew' })),
    }))
    render(<ChannelWorkspace server="server" />)
    await act(async () => {})
    fireEvent.click(screen.getByRole('button', { name: 'Server menu for Tuesday crew' }))
    fireEvent.click(screen.getByRole('menuitem', { name: 'Rename…' }))
    const field = screen.getByRole('textbox', { name: 'Name' })
    expect(field).toHaveValue('Tuesday crew')
    expect(field).toHaveAttribute('placeholder', 'Friends')
  })
  it('renders immutable usernames and collapses category descendants', async () => {
    render(<ChannelWorkspace server="server" />)
    expect(screen.getAllByText('@real_account').length).toBeGreaterThan(0)
    expect(screen.getByRole('button', { name: 'Show Studio' })).toBeEnabled()
    fireEvent.click(screen.getByRole('button', { name: /Social/ }))
    expect(screen.queryByRole('button', { name: 'Show Studio' })).not.toBeInTheDocument()
    await waitFor(() => expect(getServerView).toHaveBeenCalled())
  })
  it('keeps server order when mixed channels move into and out of a collapsed category', async () => {
    const view = fixture()
    const category = { ...channel, id: 'category', name: 'Social', kind: 1, parentId: null }
    const text = (name: string, parentId: string | null = null) => ({
      ...channel,
      id: name,
      name,
      kind: 2,
      parentId,
    })
    const lounge = { ...channel, id: 'lounge', name: 'Lounge', parentId: null }
    const news = text('news')
    const games = text('games')
    const plans = text('plans', category.id)
    view.channels = [news, lounge, games, category, plans, channel, text('photos', category.id)]
    vi.mocked(getServerView).mockResolvedValue(view)
    useVoiceStore.setState({ views: { server: view } })
    render(<ChannelWorkspace server="server" />)
    const tree = within(screen.getByRole('complementary', { name: 'Channel tree' }))
    const order = () =>
      tree
        .getAllByRole('button', { name: /^(Open .* chat|Open text channel .*|Show Studio)$/ })
        .map((button) => button.getAttribute('aria-label'))
    const top = ['Open text channel news', 'Open Lounge chat', 'Open text channel games']
    const social = ['Open text channel plans', 'Show Studio', 'Open text channel photos']
    expect(tree.queryByText(/^(Text channels|Voice rooms)$/)).toBeNull()
    expect(order()).toEqual([...top, ...social])
    const toggle = tree.getByRole('button', { name: /Social/ })
    fireEvent.click(toggle)
    expect(order()).toEqual(top)
    expect(tree.queryByText('@real_account')).toBeNull()

    // Swap the voice rooms and revoke access to photos while Social is collapsed.
    vi.mocked(getServerView).mockResolvedValue({
      ...view,
      channels: [
        news,
        { ...channel, parentId: null },
        games,
        category,
        plans,
        { ...lounge, parentId: category.id },
      ],
    })
    await act(() => refreshVoice('server'))
    const moved = ['Open text channel news', 'Show Studio', 'Open text channel games']
    expect(order()).toEqual(moved)
    expect(tree.getByText('@real_account')).toBeVisible()
    fireEvent.click(toggle)
    expect(order()).toEqual([...moved, 'Open text channel plans', 'Open Lounge chat'])
    expect(joinVoice).not.toHaveBeenCalled()
  })
  it('restores the panel and draft for this visit and keeps the draft on a fresh join', async () => {
    const view = fixture()
    view.channels.push({ ...channel, id: 'general', name: 'general', kind: 2 })
    vi.mocked(getServerView).mockResolvedValue(view)
    useVoiceStore.setState({ views: { server: view }, selected: { server: 'voice' } })
    render(<ChannelWorkspace server="server" />)
    await act(async () => {})
    const click = (name: string) => fireEvent.click(screen.getByRole('button', { name }))
    const panel = () => screen.queryByRole('complementary', { name: 'Room chat' })
    const input = () => screen.getByRole('textbox', { name: 'Message' })
    const people = () => screen.queryByRole('list', { name: 'People in voice' })
    expect(panel()).toBeNull()
    expect(people()).toBeNull()
    expect(within(screen.getByRole('main')).getByRole('textbox', { name: 'Message' })).toBeVisible()
    click('People in voice')
    expect(people()).toBeVisible()
    expect(panel()).toBeNull()
    click('Room chat')
    expect(people()).toBeVisible()
    expect(panel()).toBeVisible()
    // Closing the people leaves the chat, and they open alone again.
    click('People in voice')
    expect(people()).toBeNull()
    click('People in voice')
    expect(panel()).toBeNull()
    click('Room chat')
    const first = await screen.findByRole('textbox', { name: 'Message' })
    fireEvent.change(first, { target: { value: 'My private draft' } })
    click('Members')
    expect(panel()).toBeNull()
    click('Resume draft')
    click('Open text channel general')
    expect(panel()).toBeNull()
    click('Show Studio')
    expect(panel()).toBeVisible()
    expect(input()).toHaveValue('My private draft')
    click('Close room chat')
    click('Open text channel general')
    click('Show Studio')
    expect(panel()).toBeNull()
    fireEvent.doubleClick(screen.getByRole('button', { name: 'Show Studio' }))
    expect(joinVoice).not.toHaveBeenCalled()
    click('Resume draft')
    act(() => useVoiceStore.setState({ active: null }))
    expect(input()).toHaveValue('My private draft')
    const reading = input()
    act(() => useVoiceStore.setState({ active }))
    expect(people()).toBeNull()
    expect(panel()).toBeNull()
    // Joining the room you read leaves its chat, and what you type, in place.
    expect(input()).toBe(reading)
    expect(screen.getByRole('heading', { name: 'Studio' })).toHaveFocus()
    expect(input()).toHaveValue('My private draft')
    fireEvent.change(input(), { target: { value: '' } })
  })

  it('opens room chat from the icon on a voice channel without joining or leaving', async () => {
    const view = fixture()
    view.channels.push(
      { ...channel, id: 'general', name: 'general', kind: 2, roomChat: false },
      { ...channel, id: 'lounge', name: 'Lounge' },
      { ...channel, id: 'quiet', name: 'Quiet', roomChat: false },
    )
    vi.mocked(getServerView).mockResolvedValue(view)
    useVoiceStore.setState({ views: { server: view }, selected: { server: 'voice' } })
    render(<ChannelWorkspace server="server" />)
    await act(async () => {})
    const click = (name: string) => fireEvent.click(screen.getByRole('button', { name }))
    const panel = () => screen.queryByRole('complementary', { name: 'Room chat' })
    expect(screen.queryByRole('button', { name: 'Read general chat' })).toBeNull()
    expect(screen.queryByRole('button', { name: 'Read Quiet chat' })).toBeNull()
    const people = () => screen.queryByRole('list', { name: 'People in voice' })
    click('People in voice')
    click('Read Studio chat')
    expect(people()).toBeNull()
    expect(screen.getByRole('textbox', { name: 'Message' })).toBeVisible()
    click('People in voice')
    click('Read Lounge chat')
    fireEvent.doubleClick(screen.getByRole('button', { name: 'Read Lounge chat' }))
    expect(screen.getByRole('heading', { name: 'Lounge' })).toHaveFocus()
    expect(screen.getByRole('textbox', { name: 'Message' })).toBeVisible()
    // The joined room returns as it was left, until its icon is used.
    click('Show Studio')
    expect(people()).toBeVisible()
    expect(panel()).toBeNull()
    click('Open text channel general')
    click('Read Studio chat')
    expect(people()).toBeNull()
    expect(screen.getByRole('textbox', { name: 'Message' })).toBeVisible()
    expect(joinVoice).not.toHaveBeenCalled()
    expect(leaveVoice).not.toHaveBeenCalled()
  })

  it('keeps the compact drawer chat-only even on a double-click', async () => {
    vi.stubGlobal('matchMedia', () => ({
      matches: true,
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
    }))
    const view = { ...fixture(), activeVoice: null }
    vi.mocked(getServerView).mockResolvedValue(view)
    useVoiceStore.setState({ views: { server: view }, active: null })
    render(<ChannelWorkspace server="server" />)
    await act(async () => {})
    fireEvent.click(screen.getByRole('button', { name: 'Channels' }))
    const row = screen.getByRole('button', { name: 'Open Studio chat' })
    fireEvent.click(row)
    fireEvent.doubleClick(row)
    expect(screen.getByRole('button', { name: 'Channels' })).toHaveAttribute(
      'aria-expanded',
      'false',
    )
    expect(screen.getByRole('button', { name: 'Join voice' })).toBeEnabled()
    expect(joinVoice).not.toHaveBeenCalled()
  })

  it('keeps simultaneous speakers in stable seats and offers solo invitations only when allowed', async () => {
    const view = fixture()
    const mine = { ...view.participants[0]!, userId: 'own', connectionId: 'here' }
    view.participants.push(mine)
    vi.mocked(getServerView).mockResolvedValue(view)
    useVoiceStore.setState({ views: { server: view }, selected: { server: 'voice' } })
    const { container } = render(<ChannelWorkspace server="server" />)
    await act(async () => {})
    fireEvent.click(screen.getByRole('button', { name: 'People in voice' }))
    const seats = () => Array.from(container.querySelectorAll('.person-tile'))
    const before = seats()
    expect(before).toHaveLength(2)
    act(() => useVoiceStore.setState({ speaking: { server: ['own', 'remote'] } }))
    expect(seats().every((tile) => tile.hasAttribute('data-speaking'))).toBe(true)
    act(() => useVoiceStore.setState({ speaking: { server: ['remote'] } }))
    expect(seats()[0]).toBe(before[0])
    expect(seats()[1]).toBe(before[1])
    const solo = { ...view, participants: [mine] }
    act(() => useVoiceStore.setState({ views: { server: solo } }))
    expect(screen.queryByRole('button', { name: 'Invite friends' })).toBeNull()
    act(() => useVoiceStore.setState({ views: { server: { ...solo, canCreateInvites: true } } }))
    expect(screen.getByRole('button', { name: 'Invite friends' })).toBeVisible()
  })

  it('hides ephemeral messages during capture without replay, leaving badges and normal chat available', async () => {
    const view = fixture()
    view.channels[1] = { ...channel, unread: true, mentions: 3 }
    vi.mocked(getServerView).mockResolvedValue(view)
    useVoiceStore.setState({ views: { server: view }, selected: { server: 'voice' } })
    render(<ChannelWorkspace server="server" />)
    await act(async () => {})
    fireEvent.click(screen.getByRole('button', { name: 'People in voice' }))
    vi.useFakeTimers()
    const send = (text: string, server = 'server') =>
      act(() =>
        receiveRoomMessage({ server, channel: 'voice', user: 'own', author: 'remote', text }),
      )
    send('other', 'different')
    expect(screen.queryByText('other')).toBeNull()
    send('first')
    expect(screen.getByText('first')).toBeVisible()
    act(() => useStreams.setState({ broadcasting: true }))
    expect(screen.queryByText('first')).toBeNull()
    send('private')
    act(() => useStreams.setState({ broadcasting: false }))
    expect(screen.queryByText('private')).toBeNull()
    const trigger = screen.getByRole('button', { name: 'Room chat' })
    expect(trigger).toHaveTextContent('3')
    send('later')
    act(() => vi.advanceTimersByTime(2000))
    send('latest')
    expect(screen.queryByText('later')).toBeNull()
    act(() => vi.advanceTimersByTime(2999))
    expect(screen.getByText('latest')).toBeVisible()
    act(() => vi.advanceTimersByTime(1))
    expect(screen.queryByText('latest')).toBeNull()
    send('open this')
    fireEvent.click(screen.getByText('open this'))
    expect(trigger).toHaveAttribute('aria-expanded', 'true')
    send('already open')
    expect(screen.queryByText('already open')).toBeNull()
  })

  it('keeps one persistent set of controls while opening room chat', async () => {
    useVoiceStore.setState({ selected: { server: 'voice' } })
    render(
      <>
        <ChannelWorkspace server="server" />
        <VoiceDock />
      </>,
    )
    await act(async () => {})
    const leave = screen.getByRole('button', { name: 'Leave voice' })
    expect(screen.getByRole('region', { name: 'Voice controls' })).toContainElement(leave)
    fireEvent.click(screen.getByRole('button', { name: 'People in voice' }))
    expect(screen.getByRole('button', { name: 'Leave voice' })).toBe(leave)
    fireEvent.click(screen.getByRole('button', { name: 'Room chat' }))
    expect(screen.getByRole('button', { name: 'Leave voice' })).toBe(leave)
    fireEvent.click(screen.getByRole('button', { name: 'More voice actions' }))
    expect(screen.getByRole('menuitem', { name: 'Audio settings' })).toBeVisible()
  })

  it('opens chat first, joins on desktop double click and ignores repeated requests until it completes', async () => {
    const view = { ...fixture(), activeVoice: null }
    vi.mocked(getServerView).mockResolvedValue(view)
    useVoiceStore.setState({ views: { server: view }, active: null })
    render(<ChannelWorkspace server="server" />)
    await act(async () => {})
    const row = screen.getByRole('button', { name: 'Open Studio chat' })
    expect(row).toHaveAccessibleDescription(/1\/30 in voice/)
    let finish!: () => void
    vi.mocked(joinVoice).mockReturnValueOnce(
      new Promise((resolve) => {
        finish = resolve
      }),
    )
    fireEvent.click(row)
    expect(screen.getByRole('heading', { name: 'Studio' })).toHaveFocus()
    expect(joinVoice).not.toHaveBeenCalled()
    fireEvent.doubleClick(row)
    fireEvent.doubleClick(row)
    const joining = screen.getByRole('button', { name: 'Joining…' })
    expect(joining).toHaveAttribute('aria-disabled', 'true')
    expect(screen.getByText('Joining Studio…')).toBeVisible()
    fireEvent.click(joining)
    fireEvent.click(row)
    expect(joinVoice).toHaveBeenCalledExactlyOnceWith('server', 'voice')
    vi.mocked(getServerView).mockResolvedValue(fixture())
    await act(async () => finish())
    expect(screen.getByRole('button', { name: 'Show Studio' })).toBeEnabled()
    expect(screen.queryByRole('button', { name: 'Join voice' })).toBeNull()
  })
  it('describes occupancy without a switching reminder when the active room is missing', async () => {
    const current = { ...active, channelId: 'unlisted' }
    const view = { ...fixture(), activeVoice: current }
    vi.mocked(getServerView).mockResolvedValue(view)
    useVoiceStore.setState({ views: { server: view }, active: current })
    render(<ChannelWorkspace server="server" />)
    await act(async () => {})
    expect(useVoiceStore.getState().active?.channelId).toBe('unlisted')
    const row = screen.getByRole('button', { name: 'Open Studio chat' })
    expect(row).toHaveAccessibleDescription('1/30 in voice')
    // Sighted people see who is there below the row, not a number on it.
    expect(within(row).getByText('1/30 in voice')).toHaveClass('sr-only')
    expect(screen.getByRole('complementary', { name: 'Channel tree' })).not.toHaveTextContent(
      /switching rooms|your current voice room/i,
    )
  })
  it('keeps the current call while reading another room and allows retry after a failed join', async () => {
    const view = fixture()
    view.channels.push({ ...channel, id: 'other', name: 'Backstage' })
    vi.mocked(getServerView).mockResolvedValue(view)
    useVoiceStore.setState({ views: { server: view } })
    render(
      <>
        <ChannelWorkspace server="server" />
        <VoiceDock />
      </>,
    )
    const row = screen.getByRole('button', { name: 'Open Backstage chat' })
    fireEvent.click(row)
    expect(screen.getByText(/Switching leaves Studio/)).toBeVisible()
    expect(row).toHaveAccessibleDescription('0/30 in voice')
    expect(screen.queryByText(/disconnects? you from Studio/)).toBeNull()
    expect(screen.getByRole('region', { name: 'Voice controls' })).toHaveTextContent('Studio')
    expect(leaveVoice).not.toHaveBeenCalled()
    expect(joinVoice).not.toHaveBeenCalled()
    vi.mocked(joinVoice).mockRejectedValueOnce({ message: 'Room is full.' })
    fireEvent.click(screen.getByRole('button', { name: 'Switch voice to Backstage' }))
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Couldn’t join Backstage. Room is full.',
    )
    await waitFor(() => expect(useVoiceStore.getState().joining).toBeNull())
    vi.mocked(getServerView).mockResolvedValue({
      ...view,
      activeVoice: { ...active, channelId: 'other' },
    })
    fireEvent.click(screen.getByRole('button', { name: 'Switch voice to Backstage' }))
    await waitFor(() =>
      expect(screen.getByRole('region', { name: 'Voice controls' })).toHaveTextContent('Backstage'),
    )
    expect(screen.queryByRole('alert')).toBeNull()
  })
  it.each(['Space', 'Mouse0'])(
    'keeps room activation separate from a legacy %s talk binding',
    async (binding) => {
      useAudioStore.setState({ preferences: { ...defaults, binding } })
      const view = fixture()
      view.channels.push({ ...channel, id: 'backstage', name: 'Backstage' })
      vi.mocked(getServerView).mockResolvedValue(view)
      useVoiceStore.setState({ views: { server: view } })
      render(
        <>
          <ChannelWorkspace server="server" />
          <VoiceDock />
        </>,
      )
      await act(async () => {})
      vi.mocked(voiceControl).mockClear()
      const row = screen.getByRole('button', { name: 'Open Backstage chat' })
      if (binding === 'Space') {
        fireEvent.keyDown(row, { key: ' ', code: 'Space' })
        fireEvent.keyUp(row, { key: ' ', code: 'Space' })
      } else {
        fireEvent.pointerDown(row, { button: 0 })
        fireEvent.pointerUp(row, { button: 0 })
      }
      fireEvent.click(row)
      expect(screen.getByRole('heading', { name: 'Backstage' })).toBeInTheDocument()
      expect(voiceControl).not.toHaveBeenCalled()
      expect(joinVoice).not.toHaveBeenCalled()
      expect(useVoiceStore.getState().active).toEqual(active)
    },
  )
  it('disables denied moderation but allows local playback controls', async () => {
    render(<ChannelWorkspace server="server" />)
    fireEvent.click(screen.getAllByRole('button', { name: /@real_account/ })[0]!)
    expect(screen.getByRole('button', { name: 'Server mute' })).toBeDisabled()
    expect(screen.getByRole('button', { name: 'Kick…' })).toBeDisabled()
    expect(screen.getByRole('button', { name: 'Ban…' })).toBeDisabled()
    const slider = screen.getByRole('slider', { name: 'Playback volume' })
    slider.setPointerCapture = vi.fn()
    fireEvent.pointerDown(slider)
    fireEvent.change(slider, { target: { value: '130' } })
    fireEvent.change(slider, { target: { value: '150' } })
    expect(memberAction).toHaveBeenCalledWith(
      expect.objectContaining({ action: 'previewVolume', volume: 130, playbackSession: 'call' }),
    )
    expect(memberAction).toHaveBeenCalledTimes(1)
    fireEvent.pointerUp(slider)
    fireEvent.blur(slider)
    await waitFor(() =>
      expect(memberAction).toHaveBeenLastCalledWith(
        expect.objectContaining({
          userId: 'remote',
          action: 'volume',
          volume: 150,
          playbackSession: 'call',
        }),
      ),
    )
    expect(memberAction).toHaveBeenCalledTimes(2)
  })

  const openLevel = () => {
    fireEvent.click(screen.getAllByRole('button', { name: /@real_account/ })[0]!)
    return screen.getByRole('slider', { name: 'Playback volume' })
  }

  it('coalesces keyboard input, then saves only the final level after a pause', async () => {
    vi.useFakeTimers()
    render(<ChannelWorkspace server="server" />)
    const slider = openLevel()
    for (const value of ['80', '65', '0']) {
      fireEvent.change(slider, { target: { value } })
      await act(() => vi.advanceTimersByTimeAsync(200))
    }
    expect(vi.mocked(memberAction).mock.calls.map(([c]) => c.action)).toEqual([
      'previewVolume',
      'previewVolume',
      'previewVolume',
    ])
    await act(() => vi.advanceTimersByTimeAsync(151))
    expect(memberAction).toHaveBeenLastCalledWith(
      expect.objectContaining({ action: 'volume', volume: 0 }),
    )
    expect(screen.getByRole('button', { name: 'Mute for me' })).toBeEnabled()
  })

  it('keeps the last adjustment across Escape and immediately reopening the menu', async () => {
    let release!: () => void
    vi.mocked(memberAction).mockImplementationOnce(
      () =>
        new Promise<void>((resolve) => {
          release = resolve
        }),
    )
    render(<ChannelWorkspace server="server" />)
    fireEvent.change(openLevel(), { target: { value: '65' } })
    fireEvent(screen.getByRole('dialog'), new Event('cancel'))
    expect(openLevel()).toHaveValue('65')
    expect(memberAction).toHaveBeenCalledTimes(1)
    await act(async () => release())
    expect(memberAction).toHaveBeenLastCalledWith(
      expect.objectContaining({ action: 'volume', volume: 65 }),
    )
    fireEvent.click(screen.getByRole('button', { name: 'Reset to 100%' }))
    await waitFor(() =>
      expect(memberAction).toHaveBeenLastCalledWith(
        expect.objectContaining({ action: 'volume', volume: 100 }),
      ),
    )
  })

  it('drops a queued adjustment after switching playback sessions', async () => {
    let release!: () => void
    vi.mocked(memberAction).mockImplementationOnce(
      () =>
        new Promise<void>((resolve) => {
          release = resolve
        }),
    )
    render(<ChannelWorkspace server="server" />)
    fireEvent.change(openLevel(), { target: { value: '65' } })
    act(() => useVoiceStore.setState({ active: { ...active, playbackSession: 'another' } }))
    await act(async () => release())
    expect(memberAction).toHaveBeenCalledTimes(1)
    expect(screen.getByRole('slider', { name: 'Playback volume' })).toHaveValue('100')
  })

  it.each([true, false])('reports rollback even if the menu was closed (%s)', async (closed) => {
    vi.mocked(memberAction).mockResolvedValueOnce().mockRejectedValueOnce(new Error('disk full'))
    render(<ChannelWorkspace server="server" />)
    const slider = openLevel()
    fireEvent.change(slider, { target: { value: '65' } })
    if (closed) fireEvent.click(screen.getByRole('button', { name: 'Close member actions' }))
    else fireEvent.blur(slider)
    await act(async () => {})
    if (closed) expect(useVoiceStore.getState().error).toContain('volume to 100%')
    else {
      expect(slider).toHaveValue('100')
      expect(screen.getByText(/Couldn’t save. Restored/)).toHaveAttribute('role', 'alert')
    }
  })

  it('leaves push-to-talk to the native listener but still handles in-app mute', async () => {
    render(<VoiceDock />)
    expect(screen.queryByRole('button', { name: /hold/i })).toBeNull()
    fireEvent.keyDown(window, { key: ' ', code: 'Space' })
    expect(voiceControl).not.toHaveBeenCalled()
    fireEvent.blur(window)
    expect(voiceControl).not.toHaveBeenCalled()
    fireEvent.keyDown(window, { key: 'm', ctrlKey: true, shiftKey: true })
    await waitFor(() => expect(voiceControl).toHaveBeenCalledWith('mute', true))
  })
  it('prompts on an unbound join and stays silent after dismissal', () => {
    useAudioStore.setState({ preferences: defaults })
    useShortcuts.setState({ snapshot: null })
    render(<VoiceDock />)
    const dialog = screen.getByRole('dialog', { name: 'You joined with your mic off' })
    expect(within(dialog).getByRole('button', { name: 'Set up key' })).toHaveFocus()
    fireEvent.click(within(dialog).getByRole('button', { name: 'Later' }))
    fireEvent.keyDown(window, { key: ' ', code: 'Space' })
    expect(voiceControl).not.toHaveBeenCalledWith('ptt', true)
    expect(screen.getByRole('button', { name: 'Set up key' })).toBeVisible()
    act(() => useVoiceStore.setState({ active: null }))
    act(() => useVoiceStore.setState({ active }))
    expect(screen.getByRole('dialog', { name: 'You joined with your mic off' })).toBeVisible()
  })
  it('never falls back to an in-app key while global push-to-talk is configured', () => {
    const snapshot = talkKey('F9')
    useShortcuts.setState({ snapshot })
    const { container } = render(<VoiceDock />)
    expect(container.querySelector('.call-status')).toBeEmptyDOMElement()
    expect(screen.queryByText(/F9/)).toBeNull()
    act(() => useShortcuts.setState({ snapshot: { ...snapshot, suspended: true } }))
    expect(screen.getByTitle('Your global shortcut is paused.')).toBeVisible()
    act(() => useShortcuts.setState({ snapshot: { ...snapshot, running: false } }))
    expect(screen.getByText('Key unavailable')).toBeVisible()
    fireEvent.keyDown(window, { key: ' ', code: 'Space' })
    expect(voiceControl).not.toHaveBeenCalledWith('ptt', true)
    expect(screen.queryByRole('dialog')).toBeNull()
  })
  it('stops showing speech when shortcuts pause while the key is held, then goes quiet', () => {
    const snapshot = talkKey('F9')
    useShortcuts.setState({ snapshot })
    const { container } = render(<VoiceDock />)
    act(() => useVoiceStore.setState({ speaking: { [active.serverId]: ['own'] } }))
    expect(screen.getByText('Transmitting').parentElement).toHaveAttribute('role', 'status')
    act(() => useShortcuts.setState({ snapshot: { ...snapshot, suspended: true } }))
    expect(screen.queryByText('Transmitting')).toBeNull()
    expect(screen.getByTitle('Your global shortcut is paused.')).toHaveTextContent('Mic off')
    act(() => {
      useVoiceStore.setState({ speaking: {} })
      useShortcuts.setState({ snapshot })
    })
    expect(container.querySelector('.call-status')).toBeEmptyDOMElement()
  })
  it('names a slow connection, and shows talking before it', () => {
    useShortcuts.setState({ snapshot: talkKey('F9') })
    const { container } = render(<VoiceDock />)
    const stats = (rttMs: number) =>
      act(() =>
        useVoiceStore.setState({
          stats: { [active.serverId]: { rttMs, encoderBitrate: 64000 } as never },
        }),
      )
    stats(40)
    expect(screen.queryByText('Slow connection')).toBeNull()
    stats(200)
    expect(screen.getByText('Slow connection')).toHaveAttribute('role', 'status')
    expect(container.querySelector('[data-trouble]')).toBeVisible()
    act(() => useVoiceStore.setState({ speaking: { [active.serverId]: ['own'] } }))
    expect(container.querySelector('[data-talking]')).toBeVisible()
    expect(container.querySelector('[data-trouble]')).toBeNull()
    act(() => useVoiceStore.setState({ speaking: {}, stats: {} }))
    expect(container.querySelector('.call-server')).toHaveTextContent(/./)
  })
  it('never routes an old mouse button through the webview on cancellation or mute', () => {
    useAudioStore.setState({ preferences: { ...defaults, binding: 'Mouse4' } })
    render(<VoiceDock />)
    fireEvent.pointerDown(window, { button: 4 })
    expect(voiceControl).not.toHaveBeenCalled()
    fireEvent.pointerCancel(window)
    expect(voiceControl).not.toHaveBeenCalled()
    fireEvent.pointerDown(window, { button: 4 })
    act(() => useVoiceStore.setState({ active: { ...active, muted: true } }))
    expect(voiceControl).not.toHaveBeenCalled()
  })
  it('reserves Ctrl+Shift+D for diagnostics and requires Alt for built-in deafen', async () => {
    render(<VoiceDock />)
    fireEvent.keyDown(window, { key: 'D', code: 'KeyD', ctrlKey: true, shiftKey: true })
    expect(voiceControl).not.toHaveBeenCalledWith('deafen', true)
    fireEvent.keyDown(window, {
      key: 'Î',
      code: 'KeyD',
      ctrlKey: true,
      shiftKey: true,
      altKey: true,
    })
    await waitFor(() => expect(voiceControl).toHaveBeenCalledWith('deafen', true))
  })
  it('lets a member read a visible room without permission to join', async () => {
    const view = { ...fixture(), activeVoice: null }
    view.channels[1] = { ...channel, canJoin: false }
    useVoiceStore.setState({ views: { server: view }, active: null })
    vi.mocked(getServerView).mockResolvedValue(view)
    render(<ChannelWorkspace server="server" />)
    fireEvent.doubleClick(screen.getByRole('button', { name: 'Open Studio chat' }))
    fireEvent.click(screen.getByRole('button', { name: 'Open Studio chat' }))
    expect(screen.getByRole('button', { name: 'Join voice' })).toBeDisabled()
    expect(screen.getByText(/permission to join/)).toBeVisible()
    await waitFor(() => expect(getServerView).toHaveBeenCalled())
    expect(joinVoice).not.toHaveBeenCalled()
  })
  it('tags bot accounts and only them', () => {
    const menu = vi.fn()
    render(
      <>
        <MemberRow server="server" member={{ ...member, id: 'bot', bot: true }} onMenu={menu} />
        <MemberRow server="server" member={{ ...member, id: 'person' }} onMenu={menu} />
      </>,
    )
    expect(screen.getAllByTitle('Bot account')).toHaveLength(1)
  })
  it('keeps sharing and member actions separate in Channels and Members', () => {
    const menu = vi.fn()
    const participant = fixture().participants[0]!
    const publish = (user: string, room: string) =>
      act(() =>
        useStreams.setState({
          views: {
            server: {
              canShare: false,
              share: null,
              watching: [],
              tracks: [{ track: 7, user, channel: room }],
            },
          },
        }),
      )
    const row = { server: 'server', member, participant, onMenu: menu }
    render(
      <>
        <MemberRow {...row} />
        <MemberRow {...row} inChatRoster />
      </>,
    )
    publish(member.id, 'elsewhere')
    expect(screen.queryByText('LIVE')).toBeNull()
    publish(member.id, participant.channelId)
    expect(screen.getAllByText('LIVE')).toHaveLength(2)
    expect(screen.getAllByRole('button', { name: 'Watch Same nickname’s screen' })).toHaveLength(2)
    fireEvent.click(screen.getAllByRole('button', { name: /is sharing their screen/ })[0]!)
    expect(menu).toHaveBeenCalledWith(member.id)
    act(() => useVoiceStore.setState({ views: { server: { ...fixture(), ownUserId: member.id } } }))
    expect(screen.getAllByText('LIVE')).toHaveLength(2)
    expect(screen.queryByRole('button', { name: /Watch/ })).toBeNull()
    act(() => useStreams.setState({ views: {} }))
    expect(screen.queryByText('LIVE')).toBeNull()
    expect(screen.queryByText(/is sharing their screen/)).toBeNull()
  })
  it('updates only the speaking member row, not unrelated rows', () => {
    const changed = vi.fn()
    const unchanged = vi.fn()
    const menu = vi.fn()
    render(
      <>
        <Profiler id="changed" onRender={changed}>
          <MemberRow server="server" member={member} onMenu={menu} />
        </Profiler>
        <Profiler id="unchanged" onRender={unchanged}>
          <MemberRow server="server" member={{ ...member, id: 'other' }} onMenu={menu} />
        </Profiler>
      </>,
    )
    changed.mockClear()
    unchanged.mockClear()
    act(() => useVoiceStore.setState({ speaking: { server: ['remote'] } }))
    expect(changed).toHaveBeenCalledTimes(1)
    expect(unchanged).not.toHaveBeenCalled()
    expect(screen.getByLabelText('Speaking')).toBeInTheDocument()
  })
  it('renders 50 channels with 30 members each and updates speaking without rebuilding the tree', async () => {
    const view = fixture()
    view.channels = Array.from({ length: 50 }, (_, i) => ({
      ...channel,
      id: `channel-${i}`,
      parentId: null,
      name: `Room ${i}`,
    }))
    view.members = Array.from({ length: 1500 }, (_, i) => ({
      ...member,
      id: `user-${i}`,
      username: `user_${i}`,
    }))
    view.participants = view.members.map((m, i) => ({
      userId: m.id,
      connectionId: `conn-${i}`,
      channelId: `channel-${Math.floor(i / 30)}`,
      muted: false,
      deafened: false,
      serverMuted: false,
    }))
    view.activeVoice = null
    useVoiceStore.setState({ views: { server: view }, active: null })
    vi.mocked(getServerView).mockResolvedValue(view)
    const profile = vi.fn()
    const rendered = render(
      <Profiler id="large-channel-tree" onRender={profile}>
        <ChannelWorkspace server="server" />
      </Profiler>,
    )
    await waitFor(() => expect(getServerView).toHaveBeenCalled())
    expect(rendered.container.querySelectorAll('.room-channel-row .live-channel')).toHaveLength(50)
    profile.mockClear()
    act(() => useVoiceStore.setState({ speaking: { server: ['user-0'] } }))
    expect(rendered.container.querySelectorAll('.live-avatar.speaking')).toHaveLength(1)
    expect(profile).toHaveBeenCalledTimes(1)
  }, 20000)
})
describe('dragging members between voice rooms (#113)', () => {
  // Studio holds Same nickname and you; Backstage and Locked are empty.
  const dragView = (overrides: { canMove?: boolean; lockedJoin?: boolean } = {}) => {
    const view = fixture()
    if (useVoiceStore.getState().active === null) view.activeVoice = null
    view.channels.push(
      { ...channel, id: 'backstage', name: 'Backstage' },
      { ...channel, id: 'locked', name: 'Locked', canJoin: overrides.lockedJoin ?? false },
      { ...channel, id: 'general', name: 'general', kind: 2 },
    )
    view.members = view.members.map((m) =>
      m.id === 'remote' ? { ...m, canMove: overrides.canMove ?? true } : m,
    )
    view.participants.push({
      userId: 'own',
      connectionId: 'mine',
      channelId: 'voice',
      muted: false,
      deafened: false,
      serverMuted: false,
    })
    useVoiceStore.setState({ views: { server: view } })
    vi.mocked(getServerView).mockResolvedValue(view)
    return view
  }
  const tree = () => within(document.getElementById('channel-tree')!)
  const row = (name: RegExp) => tree().getByRole('button', { name }).closest('.live-member')!
  const room = (name: string) =>
    tree()
      .getByRole('button', { name: name === 'Studio' ? 'Show Studio' : `Open ${name} chat` })
      .closest('.room-channel-row')!.parentElement!
  const transfer = () => ({
    setData: vi.fn(),
    setDragImage: vi.fn(),
    getData: vi.fn(() => ''),
    effectAllowed: 'uninitialized',
    dropEffect: 'none',
    types: ['application/x-sideband-member'],
  })

  it('makes rows draggable only for members you may move, and your own seat', async () => {
    dragView({ canMove: false })
    render(<ChannelWorkspace server="server" />)
    await act(async () => {})
    expect(row(/@real_account/)).toHaveAttribute('draggable', 'false')
    expect(row(/@me/)).toHaveAttribute('draggable', 'true')
    cleanup()
    // Your seat on another device cannot be dragged from here.
    useVoiceStore.setState({ active: null })
    dragView({ canMove: true })
    render(<ChannelWorkspace server="server" />)
    await act(async () => {})
    expect(row(/@real_account/)).toHaveAttribute('draggable', 'true')
    expect(row(/@me/)).toHaveAttribute('draggable', 'false')
  })

  it('highlights rooms that take the drop, refuses the current room, and moves on drop', async () => {
    dragView()
    render(<ChannelWorkspace server="server" />)
    await act(async () => {})
    const data = transfer()
    fireEvent.dragStart(row(/@real_account/), { dataTransfer: data })
    expect(data.setData).toHaveBeenCalledWith(
      'application/x-sideband-member',
      JSON.stringify({ server: 'server', user: 'remote' }),
    )
    expect(row(/@real_account/)).toHaveClass('dragging')
    // A move bypasses Connect, so Locked takes Same nickname too.
    expect(room('Backstage')).toHaveClass('drop-room')
    expect(room('Backstage')).not.toHaveClass('drop-blocked')
    expect(room('Locked')).not.toHaveClass('drop-blocked')
    expect(room('Studio')).toHaveClass('drop-blocked')
    expect(
      tree().getByRole('button', { name: 'Open text channel general' }).closest('.drop-room'),
    ).toBeNull()

    const over = transfer()
    fireEvent.dragOver(room('Backstage'), { dataTransfer: over })
    expect(over.dropEffect).toBe('move')
    expect(room('Backstage')).toHaveClass('drop-over')
    const refused = transfer()
    fireEvent.dragOver(room('Studio'), { dataTransfer: refused })
    expect(refused.dropEffect).toBe('none')
    expect(room('Backstage')).not.toHaveClass('drop-over')

    fireEvent.dragOver(room('Backstage'), { dataTransfer: transfer() })
    fireEvent.drop(room('Backstage'), { dataTransfer: transfer() })
    await waitFor(() =>
      expect(memberAction).toHaveBeenCalledWith(
        expect.objectContaining({ userId: 'remote', action: 'move', channelId: 'backstage' }),
      ),
    )
    expect(room('Backstage')).not.toHaveClass('drop-room')
    expect(joinVoice).not.toHaveBeenCalled()
  })

  it('joins a room when you drag your own row, and refuses rooms you cannot join', async () => {
    dragView()
    render(<ChannelWorkspace server="server" />)
    await act(async () => {})
    fireEvent.dragStart(row(/@me/), { dataTransfer: transfer() })
    expect(room('Locked')).toHaveClass('drop-blocked')
    const refused = transfer()
    fireEvent.dragOver(room('Locked'), { dataTransfer: refused })
    expect(refused.dropEffect).toBe('none')
    expect(room('Locked')).toHaveTextContent('You can’t join this room')
    fireEvent.dragOver(room('Backstage'), { dataTransfer: transfer() })
    expect(tree().queryByText('You can’t join this room')).toBeNull()
    fireEvent.drop(room('Backstage'), { dataTransfer: transfer() })
    await waitFor(() => expect(joinVoice).toHaveBeenCalledWith('server', 'backstage'))
    expect(joinVoice).toHaveBeenCalledTimes(1)
    expect(memberAction).not.toHaveBeenCalled()
  })

  it('ends the drag states when the drag is cancelled', async () => {
    dragView()
    render(<ChannelWorkspace server="server" />)
    await act(async () => {})
    fireEvent.dragStart(row(/@real_account/), { dataTransfer: transfer() })
    expect(room('Backstage')).toHaveClass('drop-room')
    fireEvent.dragEnd(row(/@real_account/), { dataTransfer: transfer() })
    expect(room('Backstage')).not.toHaveClass('drop-room')
    expect(row(/@real_account/)).not.toHaveClass('dragging')
  })

  it('ends the drag states when the dragged member leaves the room mid-drag', async () => {
    const view = dragView()
    render(<ChannelWorkspace server="server" />)
    await act(async () => {})
    fireEvent.dragStart(row(/@real_account/), { dataTransfer: transfer() })
    expect(room('Backstage')).toHaveClass('drop-room')
    // Someone else moves them; their row unmounts and its dragend is lost.
    const moved = {
      ...view,
      participants: view.participants.map((seat) =>
        seat.userId === 'remote' ? { ...seat, channelId: 'backstage' } : seat,
      ),
    }
    act(() => useVoiceStore.setState({ views: { server: moved } }))
    expect(room('Backstage')).not.toHaveClass('drop-room')
    expect(document.getElementById('channel-tree')).not.toHaveAttribute('data-dragging')
    fireEvent.drop(room('Studio'), { dataTransfer: transfer() })
    expect(memberAction).not.toHaveBeenCalled()
  })

  it('shows the server’s reason when it refuses a move', async () => {
    dragView()
    vi.mocked(memberAction).mockRejectedValue({
      code: 'server_2',
      message: 'cannot move a higher role',
    })
    render(
      <>
        <ChannelWorkspace server="server" />
        <VoiceDock />
      </>,
    )
    await act(async () => {})
    fireEvent.dragStart(row(/@real_account/), { dataTransfer: transfer() })
    fireEvent.dragOver(room('Backstage'), { dataTransfer: transfer() })
    fireEvent.drop(room('Backstage'), { dataTransfer: transfer() })
    // The dock shows it; the preview bridge adds an unrelated alert here.
    expect(
      await screen.findByText(
        'Couldn’t move Same nickname to Backstage. Same nickname has a higher role than yours. You can move members whose highest role is at your level or below.',
      ),
    ).toHaveAttribute('role', 'alert')
  })

  it('keeps moderation in the menu and moving in Channels', async () => {
    const view = dragView()
    Object.assign(view.members[1]!, { canKick: true, canBan: true, canMute: true })
    render(<ChannelWorkspace server="server" />)
    await act(async () => {})
    fireEvent.click(tree().getByRole('button', { name: /@real_account/ }))
    expect(screen.queryByRole('combobox', { name: /Move to/ })).toBeNull()
    expect(screen.queryByRole('button', { name: 'Move member' })).toBeNull()
    for (const name of ['Kick…', 'Ban…', 'Server mute'])
      expect(screen.getByRole('button', { name })).toBeEnabled()
  })
})

describe('channel and category dragging in the sidebar', () => {
  const start = () => {
    const view = { ...fixture(), canManageChannels: true }
    view.channels.push({
      ...channel,
      kind: 2,
      name: 'maps',
      id: 'maps',
      parentId: null,
      position: 4,
    })
    useVoiceStore.setState({ views: { server: view } })
    vi.mocked(getServerView).mockResolvedValue(view)
    render(<ChannelWorkspace server="server" />)
    const maps = screen.getByRole('button', { name: 'Open text channel maps' })
    const social = screen.getByRole('button', { name: 'Social' })
    const transfer = { dataTransfer: { setData: vi.fn() } }
    const begin = () => {
      fireEvent.dragStart(maps, transfer)
      fireEvent.dragOver(social, transfer)
    }
    return { view, begin, maps, social, transfer }
  }
  it('cancels an active drag on escape, changed positions or lost permission', () => {
    const { view, begin, maps, social, transfer } = start()
    begin()
    expect(social.closest('[data-channel-drop]')).toHaveAttribute('data-channel-drop', 'into')
    fireEvent.keyDown(window, { key: 'Escape' })
    fireEvent.drop(social, transfer)
    expect(social.closest('[data-channel-drop]')).toBeNull()
    begin()
    act(() =>
      useVoiceStore.setState({
        views: {
          server: {
            ...view,
            channels: view.channels.map((c) => ({ ...c, position: c.position + 1 })),
          },
        },
      }),
    )
    fireEvent.drop(social, transfer)
    expect(screen.getByRole('alert')).toHaveTextContent('Channels changed')
    begin()
    act(() => useVoiceStore.setState({ views: { server: { ...view, canManageChannels: false } } }))
    fireEvent.drop(social, transfer)
    expect(screen.getByRole('alert')).toHaveTextContent('permission')
    expect(maps.closest('.room-channel-row')).toHaveAttribute('draggable', 'false')
    expect(channelAction).not.toHaveBeenCalled()
    expect(memberAction).not.toHaveBeenCalled()
    expect(joinVoice).not.toHaveBeenCalled()
  })
  it('accepts one move into a collapsed category and leaves order and voice alone on rejection', async () => {
    const { begin, social, transfer } = start()
    vi.mocked(channelAction).mockRejectedValueOnce({ message: 'Unable to save this order.' })
    fireEvent.click(social)
    begin()
    fireEvent.drop(social, transfer)
    fireEvent.drop(social, transfer)
    expect(await screen.findByRole('alert')).toHaveTextContent('Unable to save this order.')
    expect(channelAction).toHaveBeenCalledExactlyOnceWith('server', {
      kind: 'move',
      channel: 'maps',
      parentId: 'category',
      position: 0,
    })
    expect(social).toHaveAttribute('aria-expanded', 'false')
    expect(screen.getByRole('button', { name: 'Open text channel maps' })).toBeVisible()
    expect(useVoiceStore.getState().active).toEqual(active)
    expect(chatSnapshot).not.toHaveBeenCalled()
  })
})
it('counts DMs across pages without opening a thread or carrying filters into another membership', async () => {
  const pair = {
    id: 'pair',
    kind: 4,
    name: '',
    creatorId: null,
    memberIds: ['own', 'remote'],
    lastActivity: 500,
    unread: true,
    unreadCount: 2,
    mentions: 0,
  }
  const view = { ...fixture(), directMessages: [pair], moreDirectMessages: true, olderDmUnread: 7 }
  useVoiceStore.setState({ views: { server: view } })
  vi.mocked(getServerView).mockResolvedValue(view)
  render(<ChannelWorkspace server="server" />)
  const inbox = () => screen.getByRole('button', { name: 'Direct messages' })
  expect(inbox()).toHaveAccessibleDescription('9 unread messages')
  fireEvent.click(inbox())
  expect(chatSnapshot).not.toHaveBeenCalled()
  expect(screen.getByRole('heading', { name: 'Choose a conversation' })).toBeVisible()
  fireEvent.change(screen.getByRole('searchbox'), { target: { value: 'private-query' } })
  vi.mocked(getServerView).mockResolvedValue({ ...fixture(), ownUserId: 'other' })
  await act(async () => refreshVoice('server'))
  expect(inbox()).not.toHaveAccessibleDescription()
  expect(screen.getByRole('heading', { name: 'Welcome' })).toBeVisible()
  fireEvent.click(inbox())
  expect(screen.getByRole('searchbox')).toHaveValue('')
  expect(screen.getByText('No messages yet')).toBeVisible()
  expect(loadDmPage).not.toHaveBeenCalled()
})

it('refreshes a stale unread subtotal once after a remote read without entering the inbox', async () => {
  const stale = { ...fixture(), moreDirectMessages: true }
  useVoiceStore.setState({ views: { server: stale } })
  vi.mocked(getServerView)
    .mockResolvedValueOnce(stale)
    .mockResolvedValue({ ...stale, olderDmUnread: 6 })
  vi.mocked(loadDmPage).mockResolvedValue(true)
  render(<ChannelWorkspace server="server" />)
  await waitFor(() =>
    expect(screen.getByRole('button', { name: 'Direct messages' })).toHaveAccessibleDescription(
      '6 unread messages',
    ),
  )
  expect(loadDmPage).toHaveBeenCalledExactlyOnceWith('server')
  expect(chatSnapshot).not.toHaveBeenCalled()
  expect(screen.getByRole('heading', { name: 'Welcome' })).toBeVisible()
})

it('reads unread channels out, also from a folded category', async () => {
  const view = fixture()
  view.channels[1] = { ...channel, unread: true, mentions: 1 }
  view.channels.push({ ...channel, kind: 2, id: 'text', name: 'general', unread: true })
  vi.mocked(getServerView).mockResolvedValue(view)
  useVoiceStore.setState({ views: { server: view }, active: null })
  render(<ChannelWorkspace server="server" />)
  expect(screen.getByRole('button', { name: 'Open Studio chat' })).toHaveAccessibleDescription(
    /^Unread messages, 1 mention /,
  )
  expect(
    screen.getByRole('button', { name: 'Open text channel general' }),
  ).toHaveAccessibleDescription('Unread messages')
  const category = screen.getByRole('button', { name: 'Social' })
  expect(category).not.toHaveAccessibleDescription()
  expect(category.querySelector('.unread-marker, .unread-count')).toBeNull()
  fireEvent.click(category)
  expect(screen.queryByRole('button', { name: 'Open text channel general' })).toBeNull()
  expect(category).toHaveAccessibleName('Social')
  expect(category).toHaveAccessibleDescription('Unread messages, 1 mention')
  expect(category.querySelector('.unread-count')).toHaveTextContent('1')
  fireEvent.click(screen.getByRole('button', { name: 'Collapse Channels' }))
  expect(screen.getByRole('button', { name: 'Channels' })).toHaveAccessibleDescription(
    'Unread messages',
  )
})

it('leaves muted channels without a dot and keeps their mentions', () => {
  const view = fixture()
  view.channels[1] = { ...channel, unread: true, mentions: 1 }
  view.channels.push({ ...channel, kind: 2, id: 'text', name: 'general', unread: true })
  vi.mocked(usePreferences).mockReturnValue({
    ...defaultPreferences,
    channels: { 'server/text': 'none', 'server/voice': 'none' },
  })
  useVoiceStore.setState({ views: { server: view }, active: null })
  try {
    render(<ChannelWorkspace server="server" />)
    const general = screen.getByRole('button', { name: 'Open text channel general' })
    expect(general).not.toHaveAccessibleDescription('Unread messages')
    expect(general.querySelector('.unread-marker')).toBeNull()
    expect(
      screen.getByRole('button', { name: 'Open Studio chat' }).querySelector('.unread-count'),
    ).toHaveTextContent('1')
  } finally {
    vi.mocked(usePreferences).mockReset()
  }
})
