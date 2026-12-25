import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { ConnectionStatus } from '../../lib/generated/ConnectionStatus'
import type { ServerSettingsView } from '../../lib/generated/ServerSettingsView'
import type { ServerSummary } from '../../lib/generated/ServerSummary'
import type { ServerView } from '../../lib/generated/ServerView'
import { dismissToast, useToasts } from '../../components/toast-store'
import { invokeBridge } from '../../lib/tauri'
import { useAppStore } from '../../store/app-store'
import { reconnect } from '../onboarding/reconnect'
import { useVoiceStore } from '../voice/store'
import { AdminHost } from './AdminHost'
import { closeAdmin, openAdmin } from './useAdmin'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn(), isTauri: () => true }))
vi.mock('../onboarding/reconnect', () => ({ reconnect: vi.fn() }))

const view = {
  ownUserId: 'own',
  canManageServer: true,
  canManageWebhooks: true,
  canViewAuditLog: true,
  channels: [],
  directMessages: [],
  members: [],
  participants: [],
  activeVoice: null,
} as unknown as ServerView
const summary: ServerSummary = {
  id: 'a',
  label: 'Night Shift',
  host: 'localhost',
  port: 443,
  httpsPort: 443,
  unread: 0,
  connectedProfileId: 'alex',
  status: { kind: 'connected' },
}
const settings = {
  fields: {
    name: 'Night Shift',
    description: '',
    iconId: null,
    publicIcon: false,
    profileSync: false,
    registrationMode: 'invite',
    serverPasswordRequired: false,
    revision: '1',
  },
  version: '0.1.0',
  fingerprint: 'AB',
  icon: null,
  iconWarning: null,
} as ServerSettingsView
let current: ServerSettingsView

beforeEach(() => {
  current = structuredClone(settings)
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true
  }
  HTMLDialogElement.prototype.close = function () {
    this.open = false
  }
  vi.mocked(reconnect).mockReset()
  vi.mocked(invokeBridge)
    .mockReset()
    .mockImplementation(async (command) =>
      command === 'get_server_settings'
        ? structuredClone(current)
        : command === 'webhook_page' || command === 'audit_page'
          ? []
          : undefined,
    )
})
afterEach(() => {
  cleanup()
  closeAdmin()
  dismissToast()
  vi.useRealTimers()
})

const connection = (status: ConnectionStatus, change: Partial<ServerSummary> = {}) =>
  act(() => useAppStore.setState({ servers: [{ ...summary, ...change, status }] }))
const lose = () => connection({ kind: 'reconnecting', attempt: 1, delayMs: 2000 })
const show = (next: Partial<ServerView>) =>
  act(() => useVoiceStore.setState({ views: { a: { ...view, ...next } } }))
const section = (name: string) =>
  within(screen.getByRole('navigation', { name: 'Administration sections' })).getByRole('button', {
    name,
  })
const field = () => screen.getByLabelText('Server name')
const save = () => screen.getByRole('button', { name: 'Save settings' })
const saves = () =>
  vi.mocked(invokeBridge).mock.calls.filter(([name]) => name === 'save_server_settings')
const toast = () => useToasts.getState().toast?.message

async function mount() {
  useAppStore.setState({ servers: [summary], selectedServerId: 'a' })
  useVoiceStore.setState({ views: { a: view } })
  render(<AdminHost />)
  act(() => openAdmin({ server: 'a', selected: 'a', view, initial: 'server' }))
  await screen.findByLabelText('Server name')
}
const edit = () => fireEvent.change(field(), { target: { value: 'Late Shift' } })

it('keeps edits through a lost connection and leaves saving to the person', async () => {
  await mount()
  edit()
  lose()
  expect(screen.getByText('Connection lost · Your changes stay here.')).toBeInTheDocument()
  expect(field()).toHaveValue('Late Shift')
  expect(save()).toBeDisabled()
  // Only what is already open can be shown without the server.
  expect(section('Webhooks')).toBeDisabled()
  expect(section('Server settings')).toBeEnabled()
  connection({ kind: 'connected' })
  await screen.findByText('Connected again. You can save your changes.')
  expect(field()).toHaveValue('Late Shift')
  expect(save()).toBeEnabled()
  expect(saves()).toHaveLength(0)
})

it('hides the message after five seconds', async () => {
  await mount()
  edit()
  lose()
  vi.useFakeTimers()
  connection({ kind: 'connected' })
  await act(async () => {})
  expect(screen.getByText(/^Connected again/)).toBeInTheDocument()
  act(() => vi.advanceTimersByTime(5000))
  expect(screen.queryByText(/^Connected again/)).toBeNull()
  expect(field()).toHaveValue('Late Shift')
})

