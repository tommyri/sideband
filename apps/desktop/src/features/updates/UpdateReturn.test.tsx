import '@testing-library/jest-dom/vitest'
import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { useAppStore } from '../../store/app-store'
import { invokeBridge } from '../../lib/tauri'
import { buildIdentity } from '../testing/api'
import { useVoiceStore } from '../voice/store'
import { takeReturn } from './returnToVoice'
import { UpdateReturn } from './UpdateReturn'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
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
  useVoiceStore.setState({ views: {} })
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
