import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { useAppStore } from '../../../store/app-store'
import { useVoiceStore } from '../../voice/store'
import { invokeBridge } from '../../../lib/tauri'
import { pairingLink, readInvitation, relayAddress } from './api'
import { DevicePairing } from './DevicePairing'
vi.mock('../../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
afterEach(() => {
  cleanup()
  vi.resetAllMocks()
})
const target = { host: '2001:db8::1', port: 443, httpsPort: 8443 }
const code = 'ABCDE-FGHIJ-KLMNO'
const profile = {
  id: 'primary',
  name: 'Tommy',
  memberships: [],
  connected: [],
  devices: [],
  photo: null,
  unsynced: false,
}
const relay = { id: 'green', name: 'Green Room', target }
const handlers = {
  onBackup: vi.fn(),
  onHome: vi.fn(),
  onInstalling: vi.fn(),
  onClose: vi.fn(),
  onLinked: vi.fn(),
}
it('carries the same IPv6 relay and split HTTPS port through links and manual entry', () => {
  expect(readInvitation(pairingLink(target, code), '')).toEqual({ target, code })
  expect(readInvitation(relayAddress(target), code)).toEqual({ target, code })
  expect(() => readInvitation('sideband://other?relay=host#code', '')).toThrow()
  expect(() => readInvitation('host:443?https=0', code)).toThrow()
})
it('shows access and the phrase and requires an explicit match before allowing', async () => {
  vi.mocked(invokeBridge).mockImplementation(async (command, args) => {
    if (command === 'sync_server_list') return { chosen: relay }
    if (command === 'pair_start') return { kind: 'invite', code, target }
    if (args?.action === 'check')
      return { kind: 'review', device: 'Windows PC', phrase: 'lamp · desk · chair', memberships: 2 }
    return { kind: 'allowed' }
  })
  render(<DevicePairing profile={profile} {...handlers} />)
  expect(await screen.findByText(relayAddress(target))).toBeVisible()
  const approve = await screen.findByRole('button', { name: 'Allow Windows PC' }, { timeout: 3500 })
  expect(approve).toBeDisabled()
  expect(screen.getByText(/Tommy’s 2 server accounts/)).toBeVisible()
  expect(screen.getByText('lamp · desk · chair')).toBeVisible()
  fireEvent.click(screen.getByRole('checkbox'))
  expect(invokeBridge).not.toHaveBeenCalledWith(
    'pair_update',
    expect.objectContaining({ action: 'approve' }),
  )
  fireEvent.click(approve)
  expect(await screen.findByText('Access approved')).toBeVisible()
})
it('accepts an opened invitation only after Continue and cancels a mismatched phrase', async () => {
  vi.mocked(invokeBridge).mockImplementation(async (command, args) =>
    command === 'pair_join'
      ? { kind: 'compare', device: 'Gaming PC', phrase: 'red · blue · green' }
      : args?.action === 'cancel'
        ? { kind: 'closed' }
        : { kind: 'waiting' },
  )
  render(<DevicePairing invitation={pairingLink(target, code)} {...handlers} />)
  expect(invokeBridge).not.toHaveBeenCalled()
  fireEvent.change(screen.getByLabelText('Name this computer'), {
    target: { value: 'Gaming PC' },
  })
  fireEvent.click(screen.getByRole('button', { name: 'Continue' }))
  await screen.findByText('red · blue · green')
  expect(invokeBridge).toHaveBeenCalledWith(
    'pair_join',
    expect.objectContaining({ target, code, name: 'Gaming PC' }),
  )
  fireEvent.click(screen.getByRole('button', { name: 'Cancel pairing' }))
  await screen.findByText('Pairing stopped')
  expect(invokeBridge).not.toHaveBeenCalledWith(
    'pair_update',
    expect.objectContaining({ action: 'install' }),
  )
})
it('recovers polling after a relay outage and installs only from Finish setup', async () => {
  let polls = 0
  vi.mocked(invokeBridge).mockImplementation(async (command, args) => {
    if (command === 'pair_join')
      return { kind: 'compare', device: 'Mac', phrase: 'one · two · three' }
    if (args?.action === 'check' && ++polls === 1)
      throw { code: 'pair_network', message: 'Sync server offline' }
    return args?.action === 'install' ? { kind: 'linked', name: 'Sam' } : { kind: 'ready' }
  })
  render(<DevicePairing {...handlers} />)
  fireEvent.click(screen.getByText('I have a link or code'))
  fireEvent.click(screen.getByText('Enter an address and code instead'))
  fireEvent.change(screen.getByLabelText('Server address'), {
    target: { value: relayAddress(target) },
  })
  fireEvent.change(screen.getByLabelText('One-time code'), { target: { value: code } })
  fireEvent.click(screen.getByRole('button', { name: 'Continue' }))
  await screen.findByText('Sync server offline', {}, { timeout: 3500 })
  const finish = await screen.findByRole('button', { name: 'Finish setup' }, { timeout: 3500 })
  expect(invokeBridge).not.toHaveBeenCalledWith(
    'pair_update',
    expect.objectContaining({ action: 'install' }),
  )
  fireEvent.click(finish)
  await waitFor(() => expect(handlers.onLinked).toHaveBeenCalledWith('Sam', expect.any(String)))
})

it('requires confirmation even with one eligible server and retries the copy before creating a link', async () => {
  let saves = 0
  const bridge = vi.mocked(invokeBridge)
  bridge.mockImplementation(async (command) => {
    if (command === 'sync_server_list') return { profileName: 'Tommy', available: [relay] }
    if (command === 'choose_sync_server') {
      if (!saves++) throw { message: 'Offline' }
      return
    }
    if (command === 'pair_start') return { kind: 'invite', target, code }
  })
  render(<DevicePairing profile={profile} {...handlers} />)
  await screen.findByText('Use Green Room for profile sync?')
  expect(bridge).toHaveBeenCalledTimes(1)
  fireEvent.click(screen.getByText('Use this server'))
  await screen.findByText('Green Room didn’t confirm the copy')
  expect(bridge).toHaveBeenCalledWith('choose_sync_server', {
    profileId: 'primary',
    serverId: 'green',
    refreshOnly: false,
  })
  expect(bridge.mock.calls.some(([cmd]) => cmd === 'pair_start')).toBe(false)
  fireEvent.click(screen.getByText('Try again'))
  await screen.findByText(code)
  expect(saves).toBe(2)
})
it('lets a member review a choice or use a backup without enabling sync', async () => {
  const bridge = vi.mocked(invokeBridge)
  bridge.mockResolvedValue({
    profileName: 'Tommy',
    available: [relay, { ...relay, id: 'games', name: 'Friday Games' }],
  })
  render(<DevicePairing profile={profile} {...handlers} />)
  await screen.findByText('Choose where to sync')
  fireEvent.click(screen.getAllByText('Choose')[1]!)
  await screen.findByText('Use Friday Games for profile sync?')
  fireEvent.click(screen.getByText('Back'))
  fireEvent.click(screen.getByText('Use a backup instead'))
  expect(handlers.onBackup).toHaveBeenCalledOnce()
  expect(bridge).toHaveBeenCalledTimes(1)
})
it('clears expired details and does not send an incomplete private link', async () => {
  const bridge = vi.mocked(invokeBridge)
  bridge.mockRejectedValue({ code: 'pair_ended' })
  render(<DevicePairing {...handlers} invitation={pairingLink(target, code)} />)
  fireEvent.click(screen.getByText('Continue'))
  await screen.findByText('This request ended or expired')
  fireEvent.click(screen.getByText('Try again'))
  const field = screen.getByLabelText('Private link')
  expect(field).toHaveValue('')
  fireEvent.change(field, { target: { value: 'nightshift.example' } })
  expect(screen.getByText('Continue')).toBeDisabled()
  expect(bridge).toHaveBeenCalledTimes(1)
})
it('opens the existing account list for an already installed profile', async () => {
  vi.mocked(invokeBridge).mockRejectedValue({ code: 'profile_exists' })
  render(<DevicePairing {...handlers} invitation={pairingLink(target, code)} />)
  fireEvent.click(screen.getByText('Continue'))
  fireEvent.click(await screen.findByText('Show my servers'))
  expect(handlers.onHome).toHaveBeenCalledOnce()
  expect(handlers.onLinked).not.toHaveBeenCalled()
})

it('separates Manage server permission, hosting consent and personal copy consent', async () => {
  const servers = useAppStore.getState().servers
  const views = useVoiceStore.getState().views
  try {
    useAppStore.setState({
      servers: [
        {
          ...target,
          id: 'green',
          label: 'Green Room',
          status: { kind: 'connected' },
          connectedProfileId: 'primary',
          unread: 0,
        },
      ],
    })
    const fields = { revision: 'v1', profileSync: false, publicIcon: true }
    let enabled = false
    const bridge = vi.mocked(invokeBridge)
    bridge.mockImplementation(async (command) => {
      if (command === 'sync_server_list')
        return { profileName: 'Tommy', available: enabled ? [relay] : [] }
      if (command === 'get_server_settings') return { fields }
      if (command === 'save_server_settings') enabled = true
    })
    render(<DevicePairing profile={profile} {...handlers} />)
    await screen.findByText('No server offers profile sync')
    expect(screen.queryByText('Review settings')).toBeNull()
    act(() =>
      useVoiceStore.setState({
        views: { green: { canManageServer: true } as (typeof views)[string] },
      }),
    )
    fireEvent.click(screen.getByText('Review settings'))
    fireEvent.click(screen.getByText('Cancel'))
    expect(bridge).toHaveBeenCalledTimes(1)
    fireEvent.click(screen.getByText('Review settings'))
    fireEvent.click(screen.getByText('Enable for all members'))
    await screen.findByText('Use Green Room for profile sync?')
    expect(bridge).toHaveBeenCalledWith('save_server_settings', {
      serverId: 'green',
      fields: { ...fields, profileSync: true },
    })
    expect(bridge.mock.calls.map(([cmd]) => cmd)).toEqual([
      'sync_server_list',
      'get_server_settings',
      'save_server_settings',
      'sync_server_list',
    ])
  } finally {
    cleanup()
    useAppStore.setState({ servers })
    useVoiceStore.setState({ views })
  }
})
