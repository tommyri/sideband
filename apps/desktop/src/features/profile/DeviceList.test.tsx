import '@testing-library/jest-dom/vitest'
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { invokeBridge } from '../../lib/tauri'
import type { DevicesView } from '../../lib/generated/DevicesView'
import { useAppStore } from '../../store/app-store'
import { DeviceList } from './DeviceList'
import { listNames } from './deviceNames'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn(), isTauri: () => false }))

const friday = { id: 'games.example:443', name: 'Friday Games' }
const north = { id: 'north.example:443', name: 'North Studio' }
const night = { id: 'night.example:443', name: 'Night Shift' }
const listed: DevicesView = {
  profile: 'Tommy',
  devices: [
    { id: 'pc', name: 'Gaming PC', platform: 'Windows', current: true, linkedAt: null },
    {
      id: 'mac',
      name: 'MacBook',
      platform: 'macOS',
      current: false,
      linkedAt: Date.UTC(2026, 10, 12),
    },
  ],
  unrecognized: [
    { serverId: night.id, serverName: night.name, key: 'AAAA', linkedAt: Date.UTC(2026, 10, 3) },
  ],
  removals: [],
  servers: [friday, north, night],
  backupNotice: false,
}
const pending: DevicesView = {
  ...listed,
  devices: listed.devices.slice(0, 1),
  removals: [{ id: 'mac', name: 'MacBook', pending: [north], removed: [friday, night] }],
  backupNotice: true,
}
const done: DevicesView = { ...pending, removals: [] }

beforeEach(() => {
  vi.resetAllMocks()
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true
  }
  HTMLDialogElement.prototype.close = function () {
    this.open = false
  }
  useAppStore.setState({
    servers: [friday, north, night].map((s) => ({
      id: s.id,
      label: s.name,
      host: s.id.split(':')[0],
      port: 443,
      httpsPort: 443,
      unread: 0,
      status: s === north ? { kind: 'disconnected' } : { kind: 'connected' },
    })),
  } as never)
})
afterEach(cleanup)

it('names computers in a list and confirms the removal with what stays and what is pending', async () => {
  vi.mocked(invokeBridge)
    .mockResolvedValueOnce(listed)
    .mockResolvedValueOnce(pending)
    .mockResolvedValueOnce(done)
  const backup = vi.fn()
  render(<DeviceList onManageBackup={backup} />)
  const rows = await screen.findAllByRole('listitem')
  expect(rows[0]).toHaveTextContent('Gaming PC')
  expect(rows[0]).toHaveTextContent('This device · Windows')
  expect(within(rows[0] as HTMLElement).queryByRole('button')).toBeNull()
  expect(rows[2]).toHaveTextContent('Unrecognized device · Night Shift')

  const remove = screen.getByRole('button', { name: 'Remove MacBook' })
  fireEvent.click(remove)
  const dialog = screen.getByRole('dialog', { name: 'Remove MacBook?' })
  expect(dialog).toHaveTextContent('Gaming PC stays linked.')
  expect(dialog).toHaveTextContent(
    'North Studio is offline. It applies the removal when it reconnects.',
  )
  expect(dialog).toHaveTextContent('keeps messages and files it already downloaded')
  expect(within(dialog).getByRole('button', { name: 'Keep device' })).toHaveFocus()
  fireEvent.click(within(dialog).getByRole('button', { name: 'Keep device' }))
  expect(screen.queryByRole('dialog')).toBeNull()
  expect(remove).toHaveFocus()

  fireEvent.click(remove)
  fireEvent.click(
    within(screen.getByRole('dialog')).getByRole('button', { name: 'Remove MacBook' }),
  )
  expect(invokeBridge).toHaveBeenCalledWith('remove_profile_device', { id: 'mac' })
  const row = await screen.findByText('Removal pending on 1 offline server')
  expect(row.closest('li')).toHaveTextContent('North Studio · waiting to reconnect')
  expect(row.closest('li')).toHaveTextContent('Friday Games · removed')
  expect(row.closest('li')).toHaveTextContent('+ 1 more server · removed')
  expect(screen.getByRole('button', { name: 'Check again' })).toHaveFocus()
  fireEvent.click(screen.getByRole('button', { name: 'Manage backup' }))
  expect(backup).toHaveBeenCalled()

  fireEvent.click(screen.getByRole('button', { name: 'Check again' }))
  expect(await screen.findByRole('status')).toHaveTextContent('MacBook removed from all servers')
  await waitFor(() => expect(screen.getByRole('heading', { name: 'Devices' })).toHaveFocus())
  expect(screen.getByText(/Save a new backup/)).toBeVisible()
})

it('removes an unrecognized key on its own server', async () => {
  vi.mocked(invokeBridge).mockResolvedValueOnce(listed).mockResolvedValueOnce(listed)
  render(<DeviceList onManageBackup={() => {}} />)
  fireEvent.click(
    await screen.findByRole('button', { name: 'Remove unrecognized device on Night Shift' }),
  )
  const dialog = screen.getByRole('dialog', { name: 'Remove this device from Night Shift?' })
  expect(dialog).not.toHaveTextContent('offline')
  fireEvent.click(within(dialog).getByRole('button', { name: 'Remove device' }))
  expect(invokeBridge).toHaveBeenCalledWith('remove_unrecognized_device', {
    serverId: night.id,
    key: 'AAAA',
  })
})

it('lists names the way the confirmation reads them', () => {
  expect(listNames(['A'])).toBe('A')
  expect(listNames(['A', 'B'])).toBe('A and B')
  expect(listNames(['A', 'B', 'C'])).toBe('A, B and C')
  expect(listNames(['A', 'B', 'C', 'D', 'E'])).toBe('A, B, C and 2 more')
})
