import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { invokeBridge } from '../../lib/tauri'
import { useAppStore } from '../../store/app-store'
import { SyncServers } from './SyncServers'
import type { SyncOptions } from '../../lib/generated/SyncOptions'
import type { ProfileSyncStatus } from '../../lib/generated/ProfileSyncStatus'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn(), isTauri: () => false }))
const friday = {
  id: '[games.example]:443',
  name: 'Friday Games',
  target: { host: 'games.example', port: 443, httpsPort: 443 },
  hasPublicIcon: false,
}
let options: SyncOptions
let progress: ProfileSyncStatus
beforeEach(() => {
  vi.resetAllMocks()
  options = { available: [friday], chosen: null, servers: [], unchecked: 0 }
  progress = { server: null, pending: false, reached: null, servers: [] }
  vi.mocked(invokeBridge).mockImplementation(async (command) =>
    command === 'sync_server_list'
      ? options
      : command === 'profile_sync_status'
        ? progress
        : undefined,
  )
})
afterEach(() => {
  cleanup()
  useAppStore.setState({ servers: [] })
})

it('shows the live public name and refreshes a replaced public logo even while confirming', async () => {
  let logo = ''
  const publish = (name: string, hasPublicIcon: boolean, revision: string) => {
    logo = `data:image/png;base64,${revision}`
    act(() =>
      useAppStore.setState({
        servers: [
          {
            ...friday.target,
            id: friday.id,
            status: { kind: 'connected' },
            unread: 0,
            localName: 'My alias',
            label: name,
            appearance: { name, hasPublicIcon, revision },
          },
        ],
      }),
    )
  }
  vi.mocked(invokeBridge).mockImplementation(async (command) => {
    if (command === 'get_public_server_icon') return logo
    if (command === 'sync_server_list') return options
    if (command === 'profile_sync_status') return progress
  })
  const { container } = render(<SyncServers />)
  await screen.findByText('FG')
  publish('Friday Crew', true, 'one')
  await waitFor(() => expect(container.querySelector('img')).toHaveAttribute('src', logo))
  fireEvent.click(screen.getByRole('button', { name: 'Choose Friday Crew' }))
  expect(screen.getByRole('heading', { name: 'Use Friday Crew for sync?' })).toBeVisible()
  publish('Sunday Games', true, 'two')
  await waitFor(() => expect(container.querySelector('img')).toHaveAttribute('src', logo))
  expect(screen.getByRole('heading', { name: 'Use Sunday Games for sync?' })).toBeVisible()
  publish('Sunday Games', false, 'three')
  expect(container.querySelector('img')).toBeNull()
  expect(screen.getByText('SG')).toBeVisible()
})

it('previews the community, allows cancelling and acknowledges only a confirmed upload', async () => {
  render(<SyncServers />)
  await screen.findByText('games.example:443')
  expect(screen.getByText('FG')).toBeVisible()
  fireEvent.click(screen.getByRole('button', { name: 'Choose Friday Games' }))
  expect(screen.getByRole('heading', { name: 'Use Friday Games for sync?' })).toBeVisible()
  fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
  expect(invokeBridge).not.toHaveBeenCalledWith('choose_sync_server', expect.anything())
  fireEvent.click(screen.getByRole('button', { name: 'Choose Friday Games' }))
  fireEvent.click(screen.getByRole('button', { name: 'Use this server' }))
  expect(await screen.findByText('Encrypted profile copy saved.')).toBeVisible()
  expect(invokeBridge).toHaveBeenCalledWith('choose_sync_server', { serverId: friday.id })
  fireEvent.click(screen.getByRole('button', { name: 'Verify saved copy' }))
  expect(await screen.findByText('Sideband opened and verified your encrypted copy.')).toBeVisible()
})

it('shows a distinct recovery action and can recheck an empty eligibility list', async () => {
  options = { available: [], chosen: null, servers: [], unchecked: 1 }
  const manage = vi.fn()
  render(<SyncServers onManageBackup={manage} />)
  expect(await screen.findByRole('heading', { name: 'No sync servers available' })).toBeVisible()
  fireEvent.click(screen.getByRole('button', { name: 'Manage recovery backup' }))
  expect(manage).toHaveBeenCalledOnce()
  options.available = [friday]
  fireEvent.click(screen.getByRole('button', { name: 'Check again' }))
  expect(await screen.findByRole('button', { name: 'Choose Friday Games' })).toBeVisible()
})

it('preserves the confirmation when the transfer fails and lets the user retry', async () => {
  render(<SyncServers />)
  fireEvent.click(await screen.findByRole('button', { name: 'Choose Friday Games' }))
  vi.mocked(invokeBridge).mockRejectedValueOnce({ message: 'Server unavailable' })
  fireEvent.click(screen.getByRole('button', { name: 'Use this server' }))
  expect(await screen.findByRole('alert')).toHaveTextContent('Server unavailable')
  expect(screen.queryByText('Your sync server')).toBeNull()
  fireEvent.click(screen.getByRole('button', { name: 'Use this server' }))
  expect(await screen.findByText('Encrypted profile copy saved.')).toBeVisible()
})

