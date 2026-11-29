import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { ConnectDialog } from './ConnectDialog'
import { ServerHome } from './ServerHome'
import { useAppStore } from '../../store/app-store'
import {
  approveFingerprint,
  connect,
  getSnapshot,
  getPublicServerIcon,
  probeServer,
  enablePublicCertificate,
} from '../../lib/api'
import { accountErrors, parseAddress } from './validation'
import { createLocalProfile, getLocalProfile } from './localProfile'

vi.mock('./localProfile', async (original) => ({
  ...(await original<typeof import('./localProfile')>()),
  getLocalProfile: vi.fn(),
  createLocalProfile: vi.fn(),
}))

vi.mock('../../lib/api', () => ({
  probeServer: vi.fn(),
  approveFingerprint: vi.fn(),
  enablePublicCertificate: vi.fn(),
  connect: vi.fn(),
  getSnapshot: vi.fn(),
  getPublicServerIcon: vi.fn(),
}))
const metadata = {
  name: 'Friends',
  hasPublicIcon: false,
  registrationMode: 'invite',
  capabilities: [] as string[],
  fingerprint: 'ab'.repeat(32),
  previousFingerprint: null,
  trusted: false,
  publicCertificate: false,
}

beforeEach(() => {
  vi.resetAllMocks()
  vi.mocked(getLocalProfile).mockResolvedValue(null)
  HTMLDialogElement.prototype.showModal = function () {
    this.setAttribute('open', '')
  }
  HTMLDialogElement.prototype.close = function () {
    this.removeAttribute('open')
  }
  useAppStore.setState({
    connectOpen: true,
    connectServer: null,
    reconnectAfterTrust: false,
    servers: [],
    selectedServerId: null,
  })
  vi.mocked(probeServer).mockResolvedValue(metadata)
  vi.mocked(approveFingerprint).mockResolvedValue()
  vi.mocked(getSnapshot).mockResolvedValue({ servers: [] })
})
afterEach(cleanup)