it('shows what changed on the server instead of the green message', async () => {
  await mount()
  edit()
  lose()
  current.fields = { ...current.fields, name: 'Friday Crew', revision: '2' }
  connection({ kind: 'connected' })
  await screen.findByRole('button', { name: 'Review changes' })
  expect(screen.queryByText(/^Connected again/)).toBeNull()
  expect(field()).toHaveValue('Late Shift')
  expect(save()).toBeDisabled()
})

it('names the server when there is nothing to save, and says nothing on return', async () => {
  await mount()
  lose()
  expect(screen.getByText('Connection lost · Reconnecting to Night Shift.')).toBeInTheDocument()
  connection({ kind: 'connected' })
  await waitFor(() => expect(field()).not.toHaveAttribute('readonly'))
  expect(screen.queryByText(/^Connected again/)).toBeNull()
})

it('waits for the view of the new connection', async () => {
  const stamp = (generation: number) => ({
    serverId: 'a',
    accountId: 'own',
    generation,
    sequence: 1,
    views: [],
  })
  await mount()
  show({ stamp: stamp(1) })
  edit()
  lose()
  vi.mocked(invokeBridge).mockClear()
  connection({ kind: 'connected' }, { stamp: stamp(2) })
  await act(async () => {})
  expect(save()).toBeDisabled()
  expect(invokeBridge).not.toHaveBeenCalled()
  show({ stamp: stamp(2) })
  await waitFor(() => expect(save()).toBeEnabled())
})

it('tries again with the same profile and keeps the window open', async () => {
  await mount()
  edit()
  lose()
  act(() => useVoiceStore.setState({ views: {} }))
  connection({ kind: 'failed', message: 'Gone' })
  expect(screen.getByText('Couldn’t reconnect. Your changes stay here.')).toBeInTheDocument()
  let answer!: (reply: unknown) => void
  vi.mocked(reconnect).mockReturnValue(new Promise((done) => (answer = done)) as never)
  fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
  fireEvent.click(screen.getByRole('button', { name: 'Connecting…' }))
  expect(reconnect).toHaveBeenCalledTimes(1)
  expect(vi.mocked(reconnect).mock.calls[0]![3]).toBe('alex')
  vi.mocked(invokeBridge).mockImplementation(async (command) =>
    command === 'get_snapshot'
      ? { directoryRevision: 1, servers: [summary] }
      : structuredClone(current),
  )
  // Connecting starts by leaving the old session.
  connection({ kind: 'disconnected' })
  expect(field()).toHaveValue('Late Shift')
  await act(async () =>
    answer({ serverId: 'a', label: 'Night Shift', status: { kind: 'connected' } }),
  )
  show({})
  connection({ kind: 'connected' })
  await waitFor(() => expect(save()).toBeEnabled())
  expect(field()).toHaveValue('Late Shift')
})

it('asks before closing with edits that cannot be saved yet', async () => {
  await mount()
  edit()
  lose()
  fireEvent.click(screen.getByRole('button', { name: 'Close' }))
  const question = screen.getByRole('dialog', { name: 'Discard your changes?' })
  expect(question).toHaveTextContent(
    'You’re offline, so nothing can be saved yet. Closing this window will discard unsaved changes in Server settings.',
  )
  expect(within(question).getByRole('button', { name: 'Cancel' })).toHaveFocus()
  fireEvent.click(within(question).getByRole('button', { name: 'Cancel' }))
  expect(field()).toHaveValue('Late Shift')
  fireEvent.click(screen.getByRole('button', { name: 'Close' }))
  fireEvent.click(screen.getByRole('button', { name: 'Discard changes' }))
  expect(screen.queryByRole('dialog')).toBeNull()
})

it('discards edits at once when the permission is gone, also after reconnecting', async () => {
  await mount()
  edit()
  lose()
  show({ canManageServer: false })
  connection({ kind: 'connected' })
  expect(screen.queryByDisplayValue('Late Shift')).toBeNull()
  expect(screen.getByText('You can no longer manage settings on Night Shift.')).toBeInTheDocument()
  expect(screen.getByText('Your unsaved changes were discarded.')).toBeInTheDocument()
  fireEvent.click(screen.getByRole('button', { name: 'Dismiss' }))
  expect(screen.queryByText(/^You can no longer/)).toBeNull()
  // Regaining it starts from the server's version.
  show({})
  fireEvent.click(section('Server settings'))
  expect(await screen.findByLabelText('Server name')).toHaveValue('Night Shift')
})

