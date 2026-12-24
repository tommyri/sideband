import '@testing-library/jest-dom/vitest'
import { cleanup, fireEvent, render, screen, waitFor, act } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { AuditLog } from './AuditLog'
import { auditFilters } from './audit'
import { invokeBridge } from '../../lib/tauri'
import type { AuditEntryView } from '../../lib/generated/AuditEntryView'
import type { ServerView } from '../../lib/generated/ServerView'
import { accessChanged, guest, memberEvent, scoped } from './testEvents'
vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
const row: AuditEntryView = {
  id: '00000000000000000000000001',
  actorId: null,
  action: 'server.update',
  targetKind: 'server',
  targetId: null,
  details: '{"name":"<script>alert(1)</script>"}',
  createdAt: 1000,
}
const view: ServerView = {
  ownUserId: 'own',
  canModerateMembers: false,
  canManageServer: false,
  canManageRoles: false,
  canManageChannels: false,
  canManageWebhooks: false,
  canViewAuditLog: true,
  canCreateInvites: false,
  canManageInvites: false,
  channels: [],
  directMessages: [],
  moreDirectMessages: false,
  members: [],
  participants: [],
  activeVoice: null,
}
beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true
  }
  HTMLDialogElement.prototype.close = function () {
    this.open = false
  }
  vi.mocked(invokeBridge).mockReset().mockResolvedValue([row])
})
afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
})
it('validates exact actor and time filters', () => {
  expect(auditFilters('', ' invite.create ', '', '')).toEqual({
    actor: null,
    action: 'invite.create',
    since: null,
    until: null,
  })
  expect(auditFilters(row.id, '', '2026-01-01T12:00', '2026-01-01T13:00').until).toBeGreaterThan(0)
  expect(() => auditFilters('not-id', '', '', '')).toThrow('user ID')
  expect(() => auditFilters('', '', '2026-01-02T12:00', '2026-01-01T12:00')).toThrow('earlier')
  expect(() => auditFilters('', '', 'bad date', '')).toThrow('valid date')
  expect(() => auditFilters('', 'ø'.repeat(65), '', '')).toThrow('128 bytes')
})
it('shows system actors and treats event details as text', async () => {
  render(<AuditLog server="server" view={view} connected close={() => {}} />)
  expect(await screen.findByText('System')).toBeInTheDocument()
  fireEvent.click(screen.getByText('Inspect event'))
  expect(screen.getByText(row.details)).toBeInTheDocument()
  expect(document.querySelector('script')).toBeNull()
})
it('keeps filters with older pages and starts over when filters are applied or reset', async () => {
  const page = Array.from({ length: 50 }, (_, i) => ({
    ...row,
    id: String(100 - i).padStart(26, '0'),
  }))
  vi.mocked(invokeBridge).mockResolvedValue(page)
  render(<AuditLog server="server" view={view} connected close={() => {}} />)
  await screen.findByRole('button', { name: 'Load older events' })
  fireEvent.change(screen.getByLabelText('Action'), { target: { value: 'invite.create' } })
  fireEvent.click(screen.getByRole('button', { name: 'Apply filters' }))
  await waitFor(() =>
    expect(invokeBridge).toHaveBeenLastCalledWith('audit_page', {
      query: {
        serverId: 'server',
        before: null,
        actor: null,
        action: 'invite.create',
        since: null,
        until: null,
      },
    }),
  )
  await waitFor(() =>
    expect(screen.getByRole('button', { name: 'Load older events' })).toBeEnabled(),
  )
  vi.mocked(invokeBridge).mockResolvedValueOnce([row])
  fireEvent.click(screen.getByRole('button', { name: 'Load older events' }))
  await waitFor(() => expect(screen.getAllByRole('row')).toHaveLength(52))
  expect(invokeBridge).toHaveBeenLastCalledWith('audit_page', {
    query: expect.objectContaining({ before: page[49]!.id, action: 'invite.create' }),
  })
  fireEvent.click(screen.getByRole('button', { name: 'Reset filters' }))
  await waitFor(() =>
    expect(invokeBridge).toHaveBeenLastCalledWith('audit_page', {
      query: expect.objectContaining({ before: null, action: null }),
    }),
  )
})
it('clears rows after server denial and can refresh to recover', async () => {
  render(<AuditLog server="server" view={view} connected close={() => {}} />)
  await screen.findByText('server.update')
  vi.mocked(invokeBridge).mockRejectedValueOnce({
    code: 'forbidden',
    message: 'Permission denied',
  })
  fireEvent.click(screen.getByRole('button', { name: 'Refresh' }))
  await screen.findByText('Permission denied')
  expect(screen.queryByText('server.update')).not.toBeInTheDocument()
  fireEvent.click(screen.getByRole('button', { name: 'Refresh' }))
  await screen.findByText('server.update')
  expect(screen.queryByRole('alert')).not.toBeInTheDocument()
})
it('ignores stale responses after filter changes, and keeps its rows while offline', async () => {
  let resolve!: (rows: AuditEntryView[]) => void
  vi.mocked(invokeBridge).mockReturnValueOnce(
    new Promise((done) => {
      resolve = done
    }),
  )
  const result = render(<AuditLog server="server" view={view} connected close={() => {}} />)
  vi.mocked(invokeBridge).mockResolvedValueOnce([{ ...row, action: 'invite.create' }])
  fireEvent.change(screen.getByLabelText('Action'), { target: { value: 'invite.create' } })
  fireEvent.click(screen.getByRole('button', { name: 'Apply filters' }))
  await screen.findByText('invite.create')
  await act(async () => resolve([row]))
  expect(screen.queryByText('server.update')).not.toBeInTheDocument()
  result.rerender(<AuditLog server="server" view={view} connected={false} close={() => {}} />)
  // The rows stay to read, but nothing asks the server.
  expect(screen.getByText('invite.create')).toBeInTheDocument()
  expect(screen.getByLabelText('Action')).toHaveAttribute('readonly')
  for (const name of ['Refresh', 'Apply filters', 'Reset filters'])
    expect(screen.getByRole('button', { name })).toBeDisabled()
  vi.mocked(invokeBridge).mockResolvedValueOnce([{ ...row, action: 'invite.revoke' }])
  result.rerender(<AuditLog server="server" view={view} connected close={() => {}} />)
  await screen.findByText('invite.revoke')
  result.rerender(
    <AuditLog
      server="server"
      view={{ ...view, canViewAuditLog: false }}
      connected
      close={() => {}}
    />,
  )
  expect(screen.queryByRole('table')).not.toBeInTheDocument()
  expect(screen.getByRole('button', { name: 'Apply filters' })).toBeDisabled()
})

