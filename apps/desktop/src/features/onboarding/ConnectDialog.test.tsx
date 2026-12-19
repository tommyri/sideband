import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import {
  askHost,
  invitationLink,
  parseInvitationLink,
  invitationInstruction,
} from './invitation-link'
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
  serverPasswordRequired: false,
  capabilities: ['profileSignIn'] as string[],
  fingerprint: 'ab'.repeat(32),
  previousFingerprint: null,
  trusted: false,
  publicCertificate: false,
}

const code = 'Qj5aBXoMRZ0rjx2-D4_Gww'
const address = { host: 'friends.example', port: 5781, httpsPort: 8443 }
const link = invitationLink(address, code, metadata.fingerprint)
const message = [
  'Join Friends on Sideband',
  askHost,
  invitationInstruction,
  '',
  link,
  '',
  'Server: friends.example:5781',
].join('\r\n')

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
  fireEvent.click(screen.getByRole('button', { name: 'Trust and continue' }))
  await screen.findByLabelText(/^Username on /)
}
function enterUsername(value: string) {
  fireEvent.change(screen.getByLabelText('Username on Friends'), { target: { value } })
}
describe('onboarding', () => {
  function paste(text: string) {
    fireEvent.paste(screen.getByLabelText('Server address or invitation'), {
      clipboardData: { getData: () => text },
    })
  }
  it.each([link, message])(
    'checks only the identity at discovery and the code on Join %#',
    async (text) => {
      vi.mocked(probeServer).mockResolvedValue({ ...metadata, trusted: true, hasPublicIcon: true })
      await open()
      paste(text)
      expect(screen.getByText('friends.example')).toBeVisible()
      expect(screen.getByText(/Voice port 5781.*HTTPS port 8443/)).toBeVisible()
      expect(screen.queryByText(code)).toBeNull()
      const review = screen.getByRole('button', { name: 'Join server' })
      expect(review).toHaveTextContent(/^Join server$/)
      expect(review).toHaveFocus()
      expect(
        screen.getByText(
          /Sideband will check this server\. You’ll choose a profile before joining\./,
        ),
      ).toBeVisible()
      expect(probeServer).not.toHaveBeenCalled()
      fireEvent.click(review)
      expect(probeServer).toHaveBeenCalledExactlyOnceWith(address, metadata.fingerprint)
      expect(await screen.findByText('Matches your invitation')).toBeVisible()
      expect(screen.getByText('Invitation code included')).toBeVisible()
      expect(screen.queryByLabelText('Invite code')).toBeNull()
      expect(screen.getByLabelText('Username on Friends')).toHaveValue('')
      enterUsername('tommy')
      expect(getPublicServerIcon).not.toHaveBeenCalled()
      expect(approveFingerprint).not.toHaveBeenCalled()
      expect(connect).not.toHaveBeenCalled()
      vi.mocked(connect).mockResolvedValueOnce({
        serverId: 'friends.example:5781',
        label: 'Friends',
        status: { kind: 'connected' },
      })
      fireEvent.click(screen.getByRole('button', { name: 'Join with profile' }))
      expect(connect).toHaveBeenCalledExactlyOnceWith({
        ...address,
        username: 'tommy',
        mode: 'profile',
        inviteCode: code,
        invitationIdentity: metadata.fingerprint,
      })
      await waitFor(() => expect(useAppStore.getState().connectOpen).toBe(false))
    },
  )
  it('keeps a pending link on duplicates, malformed URLs and Escape, and drops stale discovery on Replace', async () => {
    const lookup = deferred<typeof metadata>()
    vi.mocked(probeServer).mockReturnValueOnce(lookup.promise)
    const delivery = (value: string) => ({
      kind: 'invite' as const,
      value,
      invitation: parseInvitationLink(value),
    })
    const consume = vi.fn()
    const { rerender } = render(<ConnectDialog incoming={delivery(link)} consume={consume} />)
    fireEvent.click(await screen.findByRole('button', { name: 'Join server' }))
    await act(async () => rerender(<ConnectDialog incoming={delivery(link)} consume={consume} />))
    rerender(<ConnectDialog incoming={{ kind: 'invalid', value: null }} consume={consume} />)
    expect(screen.queryByText('Keep current')).toBeNull()
    const other = 'https://studio.example/join#' + code
    await act(async () => rerender(<ConnectDialog incoming={delivery(other)} consume={consume} />))
    const dialog = await screen.findByRole('dialog', { name: 'Replace your current invitation?' })
    expect(screen.getByText('Keep current')).toHaveFocus()
    rerender(<ConnectDialog />)
    fireEvent(dialog, new Event('cancel', { cancelable: true }))
    expect(screen.getByText('friends.example')).toBeVisible()
    await act(async () => rerender(<ConnectDialog incoming={delivery(other)} consume={consume} />))
    rerender(<ConnectDialog />)
    fireEvent.click(screen.getByText('Replace invitation'))
    await act(async () => lookup.resolve(metadata))
    expect(screen.getByText('studio.example')).toBeVisible()
    expect(probeServer).toHaveBeenCalledTimes(1)
    vi.mocked(probeServer).mockResolvedValue({
      ...metadata,
      trusted: true,
      publicCertificate: true,
    })
    fireEvent.click(screen.getByText('Join server'))
    expect(await screen.findByText('Verified domain')).toBeVisible()
    expect(probeServer).toHaveBeenLastCalledWith(
      { host: 'studio.example', port: 443, httpsPort: 443 },
      'public',
    )
    expect(approveFingerprint).not.toHaveBeenCalled()
    expect(connect).not.toHaveBeenCalled()
  })
  it.each([
    ['invitation_mismatch', 'The server doesn’t match your invite'],
    ['certificate_validation', 'We couldn’t verify this address'],
  ])('does not offer manual trust for %s', async (failure, title) => {
    vi.mocked(probeServer).mockRejectedValueOnce({ code: failure })
    await open()
    paste(link)
    fireEvent.click(screen.getByText('Join server'))
    expect(await screen.findByText(title)).toBeVisible()
    expect(screen.queryByText('Trust and continue')).toBeNull()
    fireEvent.click(screen.getByText('Back'))
    expect(screen.getByLabelText('Server address or invitation')).toHaveValue('')
    expect(approveFingerprint).not.toHaveBeenCalled()
    expect(connect).not.toHaveBeenCalled()
  })
  it('clears the pasted code and HTTPS override when the guest enters a different address', async () => {
    vi.mocked(probeServer).mockResolvedValue({ ...metadata, trusted: true })
    await open()
    paste(link)
    fireEvent.click(screen.getByText('Cancel'))
    fireEvent.change(screen.getByLabelText('Server address or invitation'), {
      target: { value: 'other.example' },
    })
    fireEvent.click(screen.getByRole('button', { name: 'Find server' }))
    expect(probeServer).toHaveBeenCalledWith({ host: 'other.example', port: 443, httpsPort: 443 })
    expect(await screen.findByLabelText('Invite code')).toHaveValue('')
  })
  it('handles an incomplete invitation without applying partial or stale details', async () => {
    await open()
    paste(link.slice(0, -2))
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
        name: username ? 'This server’s identity changed' : 'Join Friends',
      })
      if (username) expect(probeServer).not.toHaveBeenCalled()
      else expect(probeServer).toHaveBeenCalledWith(address)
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
    'stays disconnected when a certificate changes during %s',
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
      await screen.findByRole('heading', { name: 'This server’s identity changed' })
      fireEvent.click(screen.getByText('Stay disconnected'))
      expect(connect).toHaveBeenCalledTimes(direct ? 1 : 0)
      expect(approveFingerprint).not.toHaveBeenCalled()
      expect(useAppStore.getState().connectOpen).toBe(false)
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
    fireEvent.click(screen.getByRole('button', { name: 'Trust and continue' }))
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
    fireEvent.click(screen.getByRole('button', { name: 'Trust and continue' }))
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
  it('keeps both fingerprints behind details, with no trust override', async () => {
    vi.mocked(probeServer).mockResolvedValue({ ...metadata, previousFingerprint: 'cd'.repeat(32) })
    fireEvent.change(await open(), { target: { value: 'friends.example' } })
    fireEvent.click(screen.getByText('Find server'))
    await screen.findByText('This server’s identity changed')
    expect(screen.queryByText('Saved fingerprint')).toBeNull()
    fireEvent.click(screen.getByText('Security details'))
    expect(screen.getByText('Saved fingerprint')).toBeVisible()
    expect(screen.getByText('Fingerprint received')).toBeVisible()
    fireEvent.click(screen.getByText('Back'))
    fireEvent.click(screen.getByText('Stay disconnected'))
    expect(approveFingerprint).not.toHaveBeenCalled()
    expect(connect).not.toHaveBeenCalled()
  })
  it('reports a declined profile without saving the server', async () => {
    await trust()
    enterUsername('tommy')
    vi.mocked(connect).mockRejectedValue({ code: 'server_1', message: 'internal detail' })
    fireEvent.click(screen.getByRole('button', { name: 'Join with profile' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('declined your profile')
    expect(screen.getByLabelText(/^Username on /)).toHaveValue('tommy')
    expect(useAppStore.getState().servers).toHaveLength(0)
  })
  it('submits one join when Enter repeats before the pending state renders', async () => {
    await trust()
    enterUsername('tommy')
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
  it('stops when the identity changes during sign-in without re-probing', async () => {
    await trust()
    enterUsername('tommy')
    vi.mocked(connect).mockRejectedValue({
      code: 'fingerprint_changed',
      fingerprint: 'cd'.repeat(32),
      previousFingerprint: metadata.fingerprint,
    })
    fireEvent.click(screen.getByText('Join with profile'))
    await screen.findByText('This server’s identity changed')
    expect(probeServer).toHaveBeenCalledTimes(1)
    expect(approveFingerprint).toHaveBeenCalledTimes(1)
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
  it('requires the guest to choose a username for each new membership', async () => {
    await trust()
    expect(screen.getByLabelText('Username on Friends')).toHaveValue('')
    fireEvent.change(screen.getByLabelText('Invite code'), { target: { value: 'invite' } })
    expect(screen.getByRole('button', { name: 'Join with profile' })).toBeDisabled()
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
  it.each(['address', 'invitation link'])(
    'joins an open server by %s without an invite code or server password',
    async (entry) => {
      vi.mocked(probeServer).mockResolvedValue({
        ...metadata,
        registrationMode: 'open',
        trusted: true,
      })
      vi.mocked(connect).mockResolvedValueOnce({
        serverId: 'friends.example:5781',
        label: 'Friends',
        status: { kind: 'connected' },
      })
      if (entry === 'address') {
        await discover()
      } else {
        await open()
        paste(link)
        fireEvent.click(screen.getByRole('button', { name: 'Join server' }))
        await screen.findByText('Matches your invitation')
      }
      expect(screen.queryByLabelText(/invite code|password/i)).toBeNull()
      enterUsername('friend')
      expect(connect).not.toHaveBeenCalled()
      fireEvent.click(screen.getByRole('button', { name: 'Join with profile' }))
      await waitFor(() => expect(useAppStore.getState().connectOpen).toBe(false))
      expect(connect).toHaveBeenCalledExactlyOnceWith({
        ...address,
        ...(entry === 'address'
          ? { httpsPort: address.port }
          : { invitationIdentity: metadata.fingerprint }),
        username: 'friend',
        mode: 'profile',
        inviteCode: '',
      })
    },
  )
  it('asks after verification, preserves the chosen profile and retries only on submit', async () => {
    vi.mocked(probeServer).mockResolvedValue({
      ...metadata,
      registrationMode: 'open',
      trusted: true,
      serverPasswordRequired: true,
    })
    vi.mocked(connect)
      .mockRejectedValueOnce({ code: 'server_13' })
      .mockResolvedValueOnce({
        serverId: 'friends.example:5781',
        label: 'Friends',
        status: { kind: 'connected' },
      })
    await discover()
    enterUsername('friend')
    fireEvent.click(screen.getByRole('button', { name: 'Join with profile' }))
    const field = await screen.findByLabelText('Server password')
    const form = within(field.closest('form')!)
    expect(connect).not.toHaveBeenCalled()
    expect(form.getByLabelText('Remember password')).not.toBeChecked()
    const join = form.getByRole('button', { name: 'Join with profile' })
    expect(join).toBeDisabled()
    fireEvent.change(field, { target: { value: 'old' } })
    fireEvent.click(join)
    await screen.findByText(/Incorrect server password/)
    expect(field).toHaveValue('')
    expect(connect).toHaveBeenCalledTimes(1)
    fireEvent.change(field, { target: { value: 'new' } })
    fireEvent.click(form.getByLabelText('Remember password'))
    fireEvent.click(join)
    await waitFor(() =>
      expect(connect).toHaveBeenLastCalledWith(
        expect.objectContaining({
          username: 'friend',
          serverPassword: 'new',
          rememberPassword: true,
          inviteCode: '',
        }),
      ),
    )
    expect(createLocalProfile).not.toHaveBeenCalled()
  })
  it('keeps the username and asks again if Open becomes Invite only during setup', async () => {
    vi.mocked(probeServer)
      .mockResolvedValueOnce({ ...metadata, registrationMode: 'open', trusted: true })
      .mockResolvedValueOnce({ ...metadata, trusted: true })
    vi.mocked(connect).mockRejectedValueOnce({ code: 'server_4', message: 'invite is not valid' })
    await discover()
    enterUsername('friend')
    fireEvent.click(screen.getByRole('button', { name: 'Join with profile' }))
    await screen.findByText(/Server access changed/)
    expect(screen.getByLabelText('Invite code')).toBeVisible()
    expect(screen.getByDisplayValue('friend')).toBeVisible()
    expect(connect).toHaveBeenCalledTimes(1)
  })
  it('offers only sign-in when registration is closed', async () => {
    vi.mocked(probeServer).mockResolvedValue({
      ...metadata,
      registrationMode: 'closed',
      trusted: true,
    })
    await discover()
    expect(screen.queryByLabelText('Invite code')).toBeNull()
    expect(screen.getByRole('button', { name: 'Sign in with profile' })).toBeEnabled()
    expect(screen.queryByLabelText(/^Username on /)).toBeNull()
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
  it('keeps first-use details optional and cancels without writing trust', async () => {
    await discover()
    expect(screen.queryByText('Server fingerprint (SHA-256)')).toBeNull()
    fireEvent.click(screen.getByText('Security details'))
    expect(screen.getByText('Server fingerprint (SHA-256)')).toBeVisible()
    fireEvent.click(screen.getByText('Hide security details'))
    fireEvent(screen.getByRole('dialog'), new Event('cancel', { cancelable: true }))
    expect(screen.getByLabelText('Server address or invitation')).toHaveFocus()
    expect(approveFingerprint).not.toHaveBeenCalled()
    expect(enablePublicCertificate).not.toHaveBeenCalled()
    expect(connect).not.toHaveBeenCalled()
  })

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
    expect(username).toHaveValue('')
    fireEvent.change(username, { target: { value: 'new_studio' } })
    fireEvent.click(screen.getByRole('button', { name: 'Back' }))
    fireEvent.click(screen.getByRole('button', { name: /Tommy/ }))
    expect(screen.getByLabelText('Username on Friends')).toHaveValue('')
    enterUsername('other.name')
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
    paste(link)
    fireEvent.click(screen.getByRole('button', { name: 'Join server' }))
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
    expect(await screen.findByLabelText('Username on Friends')).toHaveValue('')
    expect(screen.queryByLabelText('Invite code')).toBeNull()
    enterUsername('river')
    expect(probeServer).toHaveBeenCalledTimes(1)
    expect(createLocalProfile).not.toHaveBeenCalled()
    expect(connect).not.toHaveBeenCalled()
    expect(JSON.stringify(invoke.mock.calls)).not.toContain(code)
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
      inviteCode: code,
      invitationIdentity: metadata.fingerprint,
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
    enterUsername('friend')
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
        expect(screen.getByRole('heading', { name: 'Trust this server?' })).toHaveFocus(),
      )
      fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Tab', shiftKey: true })
      expect(screen.getByRole('button', { name: 'Cancel' })).toHaveFocus()
      fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Tab' })
      expect(screen.getByRole('button', { name: 'Close' })).toHaveFocus()
      fireEvent.click(screen.getByRole('button', { name: 'Trust and continue' }))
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
  expect(screen.getByText(/Verified domain/)).toBeInTheDocument()
  expect(screen.getByRole('button', { name: 'Join with profile' })).toBeDisabled()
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
  await screen.findByText(/Verified domain/)
  expect(enablePublicCertificate).toHaveBeenCalledWith({
    host: 'friends.example',
    port: 443,
    httpsPort: 443,
  })
  expect(approveFingerprint).not.toHaveBeenCalled()
  expect(connect).not.toHaveBeenCalled()
})

it('keeps a failed domain switch out of the join step', async () => {
  vi.mocked(enablePublicCertificate).mockRejectedValue({ code: 'timeout' })
  fireEvent.change(await open(), {
    target: { value: 'friends.example:443' },
  })
  fireEvent.click(screen.getByText('Advanced connection options'))
  fireEvent.click(screen.getByRole('button', { name: 'Use domain certificate validation' }))
  await screen.findByText('The server took too long to respond')
  expect(screen.queryByLabelText(/^Username on /)).not.toBeInTheDocument()
  fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
  await screen.findByText('The server took too long to respond')
  expect(enablePublicCertificate).toHaveBeenCalledTimes(2)
  expect(probeServer).not.toHaveBeenCalled()
  expect(approveFingerprint).not.toHaveBeenCalled()
  expect(connect).not.toHaveBeenCalled()
})

async function firstProfile() {
  vi.mocked(getLocalProfile).mockResolvedValue(null)
  vi.mocked(probeServer).mockResolvedValue({ ...metadata, trusted: true })
  fireEvent.paste(await open(), { clipboardData: { getData: () => link } })
  fireEvent.click(screen.getByRole('button', { name: 'Join server' }))
  const name = await screen.findByLabelText('Profile name')
  return {
    name,
    username: screen.getByLabelText('Username on Friends'),
    join: screen.getByRole('button', { name: 'Join with profile' }),
  }
}

it('keeps independent names and the edited code through Back, dropping them on Cancel', async () => {
  const { name, username, join } = await firstProfile()
  expect(name).toHaveFocus()
  expect(name).toHaveAccessibleDescription('For your devices and backups')
  expect(username).toHaveAccessibleDescription(/What friends will see/)
  expect(screen.getByText('friends.example:5781')).toBeVisible()
  expect(join).toBeDisabled()
  fireEvent.change(name, { target: { value: 'Tommy' } })
  expect(username).toHaveValue('')
  expect(join).toBeDisabled()
  enterUsername('night.owl')
  expect(name).toHaveValue('Tommy')
  fireEvent.change(name, { target: { value: '海 · Åse' } })
  expect(username).toHaveValue('night.owl')
  expect(join).toBeEnabled()
  fireEvent.click(screen.getByRole('button', { name: 'Edit' }))
  const field = screen.getByLabelText('Invite code')
  expect(field).toHaveFocus()
  expect(field).toHaveValue(code)
  fireEvent.change(field, { target: { value: '' } })
  expect(join).toBeDisabled()
  expect(screen.getByText('Done')).toBeDisabled()
  fireEvent.change(field, { target: { value: 'replacement' } })
  fireEvent.click(screen.getByText('Done'))
  expect(screen.queryByLabelText('Invite code')).toBeNull()
  fireEvent.click(screen.getByRole('button', { name: 'Back' }))
  expect(screen.getByText('friends.example')).toBeVisible()
  fireEvent.click(screen.getByText('Join server'))
  expect(await screen.findByLabelText('Username on Friends')).toHaveValue('night.owl')
  expect(screen.getByLabelText('Profile name')).toHaveValue('海 · Åse')
  fireEvent.click(screen.getByText('Edit'))
  expect(screen.getByLabelText('Invite code')).toHaveValue('replacement')
  expect(connect).not.toHaveBeenCalled()
  expect(probeServer).toHaveBeenCalledTimes(2)
  expect(createLocalProfile).not.toHaveBeenCalled()
  fireEvent.click(screen.getByText('Back'))
  fireEvent.click(screen.getByText('Cancel'))
  vi.mocked(probeServer).mockResolvedValue(metadata)
  fireEvent.change(screen.getByLabelText('Server address or invitation'), {
    target: { value: 'another.example' },
  })
  expect(screen.queryByText('Invitation code included')).toBeNull()
  fireEvent.click(screen.getByRole('button', { name: 'Find server' }))
  await screen.findByRole('heading', { name: 'Trust this server?' })
  fireEvent.click(screen.getByText('Trust and continue'))
  expect(await screen.findByLabelText('Profile name')).toHaveValue('')
  expect(screen.getByLabelText('Username on Friends')).toHaveValue('')
  expect(screen.getByLabelText('Invite code')).toHaveValue('')
})

it('checks both names and requires a missing code before creating a new profile', async () => {
  vi.mocked(getLocalProfile).mockResolvedValue(null)
  await trust()
  const name = screen.getByLabelText('Profile name')
  const join = screen.getByRole('button', { name: 'Join with profile' })
  const invite = screen.getByLabelText('Invite code')
  expect(invite).toBeRequired()
  fireEvent.change(name, { target: { value: '🦉'.repeat(65) } })
  expect(name).toBeInvalid()
  fireEvent.change(name, { target: { value: '🦉'.repeat(64) } })
  expect(name).toBeValid()
  enterUsername('night owl')
  expect(screen.getByRole('alert')).toHaveTextContent('Usernames can’t contain spaces.')
  expect(join).toBeDisabled()
  enterUsername('night_owl')
  expect(join).toBeDisabled()
  fireEvent.submit(join.closest('form')!)
  expect(invite).toHaveFocus()
  fireEvent.change(invite, { target: { value: 'replacement' } })
  expect(join).toBeEnabled()
  expect(createLocalProfile).not.toHaveBeenCalled()
  expect(connect).not.toHaveBeenCalled()
})

it('creates once, joins with the fresh revision, and retries only the refused field', async () => {
  let created = false
  const request = deferred<string>()
  vi.mocked(createLocalProfile).mockReturnValue(request.promise)
  vi.stubGlobal('__TAURI_INTERNALS__', {
    invoke: async (command: string) =>
      command === 'server_profile_choices'
        ? {
            profiles: created
              ? [{ id: 'primary', name: 'Åse Lund', username: null, photo: null }]
              : [],
            revision: created ? 'fresh' : 'before',
          }
        : null,
  })
  vi.mocked(connect)
    .mockRejectedValueOnce({ code: 'server_6' })
    .mockRejectedValueOnce({ code: 'server_4', message: 'Invalid invite' })
    .mockRejectedValueOnce({ code: 'connection_lost' })
    .mockResolvedValueOnce({
      serverId: 'friends.example:5781',
      label: 'Friends',
      status: { kind: 'connected' },
    })
  const { name, join } = await firstProfile()
  fireEvent.change(name, { target: { value: ' Åse Lund ' } })
  enterUsername('owl')
  fireEvent.click(screen.getByRole('checkbox', { name: 'Remember this profile for Friends' }))
  const form = join.closest('form')!
  act(() => {
    fireEvent.submit(form)
    fireEvent.submit(form)
  })
  expect(connect).not.toHaveBeenCalled()
  created = true
  await act(async () => request.resolve('Åse Lund'))
  const membership = {
    ...address,
    mode: 'profile',
    profileId: 'primary',
    username: 'owl',
    inviteCode: code,
    invitationIdentity: metadata.fingerprint,
    rememberRevision: 'fresh',
  }
  expect(connect).toHaveBeenCalledExactlyOnceWith(membership)
  expect(screen.getByRole('alert')).toHaveTextContent('already taken')
  expect(screen.getByLabelText('Username on Friends')).toHaveFocus()
  expect(screen.queryByLabelText('Profile name')).toBeNull()
  expect(screen.getByText('Åse Lund')).toBeVisible()
  const retry = screen.getByText('Join with profile')
  expect(retry).toBeDisabled()
  enterUsername('night.owl')
  fireEvent.click(retry)
  const invite = await screen.findByLabelText('Invite code')
  expect(invite).toHaveFocus()
  expect(invite).toHaveValue(code)
  expect(retry).toBeDisabled()
  expect(screen.getByLabelText('Username on Friends')).toHaveValue('night.owl')
  fireEvent.change(invite, { target: { value: 'replacement' } })
  fireEvent.click(retry)
  expect(await screen.findByRole('alert')).toHaveTextContent('We lost the connection while joining')
  fireEvent.click(screen.getByRole('button', { name: 'Summary for host' }))
  expect(screen.getByLabelText('Host summary')).toHaveTextContent('Join with profile')
  fireEvent.click(screen.getByRole('button', { name: 'Back' }))
  fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
  await waitFor(() => expect(useAppStore.getState().connectOpen).toBe(false))
  expect(connect).toHaveBeenCalledTimes(4)
  expect(connect).toHaveBeenLastCalledWith({
    ...membership,
    username: 'night.owl',
    inviteCode: 'replacement',
  })
  expect(createLocalProfile).toHaveBeenCalledExactlyOnceWith('Åse Lund')
  expect(probeServer).toHaveBeenCalledTimes(1)
})

it('pauses for a fresh choice if another profile appears during creation', async () => {
  let created = false
  vi.stubGlobal('__TAURI_INTERNALS__', {
    invoke: async (command: string) =>
      command === 'server_profile_choices'
        ? {
            profiles: created
              ? [
                  { id: 'primary', name: 'Owl', photo: null, username: null },
                  { id: 'other', name: 'Studio', photo: null, username: 'studio' },
                ]
              : [],
            revision: 'changed',
          }
        : null,
  })
  vi.mocked(createLocalProfile).mockImplementation(async (name) => {
    created = true
    return name
  })
  const { name, join } = await firstProfile()
  fireEvent.change(name, { target: { value: 'Owl' } })
  enterUsername('night.owl')
  fireEvent.click(screen.getByRole('checkbox'))
  fireEvent.click(join)
  expect(await screen.findByText('Choose a profile')).toBeVisible()
  expect(screen.getByRole('checkbox')).not.toBeChecked()
  expect(connect).not.toHaveBeenCalled()
  fireEvent.click(screen.getByRole('button', { name: /Owl/ }))
  expect(screen.getByLabelText('Username on Friends')).toHaveValue('night.owl')
  expect(createLocalProfile).toHaveBeenCalledOnce()
})

it.each(['profile_cancelled', 'profile_locked'])(
  'retains both names after %s during creation',
  async (code) => {
    const { name, username, join } = await firstProfile()
    vi.mocked(createLocalProfile)
      .mockRejectedValueOnce({ code, message: 'Access cancelled' })
      .mockResolvedValueOnce('海 · Åse')
    vi.mocked(connect).mockRejectedValueOnce({ code: 'timeout' })
    fireEvent.change(name, { target: { value: '海 · Åse' } })
    enterUsername('night.owl')
    fireEvent.click(join)
    expect(await screen.findByRole('alert')).toHaveTextContent(
      code === 'profile_locked' ? 'Unlock your system keyring' : 'Access cancelled',
    )
    expect(name).toHaveValue('海 · Åse')
    expect(username).toHaveValue('night.owl')
    expect(connect).not.toHaveBeenCalled()
    fireEvent.click(join)
    await screen.findByText('The server took too long to respond')
    expect(screen.getByLabelText('Username on Friends')).toHaveValue('night.owl')
    expect(screen.getByText('海 · Åse')).toBeVisible()
    expect(connect).toHaveBeenCalledOnce()
    expect(probeServer).toHaveBeenCalledOnce()
  },
)

it('keeps a verified destination when an existing profile owner cancels a restore', async () => {
  vi.mocked(getLocalProfile).mockResolvedValue(null)
  vi.mocked(probeServer).mockResolvedValue({ ...metadata, trusted: true })
  await discover()
  fireEvent.change(screen.getByLabelText('Profile name'), { target: { value: '海' } })
  enterUsername('night.owl')
  fireEvent.click(await screen.findByRole('button', { name: 'I already have a profile' }))
  expect(screen.getByRole('button', { name: 'Link this computer' })).toBeEnabled()
  fireEvent.click(screen.getByRole('button', { name: 'Restore from backup' }))
  const restore = await screen.findByRole('button', { name: 'Restore profile' })
  expect(restore).toBeDisabled()
  const recovery = screen.getByRole('dialog', { name: 'Profile recovery' })
  fireEvent.click(within(recovery).getByRole('button', { name: 'Back' }))
  await waitFor(() => expect(restore).not.toBeInTheDocument())
  expect(screen.getByRole('heading', { name: 'Join Friends' })).toBeVisible()
  expect(screen.getByRole('button', { name: 'Link this computer' })).toHaveFocus()
  fireEvent.click(screen.getByRole('button', { name: 'Back' }))
  expect(screen.getByLabelText('Profile name')).toHaveFocus()
  expect(screen.getByLabelText('Profile name')).toHaveValue('海')
  expect(screen.getByLabelText('Username on Friends')).toHaveValue('night.owl')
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
  fireEvent.click(screen.getByRole('button', { name: 'Trust and continue' }))
  expect(await screen.findByLabelText(/^Username on /)).toHaveValue('')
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
  enterUsername('tommy')
  fireEvent.click(screen.getByRole('button', { name: 'Join with profile' }))
  await waitFor(() => expect(useAppStore.getState().connectOpen).toBe(false))
  expect(connect).toHaveBeenCalledWith(expect.objectContaining({ mode: 'profile', inviteCode: '' }))
})

it('offers link and restore instead of creating a new profile when enrollment is closed', async () => {
  vi.mocked(getLocalProfile).mockResolvedValue(null)
  vi.mocked(probeServer).mockResolvedValue({
    ...metadata,
    trusted: true,
    registrationMode: 'closed',
  })
  fireEvent.paste(await open(), { clipboardData: { getData: () => link } })
  fireEvent.click(screen.getByText('Join server'))
  expect(await screen.findByText('Link this computer')).toHaveFocus()
  expect(screen.getByText('Restore from backup')).toBeEnabled()
  expect(screen.queryByLabelText('Profile name')).toBeNull()
  expect(screen.queryByText('Join with profile')).toBeNull()
  fireEvent.click(screen.getByText('Back'))
  expect(screen.getByText('Join server')).toHaveFocus()
  expect(createLocalProfile).not.toHaveBeenCalled()
  expect(connect).not.toHaveBeenCalled()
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

describe('connection troubleshooting', () => {
  const secret = 'https://private.example:443/join#' + code
  const native = (data: unknown) => {
    const invoke = vi.fn(async (command: string) => {
      if (command !== 'test_build_identity') throw new Error('Unexpected command ' + command)
      return data
    })
    vi.stubGlobal('__TAURI_INTERNALS__', { invoke })
    return invoke
  }

  const button = (name: string) => screen.getByRole('button', { name })
  function escape() {
    fireEvent(screen.getByRole('dialog'), new Event('cancel', { cancelable: true }))
  }

  it.each([
    [
      'address_lookup',
      'We couldn’t find this address',
      'The server address couldn’t be looked up.',
    ],
    ['timeout', 'The server took too long to respond', 'The connection timed out.'],
    [
      'server_details',
      'We couldn’t load the server details',
      'The server answered, but its details didn’t load.',
    ],
    [
      'invalid_details',
      'We couldn’t read the server details',
      'The server returned unreadable details.',
    ],
    ['server_9', 'You need a matching build', 'The app and server use incompatible protocols.'],
    ['client', 'We couldn’t connect', 'The connection failed. Cause unknown.'],
    ['unexpected', 'We couldn’t connect', 'The connection failed. Cause unknown.'],
  ])(
    'explains %s without sending or copying any private fields',
    async (reason, title, outcome) => {
      const writeText = vi.fn().mockResolvedValue(undefined)
      vi.stubGlobal('navigator', { clipboard: { writeText } })
      const invoke = native({
        version: '0.1.4-alpha.5',
        commit: '3ecee3b' + 'e'.repeat(33),
        target: 'x86_64-pc-windows-msvc',
        origin: secret,
      })
      vi.mocked(probeServer).mockRejectedValueOnce({
        code: reason,
        message: secret,
        detail: secret,
      })
      fireEvent.paste(await open(), { clipboardData: { getData: () => link } })
      fireEvent.click(button('Join server'))
      expect(await screen.findByRole('alert')).toHaveTextContent(title)
      expect(screen.queryByText(secret)).toBeNull()
      const action = reason === 'server_9' ? 'Back' : 'Try again'
      expect(button(action)).toHaveFocus()
      if (reason === 'server_9') {
        expect(screen.queryByText('Try again')).toBeNull()
        expect(await screen.findByText(/Your build is 3ecee3b/)).toBeVisible()
      }
      fireEvent.click(button('Summary for host'))
      expect(screen.getByRole('heading', { name: 'Summary for your host' })).toHaveFocus()
      expect(writeText).not.toHaveBeenCalled()
      const expected =
        'Sideband 0.1.4-alpha.5  ·  3ecee3b  ·  Windows\nStep    Find server\n' + outcome
      const box = screen.getByLabelText('Host summary')
      expect(box.textContent).toBe(expected)
      button('Copy summary').focus()
      fireEvent.click(button('Copy summary'))
      await screen.findByText(/^Copied\./)
      expect(writeText).toHaveBeenCalledExactlyOnceWith(expected)
      expect(button('Copy summary')).toHaveFocus()
      escape()
      expect(button('Summary for host')).toHaveFocus()
      escape()
      expect(button('Join server')).toHaveFocus()
      expect(screen.getByText('friends.example')).toBeVisible()
      expect(invoke).toHaveBeenCalledOnce()
      expect(probeServer).toHaveBeenCalledExactlyOnceWith(address, metadata.fingerprint)
      expect(connect).not.toHaveBeenCalled()
      expect(approveFingerprint).not.toHaveBeenCalled()
    },
  )

  it('focuses and selects the same allowlisted text on clipboard denial, then retries the manual destination', async () => {
    const writeText = vi.fn().mockRejectedValue(new Error(secret))
    vi.stubGlobal('navigator', { clipboard: { writeText } })
    vi.mocked(probeServer).mockRejectedValueOnce({ code: 'timeout', message: secret })
    const input = await open()
    native({ version: secret, commit: secret, target: 'aarch64-apple-darwin' })
    fireEvent.change(input, { target: { value: 'friends.example:5781' } })
    fireEvent.click(button('Find server'))
    await screen.findByRole('alert')
    fireEvent.click(button('Summary for host'))
    fireEvent.click(button('Copy summary'))
    await screen.findByText(/press Command\+C/)
    const box = screen.getByLabelText('Host summary')
    expect(box).toHaveFocus()
    expect(box.textContent).toBe(
      'Sideband Unknown version  ·  Unknown revision  ·  macOS\nStep    Find server\nThe connection timed out.',
    )
    expect(window.getSelection()?.toString()).toBe(box.textContent)
    expect(writeText).toHaveBeenCalledExactlyOnceWith(box.textContent)
    fireEvent.click(button('Back'))
    expect(button('Summary for host')).toHaveFocus()
    vi.unstubAllGlobals()
    fireEvent.click(button('Try again'))
    await screen.findByText('Trust this server?')
    expect(probeServer).toHaveBeenCalledTimes(2)
    expect(vi.mocked(probeServer).mock.calls[0]).toEqual(vi.mocked(probeServer).mock.calls[1])
    expect(screen.queryByText(/Clipboard blocked/)).toBeNull()
  })

  it('does not apply an old failure or retry after editing the target', async () => {
    const lookup = deferred<typeof metadata>()
    vi.mocked(probeServer)
      .mockReturnValueOnce(lookup.promise)
      .mockRejectedValueOnce({ code: 'timeout' })
    const input = await open()
    fireEvent.change(input, { target: { value: 'first.example' } })
    fireEvent.click(button('Find server'))
    fireEvent.change(input, { target: { value: 'second.example' } })
    fireEvent.click(button('Find server'))
    await screen.findByText('The server took too long to respond')
    await act(async () => lookup.reject({ code: 'server_details' }))
    expect(screen.queryByText('We couldn’t load the server details')).toBeNull()
    fireEvent.change(input, { target: { value: 'third.example' } })
    expect(screen.queryByText('Summary for host')).toBeNull()
    expect(button('Find server')).toBeEnabled()
    expect(probeServer).toHaveBeenCalledTimes(2)
  })

  it('recovers a saved server without switching the membership or exposing raw errors', async () => {
    const saved = {
      ...address,
      id: 'friends',
      label: 'Friends',
      profileUsername: 'night.owl',
      unread: 0,
      profileSelection: {
        memberships: [{ profileId: 'primary', userId: 'u', name: 'Tommy' }],
        defaultId: 'primary',
        revision: 'r1',
      },
      status: { kind: 'disconnected' as const },
    }
    useAppStore.setState({ servers: [saved], selectedServerId: saved.id, connectOpen: false })
    vi.mocked(connect)
      .mockRejectedValueOnce({ code: 'timeout', message: secret })
      .mockResolvedValueOnce({
        serverId: saved.id,
        label: saved.label,
        status: { kind: 'connected' },
      })
    render(<ServerHome />)
    fireEvent.click(button('Connect as Tommy'))
    expect(await screen.findByRole('alert')).toHaveTextContent('We couldn’t reconnect in time')
    expect(screen.queryByText(secret)).toBeNull()
    fireEvent.click(button('Summary for host'))
    const box = screen.getByLabelText('Host summary')
    expect(box).toHaveTextContent('Reconnect to saved server')
    expect(box).not.toHaveTextContent(/night.owl|friends|Tommy|primary|r1/)
    expect(connect).toHaveBeenCalledTimes(1)
    fireEvent.keyDown(window, { key: 'Escape' })
    expect(button('Summary for host')).toHaveFocus()
    fireEvent.click(button('Try again'))
    await waitFor(() => expect(useAppStore.getState().servers[0]?.status.kind).toBe('connected'))
    expect(connect).toHaveBeenCalledTimes(2)
    expect(vi.mocked(connect).mock.calls[0]).toEqual(vi.mocked(connect).mock.calls[1])
  })
})
