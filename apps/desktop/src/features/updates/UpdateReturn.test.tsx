import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { useAppStore } from '../../store/app-store'
import { invokeBridge } from '../../lib/tauri'
import { buildIdentity } from '../testing/api'
import type { ServerView } from '../../lib/generated/ServerView'
import { joinRoom, leaveRoom, useVoiceStore } from '../voice/store'
import { takeReturn } from './returnToVoice'
import { UpdateReturn } from './UpdateReturn'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn(), isTauri: () => true }))
vi.mock('../testing/api', () => ({ buildIdentity: vi.fn(async () => ({ version: '1.0.0' })) }))

const member = { profileId: 'primary', userId: 'alex', name: 'Alex' }
const hint = {
  serverId: 'night',
  channelId: 'green',
  userId: member.userId,
  profileId: member.profileId,
  room: 'Green Room',
  created: Date.now(),
  version: '1.0.0',
  deafened: true,
}
const key = 'sideband.updateReturn'

beforeEach(() => {
  useAppStore.setState({
    servers: [
      {
        id: 'night',
        label: 'Night Shift',
        host: 'night.example',
        port: 443,
        httpsPort: 443,
        unread: 0,
        status: { kind: 'disconnected' },
        profileSelection: { defaultId: null, revision: '1', memberships: [member] },
      },
    ],
  })
  localStorage.setItem(key, JSON.stringify(hint))
})
afterEach(() => {
  cleanup()
  useAppStore.setState({ servers: [] })
  useVoiceStore.setState(useVoiceStore.getInitialState(), true)
  localStorage.removeItem(key)
  vi.clearAllMocks()
})

it('uses a return offer once and dismisses it without connecting or opening the mic', async () => {
  expect(await takeReturn()).toEqual(hint)
  expect(await takeReturn()).toBeNull()
  const dismiss = vi.fn()
  render(<UpdateReturn target={hint} dismiss={dismiss} />)
  expect(screen.getByText('Rejoin Green Room?')).toBeVisible()
  fireEvent.click(screen.getByRole('button', { name: 'Dismiss' }))
  expect(dismiss).toHaveBeenCalledOnce()
  expect(invokeBridge).not.toHaveBeenCalled()
  expect(buildIdentity).toHaveBeenCalledOnce()
})

it('does not show the old room to a different connected profile', () => {
  const server = useAppStore.getState().servers[0]!
  useAppStore.setState({
    servers: [{ ...server, status: { kind: 'connected' }, connectedProfileId: 'other' }],
  })
  render(<UpdateReturn target={hint} dismiss={vi.fn()} />)
  expect(screen.queryByLabelText('Return to voice')).toBeNull()
  expect(invokeBridge).not.toHaveBeenCalled()
})

it('offers only dismissal if the previous room is no longer visible', () => {
  const server = useAppStore.getState().servers[0]!
  useAppStore.setState({ servers: [{ ...server, status: { kind: 'connected' } }] })
  useVoiceStore.setState({
    views: {
      night: {
        ownUserId: member.userId,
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
      },
    },
  })
  render(<UpdateReturn target={hint} dismiss={vi.fn()} />)
  expect(screen.getByText('Green Room is unavailable.')).toBeVisible()
  expect(screen.getByRole('button')).toHaveTextContent('Dismiss')
  expect(invokeBridge).not.toHaveBeenCalled()
})

it.each([
  { version: '0.9.9' },
  { created: Date.now() - 16 * 60 * 1000 },
  { created: Date.now() + 3600000 },
  { profileId: 'deleted' },
  { userId: 'previous occupant' },
  { serverId: 'other' },
  { room: '' },
])('discards an expired, malformed or mismatched offer %o', async (changed) => {
  localStorage.setItem(key, JSON.stringify({ ...hint, ...changed }))
  expect(await takeReturn()).toBeNull()
  expect(localStorage.getItem(key)).toBeNull()
  expect(invokeBridge).not.toHaveBeenCalled()
})