it('keeps a saved server visible after restart when it is offline', async () => {
  options = { available: [], chosen: friday, servers: [friday], unchecked: 1 }
  const manage = vi.fn()
  render(<SyncServers onManageBackup={manage} />)
  expect(await screen.findByRole('heading', { name: 'Your sync server' })).toBeVisible()
  expect(screen.getByText('Friday Games')).toBeVisible()
  expect(screen.getByText(/server is unavailable/)).toBeVisible()
  expect(screen.queryByRole('button', { name: 'Verify saved copy' })).toBeNull()
  fireEvent.click(screen.getByRole('button', { name: 'Manage recovery backup' }))
  expect(manage).toHaveBeenCalledOnce()
})

it('keeps protected actions available after dismissing a credential prompt', async () => {
  const cancelled = { code: 'profile_locked', message: 'Your profile key is locked.' }
  render(<SyncServers />)
  fireEvent.click(await screen.findByRole('button', { name: 'Choose Friday Games' }))
  vi.mocked(invokeBridge).mockRejectedValueOnce(cancelled)
  fireEvent.click(screen.getByRole('button', { name: 'Use this server' }))
  expect(await screen.findByRole('alert')).toHaveTextContent(cancelled.message)
  fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
  expect(screen.queryByRole('alert')).toBeNull()
  fireEvent.click(screen.getByRole('button', { name: 'Choose Friday Games' }))
  fireEvent.click(screen.getByRole('button', { name: 'Use this server' }))
  await screen.findByText('Encrypted profile copy saved.')
  vi.mocked(invokeBridge).mockRejectedValueOnce(cancelled)
  fireEvent.click(screen.getByRole('button', { name: 'Verify saved copy' }))
  expect(await screen.findByRole('alert')).toHaveTextContent(cancelled.message)
  fireEvent.click(screen.getByRole('button', { name: 'Verify saved copy' }))
  await screen.findByText('Sideband opened and verified your encrypted copy.')
  expect(screen.queryByRole('alert')).toBeNull()
})

it('shows sync progress apart from whether the sync server is reachable', async () => {
  options = { available: [], chosen: friday, servers: [friday], unchecked: 1 }
  progress = { server: friday.name, pending: true, reached: false, servers: [] }
  render(<SyncServers />)
  expect(await screen.findByText(/server is unavailable/)).toBeVisible()
  expect(
    await screen.findByText(
      'Waiting to sync. Keep this device available until a sync server reconnects.',
    ),
  ).toBeVisible()
  options = { available: [friday], chosen: friday, servers: [friday], unchecked: 0 }
  progress = { server: friday.name, pending: false, reached: true, servers: [] }
  fireEvent.click(screen.getByRole('button', { name: 'Check again' }))
  expect(await screen.findByText('Your sync server has the latest profile update.')).toBeVisible()
  expect(screen.getByText('Your encrypted profile copy is stored here.')).toBeVisible()
})

const north = {
  id: '[north.example]:443',
  name: 'North Studio',
  target: { host: 'north.example', port: 443, httpsPort: 443 },
  hasPublicIcon: false,
}
const sound = {
  id: '[sound.example]:443',
  name: 'Soundcheck',
  target: { host: 'sound.example', port: 443, httpsPort: 443 },
  hasPublicIcon: false,
}
const row = (
  server: typeof friday,
  reach: ProfileSyncStatus['servers'][number]['reach'],
  current: boolean,
) => ({ server, reach, current })

it('shows how far a change traveled when one of two servers is offline', async () => {
  options = { available: [north], chosen: friday, servers: [friday, north], unchecked: 1 }
  progress = {
    server: friday.name,
    pending: false,
    reached: true,
    servers: [row(friday, 'offline', false), row(north, 'available', true)],
  }
  const opened = vi.fn()
  render(<SyncServers activity={false} onActivity={opened} />)
  expect(await screen.findByRole('heading', { name: 'Your sync servers' })).toBeVisible()
  expect(screen.getByText('Offline')).toBeVisible()
  expect(screen.getByText('Up to date')).toBeVisible()
  expect(
    await screen.findByText(
      'Synced to 1 of 2 servers. North Studio has your latest change. Sideband will retry Friday Games.',
    ),
  ).toBeVisible()
  fireEvent.click(screen.getByRole('button', { name: 'View sync activity' }))
  expect(opened).toHaveBeenCalledWith(true)
})