async function discover() {
  render(<ConnectDialog />)
  fireEvent.change(screen.getByLabelText('Server address or invitation'), {
    target: { value: 'ss://friends.example:5781' },
  })
  fireEvent.click(screen.getByRole('button', { name: 'Find server' }))
  await waitFor(() =>
    expect(screen.queryByLabelText('Server address or invitation')).not.toBeInTheDocument(),
  )
}
async function trust() {
  await discover()
  fireEvent.click(screen.getByRole('checkbox', { name: /I compared/ }))
  fireEvent.click(screen.getByRole('button', { name: 'Trust this server' }))
  await screen.findByLabelText('Username')
}
describe('onboarding', () => {
  function paste(text: string) {
    fireEvent.paste(screen.getByLabelText('Server address or invitation'), {
      clipboardData: { getData: () => text },
    })
  }
  it('replaces invitation details together and keeps the guest in control of trust and joining', async () => {
    vi.mocked(getLocalProfile).mockResolvedValue('River')
    vi.mocked(probeServer).mockResolvedValue({ ...metadata, capabilities: ['profileSignIn'] })
    render(<ConnectDialog />)
    const first =
      'Join Old on Sideband\r\nOpen Sideband, add this server and create an account with the code below.\r\n\r\nServer: [2001:db8::4]:5781\r\nAdvanced HTTPS port: 8443\r\nInvite code: Old-Code'
    paste(first)
    expect(screen.getByLabelText('Server address or invitation')).toHaveValue('[2001:db8::4]:5781')
    expect(screen.getByLabelText('HTTPS port')).toHaveValue('8443')
    expect(probeServer).not.toHaveBeenCalled()
    expect(connect).not.toHaveBeenCalled()
    paste('Server: friends.example:9433\nInvite code: New-Code')
    expect(screen.getByLabelText('HTTPS port')).toHaveValue('')
    fireEvent.change(screen.getByLabelText('HTTPS port'), { target: { value: '8444' } })
    const address = { host: 'friends.example', port: 9433, httpsPort: 8444 }
    fireEvent.click(screen.getByRole('button', { name: 'Find server' }))
    expect(probeServer).toHaveBeenCalledWith(address)
    await screen.findByRole('heading', { name: 'Check the server fingerprint' })
    fireEvent.click(screen.getByRole('button', { name: 'Back' }))
    expect(screen.getByLabelText('Server address or invitation')).toHaveValue(
      'friends.example:9433',
    )
    fireEvent.click(screen.getByRole('button', { name: 'Find server' }))
    fireEvent.click(await screen.findByRole('button', { name: 'Trust this server' }))
    expect(approveFingerprint).not.toHaveBeenCalled()
    fireEvent.click(screen.getByRole('checkbox', { name: /I compared/ }))
    fireEvent.click(screen.getByRole('button', { name: 'Trust this server' }))
    expect(await screen.findByLabelText('Invite code')).toHaveValue('New-Code')
    expect(connect).not.toHaveBeenCalled()
    fireEvent.click(screen.getByRole('button', { name: 'Join with profile' }))
    expect(connect).toHaveBeenCalledWith({
      ...address,
      username: 'river',
      password: '',
      mode: 'profile',
      inviteCode: 'New-Code',
    })
  })
  it('clears the pasted code and HTTPS override when the guest enters a different address', async () => {
    vi.mocked(probeServer).mockResolvedValue({ ...metadata, trusted: true })
    render(<ConnectDialog />)
    paste('Server: first.example\nAdvanced HTTPS port: 8443\nInvite code: FIRST')
    fireEvent.change(screen.getByLabelText('Server address or invitation'), {
      target: { value: 'other.example' },
    })
    fireEvent.click(screen.getByRole('button', { name: 'Find server' }))
    expect(probeServer).toHaveBeenCalledWith({ host: 'other.example', port: 443, httpsPort: 443 })
    expect(await screen.findByLabelText('Invite code')).toHaveValue('')
  })
  it('handles an incomplete invitation without applying partial or stale details', async () => {
    render(<ConnectDialog />)
    paste('Server: friends.example\nAdvanced HTTPS port: 8443\nInvite code: FIRST')
    for (const bad of [
      'Server: other.example\nExpires: Never',
      'Server: other.example\nServer: changed.example\nInvite code: SECOND',
      'Server: other.example\nAdvanced HTTPS port: 99999\nInvite code: SECOND',
    ]) {
      paste(bad)
      expect(screen.getByRole('alert')).toBeVisible()
      expect(screen.getByLabelText('Server address or invitation')).toHaveValue('')
      expect(screen.getByLabelText('HTTPS port')).toHaveValue('')
      expect(probeServer).not.toHaveBeenCalled()
    }
    await act(async () => {})
  })
  it.each([
    { username: 'river', code: 'fingerprint_changed', mode: 'linkedProfile' },
    { username: undefined, code: 'disconnected', mode: 'saved' },
    { username: undefined, code: 'server_1', mode: 'saved' },
  ])(
    'opens sign-in options when the $mode connection requires user action',
    async ({ username, code, mode }) => {
      const saved = {
        id: 'friends.example:5781',
        host: 'friends.example',
        label: 'Friends',
        port: 5781,
        httpsPort: 8443,
        profileUsername: username,
        unread: 0,
        status: { kind: 'disconnected' as const },
      }
      useAppStore.setState({ connectOpen: false, servers: [saved], selectedServerId: saved.id })
      vi.mocked(connect).mockRejectedValue({
        code,
        fingerprint: username ? metadata.fingerprint : undefined,
      })
      vi.mocked(probeServer).mockResolvedValue({
        ...metadata,
        trusted: !username,
        previousFingerprint: username ? '00'.repeat(32) : null,
      })
      render(
        <>
          <ServerHome />
          <ConnectDialog />
        </>,
      )
      fireEvent.click(
        screen.getByRole('button', { name: username ? 'Connect as river' : 'Connect to server' }),
      )
      const address = { host: saved.host, port: saved.port, httpsPort: 8443 }
      expect(connect).toHaveBeenCalledWith({
        ...address,
        mode,
        username: '',
        password: '',
        inviteCode: '',
      })
      await screen.findByRole('heading', {
        name: username ? 'Server certificate changed' : 'Sign in to Friends',
      })
      expect(probeServer).toHaveBeenCalledWith(address)
      expect(connect).toHaveBeenCalledTimes(1)
      expect(approveFingerprint).not.toHaveBeenCalled()
    },
  )
  it('keeps a declined linked membership and lets the user explicitly choose another sign-in', async () => {
    const server = {
      id: 'friends.example:5781',
      label: 'Friends',
      host: 'friends.example',
      port: 5781,
      httpsPort: 8443,
      profileUsername: 'river',
      unread: 0,
      status: { kind: 'disconnected' as const },
    }
    useAppStore.setState({ servers: [server], selectedServerId: server.id, connectOpen: false })
    vi.mocked(connect).mockRejectedValue({ code: 'server_1' })
    render(<ServerHome />)
    fireEvent.click(screen.getByRole('button', { name: 'Connect as river' }))
    await screen.findByRole('alert')
    expect(useAppStore.getState().servers).toEqual([server])
    expect(useAppStore.getState().connectOpen).toBe(false)
    fireEvent.click(screen.getByRole('button', { name: 'Sign-in options' }))
    expect(useAppStore.getState().connectServer?.id).toBe(server.id)
    expect(connect).toHaveBeenCalledTimes(1)
    expect(connect).toHaveBeenCalledWith({
      host: server.host,
      port: 5781,
      httpsPort: 8443,
      mode: 'linkedProfile',
      username: '',
      password: '',
      inviteCode: '',
    })
  })
  it.each(['Connect as river', 'Sign-in options'])(
    'preserves the selected sign-in method when certificate review interrupts %s',
    async (action) => {
      const saved = {
        id: 'friends',
        host: 'friends.example',
        label: 'Friends',
        port: 5781,
        httpsPort: 8443,
        profileUsername: 'river',
        status: { kind: 'disconnected' as const },
        unread: 0,
      }
      useAppStore.setState({ connectOpen: false, servers: [saved], selectedServerId: saved.id })
      const direct = action === 'Connect as river'
      if (direct) vi.mocked(connect).mockRejectedValueOnce({ fingerprint: metadata.fingerprint })
      vi.mocked(connect).mockResolvedValue({
        serverId: saved.id,
        label: saved.label,
        status: { kind: 'connected' },
      })
      vi.mocked(probeServer).mockResolvedValue({
        ...metadata,
        previousFingerprint: '00'.repeat(32),
        capabilities: ['profileSignIn'],
      })
      render(
        <>
          <ServerHome />
          <ConnectDialog />
        </>,
      )
      fireEvent.click(screen.getByRole('button', { name: action }))
      await screen.findByRole('heading', { name: 'Server certificate changed' })
      expect(connect).toHaveBeenCalledTimes(direct ? 1 : 0)
      fireEvent.click(screen.getByRole('checkbox', { name: /I compared/ }))
      fireEvent.click(screen.getByRole('button', { name: 'Replace trusted certificate' }))
      if (direct) {
        await waitFor(() => expect(useAppStore.getState().connectOpen).toBe(false))
        expect(connect).toHaveBeenCalledTimes(2)
        expect(vi.mocked(connect).mock.calls[1]).toEqual(vi.mocked(connect).mock.calls[0])
        expect(useAppStore.getState().servers[0]?.status.kind).toBe('connected')
      } else {
        await screen.findByLabelText('Password')
        expect(connect).not.toHaveBeenCalled()
        expect(screen.queryByRole('button', { name: 'Back' })).toBeNull()
      }
    },
  )
  it.each(['success', 'expired session'] as const)(
    'keeps the selected server and sign-in dialog when a late reconnect returns %s',
    async (outcome) => {
      const saved = {
        id: 'saved',
        host: 'saved.example',
        label: 'Saved',
        port: 5781,
        httpsPort: 8443,
        profileUsername: outcome === 'success' ? 'river' : undefined,
        unread: 4,
        status: { kind: 'disconnected' as const },
      }
      const other = { ...saved, id: 'other', host: 'other.example' }
      useAppStore.setState({
        connectOpen: false,
        servers: [saved, other],
        selectedServerId: saved.id,
      })
      let finish!: () => void
      vi.mocked(connect).mockImplementation(
        () =>
          new Promise((resolve, reject) => {
            finish = () => {
              if (outcome === 'success')
                resolve({ serverId: saved.id, label: 'Friends', status: { kind: 'connected' } })
              else reject({ code: 'server_1' })
            }
          }),
      )
      render(<ServerHome />)
      fireEvent.click(
        screen.getByRole('button', {
          name: outcome === 'success' ? 'Connect as river' : 'Connect to server',
        }),
      )
      act(() => {
        if (outcome === 'success') useAppStore.getState().selectServer(other.id)
        // The user can open Add server from the rail while a connection is pending.
        useAppStore.getState().setConnectOpen(true)
      })
      await act(async () => {
        finish()
      })
      const app = useAppStore.getState()
      expect(app.connectOpen).toBe(true)
      expect(app.connectServer).toBeNull()
      expect(app.selectedServerId).toBe(outcome === 'success' ? other.id : saved.id)
      expect(app.servers[0]).toEqual(
        outcome === 'success'
          ? { ...saved, label: 'Friends', status: { kind: 'connected' } }
          : saved,
      )
    },
  )
  it('does not send credentials before explicit trust and submits invite registration', async () => {
    await discover()
    expect(connect).not.toHaveBeenCalled()
    expect(approveFingerprint).not.toHaveBeenCalled()
    fireEvent.click(screen.getByRole('checkbox', { name: /I compared/ }))
    fireEvent.click(screen.getByRole('button', { name: 'Trust this server' }))
    await screen.findByLabelText('Username')
    expect(approveFingerprint).toHaveBeenCalledWith({
      host: 'friends.example',
      port: 5781,
      fingerprint: metadata.fingerprint,
    })
    fireEvent.change(screen.getByLabelText('Username'), { target: { value: 'friend' } })
    fireEvent.change(screen.getByLabelText('Password'), {
      target: { value: 'a unique passphrase' },
    })
    fireEvent.change(screen.getByLabelText('Invite code'), { target: { value: 'invite' } })
    vi.mocked(connect).mockResolvedValue({
      serverId: '[friends.example]:5781',
      label: 'Friends',
      status: { kind: 'connected' },
    })
    fireEvent.click(screen.getByRole('button', { name: 'Create account and join' }))
    await waitFor(() => expect(useAppStore.getState().connectOpen).toBe(false))
    expect(connect).toHaveBeenCalledWith(
      expect.objectContaining({ mode: 'register', inviteCode: 'invite', username: 'friend' }),
    )
  })
  it('shows the invitation identity and fetches its logo only after certificate approval', async () => {
    vi.mocked(probeServer).mockResolvedValue({ ...metadata, hasPublicIcon: true })
    vi.mocked(getPublicServerIcon).mockResolvedValue('data:image/png;base64,AA==')
    await discover()
    expect(getPublicServerIcon).not.toHaveBeenCalled()
    fireEvent.click(screen.getByRole('checkbox', { name: /I compared/ }))
    fireEvent.click(screen.getByRole('button', { name: 'Trust this server' }))
    expect(await screen.findByText('friends.example:5781')).toBeVisible()
    expect(screen.getByText('Friends')).toBeVisible()
    expect(screen.getByLabelText('Invite code')).toBeVisible()
    await waitFor(() =>
      expect(document.querySelector('.server-preview img')).toHaveAttribute(
        'src',
        'data:image/png;base64,AA==',
      ),
    )
    fireEvent.error(document.querySelector('.server-preview img')!)
    expect(screen.getByText('F')).toBeVisible()
  })
  it('shows initials when the server has no public icon', async () => {
    await trust()
    expect(screen.getByText('F')).toBeVisible()
    expect(getPublicServerIcon).not.toHaveBeenCalled()
  })
  it('shows both fingerprints and requires explicit replacement on certificate change', async () => {
    vi.mocked(probeServer).mockResolvedValue({ ...metadata, previousFingerprint: 'cd'.repeat(32) })
    await discover()
    expect(screen.getByText('Server certificate changed')).toBeInTheDocument()
    expect(screen.getByText(/intercepting/)).toBeInTheDocument()
    expect(approveFingerprint).not.toHaveBeenCalled()
    fireEvent.click(screen.getByRole('button', { name: 'Replace trusted certificate' }))
    expect(screen.getByRole('checkbox')).toHaveFocus()
    expect(approveFingerprint).not.toHaveBeenCalled()
    fireEvent.click(screen.getByRole('checkbox'))
    fireEvent.click(screen.getByRole('button', { name: 'Replace trusted certificate' }))
    await screen.findByLabelText('Username')
    expect(approveFingerprint).toHaveBeenCalledTimes(1)
  })
  it('maps login errors and clears the failed password', async () => {
    await trust()
    fireEvent.click(screen.getByRole('button', { name: 'Sign in with username and password' }))
    fireEvent.change(screen.getByLabelText('Username'), { target: { value: 'friend' } })
    fireEvent.change(screen.getByLabelText('Password'), { target: { value: 'wrong-password' } })
    vi.mocked(connect).mockRejectedValue({ code: 'server_1', message: 'internal detail' })
    fireEvent.click(screen.getByRole('button', { name: 'Sign in' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('not accepted')
    expect(screen.getByLabelText('Password')).toHaveValue('')
    expect(useAppStore.getState().servers).toHaveLength(0)
  })
  it.each(['password', 'profile'])(
    'rediscovers identity and capabilities when the certificate changes during %s sign-in',
    async (method) => {
      const profile = method === 'profile'
      if (profile) {
        vi.mocked(getLocalProfile).mockResolvedValue('Tommy')
        vi.mocked(probeServer).mockResolvedValue({ ...metadata, capabilities: ['profileSignIn'] })
      }
      await trust()
      if (!profile) {
        fireEvent.click(screen.getByRole('button', { name: 'Sign in with username and password' }))
        fireEvent.change(screen.getByLabelText('Username'), { target: { value: 'friend' } })
        fireEvent.change(screen.getByLabelText('Password'), { target: { value: 'a password' } })
      }
      const fingerprint = 'cd'.repeat(32)
      vi.mocked(connect).mockRejectedValue({ fingerprint })
      vi.mocked(probeServer).mockResolvedValue({
        ...metadata,
        name: 'New community',
        previousFingerprint: metadata.fingerprint,
        fingerprint,
      })
      fireEvent.click(
        screen.getByRole('button', { name: profile ? 'Join with profile' : 'Sign in' }),
      )
      await screen.findByRole('heading', { name: 'Server certificate changed' })
      expect(screen.queryByText('Friends')).not.toBeInTheDocument()
      fireEvent.click(screen.getByRole('checkbox', { name: /I compared/ }))
      fireEvent.click(screen.getByRole('button', { name: 'Replace trusted certificate' }))
      expect(await screen.findByText('New community')).toBeVisible()
      expect(screen.getByLabelText('Password')).toHaveValue('')
      expect(screen.queryByRole('button', { name: 'Join with profile' })).toBeNull()
      expect(connect).toHaveBeenCalledTimes(1)
    },
  )
  it('rejects invalid registration without invoking the bridge', async () => {
    await trust()
    fireEvent.change(screen.getByLabelText('Username'), { target: { value: 'UPPER' } })
    fireEvent.change(screen.getByLabelText('Password'), { target: { value: 'long-enough' } })
    fireEvent.change(screen.getByLabelText('Invite code'), { target: { value: 'invite' } })
    fireEvent.click(screen.getByRole('button', { name: 'Create account and join' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('lowercase')
    expect(connect).not.toHaveBeenCalled()
  })
  it.each([
    ['open', true],
    ['closed', false],
  ])('uses the registration policy advertised as %s', async (registrationMode, register) => {
    vi.mocked(probeServer).mockResolvedValue({
      ...metadata,
      registrationMode: String(registrationMode),
      trusted: true,
    })
    await discover()
    expect(screen.queryByLabelText('Invite code')).toBeNull()
    expect(
      screen.getByRole('button', {
        name: register ? 'Create account and join' : 'Sign in',
      }),
    ).toBeEnabled()
    if (!register) expect(screen.queryByRole('button', { name: 'Create an account' })).toBeNull()
  })
  it('keeps the username and focuses the rejected invite after clearing the password', async () => {
    await trust()
    fireEvent.change(screen.getByLabelText('Username'), { target: { value: 'friend' } })
    fireEvent.change(screen.getByLabelText('Password'), { target: { value: 'long-enough' } })
    fireEvent.change(screen.getByLabelText('Invite code'), { target: { value: 'old' } })
    vi.mocked(connect).mockRejectedValue({ code: 'server_4', message: 'invite is not valid' })
    fireEvent.click(screen.getByRole('button', { name: 'Create account and join' }))
    await screen.findByRole('alert')
    expect(screen.getByLabelText('Invite code')).toHaveAccessibleDescription(/new code/)
    await waitFor(() => expect(screen.getByLabelText('Invite code')).toHaveFocus())
    expect(screen.getByLabelText('Password')).toHaveValue('')
    expect(screen.getByLabelText('Username')).toHaveValue('friend')
  })
  it('ignores late discovery responses after the address changes', async () => {
    let finish!: (value: typeof metadata) => void
    vi.mocked(probeServer).mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finish = resolve
        }),
    )
    render(<ConnectDialog />)
    fireEvent.change(screen.getByLabelText('Server address or invitation'), {
      target: { value: 'old.example' },
    })
    expect(probeServer).not.toHaveBeenCalled()
    fireEvent.click(screen.getByRole('button', { name: 'Find server' }))
    await waitFor(() => expect(probeServer).toHaveBeenCalled())
    fireEvent.change(screen.getByLabelText('Server address or invitation'), {
      target: { value: '' },
    })
    await act(async () => finish(metadata))
    expect(screen.queryByRole('checkbox')).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Find server' })).toBeEnabled()
  })
  it('validates addresses, IPv6, ports and password byte limits', () => {
    expect(parseAddress('host')).toEqual({ host: 'host', port: 443, httpsPort: 443 })
    expect(parseAddress('ss://[::1]:9000', '9443')).toEqual({
      host: '::1',
      port: 9000,
      httpsPort: 9443,
    })
    for (const value of ['https://host', 'host:0', 'host:65536', 'host/path', 'user@host', '::1'])
      expect(() => parseAddress(value)).toThrow()
    expect(accountErrors('friend', 'é'.repeat(65), true, false, '').password).toContain('128 bytes')
  })
  it('keeps keyboard focus within the dialog and focuses each new step', async () => {
    const geometry = vi
      .spyOn(HTMLElement.prototype, 'getClientRects')
      .mockReturnValue({ length: 1 } as DOMRectList)
    try {
      await discover()
      expect(screen.getByRole('heading', { name: 'Check the server fingerprint' })).toHaveFocus()
      fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Tab', shiftKey: true })
      expect(screen.getByRole('button', { name: 'Back' })).toHaveFocus()
      fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Tab' })
      expect(screen.getByRole('button', { name: 'Close' })).toHaveFocus()
      fireEvent.click(screen.getByRole('checkbox', { name: /I compared/ }))
      fireEvent.click(screen.getByRole('button', { name: 'Trust this server' }))
      await waitFor(() => expect(screen.getByLabelText('Username')).toHaveFocus())
    } finally {
      geometry.mockRestore()
    }
  })
  it('skips inputs inside collapsed advanced options during keyboard navigation', () => {
    const geometry = vi
      .spyOn(HTMLElement.prototype, 'getClientRects')
      .mockReturnValue({ length: 1 } as DOMRectList)
    try {
      render(<ConnectDialog />)
      expect(screen.getByLabelText('Server address or invitation')).toHaveFocus()
      fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Tab' })
      expect(screen.getByText('Advanced connection options')).toHaveFocus()
      fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Tab' })
      expect(screen.getByRole('button', { name: 'Find server' })).toHaveFocus()
    } finally {
      geometry.mockRestore()
    }
  })
  it('restores focus to the invoking control when closed', () => {
    const opener = document.createElement('button')
    document.body.append(opener)
    opener.focus()
    render(<ConnectDialog />)
    fireEvent.click(screen.getByRole('button', { name: 'Close' }))
    expect(opener).toHaveFocus()
    opener.remove()
  })
})

it('uses domain validation without asking for a fingerprint', async () => {
  vi.mocked(probeServer).mockResolvedValue({ ...metadata, publicCertificate: true, trusted: true })
  await discover()
  expect(screen.getByText(/Verified domain certificate/)).toBeInTheDocument()
  expect(screen.getByLabelText('Password')).toBeInTheDocument()
  expect(approveFingerprint).not.toHaveBeenCalled()
})

it('explicitly switches a legacy pin only through the validated domain action', async () => {
  vi.mocked(enablePublicCertificate).mockResolvedValue({
    ...metadata,
    publicCertificate: true,
    trusted: true,
  })
  render(<ConnectDialog />)
  fireEvent.change(screen.getByLabelText('Server address or invitation'), {
    target: { value: 'friends.example:443' },
  })
  fireEvent.click(screen.getByText('Advanced connection options'))
  fireEvent.click(screen.getByRole('button', { name: 'Use domain certificate validation' }))
  await screen.findByText(/Verified domain certificate/)
  expect(enablePublicCertificate).toHaveBeenCalledWith({
    host: 'friends.example',
    port: 443,
    httpsPort: 443,
  })
  expect(approveFingerprint).not.toHaveBeenCalled()
  expect(connect).not.toHaveBeenCalled()
})

it('keeps a failed domain switch out of the login step', async () => {
  vi.mocked(enablePublicCertificate).mockRejectedValue({ message: 'Certificate validation failed' })
  render(<ConnectDialog />)
  fireEvent.change(screen.getByLabelText('Server address or invitation'), {
    target: { value: 'friends.example:443' },
  })
  fireEvent.click(screen.getByText('Advanced connection options'))
  fireEvent.click(screen.getByRole('button', { name: 'Use domain certificate validation' }))
  await screen.findByText('Certificate validation failed')
  expect(screen.queryByLabelText('Password')).not.toBeInTheDocument()
  fireEvent.click(screen.getByRole('button', { name: 'Retry domain validation' }))
  await screen.findByText('Certificate validation failed')
  expect(enablePublicCertificate).toHaveBeenCalledTimes(2)
  expect(probeServer).not.toHaveBeenCalled()
  expect(approveFingerprint).not.toHaveBeenCalled()
  expect(connect).not.toHaveBeenCalled()
})

it('creates a named profile before choosing a server', async () => {
  vi.mocked(createLocalProfile).mockResolvedValue('Tommy')
  render(<ConnectDialog />)
  fireEvent.click(await screen.findByRole('button', { name: 'Create a local profile' }))
  fireEvent.click(screen.getByRole('button', { name: 'Create profile' }))
  expect(await screen.findByRole('alert')).toHaveTextContent('Choose a profile name')
  fireEvent.change(screen.getByLabelText('Profile name'), { target: { value: ' Tommy ' } })
  fireEvent.click(screen.getByRole('button', { name: 'Create profile' }))
  await screen.findByLabelText('Server address or invitation')
  expect(createLocalProfile).toHaveBeenCalledWith('Tommy')
  expect(screen.queryByRole('button', { name: 'Create a local profile' })).toBeNull()
  expect(connect).not.toHaveBeenCalled()
})

it('joins with a profile after trust and keeps the profile available when an invite is refused', async () => {
  vi.mocked(getLocalProfile).mockResolvedValue('Tommy')
  vi.mocked(probeServer).mockResolvedValue({ ...metadata, capabilities: ['profileSignIn'] })
  await discover()
  expect(connect).not.toHaveBeenCalled()
  fireEvent.click(screen.getByRole('checkbox', { name: /I compared/ }))
  fireEvent.click(screen.getByRole('button', { name: 'Trust this server' }))
  expect(await screen.findByLabelText('Username')).toHaveValue('tommy')
  expect(screen.queryByLabelText('Password')).toBeNull()
  vi.mocked(connect).mockRejectedValueOnce({ code: 'server_4', message: 'Invalid invite' })
  fireEvent.change(screen.getByLabelText('Invite code'), { target: { value: 'old' } })
  fireEvent.click(screen.getByRole('button', { name: 'Join with profile' }))
  expect(await screen.findByRole('alert')).toHaveTextContent('new code')
  await waitFor(() => expect(screen.getByLabelText('Invite code')).toHaveFocus())
  vi.mocked(connect).mockResolvedValue({
    serverId: 'friends.example:5781',
    label: 'Friends',
    status: { kind: 'connected' },
  })
  fireEvent.change(screen.getByLabelText('Invite code'), { target: { value: 'new' } })
  fireEvent.click(screen.getByRole('button', { name: 'Join with profile' }))
  await waitFor(() => expect(useAppStore.getState().connectOpen).toBe(false))
  expect(connect).toHaveBeenLastCalledWith(
    expect.objectContaining({
      mode: 'profile',
      username: 'tommy',
      password: '',
      inviteCode: 'new',
    }),
  )
})

it('keeps an existing server account reachable on a profile-capable server', async () => {
  vi.mocked(probeServer).mockResolvedValue({
    ...metadata,
    trusted: true,
    capabilities: ['profileSignIn'],
  })
  await discover()
  await screen.findByRole('heading', { name: 'Join with a local profile' })
  fireEvent.click(screen.getByRole('button', { name: 'Sign in with username and password' }))
  expect(screen.getByLabelText('Password')).toBeInTheDocument()
  expect(screen.getByRole('button', { name: 'Sign in' })).toBeInTheDocument()
  expect(createLocalProfile).not.toHaveBeenCalled()
})

it('lets a returning profile sign in to an invite-only server without another code', async () => {
  vi.mocked(getLocalProfile).mockResolvedValue('Tommy')
  vi.mocked(probeServer).mockResolvedValue({
    ...metadata,
    trusted: true,
    capabilities: ['profileSignIn'],
  })
  vi.mocked(connect).mockResolvedValue({
    serverId: 'friends.example:5781',
    label: 'Friends',
    status: { kind: 'connected' },
  })
  await discover()
  expect(screen.getByLabelText('Invite code')).not.toBeRequired()
  fireEvent.click(screen.getByRole('button', { name: 'Join with profile' }))
  await waitFor(() => expect(useAppStore.getState().connectOpen).toBe(false))
  expect(connect).toHaveBeenCalledWith(
    expect.objectContaining({ mode: 'profile', inviteCode: '', password: '' }),
  )
})

it('signs in with an existing profile on a closed server without requesting registration details', async () => {
  vi.mocked(getLocalProfile).mockResolvedValue('Tommy')
  vi.mocked(probeServer).mockResolvedValue({
    ...metadata,
    trusted: true,
    capabilities: ['profileSignIn'],
    registrationMode: 'closed',
  })
  vi.mocked(connect).mockRejectedValue({ code: 'server_1' })
  await discover()
  await screen.findByRole('heading', { name: 'Sign in to Friends' })
  expect(screen.queryByLabelText('Username')).toBeNull()
  expect(screen.queryByLabelText('Invite code')).toBeNull()
  fireEvent.click(screen.getByRole('button', { name: 'Sign in with profile' }))
  expect(await screen.findByRole('alert')).toHaveTextContent('declined your profile')
  expect(connect).toHaveBeenCalledTimes(1)
  expect(connect).toHaveBeenCalledWith(
    expect.objectContaining({ mode: 'profile', username: '', inviteCode: '' }),
  )
  fireEvent.click(screen.getByRole('button', { name: 'Sign in with username and password' }))
  expect(screen.getByLabelText('Password')).toBeVisible()
  expect(screen.queryByRole('button', { name: 'Create an account' })).toBeNull()
})