it('forgets a previewed post with the permission', async () => {
  const answers = vi.mocked(invokeBridge).getMockImplementation()!
  const row = { id: 'hook', channelId: 'text', name: 'Jellyfin', createdBy: 'own', createdAt: 1 }
  vi.mocked(invokeBridge).mockImplementation(async (command, args) =>
    command === 'webhook_page'
      ? [{ ...row, revokedAt: null, waiting: [] }]
      : answers(command, args),
  )
  await mount()
  fireEvent.click(section('Webhooks'))
  fireEvent.click(await screen.findByRole('button', { name: 'Preview a card from Jellyfin' }))
  fireEvent.change(screen.getByRole('textbox', { name: 'Post' }), { target: { value: 'Mine' } })
  show({ canManageWebhooks: false })
  expect(screen.getByText('Your unsaved changes were discarded.')).toBeInTheDocument()
  show({})
  fireEvent.click(section('Webhooks'))
  await screen.findByRole('button', { name: 'Preview a card from Jellyfin' })
  expect(screen.queryByRole('textbox', { name: 'Post' })).toBeNull()
})

it('says nothing about lost access when nothing was discarded', async () => {
  await mount()
  show({ canManageServer: false })
  expect(screen.queryByText(/^You can no longer/)).toBeNull()
  show({ canManageServer: false, canManageWebhooks: false, canViewAuditLog: false })
  expect(screen.queryByRole('dialog')).toBeNull()
  expect(toast()).toBeUndefined()
})

it.each([
  [
    'all access is gone',
    () => show({ canManageServer: false, canManageWebhooks: false, canViewAuditLog: false }),
    'You can no longer manage Night Shift. Your unsaved changes were discarded.',
  ],
  [
    'the account changed',
    () => show({ ownUserId: 'other' }),
    'You switched account. Your unsaved changes to Night Shift were discarded.',
  ],
  [
    'another server was chosen',
    () => act(() => useAppStore.setState({ selectedServerId: 'b' })),
    'You switched server. Your unsaved changes to Night Shift were discarded.',
  ],
  [
    'the server was removed',
    () => act(() => useAppStore.setState({ servers: [] })),
    'You can no longer manage Night Shift. Your unsaved changes were discarded.',
  ],
])('closes and discards edits when %s', async (_, change, message) => {
  await mount()
  edit()
  lose()
  change()
  expect(screen.queryByRole('dialog')).toBeNull()
  expect(screen.queryByDisplayValue('Late Shift')).toBeNull()
  expect(toast()).toBe(message)
  // Opening it again has nothing from before.
  useAppStore.setState({ servers: [summary], selectedServerId: 'a' })
  useVoiceStore.setState({ views: { a: view } })
  act(() => openAdmin({ server: 'a', selected: 'a', view, initial: 'server' }))
  expect(await screen.findByLabelText('Server name')).toHaveValue('Night Shift')
})

it('stays open with its edits when trying again fails, and says what is needed', async () => {
  await mount()
  edit()
  lose()
  connection({ kind: 'failed', message: 'Gone' })
  vi.mocked(reconnect).mockRejectedValue({ code: 'unreachable', message: 'No answer' })
  fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
  expect(await screen.findByRole('button', { name: 'Try again' })).toBeEnabled()
  expect(field()).toHaveValue('Late Shift')
  connection({ kind: 'failed', message: 'Password', passwordError: 23 })
  expect(field()).toHaveValue('Late Shift')
})

it('leaves a removed URL notice behind when the section is left', async () => {
  vi.mocked(invokeBridge).mockImplementation(async (command) =>
    command === 'create_server_webhook'
      ? { id: 'hook', url: 'https://example.test/SECRET' }
      : command === 'get_server_settings'
        ? structuredClone(current)
        : [],
  )
  await mount()
  show({ channels: [{ id: 'text', name: 'general', kind: 2 }] as never })
  fireEvent.click(section('Webhooks'))
  fireEvent.change(await screen.findByLabelText('Name'), { target: { value: 'Jellyfin' } })
  fireEvent.change(screen.getByLabelText('Text channel'), { target: { value: 'text' } })
  await waitFor(() => expect(screen.getByRole('button', { name: 'Create webhook' })).toBeEnabled())
  fireEvent.click(screen.getByRole('button', { name: 'Create webhook' }))
  await screen.findByDisplayValue('https://example.test/SECRET')
  lose()
  expect(document.body.innerHTML).not.toContain('SECRET')
  expect(screen.getByText('The URL for Jellyfin is no longer shown.')).toBeInTheDocument()
  fireEvent.click(section('Server settings'))
  fireEvent.click(section('Webhooks'))
  expect(screen.queryByText('The URL for Jellyfin is no longer shown.')).toBeNull()
})