const entry = (n: number) => ({ ...row, id: String(n).padStart(26, '0'), action: 'event.' + n })
const entries = (from: number, count: number) =>
  Array.from({ length: count }, (_, i) => entry(from - i))
/** Three pages: 200 to 151, 150 to 101 and 100 to 91. */
async function threePages() {
  vi.mocked(invokeBridge)
    .mockResolvedValueOnce(entries(200, 50))
    .mockResolvedValueOnce(entries(150, 50))
    .mockResolvedValueOnce(entries(100, 10))
  const app = render(<AuditLog server="server" view={view} connected close={() => {}} />)
  fireEvent.click(await screen.findByRole('button', { name: 'Load older events' }))
  await screen.findByText('event.101')
  fireEvent.click(screen.getByRole('button', { name: 'Load older events' }))
  await screen.findByText('event.91')
  vi.mocked(invokeBridge).mockClear()
  return app
}

it('ignores status and profile changes with several pages loaded, but shows the new name', async () => {
  scoped()
  const app = await threePages()
  await memberEvent()
  app.rerender(
    <AuditLog
      server="server"
      view={{ ...view, members: [{ ...guest, presence: 'online', displayName: 'Robin' }] }}
      connected
      close={() => {}}
    />,
  )
  await memberEvent()
  expect(invokeBridge).not.toHaveBeenCalled()
  expect(screen.getAllByRole('row')).toHaveLength(111)
  expect(document.querySelector('#audit-actors option')).toHaveTextContent('Robin')
})
it('adds new events after a role change without losing older pages', async () => {
  scoped()
  await threePages()
  // More than one page was added, so the log must not get a gap.
  vi.mocked(invokeBridge)
    .mockResolvedValueOnce(entries(260, 50))
    .mockResolvedValueOnce(entries(210, 50))
  await accessChanged()
  await screen.findByText('event.260')
  expect(invokeBridge).toHaveBeenCalledTimes(2)
  const shown = screen.getAllByText(/^event\.\d+$/).map((cell) => cell.firstChild!.textContent)
  expect(shown).toEqual(entries(260, 170).map(({ action }) => action))
  expect(screen.queryByRole('button', { name: 'Load older events' })).toBeNull()
})
it('keeps every page when a background refresh fails and clears them when access is refused', async () => {
  scoped()
  await threePages()
  vi.mocked(invokeBridge).mockRejectedValueOnce({ code: 'timeout', message: 'Timed out' })
  await accessChanged()
  expect(screen.getByRole('alert')).toHaveTextContent('Timed out')
  expect(screen.getAllByRole('row')).toHaveLength(111)
  vi.mocked(invokeBridge).mockRejectedValueOnce({ code: 'forbidden', message: 'Refused' })
  await accessChanged()
  expect(screen.getByRole('alert')).toHaveTextContent('Refused')
  expect(screen.queryByText('event.200')).toBeNull()
})
it('loads the older page asked for during a background refresh', async () => {
  scoped()
  vi.mocked(invokeBridge).mockResolvedValueOnce(entries(200, 50))
  render(<AuditLog server="server" view={view} connected close={() => {}} />)
  const older = await screen.findByRole('button', { name: 'Load older events' })
  let finish!: (rows: AuditEntryView[]) => void
  vi.mocked(invokeBridge)
    .mockReturnValueOnce(new Promise((done) => (finish = done)))
    .mockResolvedValueOnce(entries(150, 10))
  await accessChanged()
  expect(older).toBeEnabled()
  fireEvent.click(older)
  await act(async () => finish(entries(201, 50)))
  await screen.findByText('event.141')
  expect(screen.getByText('event.201')).toBeInTheDocument()
  expect(screen.getAllByRole('row')).toHaveLength(62)
  expect(invokeBridge).toHaveBeenCalledTimes(3)
})
it('removes the log at once with the permission and never shows the old rows again', async () => {
  scoped()
  const app = await threePages()
  const show = (canViewAuditLog: boolean) =>
    app.rerender(
      <AuditLog server="server" view={{ ...view, canViewAuditLog }} connected close={() => {}} />,
    )
  show(false)
  expect(screen.queryByText('event.200')).toBeNull()
  vi.mocked(invokeBridge).mockReturnValueOnce(new Promise(() => {}))
  show(true)
  expect(screen.queryByText('event.200')).toBeNull()
  expect(screen.getByRole('status')).toHaveTextContent('Loading audit log')
})