describe('rejoining', () => {
  const room = (id: string, name: string) => ({ id, name, kind: 3, canJoin: true })
  const view = {
    ownUserId: member.userId,
    channels: [room('green', 'Green Room'), room('back', 'Backstage')],
    directMessages: [],
    members: [],
    participants: [],
    activeVoice: null,
  } as unknown as ServerView
  type Call = { command: string; ok: (value?: unknown) => void; fail: (error: unknown) => void }
  let calls: Call[]
  const sent = () => calls.map((call) => call.command)
  const answer = (command: string, how: (call: Call) => void) =>
    act(async () => {
      const at = calls.findIndex((call) => call.command === command)
      how(calls.splice(at, 1)[0]!)
      // Reads after an action answer by themselves, one after the other.
      for (let i = 0; i < 20; i++) await Promise.resolve()
    })
  const press = (name: string) =>
    act(async () => {
      fireEvent.click(screen.getByRole('button', { name }))
      for (let i = 0; i < 20; i++) await Promise.resolve()
    })
  const connected = () =>
    useAppStore.setState((s) => ({
      selectedServerId: 'night',
      servers: s.servers.map((server) => ({ ...server, status: { kind: 'connected' } })),
    }))
  const late = { code: 'timeout', message: 'request timed out' }
  const state = useVoiceStore.getState

  beforeEach(() => {
    calls = []
    vi.mocked(invokeBridge).mockImplementation((async (command: string) => {
      if (command === 'get_server_view') return view
      if (command === 'get_snapshot') return { servers: useAppStore.getState().servers }
      return new Promise<unknown>((ok, fail) => calls.push({ command, ok, fail }))
    }) as typeof invokeBridge)
    useVoiceStore.setState({ views: { night: view } })
  })

  it('wins over a join that is still waiting', async () => {
    connected()
    render(<UpdateReturn target={hint} dismiss={vi.fn()} />)
    await act(async () => void joinRoom({ serverId: 'night', channelId: 'back' }))
    expect(sent()).toEqual(['join_voice'])
    await press('Rejoin muted')
    // The shell refuses a rejoin beside another join, so that one ends first.
    expect(sent()).toEqual(['join_voice', 'leave_voice'])
    await answer('join_voice', (call) => call.fail({ code: 'voice_cancelled', message: '' }))
    expect(state().joining).toMatchObject({ channelId: 'green' })
    await answer('leave_voice', (call) => call.ok())
    expect(sent()).toEqual(['join_voice'])
    expect(vi.mocked(invokeBridge)).toHaveBeenLastCalledWith(
      'join_voice',
      expect.objectContaining({ channelId: 'green', rejoin: expect.anything() }),
    )
    expect(state()).toMatchObject({ failed: null, error: '' })
    await answer('join_voice', (call) => call.ok())
  })

  it('tries again on the connection that is there now', async () => {
    useAppStore.setState({ selectedServerId: 'night' })
    render(<UpdateReturn target={hint} dismiss={vi.fn()} />)
    await press('Rejoin muted')
    expect(sent()).toEqual(['connect'])
    await answer('connect', (call) => {
      connected()
      call.ok({ serverId: 'night', label: 'Night Shift', status: { kind: 'connected' } })
    })
    await answer('join_voice', (call) => call.fail(late))
    expect(state().failed).toMatchObject({ channelId: 'green' })
    expect(screen.getByRole('button', { name: 'Try again' })).toBeEnabled()
    // From another page: the voice bar is on all of them.
    act(() => useAppStore.setState({ selectedServerId: null }))
    await act(async () => {
      state().failed!.retry()
      for (let i = 0; i < 20; i++) await Promise.resolve()
    })
    expect(sent()).toEqual(['join_voice'])
    expect(screen.getByText('Joining Green Room…')).toBeVisible()
    await answer('join_voice', (call) => call.ok())
  })

  it('offers Dismiss again as soon as the rejoin is cancelled', async () => {
    useAppStore.setState({ selectedServerId: 'night' })
    const dismiss = vi.fn()
    render(<UpdateReturn target={hint} dismiss={dismiss} />)
    await press('Rejoin muted')
    expect(screen.queryByRole('button', { name: 'Dismiss' })).toBeNull()
    await act(async () => void leaveRoom())
    expect(screen.getByText('Rejoin Green Room?')).toBeVisible()
    fireEvent.click(screen.getByRole('button', { name: 'Dismiss' }))
    expect(dismiss).toHaveBeenCalledOnce()
    // The sign-in that was under way ends without joining.
    await answer('leave_voice', (call) => call.ok())
    await answer('connect', (call) => {
      connected()
      call.ok({ serverId: 'night', label: 'Night Shift', status: { kind: 'connected' } })
    })
    expect(sent()).toEqual([])
    expect(state()).toMatchObject({ failed: null, error: '', joining: null })
  })
})
