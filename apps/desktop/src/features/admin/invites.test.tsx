import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { parseInvitationLink, parseServerInvitation } from '../onboarding/invitation-link'
import { InviteManager } from './InviteManager'
import { canRevoke, inviteStatus, parseUses } from './invites'
import { invokeBridge } from '../../lib/tauri'
import type { MemberView } from '../../lib/generated/MemberView'
import type { InviteView } from '../../lib/generated/InviteView'
import type { ServerView } from '../../lib/generated/ServerView'
import { accessChanged, guest, memberEvent, scoped } from './testEvents'
vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
const server = {
  id: 'server',
  label: 'Night Shift',
  host: '2001:db8::1',
  port: 5781,
  httpsPort: 8443,
  unread: 0,
  status: { kind: 'connected' as const },
}
const endpoint = { host: server.host, port: server.port, httpsPort: server.httpsPort }
const code = 'Qj5aBXoMRZ0rjx2-D4_Gww'
const identity = 'ab'.repeat(32)
const expiresAt = Date.UTC(2026, 10, 26, 18)
const row: InviteView = {
  id: '00000000000000000000000001',
  createdBy: 'own',
  uses: 0,
  maxUses: 1,
  createdAt: 1000,
  expiresAt: null,
  revokedAt: null,
}
const view: ServerView = {
  ownUserId: 'own',
  canModerateMembers: false,
  canManageServer: false,
  canManageRoles: false,
  canManageChannels: false,
  canManageWebhooks: false,
  canViewAuditLog: false,
  canCreateInvites: true,
  canManageInvites: false,
  channels: [],
  directMessages: [],
  moreDirectMessages: false,
  members: [],
  participants: [],
  activeVoice: null,
}
const copy = vi.fn()
beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true
  }
  HTMLDialogElement.prototype.close = function () {
    this.open = false
  }
  Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText: copy } })
  copy.mockReset().mockResolvedValue(undefined)
  vi.mocked(invokeBridge)
    .mockReset()
    .mockImplementation(async (command) =>
      command === 'invite_page'
        ? [row]
        : command === 'create_server_invite'
          ? { id: row.id, code, identity, endpoint, expiresAt, installRevision: null }
          : undefined,
    )
})
afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
  vi.unstubAllEnvs()
})
it('resolves status and revoke permissions exactly like the server', () => {
  expect(inviteStatus(row, 2000)).toBe('Active')
  expect(inviteStatus({ ...row, uses: 1 }, 2000)).toBe('Used up')
  expect(inviteStatus({ ...row, expiresAt: 2000 }, 2000)).toBe('Expired')
  expect(inviteStatus({ ...row, revokedAt: 1 }, 2000)).toBe('Revoked')
  expect(canRevoke(row, 'own', true, false)).toBe(true)
  expect(canRevoke(row, 'own', false, true)).toBe(false)
  expect(canRevoke(row, 'other', true, false)).toBe(false)
  expect(canRevoke(row, 'other', false, true)).toBe(true)
  expect(parseUses('')).toBeNull()
  expect(parseUses('25')).toBe(25)
  for (const value of ['0', '-1', '1.5', '1e3', '4294967296'])
    expect(() => parseUses(value)).toThrow()
})
it('shares one private link both ways, keeps limits and discards the code on close', async () => {
  const first = render(<InviteManager server={server} view={view} connected close={() => {}} />)
  await screen.findByText('00000001')
  fireEvent.change(screen.getByLabelText('Maximum uses'), { target: { value: '5' } })
  fireEvent.change(screen.getByLabelText('Expires after'), { target: { value: '168' } })
  fireEvent.click(screen.getByRole('button', { name: 'Create invite' }))
  await screen.findByText('Your invitation')
  expect(screen.getByRole('heading', { name: 'Your invitation' })).toHaveFocus()
  expect(screen.queryByText(code)).not.toBeInTheDocument()
  expect(screen.queryByText(identity)).not.toBeInTheDocument()
  expect(invokeBridge).toHaveBeenCalledWith('create_server_invite', {
    input: { serverId: 'server', maxUses: 5, expiresInHours: 168 },
  })
  expect(screen.queryByRole('button', { name: 'Create invite' })).not.toBeInTheDocument()
  fireEvent.click(screen.getByRole('button', { name: 'Copy link' }))
  await screen.findByText('Link copied. Your friend can open it in Sideband.')
  const link = copy.mock.calls[0]![0]
  expect(link).toMatch(/^sideband:\/\/join\?.*#s\./)
  expect(parseInvitationLink(link)).toEqual({
    address: '[2001:db8::1]:5781',
    httpsPort: '8443',
    code,
    identity,
  })
  fireEvent.click(screen.getByRole('button', { name: 'Copy invitation' }))
  await screen.findByText('Invitation copied. Send the whole message to your friend.')
  const message = copy.mock.calls[1]![0]
  expect(message).toBe(
    [
      'Join Night Shift on Sideband',
      '',
      'Need the app? Ask me for the installer, then come back here.',
      '',
      'Open this link or paste the whole message into Sideband.',
      '',
      link,
      '',
      'Server: [2001:db8::1]:5781',
      'Expires: ' +
        new Date(expiresAt).toLocaleString('en-GB', { dateStyle: 'medium', timeStyle: 'long' }),
    ].join('\n'),
  )
  expect(parseServerInvitation(message)).toEqual(parseInvitationLink(link))
  first.unmount()
  render(<InviteManager server={server} view={view} connected close={() => {}} />)
  expect(screen.queryByRole('button', { name: 'Copy link' })).not.toBeInTheDocument()
})

it('only includes a reviewed installer in a complete private message for the same revision', async () => {
  const revision = 'ab'.repeat(20)
  const url = `https://get.example/download/${revision}/`
  vi.stubEnv('VITE_SIDEBAND_INSTALL_URL', url)
  const invite = { id: row.id, code, identity, endpoint, expiresAt }
  vi.mocked(invokeBridge)
    .mockResolvedValueOnce([row])
    .mockResolvedValueOnce({ ...invite, installRevision: revision })
    .mockResolvedValueOnce([row])
    .mockResolvedValueOnce({ ...invite, installRevision: revision.slice(0, 8) + 'b'.repeat(32) })
  render(<InviteManager server={server} view={view} connected close={() => {}} />)
  await screen.findByText('00000001')
  fireEvent.click(screen.getByRole('button', { name: 'Create invite' }))
  await screen.findByText(
    'Copy invitation includes an install link. Copy link opens the app directly.',
  )
  expect(screen.queryByText(url)).toBeNull()
  fireEvent.click(screen.getByRole('button', { name: 'Copy link' }))
  await screen.findByText(/^Link copied/)
  const link = copy.mock.calls[0]![0]
  expect(link).toMatch(/^sideband:\/\/join\?[^\n]+$/)
  fireEvent.click(screen.getByRole('button', { name: 'Copy invitation' }))
  await screen.findByText(/^Invitation copied/)
  const full = copy.mock.calls[1]![0]
  expect(full.split('\n').filter(Boolean)).toEqual([
    'Join Night Shift on Sideband',
    'Need the app? Install it first, then return to this message.',
    url,
    'Open this link or paste the whole message into Sideband.',
    link,
    'Server: [2001:db8::1]:5781',
    expect.stringMatching(/^Expires: /),
  ])
  expect(parseServerInvitation(full)).toEqual(parseInvitationLink(link))
  fireEvent.click(screen.getByRole('button', { name: 'Back to invites' }))
  await screen.findByText('00000001')
  fireEvent.click(screen.getByRole('button', { name: 'Create invite' }))
  await screen.findByText('Copy invitation tells your friend to ask you for the installer.')
  fireEvent.click(screen.getByRole('button', { name: 'Copy invitation' }))
  await screen.findByText(/^Invitation copied/)
  expect(copy.mock.calls[2]![0]).not.toContain('https://')
})
it('requires confirmation and reports server denial without removing the row', async () => {
  vi.mocked(invokeBridge).mockImplementation(async (command) => {
    if (command === 'revoke_server_invite') throw { message: 'Permission denied' }
    return [row]
  })
  render(<InviteManager server={server} view={view} connected close={() => {}} />)
  await screen.findByText('00000001')
  fireEvent.click(screen.getByRole('button', { name: 'Revoke' }))
  expect(invokeBridge).not.toHaveBeenCalledWith('revoke_server_invite', expect.anything())
  fireEvent.click(
    within(screen.getByRole('alertdialog')).getByRole('button', { name: 'Confirm revoke' }),
  )
  await screen.findByText('Permission denied')
  expect(screen.getByText('00000001')).toBeInTheDocument()
  expect(screen.getByRole('button', { name: 'Confirm revoke' })).toBeEnabled()
})
it('disables actions while disconnected and hides creation for managers without create permission', async () => {
  const first = render(
    <InviteManager server={server} view={view} connected={false} close={() => {}} />,
  )
  expect(screen.getByRole('button', { name: 'Create invite' })).toBeDisabled()
  expect(screen.getByRole('button', { name: 'Refresh' })).toBeDisabled()
  expect(invokeBridge).not.toHaveBeenCalled()
  first.unmount()
  render(
    <InviteManager
      server={server}
      view={{ ...view, ownUserId: 'manager', canCreateInvites: false, canManageInvites: true }}
      connected
      close={() => {}}
    />,
  )
  await screen.findByText('00000001')
  expect(screen.queryByRole('button', { name: 'Create invite' })).not.toBeInTheDocument()
  expect(screen.getByRole('button', { name: 'Revoke' })).toBeEnabled()
})
it('removes a new invite at once when the connection drops, and says so', async () => {
  const show = (connected: boolean) => (
    <InviteManager server={server} view={view} connected={connected} close={() => {}} />
  )
  const ui = render(show(true))
  await screen.findByText('00000001')
  fireEvent.click(screen.getByRole('button', { name: 'Create invite' }))
  await screen.findByText('Your invitation')
  ui.rerender(show(false))
  expect(screen.queryByText('Your invitation')).toBeNull()
  expect(screen.getByRole('status')).toHaveTextContent(
    'Your new invite is no longer shown.' +
      'Sideband hides it when the connection drops. If you didn’t share it, revoke it and create a new one.',
  )
  expect(screen.queryByRole('button', { name: 'Dismiss' })).toBeNull()
  ui.rerender(show(true))
  expect(screen.queryByText('Your invitation')).toBeNull()
  await waitFor(() => expect(screen.getByRole('button', { name: 'Create invite' })).toBeEnabled())
  fireEvent.click(screen.getByRole('button', { name: 'Dismiss' }))
  expect(screen.queryByText(/is no longer shown/)).toBeNull()
})
it('paginates from the oldest id and clears metadata when access is lost', async () => {
  const page = Array.from({ length: 50 }, (_, i) => ({
    ...row,
    id: String(100 - i).padStart(26, '0'),
  }))
  vi.mocked(invokeBridge)
    .mockResolvedValueOnce(page)
    .mockResolvedValueOnce([row])
    .mockRejectedValueOnce({ code: 'forbidden', message: 'Access removed' })
  render(<InviteManager server={server} view={view} connected close={() => {}} />)
  fireEvent.click(await screen.findByRole('button', { name: 'Load older invites' }))
  await screen.findByText('00000001')
  expect(invokeBridge).toHaveBeenCalledWith('invite_page', {
    serverId: 'server',
    before: page[49]!.id,
  })
  expect(screen.getAllByRole('row')).toHaveLength(52)
  fireEvent.click(screen.getByRole('button', { name: 'Refresh' }))
  await screen.findByText('Access removed')
  expect(screen.queryByRole('table')).not.toBeInTheDocument()
  expect(screen.queryByText('00000001')).not.toBeInTheDocument()
})
it.each(['link', 'invitation'])(
  'selects the exact %s when clipboard access fails',
  async (kind) => {
    copy.mockRejectedValue(new Error('denied'))
    render(<InviteManager server={server} view={view} connected close={() => {}} />)
    await screen.findByText('00000001')
    fireEvent.click(screen.getByRole('button', { name: 'Create invite' }))
    fireEvent.click(await screen.findByRole('button', { name: 'Copy ' + kind }))
    const fallback = await screen.findByRole<HTMLTextAreaElement>('textbox', {
      name: /Clipboard access is unavailable/,
    })
    expect(fallback).toHaveFocus()
    expect(fallback).toHaveValue(copy.mock.calls[0]![0])
    expect(fallback.selectionStart).toBe(0)
    expect(fallback.selectionEnd).toBe(fallback.value.length)
    expect(
      (kind === 'link' ? parseInvitationLink : parseServerInvitation)(fallback.value).identity,
    ).toBe(identity)
    await waitFor(() =>
      expect(screen.getByRole('button', { name: 'Back to invites' })).toBeEnabled(),
    )
  },
)

it('asks for a reachable address for a local server and omits expiry for a permanent invite', async () => {
  vi.mocked(invokeBridge).mockImplementation(async (command) =>
    command === 'create_server_invite'
      ? {
          id: row.id,
          code,
          identity,
          endpoint: { host: '127.0.0.1', port: 5781, httpsPort: 5781 },
          expiresAt: null,
        }
      : [row],
  )
  render(
    <InviteManager
      server={{ ...server, host: '127.0.0.1', httpsPort: 5781 }}
      view={view}
      connected
      close={() => {}}
    />,
  )
  await screen.findByText('00000001')
  fireEvent.change(screen.getByLabelText('Expires after'), { target: { value: '' } })
  fireEvent.click(screen.getByRole('button', { name: 'Create invite' }))
  const button = await screen.findByRole('button', { name: 'Copy invitation' })
  expect(button).toBeDisabled()
  fireEvent.change(screen.getByLabelText('Address your guest can reach'), {
    target: { value: 'friends.example' },
  })
  fireEvent.click(button)
  await screen.findByText(/Invitation copied\./)
  const message = copy.mock.calls[0]![0]
  expect(message).toContain('Server: friends.example:5781')
  expect(message).not.toMatch(/Expires:|Advanced HTTPS|127\.0\.0\.1/)
  fireEvent.click(screen.getByRole('button', { name: 'Back to invites' }))
  expect(parseServerInvitation(message)).toEqual({
    address: 'friends.example:5781',
    httpsPort: '',
    code,
    identity,
  })
  expect(screen.queryByRole('button', { name: 'Copy link' })).not.toBeInTheDocument()
})

it('only copies HTTPS for the endpoint authenticated by the active public session', async () => {
  const verified = { ...endpoint, host: 'games.example' }
  const installRevision = 'cd'.repeat(20)
  vi.stubEnv('VITE_SIDEBAND_INSTALL_URL', `https://get.example/download/${installRevision}/`)
  vi.mocked(invokeBridge).mockImplementation(async (command) =>
    command === 'create_server_invite'
      ? { id: row.id, code, identity: 'public', endpoint: verified, expiresAt, installRevision }
      : [row],
  )
  render(
    <InviteManager
      server={{ ...server, host: 'saved.example' }}
      view={view}
      connected
      close={() => {}}
    />,
  )
  await screen.findByText('00000001')
  fireEvent.click(screen.getByRole('button', { name: 'Create invite' }))
  const button = await screen.findByRole('button', { name: 'Copy link' })
  fireEvent.click(button)
  await screen.findByText('Web link copied. Your friend can open it in a browser.')
  expect(copy.mock.calls[0]![0]).toBe('https://games.example:8443/join#5781:' + code)
  fireEvent.click(screen.getByRole('button', { name: 'Copy invitation' }))
  await screen.findByText(/Invitation copied\./)
  expect(copy.mock.calls[1]![0]).not.toContain('Need the app?')
  expect(parseServerInvitation(copy.mock.calls[1]![0])).toEqual(
    parseInvitationLink(copy.mock.calls[0]![0]),
  )
  fireEvent.click(screen.getByText('games.example:5781'))
  fireEvent.change(screen.getByLabelText('HTTPS port (if different)'), { target: { value: '443' } })
  expect(screen.queryByText(/Invitation copied\./)).not.toBeInTheDocument()
  fireEvent.click(button)
  await screen.findByText('Link copied. Your friend can open it in Sideband.')
  expect(copy.mock.calls[2]![0]).toBe(
    'sideband://join?address=games.example%3A5781&https=443#p.' + code,
  )
})

it('ignores late clipboard errors after editing the destination', async () => {
  let deny!: () => void
  copy.mockReturnValueOnce(
    new Promise<void>((_, reject) => {
      deny = () => reject(new Error('Clipboard unavailable'))
    }),
  )
  render(<InviteManager server={server} view={view} connected close={() => {}} />)
  await screen.findByText('00000001')
  fireEvent.click(screen.getByRole('button', { name: 'Create invite' }))
  const button = await screen.findByRole('button', { name: 'Copy link' })
  fireEvent.click(button)
  fireEvent.click(screen.getByTitle('Shared server address'))
  fireEvent.change(screen.getByLabelText('Address your guest can reach'), {
    target: { value: 'other.example:8443' },
  })
  fireEvent.click(button)
  await screen.findByText(/Link copied\./)
  await act(async () => deny())
  expect(
    screen.queryByRole('textbox', { name: /Clipboard access is unavailable/ }),
  ).not.toBeInTheDocument()
  expect(parseInvitationLink(copy.mock.calls[1]![0])).toEqual({
    address: 'other.example:8443',
    httpsPort: '',
    code,
    identity,
  })
})

it('ignores status changes and refreshes the use counts when someone joins', async () => {
  scoped()
  const show = (members: MemberView[]) => (
    <InviteManager server={server} view={{ ...view, members }} connected close={() => {}} />
  )
  const app = render(show([]))
  await screen.findByText('0 / 1')
  vi.mocked(invokeBridge).mockClear()
  await memberEvent()
  expect(invokeBridge).not.toHaveBeenCalled()
  vi.mocked(invokeBridge).mockResolvedValue([{ ...row, uses: 1 }])
  app.rerender(show([guest]))
  await screen.findByText('Used up')
  expect(invokeBridge).toHaveBeenCalledTimes(1)
  app.rerender(show([{ ...guest, presence: 'online', displayName: 'Robin' }]))
  await memberEvent()
  expect(invokeBridge).toHaveBeenCalledTimes(1)
})
it('keeps the list when a background refresh fails', async () => {
  scoped()
  render(<InviteManager server={server} view={view} connected close={() => {}} />)
  await screen.findByText('00000001')
  vi.mocked(invokeBridge).mockRejectedValueOnce({ code: 'timeout', message: 'Timed out' })
  await accessChanged()
  expect(screen.getByRole('alert')).toHaveTextContent('Timed out')
  expect(screen.getByText('00000001')).toBeInTheDocument()
})
it('creates nothing until the list was read, so an older invite is not taken for it', async () => {
  vi.mocked(invokeBridge).mockRejectedValueOnce({ code: 'timeout', message: 'Timed out' })
  render(<InviteManager server={server} view={view} connected close={() => {}} />)
  await screen.findByText('Timed out')
  expect(screen.getByRole('button', { name: 'Create invite' })).toBeDisabled()
  fireEvent.click(screen.getByRole('button', { name: 'Refresh' }))
  await screen.findByText('00000001')
  expect(screen.getByRole('button', { name: 'Create invite' })).toBeEnabled()
})