it('opens sync activity, checks again and returns to its button', async () => {
  options = { available: [], chosen: friday, servers: [friday, north], unchecked: 2 }
  progress = {
    server: friday.name,
    pending: true,
    reached: false,
    servers: [row(friday, 'offline', false), row(north, 'offline', false)],
  }
  render(<SyncServers />)
  fireEvent.click(await screen.findByRole('button', { name: 'View sync activity' }))
  const heading = await screen.findByRole('heading', { name: 'Saved on this device' })
  expect(heading).toHaveFocus()
  expect(
    screen.getByText('Waiting to sync. Keep this device available until a sync server reconnects.'),
  ).toBeVisible()
  expect(screen.getAllByText('Offline')).toHaveLength(2)
  progress = {
    ...progress,
    pending: false,
    reached: true,
    servers: [row(friday, 'offline', false), row(north, 'available', true)],
  }
  fireEvent.click(screen.getByRole('button', { name: 'Check again' }))
  expect(invokeBridge).toHaveBeenCalledWith('sync_profile_now')
  fireEvent.click(screen.getByRole('button', { name: 'Back to sync servers' }))
  expect(await screen.findByRole('button', { name: 'View sync activity' })).toHaveFocus()
})

it('says both servers are current once each acknowledged the change', async () => {
  options = { available: [friday, north], chosen: friday, servers: [friday, north], unchecked: 0 }
  progress = {
    server: friday.name,
    pending: false,
    reached: true,
    servers: [row(friday, 'available', true), row(north, 'available', true)],
  }
  render(<SyncServers />)
  fireEvent.click(await screen.findByRole('button', { name: 'View sync activity' }))
  expect(await screen.findByRole('heading', { name: 'Synced to 2 of 2 servers' })).toBeVisible()
  expect(screen.getByText('Both sync servers have the latest profile update.')).toBeVisible()
  fireEvent.click(screen.getByRole('button', { name: 'Open sync settings' }))
  expect(await screen.findByRole('heading', { name: 'Your sync servers' })).toBeVisible()
})

it('adds a second server from the communities that offer sync', async () => {
  options = { available: [friday, north], chosen: friday, servers: [friday], unchecked: 0 }
  render(<SyncServers />)
  fireEvent.click(await screen.findByRole('button', { name: 'Add a second server' }))
  expect(screen.getByRole('heading', { name: 'Add a second sync server' })).toBeVisible()
  expect(screen.getByText('Already in use')).toBeVisible()
  options = { ...options, servers: [friday, north] }
  fireEvent.click(screen.getByRole('button', { name: 'Use North Studio for sync' }))
  expect(await screen.findByRole('heading', { name: 'Your sync servers' })).toBeVisible()
  expect(invokeBridge).toHaveBeenCalledWith('choose_sync_server', { serverId: north.id })
  expect(screen.getByText('Encrypted profile copy saved.')).toBeVisible()
})

it('keeps the old server when a replacement is not confirmed, then completes on retry', async () => {
  options = { available: [north, sound], chosen: friday, servers: [friday, north], unchecked: 1 }
  progress = {
    server: friday.name,
    pending: false,
    reached: true,
    servers: [row(friday, 'offline', false), row(north, 'available', true)],
  }
  render(<SyncServers />)
  fireEvent.click(await screen.findByRole('button', { name: 'Replace a sync server' }))
  fireEvent.click(screen.getByRole('button', { name: 'Choose Friday Games' }))
  expect(screen.getByRole('heading', { name: 'Replace Friday Games?' })).toBeVisible()
  expect(
    screen.getByText(
      'Soundcheck will receive a current encrypted copy before the switch completes.',
    ),
  ).toBeVisible()
  expect(screen.getByText(/North Studio will continue to sync/)).toBeVisible()
  let finish: (value?: unknown) => void = () => {}
  vi.mocked(invokeBridge).mockImplementationOnce(() => new Promise((resolve) => (finish = resolve)))
  fireEvent.click(screen.getByRole('button', { name: 'Use Soundcheck' }))
  expect(await screen.findByRole('button', { name: 'Saving a copy to Soundcheck…' })).toBeDisabled()
  finish(Promise.reject({ message: 'Soundcheck didn’t confirm a current copy.' }))
  expect(await screen.findByRole('alert')).toHaveTextContent('didn’t confirm a current copy')
  expect(screen.getByRole('heading', { name: 'Replace Friday Games?' })).toBeVisible()
  options = { ...options, chosen: sound, servers: [sound, north] }
  progress = {
    ...progress,
    servers: [row(sound, 'available', true), row(north, 'available', true)],
  }
  fireEvent.click(screen.getByRole('button', { name: 'Use Soundcheck' }))
  expect(
    await screen.findByText(
      'Replacement complete. Both servers have your latest encrypted update.',
    ),
  ).toBeVisible()
  expect(invokeBridge).toHaveBeenCalledWith('replace_sync_server', {
    replaced: friday.id,
    serverId: sound.id,
  })
  expect(screen.getByText('Soundcheck')).toBeVisible()
})
