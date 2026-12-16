import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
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
import { ProfileSettings } from '../profile/ProfileSettings'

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
  capabilities: ['profileSignIn'] as string[],
  fingerprint: 'ab'.repeat(32),
  previousFingerprint: null,
  trusted: false,
  publicCertificate: false,
}

beforeEach(() => {
  vi.resetAllMocks()
  vi.mocked(getLocalProfile).mockResolvedValue('Tommy')
  HTMLDialogElement.prototype.showModal = function () {
    this.setAttribute('open', '')
  }
  HTMLDialogElement.prototype.close = function () {
    this.removeAttribute('open')
  }
  useAppStore.setState({
    connectOpen: true,
    connectServer: null,
    pickerIntent: null,
    reconnectAfterTrust: false,
    servers: [],
    selectedServerId: null,
  })
  vi.mocked(probeServer).mockResolvedValue(metadata)
  vi.mocked(approveFingerprint).mockResolvedValue()
  vi.mocked(getSnapshot).mockResolvedValue({ servers: [] })
})
afterEach(() => {
  cleanup()
  vi.unstubAllGlobals()
})

function deferred<T>() {
  let resolve!: (value: T) => void
  let reject!: (error: unknown) => void
  const promise = new Promise<T>((yes, no) => {
    resolve = yes
    reject = no
  })
  return { promise, resolve, reject }
}

async function open() {
  render(<ConnectDialog />)
  return screen.findByLabelText('Server address or invitation')
}
async function discover() {
  fireEvent.change(await open(), {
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
  await screen.findByLabelText(/^Username on /)
}
describe('onboarding', () => {
  function paste(text: string) {
    fireEvent.paste(screen.getByLabelText('Server address or invitation'), {
      clipboardData: { getData: () => text },
    })
  }
  it('replaces invitation details together and keeps the guest in control of trust and joining', async () => {
    vi.mocked(getLocalProfile).mockResolvedValue('River')
    await open()
    const first =
      'Join Old on Sideband\r\nOpen Sideband, add this server and create an account with the code below.\r\n\r\nServer: [2001:db8::4]:5781\r\nAdvanced HTTPS port: 8443\r\nInvite code: Old-Code'
    paste(first)
    expect(screen.getByLabelText('Server address or invitation')).toHaveValue('[2001:db8::4]:5781')
    expect(screen.getByLabelText('HTTPS port')).toHaveValue('8443')
    expect(probeServer).not.toHaveBeenCalled()
    expect(connect).not.toHaveBeenCalled()
    paste('Server: friends.example:9433\nInvite code: New-Code')
    expect(screen.getByLabelText('HTTPS port')).toHaveValue('')
    expect(screen.getByText('Invitation code included')).toBeVisible()
    expect(screen.queryByText('New-Code')).toBeNull()
    fireEvent.change(screen.getByLabelText('HTTPS port'), { target: { value: '8444' } })
    expect(screen.queryByText('Invitation code included')).toBeNull()
    paste('Server: friends.example:9433\nAdvanced HTTPS port: 8444\nInvite code: New-Code')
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
    vi.mocked(connect).mockResolvedValueOnce({
      serverId: 'friends.example:9433',
      label: 'Friends',
      status: { kind: 'connected' },
    })
    fireEvent.click(screen.getByRole('button', { name: 'Join with profile' }))
    expect(connect).toHaveBeenCalledWith({
      ...address,
      username: 'river',
      mode: 'profile',
      inviteCode: 'New-Code',
    })
    await waitFor(() => expect(useAppStore.getState().connectOpen).toBe(false))
  })
  it('clears the pasted code and HTTPS override when the guest enters a different address', async () => {
    vi.mocked(probeServer).mockResolvedValue({ ...metadata, trusted: true })
    await open()
    paste('Server: first.example\nAdvanced HTTPS port: 8443\nInvite code: FIRST')
    fireEvent.change(screen.getByLabelText('Server address or invitation'), {
      target: { value: 'other.example' },
    })
    fireEvent.click(screen.getByRole('button', { name: 'Find server' }))
    expect(probeServer).toHaveBeenCalledWith({ host: 'other.example', port: 443, httpsPort: 443 })
    expect(await screen.findByLabelText('Invite code')).toHaveValue('')
  })
  it('handles an incomplete invitation without applying partial or stale details', async () => {
    await open()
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
        inviteCode: '',
      })
      await screen.findByRole('heading', {
        name: username ? 'Server certificate changed' : 'Join Friends',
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
        expect(await screen.findByRole('button', { name: 'Connect as river' })).toBeEnabled()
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
  it('sends no proof before explicit trust and joins with the invitation', async () => {
    await discover()
    expect(connect).not.toHaveBeenCalled()
    expect(approveFingerprint).not.toHaveBeenCalled()
    fireEvent.click(screen.getByRole('checkbox', { name: /I compared/ }))
    fireEvent.click(screen.getByRole('button', { name: 'Trust this server' }))
    await screen.findByLabelText(/^Username on /)
    expect(approveFingerprint).toHaveBeenCalledWith({
      host: 'friends.example',
      port: 5781,
      fingerprint: metadata.fingerprint,
    })
    expect(screen.queryByLabelText('Password')).toBeNull()
    fireEvent.change(screen.getByLabelText(/^Username on /), { target: { value: 'friend' } })
    fireEvent.change(screen.getByLabelText('Invite code'), { target: { value: 'invite' } })
    vi.mocked(connect).mockResolvedValue({
      serverId: '[friends.example]:5781',
      label: 'Friends',
      status: { kind: 'connected' },
    })
    fireEvent.click(screen.getByRole('button', { name: 'Join with profile' }))
    await waitFor(() => expect(useAppStore.getState().connectOpen).toBe(false))
    expect(connect).toHaveBeenCalledWith(
      expect.objectContaining({
        mode: 'profile',
        inviteCode: 'invite',
        username: 'friend',
      }),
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
    await screen.findByLabelText(/^Username on /)
    expect(approveFingerprint).toHaveBeenCalledTimes(1)
  })
  it('reports a declined profile without saving the server', async () => {
    await trust()
    vi.mocked(connect).mockRejectedValue({ code: 'server_1', message: 'internal detail' })
    fireEvent.click(screen.getByRole('button', { name: 'Join with profile' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('declined your profile')
    expect(screen.getByLabelText(/^Username on /)).toHaveValue('tommy')
    expect(useAppStore.getState().servers).toHaveLength(0)
  })
  it('submits one join when Enter repeats before the pending state renders', async () => {
    await trust()
    const request = deferred<Awaited<ReturnType<typeof connect>>>()
    vi.mocked(connect).mockReturnValue(request.promise)
    const form = screen.getByRole('button', { name: 'Join with profile' }).closest('form')!
    act(() => {
      fireEvent.submit(form)
      fireEvent.submit(form)
    })
    expect(connect).toHaveBeenCalledTimes(1)
    await act(async () => request.reject({ code: 'server_1' }))
    expect(screen.getByRole('button', { name: 'Join with profile' })).toBeEnabled()
  })
  it('rediscovers identity and capabilities when the certificate changes during sign-in', async () => {
    await trust()
    const fingerprint = 'cd'.repeat(32)
    vi.mocked(connect).mockRejectedValue({ fingerprint })
    vi.mocked(probeServer).mockResolvedValue({
      ...metadata,
      name: 'New community',
      previousFingerprint: metadata.fingerprint,
      fingerprint,
    })
    fireEvent.click(screen.getByRole('button', { name: 'Join with profile' }))
    await screen.findByRole('heading', { name: 'Server certificate changed' })
    expect(screen.queryByText('Friends')).not.toBeInTheDocument()
    fireEvent.click(screen.getByRole('checkbox', { name: /I compared/ }))
    fireEvent.click(screen.getByRole('button', { name: 'Replace trusted certificate' }))
    expect(await screen.findByText('New community')).toBeVisible()
    expect(screen.getByLabelText('Username on New community')).toBeVisible()
    expect(connect).toHaveBeenCalledTimes(1)
  })
  it('rejects an invalid username without invoking the bridge', async () => {
    await trust()
    fireEvent.change(screen.getByLabelText(/^Username on /), { target: { value: 'UPPER' } })
    fireEvent.change(screen.getByLabelText('Invite code'), { target: { value: 'invite' } })
    fireEvent.click(screen.getByRole('button', { name: 'Join with profile' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('lowercase')
    expect(connect).not.toHaveBeenCalled()
  })
  it('names the server on the username field and in its empty error', async () => {
    await trust()
    fireEvent.change(screen.getByLabelText('Username on Friends'), { target: { value: '' } })
    fireEvent.change(screen.getByLabelText('Invite code'), { target: { value: 'invite' } })
    fireEvent.click(screen.getByRole('button', { name: 'Join with profile' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('Enter your username on Friends.')
    expect(connect).not.toHaveBeenCalled()
  })
  it('flags a disallowed username character while typing and clears it once fixed', async () => {
    await trust()
    const username = screen.getByLabelText(/^Username on /)
    fireEvent.change(username, { target: { value: 'to' } })
    expect(screen.queryByRole('alert')).toBeNull()
    fireEvent.change(username, { target: { value: 'Tommy' } })
    expect(screen.getByRole('alert')).toHaveTextContent('lowercase')
    expect(username).toBeInvalid()
    fireEvent.change(username, { target: { value: 'tommy' } })
    expect(screen.queryByRole('alert')).toBeNull()
    expect(username).toBeValid()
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
        name: register ? 'Join with profile' : 'Sign in with profile',
      }),
    ).toBeEnabled()
    if (!register) expect(screen.queryByLabelText(/^Username on /)).toBeNull()
  })
  it('keeps the username and focuses the rejected invite', async () => {
    await trust()
    fireEvent.change(screen.getByLabelText(/^Username on /), { target: { value: 'friend' } })
    fireEvent.change(screen.getByLabelText('Invite code'), { target: { value: 'old' } })
    vi.mocked(connect).mockRejectedValue({ code: 'server_4', message: 'invite is not valid' })
    fireEvent.click(screen.getByRole('button', { name: 'Join with profile' }))
    await screen.findByRole('alert')
    expect(screen.getByLabelText('Invite code')).toHaveAccessibleDescription(/new code/)
    await waitFor(() => expect(screen.getByLabelText('Invite code')).toHaveFocus())
    expect(screen.getByLabelText(/^Username on /)).toHaveValue('friend')
  })
  it.each(['profile_locked', 'profile_key_missing', 'profile_cancelled', 'profile_unavailable'])(
    'reopens the same destination only on request after %s during join',
    async (code) => {
      await trust()
      fireEvent.change(screen.getByLabelText(/^Username on /), { target: { value: 'tuesday' } })
      fireEvent.change(screen.getByLabelText('Invite code'), { target: { value: 'invite' } })
      vi.mocked(connect).mockRejectedValueOnce({ code, message: 'Restore access to your keyring.' })
      fireEvent.click(screen.getByRole('button', { name: 'Join with profile' }))
      await screen.findByRole('heading', { name: 'Sideband can’t open your profile' })
      expect(getLocalProfile).toHaveBeenCalledTimes(1)
      fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
      expect(await screen.findByLabelText('Username on Friends')).toHaveValue('tuesday')
      expect(screen.getByLabelText('Invite code')).toHaveValue('invite')
      expect(probeServer).toHaveBeenCalledTimes(1)
      expect(connect).toHaveBeenCalledTimes(1)
      expect(createLocalProfile).not.toHaveBeenCalled()
    },
  )
  it('ignores late discovery responses after the address changes', async () => {
    let finish!: (value: typeof metadata) => void
    vi.mocked(probeServer).mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finish = resolve
        }),
    )
    fireEvent.change(await open(), {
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
    expect(screen.getByRole('button', { name: 'Find server' })).toBeDisabled()
  })
  it.each([false, true])(
    'cancels certificate review without writing the pin (replacement %s)',
    async (changed) => {
      vi.mocked(probeServer).mockResolvedValue({
        ...metadata,
        previousFingerprint: changed ? 'cd'.repeat(32) : null,
      })
      await discover()
      fireEvent.click(screen.getByRole('checkbox', { name: /I compared/ }))
      fireEvent(screen.getByRole('dialog'), new Event('cancel', { cancelable: true }))
      if (!changed) {
        expect(screen.getByLabelText('Server address or invitation')).toHaveFocus()
        fireEvent(screen.getByRole('dialog'), new Event('cancel', { cancelable: true }))
      }
      expect(useAppStore.getState().connectOpen).toBe(false)
      expect(approveFingerprint).not.toHaveBeenCalled()
      expect(enablePublicCertificate).not.toHaveBeenCalled()
      expect(connect).not.toHaveBeenCalled()
    },
  )

  it.each([
    { conflict: false, remember: false },
    { conflict: true, remember: false },
    { conflict: true, remember: true },
  ])(
    'connects the chosen member once with conflict=$conflict remember=$remember',
    async ({ conflict, remember }) => {
      const invoke = vi.fn(async (command: string) => {
        if (command !== 'server_profile_choices') return null
        return {
          profiles: [
            { id: 'primary', name: 'Tommy', photo: null, username: 'river' },
            { id: 'studio', name: 'Studio', photo: null, username: 'desk' },
          ],
          revision: 'observed',
          defaultId: null,
          unavailable: false,
          unavailableName: null,
          conflict,
        }
      })
      vi.stubGlobal('__TAURI_INTERNALS__', { invoke })
      vi.mocked(probeServer).mockResolvedValue({ ...metadata, trusted: true })
      vi.mocked(connect).mockRejectedValue({ code: 'membership_changed' })
      await discover()
      expect(invoke).toHaveBeenCalledWith(
        'server_profile_choices',
        { host: 'friends.example', port: 5781 },
        undefined,
      )
      expect(!!screen.queryByText(/remembered different profiles/)).toBe(conflict)
      expect(connect).not.toHaveBeenCalled()
      if (remember)
        fireEvent.click(screen.getByRole('checkbox', { name: 'Remember for this server' }))
      fireEvent.click(screen.getByRole('button', { name: /Studio\s*@desk/ }))
      await screen.findByRole('heading', { name: 'Friends declined sign-in' })
      expect(connect).toHaveBeenCalledTimes(1)
      expect(connect).toHaveBeenCalledWith({
        host: 'friends.example',
        port: 5781,
        httpsPort: 5781,
        profileId: 'studio',
        mode: 'linkedProfile',
        username: '',
        inviteCode: '',
        ...(remember ? { rememberRevision: 'observed' } : {}),
      })
      fireEvent.click(screen.getByRole('button', { name: 'Choose a profile' }))
      expect(screen.queryByRole('checkbox')).toBeNull()
      expect(screen.getByRole('button', { name: /Tommy\s*@river/ })).toBeVisible()
      expect(connect).toHaveBeenCalledTimes(1)
    },
  )

  it('keeps one Remember control and a per-profile username on Back with multiple new profiles', async () => {
    const profiles = [
      { id: 'primary', name: 'Tommy', photo: null, username: null },
      { id: 'studio', name: 'Studio', photo: null, username: null },
    ]
    vi.stubGlobal('__TAURI_INTERNALS__', {
      invoke: async (command: string) =>
        command === 'server_profile_choices' ? { profiles, revision: 'choices' } : null,
    })
    vi.mocked(probeServer).mockResolvedValue({ ...metadata, trusted: true })
    vi.mocked(connect).mockRejectedValue({ code: 'server_4', message: 'Invalid invite' })
    await discover()
    const choose = () => fireEvent.click(screen.getByRole('button', { name: /Studio/ }))
    expect(screen.queryByRole('checkbox')).toBeNull()
    choose()
    const username = screen.getByLabelText('Username on Friends')
    expect(username).toHaveValue('studio')
    fireEvent.change(username, { target: { value: 'new_studio' } })
    fireEvent.click(screen.getByRole('button', { name: 'Back' }))
    fireEvent.click(screen.getByRole('button', { name: /Tommy/ }))
    expect(screen.getByLabelText('Username on Friends')).toHaveValue('tommy')
    fireEvent.click(screen.getByRole('button', { name: 'Back' }))
    choose()
    expect(screen.getByLabelText('Username on Friends')).toHaveValue('new_studio')
    fireEvent.click(screen.getByRole('checkbox', { name: 'Remember this profile for Friends' }))
    expect(connect).not.toHaveBeenCalled()
    fireEvent.click(screen.getByRole('button', { name: 'Join with profile' }))
    await screen.findByRole('alert')
    expect(connect).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({
        profileId: 'studio',
        username: 'new_studio',
        rememberRevision: 'choices',
      }),
    )
  })

  it('keeps the invitation through a completed restore for a new membership', async () => {
    let restored = false
    vi.mocked(getLocalProfile).mockResolvedValue(null)
    vi.mocked(probeServer).mockResolvedValue({ ...metadata, trusted: true })
    vi.mocked(connect).mockRejectedValueOnce({ code: 'server_4', message: 'Invalid invite' })
    const invoke = vi.fn(async (command: string) => {
      switch (command) {
        case 'server_profile_choices':
          return {
            profiles: restored
              ? [{ id: 'primary', name: 'River', photo: null, username: null }]
              : [],
            revision: restored ? 'restored' : 'empty',
          }
        case 'choose_profile_backup':
          return { id: 'example-file', filename: 'Example.sideband-backup' }
        case 'restore_profile_backup':
          restored = true
          return 'River'
        default:
          return null
      }
    })
    vi.stubGlobal('__TAURI_INTERNALS__', { invoke })
    await open()
    paste('Server: friends.example:5781\nAdvanced HTTPS port: 8443\nInvite code: Example')
    fireEvent.click(screen.getByRole('button', { name: 'Find server' }))
    fireEvent.click(await screen.findByRole('button', { name: 'I already have a profile' }))
    fireEvent.click(screen.getByRole('button', { name: 'Restore from backup' }))
    await screen.findByText(/friends.example:5781 · Invitation ready/)
    fireEvent.click(screen.getByRole('button', { name: 'Choose a backup file…' }))
    fireEvent.change(await screen.findByLabelText('Recovery key'), {
      target: { value: 'test words' },
    })
    fireEvent.click(screen.getByRole('button', { name: 'Restore profile' }))
    const success = await screen.findByRole('region', { name: 'Welcome back, River' })
    fireEvent.click(within(success).getByRole('button', { name: 'Continue' }))
    expect(await screen.findByLabelText('Username on Friends')).toHaveValue('river')
    expect(screen.getByLabelText('Invite code')).toHaveValue('Example')
    expect(probeServer).toHaveBeenCalledTimes(1)
    expect(createLocalProfile).not.toHaveBeenCalled()
    expect(connect).not.toHaveBeenCalled()
    expect(JSON.stringify(invoke.mock.calls)).not.toContain('Example')
    fireEvent.click(screen.getByRole('checkbox', { name: 'Remember this profile for Friends' }))
    fireEvent.click(screen.getByRole('button', { name: 'Join with profile' }))
    await screen.findByRole('alert')
    expect(connect).toHaveBeenCalledExactlyOnceWith({
      host: 'friends.example',
      port: 5781,
      httpsPort: 8443,
      profileId: 'primary',
      username: 'river',
      mode: 'profile',
      inviteCode: 'Example',
      rememberRevision: 'restored',
    })
  })

  it('ignores dismissal of a restore sheet replaced during its profile check', async () => {
    const request = deferred<string | null>()
    vi.mocked(getLocalProfile).mockResolvedValueOnce(null).mockReturnValueOnce(request.promise)
    const close = vi.fn()
    const onRestored = vi.fn()
    const sheet = render(
      <ProfileSettings initialSection="restore" close={close} onRestored={onRestored} />,
    )
    fireEvent.click(await screen.findByRole('button', { name: 'Close profile settings' }))
    expect(getLocalProfile).toHaveBeenCalledTimes(2)
    sheet.unmount()
    await act(async () => request.resolve('Old'))
    expect(onRestored).not.toHaveBeenCalled()
    expect(close).not.toHaveBeenCalled()
  })

  it('does not start a profile lookup after discovery was cancelled', async () => {
    const request = deferred<typeof metadata>()
    const invoke = vi.fn()
    vi.stubGlobal('__TAURI_INTERNALS__', { invoke })
    vi.mocked(probeServer).mockReturnValueOnce(request.promise)
    fireEvent.change(await open(), { target: { value: 'old.example' } })
    fireEvent.click(screen.getByRole('button', { name: 'Find server' }))
    fireEvent.click(screen.getByRole('button', { name: 'Close' }))
    await act(async () => request.resolve({ ...metadata, trusted: true }))
    expect(invoke.mock.calls.map(([command]) => command)).not.toContain('server_profile_choices')
    expect(connect).not.toHaveBeenCalled()
  })

  it('keeps the newly opened server when the previous join finally succeeds', async () => {
    await trust()
    const request = deferred<Awaited<ReturnType<typeof connect>>>()
    vi.mocked(connect).mockReturnValueOnce(request.promise)
    fireEvent.click(screen.getByRole('button', { name: 'Join with profile' }))
    const other = {
      id: 'other',
      host: 'other.example',
      label: 'Other',
      port: 443,
      httpsPort: 443,
      unread: 0,
      status: { kind: 'disconnected' as const },
    }
    vi.mocked(probeServer).mockResolvedValue({ ...metadata, name: 'Other', trusted: true })
    act(() => useAppStore.getState().setConnectOpen(true, other))
    await screen.findByRole('heading', { name: 'Join Other' })
    await act(async () =>
      request.resolve({ serverId: 'old', label: 'Old', status: { kind: 'connected' } }),
    )
    expect(screen.getByRole('heading', { name: 'Join Other' })).toBeVisible()
    expect(useAppStore.getState().selectedServerId).not.toBe('old')
  })
  it('validates addresses, IPv6, ports and a required invite', () => {
    expect(parseAddress('host')).toEqual({ host: 'host', port: 443, httpsPort: 443 })
    expect(parseAddress('ss://[::1]:9000', '9443')).toEqual({
      host: '::1',
      port: 9000,
      httpsPort: 9443,
    })
    for (const value of ['https://host', 'host:0', 'host:65536', 'host/path', 'user@host', '::1'])
      expect(() => parseAddress(value)).toThrow()
    expect(accountErrors('friend', true, ' ').invite).toContain('invite code')
  })
  it('keeps keyboard focus within the dialog and focuses each new step', async () => {
    const geometry = vi
      .spyOn(HTMLElement.prototype, 'getClientRects')
      .mockReturnValue({ length: 1 } as DOMRectList)
    try {
      await discover()
      await waitFor(() =>
        expect(screen.getByRole('heading', { name: 'Check the server fingerprint' })).toHaveFocus(),
      )
      fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Tab', shiftKey: true })
      expect(screen.getByRole('button', { name: 'Back' })).toHaveFocus()
      fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Tab' })
      expect(screen.getByRole('button', { name: 'Close' })).toHaveFocus()
      fireEvent.click(screen.getByRole('checkbox', { name: /I compared/ }))
      fireEvent.click(screen.getByRole('button', { name: 'Trust this server' }))
      await waitFor(() => expect(screen.getByLabelText(/^Username on /)).toHaveFocus())
    } finally {
      geometry.mockRestore()
    }
  })
  it('skips inputs inside collapsed advanced options during keyboard navigation', async () => {
    const geometry = vi
      .spyOn(HTMLElement.prototype, 'getClientRects')
      .mockReturnValue({ length: 1 } as DOMRectList)
    try {
      const address = await open()
      fireEvent.change(address, { target: { value: 'friends.example' } })
      await waitFor(() => expect(address).toHaveFocus())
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
  expect(screen.getByText(/Server verified/)).toBeInTheDocument()
  expect(screen.getByRole('button', { name: 'Join with profile' })).toBeEnabled()
  expect(approveFingerprint).not.toHaveBeenCalled()
})

it('explicitly switches a legacy pin only through the validated domain action', async () => {
  vi.mocked(enablePublicCertificate).mockResolvedValue({
    ...metadata,
    publicCertificate: true,
    trusted: true,
  })
  fireEvent.change(await open(), {
    target: { value: 'friends.example:443' },
  })
  fireEvent.click(screen.getByText('Advanced connection options'))
  fireEvent.click(screen.getByRole('button', { name: 'Use domain certificate validation' }))
  await screen.findByText(/Server verified/)
  expect(enablePublicCertificate).toHaveBeenCalledWith({
    host: 'friends.example',
    port: 443,
    httpsPort: 443,
  })
  expect(approveFingerprint).not.toHaveBeenCalled()
  expect(connect).not.toHaveBeenCalled()
})

it('keeps a failed domain switch out of the join step', async () => {
  vi.mocked(enablePublicCertificate).mockRejectedValue({ message: 'Certificate validation failed' })
  fireEvent.change(await open(), {
    target: { value: 'friends.example:443' },
  })
  fireEvent.click(screen.getByText('Advanced connection options'))
  fireEvent.click(screen.getByRole('button', { name: 'Use domain certificate validation' }))
  await screen.findByText('Certificate validation failed')
  expect(screen.queryByLabelText(/^Username on /)).not.toBeInTheDocument()
  fireEvent.click(screen.getByRole('button', { name: 'Retry domain validation' }))
  await screen.findByText('Certificate validation failed')
  expect(enablePublicCertificate).toHaveBeenCalledTimes(2)
  expect(probeServer).not.toHaveBeenCalled()
  expect(approveFingerprint).not.toHaveBeenCalled()
  expect(connect).not.toHaveBeenCalled()
})

it('starts with a pasted invitation and keeps it through verification, profile creation and Back', async () => {
  vi.mocked(getLocalProfile).mockResolvedValue(null)
  vi.mocked(createLocalProfile).mockResolvedValue('Åse Lund')
  const address = await open()
  expect(screen.getByRole('heading', { name: 'Join a server' })).toBeVisible()
  fireEvent.paste(address, {
    clipboardData: { getData: () => 'Server: friends.example:5781\nInvite code: Welcome' },
  })
  fireEvent.click(screen.getByRole('button', { name: 'Find server' }))
  await screen.findByRole('heading', { name: 'Check the server fingerprint' })
  expect(screen.queryByLabelText('Profile name')).toBeNull()
  fireEvent.click(screen.getByRole('checkbox', { name: /I compared/ }))
  fireEvent.click(screen.getByRole('button', { name: 'Trust this server' }))
  const name = await screen.findByLabelText('Profile name')
  expect(name).toHaveFocus()
  expect(screen.getByText('friends.example:5781')).toBeVisible()
  const button = screen.getByRole('button', { name: 'Continue' })
  expect(button).toBeDisabled()
  fireEvent.change(name, { target: { value: ' Åse Lund ' } })
  fireEvent.click(button)
  const username = await screen.findByLabelText('Username on Friends')
  expect(username).toHaveValue('')
  expect(screen.getByLabelText('Invite code')).toHaveValue('Welcome')
  fireEvent.change(username, { target: { value: 'ase.lund' } })
  fireEvent.click(screen.getByRole('button', { name: 'Back' }))
  expect(screen.getByLabelText('Server address or invitation')).toHaveValue('friends.example:5781')
  fireEvent.click(screen.getByRole('button', { name: 'Continue' }))
  expect(screen.getByLabelText('Username on Friends')).toHaveValue('ase.lund')
  expect(screen.getByLabelText('Invite code')).toHaveValue('Welcome')
  expect(connect).not.toHaveBeenCalled()
  expect(probeServer).toHaveBeenCalledTimes(1)
  expect(createLocalProfile).toHaveBeenCalledExactlyOnceWith('Åse Lund')
  fireEvent.click(screen.getByRole('button', { name: 'Back' }))
  fireEvent.change(screen.getByLabelText('Server address or invitation'), {
    target: { value: 'another.example' },
  })
  expect(screen.queryByText('Invitation code included')).toBeNull()
  fireEvent.click(screen.getByRole('button', { name: 'Find server' }))
  await screen.findByRole('heading', { name: 'Check the server fingerprint' })
  expect(screen.getByRole('checkbox')).not.toBeChecked()
})

it('keeps a verified destination when an existing profile owner cancels a restore', async () => {
  vi.mocked(getLocalProfile).mockResolvedValue(null)
  vi.mocked(probeServer).mockResolvedValue({ ...metadata, trusted: true })
  await discover()
  fireEvent.click(await screen.findByRole('button', { name: 'I already have a profile' }))
  expect(screen.getByRole('button', { name: 'Link this computer' })).toBeEnabled()
  fireEvent.click(screen.getByRole('button', { name: 'Restore from backup' }))
  const restore = await screen.findByRole('button', { name: 'Restore profile' })
  expect(restore).toBeDisabled()
  const recovery = screen.getByRole('dialog', { name: 'Profile recovery' })
  fireEvent.click(within(recovery).getByRole('button', { name: 'Back' }))
  await waitFor(() => expect(restore).not.toBeInTheDocument())
  expect(screen.getByRole('heading', { name: 'Name your profile' })).toBeVisible()
  expect(screen.getByText('friends.example:5781')).toBeVisible()
  expect(createLocalProfile).not.toHaveBeenCalled()
  expect(connect).not.toHaveBeenCalled()
})

it.each([
  ['profile_unavailable', 'Start a Secret Service provider such as GNOME Keyring, then try again.'],
  ['profile_locked', 'Unlock your system keyring, then try again.'],
  [
    'profile_key_missing',
    'Your profile key is missing. Check that you’re using the right system keyring, then try again.',
  ],
  ['profile_cancelled', 'Access to your profile was cancelled. Try again when you’re ready.'],
])('preserves %s and retries without creating a replacement identity', async (code, message) => {
  vi.mocked(getLocalProfile).mockRejectedValueOnce({ code, message })
  render(<ConnectDialog />)
  await screen.findByText(message)
  expect(screen.queryByRole('heading', { name: 'Welcome to Sideband' })).toBeNull()
  fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
  await screen.findByLabelText('Server address or invitation')
  expect(createLocalProfile).not.toHaveBeenCalled()
})

it('exits a permanently unsupported platform without retrying or creating an identity', async () => {
  vi.mocked(getLocalProfile).mockRejectedValueOnce({
    code: 'profile_unsupported',
    message:
      'Use Sideband on macOS, Windows or Linux with a Secret Service keyring to open your profile.',
  })
  render(<ConnectDialog />)
  await screen.findByRole('heading', { name: 'Profiles aren’t supported here' })
  expect(screen.queryByRole('button', { name: 'Try again' })).toBeNull()
  fireEvent.click(screen.getByText('Close'))
  expect(useAppStore.getState().connectOpen).toBe(false)
  expect(getLocalProfile).toHaveBeenCalledTimes(1)
  expect(createLocalProfile).not.toHaveBeenCalled()
})

it('says when the profile cannot be opened and reads it again on request', async () => {
  vi.mocked(getLocalProfile).mockRejectedValueOnce(new Error('locked'))
  render(<ConnectDialog />)
  await screen.findByRole('heading', { name: 'Sideband can’t open your profile' })
  expect(screen.queryByLabelText('Server address or invitation')).toBeNull()
  fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
  await screen.findByLabelText('Server address or invitation')
  expect(getLocalProfile).toHaveBeenCalledTimes(2)
})

it('joins with a profile after trust and keeps the profile available when an invite is refused', async () => {
  vi.mocked(getLocalProfile).mockResolvedValue('Tommy')
  vi.mocked(probeServer).mockResolvedValue({ ...metadata, capabilities: ['profileSignIn'] })
  await discover()
  expect(connect).not.toHaveBeenCalled()
  fireEvent.click(screen.getByRole('checkbox', { name: /I compared/ }))
  fireEvent.click(screen.getByRole('button', { name: 'Trust this server' }))
  expect(await screen.findByLabelText(/^Username on /)).toHaveValue('tommy')
  expect(screen.queryByLabelText('Password')).toBeNull()
  fireEvent.change(screen.getByLabelText(/^Username on /), { target: { value: 'tommy!' } })
  expect(screen.getByRole('alert')).toHaveTextContent('“!” can’t be used')
  fireEvent.change(screen.getByLabelText(/^Username on /), { target: { value: 'tommy' } })
  expect(screen.queryByRole('alert')).toBeNull()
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
      inviteCode: 'new',
    }),
  )
})

it('offers no password form on a server without profile sign-in', async () => {
  vi.mocked(probeServer).mockResolvedValue({ ...metadata, trusted: true, capabilities: [] })
  await discover()
  await screen.findByRole('heading', { name: 'Join Friends' })
  expect(screen.getByText(/can’t sign you in with a Sideband profile yet/)).toBeVisible()
  expect(screen.queryByLabelText(/^Username on /)).toBeNull()
  expect(screen.queryByLabelText('Password')).toBeNull()
  expect(screen.queryByRole('button', { name: 'Join with profile' })).toBeNull()
  expect(connect).not.toHaveBeenCalled()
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
  expect(connect).toHaveBeenCalledWith(expect.objectContaining({ mode: 'profile', inviteCode: '' }))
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
  expect(screen.queryByLabelText(/^Username on /)).toBeNull()
  expect(screen.queryByLabelText('Invite code')).toBeNull()
  fireEvent.click(screen.getByRole('button', { name: 'Sign in with profile' }))
  expect(await screen.findByRole('alert')).toHaveTextContent('declined your profile')
  expect(connect).toHaveBeenCalledTimes(1)
  expect(connect).toHaveBeenCalledWith(
    expect.objectContaining({ mode: 'profile', username: '', inviteCode: '' }),
  )
  expect(screen.queryByRole('button', { name: 'Sign in with username and password' })).toBeNull()
})
