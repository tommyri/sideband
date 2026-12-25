import '@testing-library/jest-dom/vitest'
import { cleanup, fireEvent, render, screen, waitFor, within, act } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { WebhookManager } from './WebhookManager'
import { webhookName } from './webhooks'
import { invokeBridge } from '../../lib/tauri'
import type { WebhookView } from '../../lib/generated/WebhookView'
import type { ServerView } from '../../lib/generated/ServerView'
import { accessChanged, guest, memberEvent, scoped } from './testEvents'
vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
const row: WebhookView = {
  id: 'hook',
  channelId: 'text',
  name: 'Builds',
  createdBy: 'own',
  createdAt: 1000,
  revokedAt: null,
  waiting: [],
}
const view: ServerView = {
  ownUserId: 'own',
  canModerateMembers: false,
  canManageServer: false,
  canManageRoles: false,
  canManageChannels: false,
  canManageWebhooks: true,
  canViewAuditLog: false,
  canCreateInvites: false,
  canManageInvites: false,
  channels: [
    {
      id: 'text',
      parentId: null,
      name: 'general',
      kind: 2,
      profile: '',
      position: 0,
      slowModeSeconds: 0,
      userLimit: null,
      canJoin: false,
      canSpeak: false,
      unread: false,
      mentions: 0,
    },
  ],
  directMessages: [],
  moreDirectMessages: false,
  members: [],
  participants: [],
  activeVoice: null,
}
const secret = 'https://example.test:5781/api/v1/webhooks/hook/SECRET'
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
      command === 'webhook_page'
        ? [row]
        : command === 'create_server_webhook'
          ? { id: row.id, url: secret }
          : undefined,
    )
})
afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
})
it('validates names and creates with a text channel, revealing/copying the URL once', async () => {
  expect(webhookName(' Builds ')).toBe('Builds')
  expect(webhookName('😀'.repeat(80))).toHaveLength(160)
  for (const input of ['', ' ', 'a'.repeat(81)]) expect(() => webhookName(input)).toThrow()
  const result = render(<WebhookManager server="server" view={view} connected close={() => {}} />)
  await screen.findByText('Builds')
  fireEvent.change(screen.getByLabelText('Name'), { target: { value: ' Deploys ' } })
  fireEvent.click(screen.getByRole('button', { name: 'Create webhook' }))
  await screen.findByDisplayValue(secret)
  expect(invokeBridge).toHaveBeenCalledWith('create_server_webhook', {
    serverId: 'server',
    channelId: 'text',
    name: 'Deploys',
  })
  fireEvent.click(screen.getByRole('button', { name: 'Copy URL' }))
  await screen.findByText('Webhook URL copied.')
  expect(copy).toHaveBeenCalledWith(secret)
  expect(screen.getByRole('button', { name: 'Create webhook' })).toBeDisabled()
  result.unmount()
  render(<WebhookManager server="server" view={view} connected close={() => {}} />)
  expect(screen.queryByDisplayValue(secret)).not.toBeInTheDocument()
})
it('offers manual copy and discards a revealed URL on disconnection', async () => {
  copy.mockRejectedValue(new Error('denied'))
  const result = render(<WebhookManager server="server" view={view} connected close={() => {}} />)
  await screen.findByRole('table')
  fireEvent.change(screen.getByLabelText('Name'), { target: { value: 'Builds' } })
  fireEvent.click(screen.getByRole('button', { name: 'Create webhook' }))
  fireEvent.click(await screen.findByRole('button', { name: 'Copy URL' }))
  await screen.findByText(/Clipboard access failed/)
  expect(screen.getByDisplayValue(secret)).toBeInTheDocument()
  result.rerender(<WebhookManager server="server" view={view} connected={false} close={() => {}} />)
  expect(screen.queryByDisplayValue(secret)).not.toBeInTheDocument()
  expect(screen.getByRole('status')).toHaveTextContent(
    'The URL for Builds is no longer shown.' +
      'Sideband hides it when the connection drops. If you didn’t save it, revoke Builds and create a new webhook.',
  )
  expect(screen.queryByRole('button', { name: 'Create webhook' })).toBeNull()
  expect(screen.queryByRole('button', { name: 'Dismiss' })).toBeNull()
  result.rerender(<WebhookManager server="server" view={view} connected close={() => {}} />)
  expect(await screen.findByRole('table')).toBeInTheDocument()
  expect(screen.queryByDisplayValue(secret)).not.toBeInTheDocument()
  fireEvent.click(screen.getByRole('button', { name: 'Dismiss' }))
  expect(screen.queryByText(/is no longer shown/)).toBeNull()
})
it('requires confirmation and retains a webhook on revoke denial', async () => {
  vi.mocked(invokeBridge).mockImplementation(async (command) => {
    if (command === 'revoke_server_webhook') throw { message: 'Permission denied' }
    return [row]
  })
  render(<WebhookManager server="server" view={view} connected close={() => {}} />)
  fireEvent.click(await screen.findByRole('button', { name: 'Revoke' }))
  expect(invokeBridge).not.toHaveBeenCalledWith('revoke_server_webhook', expect.anything())
  fireEvent.click(
    within(screen.getByRole('alertdialog')).getByRole('button', { name: 'Confirm revoke' }),
  )
  await screen.findByText('Permission denied')
  expect(screen.getByText('Active')).toBeInTheDocument()
  expect(screen.getByRole('button', { name: 'Confirm revoke' })).toBeEnabled()
  vi.mocked(invokeBridge).mockImplementation(async (command) =>
    command === 'webhook_page' ? [{ ...row, revokedAt: 2000 }] : undefined,
  )
  fireEvent.click(screen.getByRole('button', { name: 'Confirm revoke' }))
  await screen.findByText('Revoked')
  // Nothing can be done with a revoked webhook, so it has no buttons.
  expect(screen.queryByRole('button', { name: 'Revoke' })).toBeNull()
  expect(screen.queryByRole('button', { name: /^Preview a card/ })).toBeNull()
})
it('paginates metadata and clears it after access loss', async () => {
  const page = Array.from({ length: 50 }, (_, i) => ({
    ...row,
    id: String(100 - i),
    name: `Build ${i}`,
  }))
  vi.mocked(invokeBridge)
    .mockResolvedValueOnce(page)
    .mockResolvedValueOnce([row])
    .mockRejectedValueOnce({ code: 'forbidden', message: 'Access removed' })
  render(<WebhookManager server="server" view={view} connected close={() => {}} />)
  fireEvent.click(await screen.findByRole('button', { name: 'Load older webhooks' }))
  await screen.findByText('Builds')
  expect(invokeBridge).toHaveBeenLastCalledWith('webhook_page', {
    serverId: 'server',
    before: '51',
  })
  expect(screen.getAllByRole('row')).toHaveLength(52)
  fireEvent.click(screen.getByRole('button', { name: 'Refresh' }))
  await screen.findByText('Access removed')
  expect(screen.queryByRole('table')).not.toBeInTheDocument()
  expect(screen.queryByText('Builds')).not.toBeInTheDocument()
})
it('never requests metadata without permission and rejects unavailable channels', async () => {
  const result = render(
    <WebhookManager
      server="server"
      view={{ ...view, canManageWebhooks: false }}
      connected
      close={() => {}}
    />,
  )
  expect(invokeBridge).not.toHaveBeenCalled()
  expect(screen.getByRole('button', { name: 'Create webhook' })).toBeDisabled()
  result.rerender(
    <WebhookManager server="server" view={{ ...view, channels: [] }} connected close={() => {}} />,
  )
  expect(screen.getByRole('button', { name: 'Create webhook' })).toBeDisabled()
})
it('does not reveal a late mutation response after connection loss', async () => {
  let resolve!: (value: unknown) => void
  vi.mocked(invokeBridge).mockImplementation(async (command) =>
    command === 'create_server_webhook'
      ? new Promise((done) => {
          resolve = done
        })
      : [row],
  )
  const result = render(<WebhookManager server="server" view={view} connected close={() => {}} />)
  await screen.findByRole('table')
  fireEvent.change(screen.getByLabelText('Name'), { target: { value: 'Builds' } })
  fireEvent.click(screen.getByRole('button', { name: 'Create webhook' }))
  await waitFor(() => expect(screen.getByRole('button', { name: 'Close' })).toBeDisabled())
  result.rerender(<WebhookManager server="server" view={view} connected={false} close={() => {}} />)
  await act(async () => resolve({ id: 'hook', url: secret }))
  expect(screen.queryByDisplayValue(secret)).not.toBeInTheDocument()
  // It was not made, so the name stays and nothing is created by itself.
  result.rerender(<WebhookManager server="server" view={view} connected close={() => {}} />)
  await screen.findByText('Couldn’t save. Your changes are still here.')
  expect(screen.getByLabelText('Name')).toHaveValue('Builds')
  expect(creates()).toHaveLength(1)
})
const creates = () =>
  vi.mocked(invokeBridge).mock.calls.filter(([name]) => name === 'create_server_webhook')
it('says that the URL is gone when an interrupted webhook was made', async () => {
  let rows = [row]
  vi.mocked(invokeBridge).mockImplementation(async (command) =>
    command === 'create_server_webhook' ? new Promise(() => {}) : rows,
  )
  const show = (connected: boolean) => (
    <WebhookManager server="server" view={view} connected={connected} close={() => {}} />
  )
  const result = render(show(true))
  await screen.findByText('Builds')
  fireEvent.change(screen.getByLabelText('Name'), { target: { value: 'Deploys' } })
  fireEvent.click(screen.getByRole('button', { name: 'Create webhook' }))
  result.rerender(show(false))
  expect(screen.getByRole('alert')).toHaveTextContent('Your changes may have been saved.')
  rows = [{ ...row, id: row.id + 'Z', name: 'Deploys', createdBy: view.ownUserId }, row]
  result.rerender(show(true))
  await screen.findByText('The URL for Deploys is no longer shown.')
  expect(screen.getByLabelText('Name')).toHaveValue('')
  expect(creates()).toHaveLength(1)
})

async function createdWebhook() {
  const app = render(<WebhookManager server="server" view={view} connected close={() => {}} />)
  await screen.findByText('Builds')
  fireEvent.change(screen.getByLabelText('Name'), { target: { value: 'Deploys' } })
  fireEvent.click(screen.getByRole('button', { name: 'Create webhook' }))
  await screen.findByDisplayValue(secret)
  await waitFor(() => expect(screen.getByRole('button', { name: 'Refresh' })).toBeEnabled())
  vi.mocked(invokeBridge).mockClear()
  return app
}
it('keeps a new URL through status changes and a failed background refresh', async () => {
  scoped()
  const app = await createdWebhook()
  await memberEvent()
  app.rerender(
    <WebhookManager
      server="server"
      view={{ ...view, members: [{ ...guest, presence: 'online' }] }}
      connected
      close={() => {}}
    />,
  )
  expect(invokeBridge).not.toHaveBeenCalled()
  vi.mocked(invokeBridge).mockRejectedValueOnce({ code: 'timeout', message: 'Timed out' })
  await accessChanged()
  expect(screen.getByRole('alert')).toHaveTextContent('Timed out')
  expect(screen.getByDisplayValue(secret)).toBeInTheDocument()
  expect(screen.getByText('Builds')).toBeInTheDocument()
  // The next successful refresh also withdraws the error.
  await accessChanged()
  expect(screen.queryByRole('alert')).toBeNull()
  expect(screen.getByDisplayValue(secret)).toBeInTheDocument()
})
it('keeps a new URL when the list cannot be read right after creating it', async () => {
  vi.mocked(invokeBridge)
    .mockResolvedValueOnce([row])
    .mockResolvedValueOnce({ id: 'hook', url: secret })
    .mockRejectedValueOnce({ code: 'timeout', message: 'Timed out' })
  render(<WebhookManager server="server" view={view} connected close={() => {}} />)
  await screen.findByText('Builds')
  fireEvent.change(screen.getByLabelText('Name'), { target: { value: 'Deploys' } })
  fireEvent.click(screen.getByRole('button', { name: 'Create webhook' }))
  await screen.findByText('Timed out')
  expect(screen.getByDisplayValue(secret)).toBeInTheDocument()
})
it('removes a new URL when access is refused or the permission is gone', async () => {
  scoped()
  const app = await createdWebhook()
  vi.mocked(invokeBridge).mockRejectedValueOnce({ code: 'forbidden', message: 'Refused' })
  await accessChanged()
  expect(screen.queryByDisplayValue(secret)).toBeNull()
  expect(screen.queryByText('Builds')).toBeNull()
  app.unmount()
  const second = await createdWebhook()
  second.rerender(
    <WebhookManager
      server="server"
      view={{ ...view, canManageWebhooks: false }}
      connected
      close={() => {}}
    />,
  )
  expect(screen.queryByDisplayValue(secret)).toBeNull()
  expect(screen.queryByText('Builds')).toBeNull()
})
it('reads every loaded page again after a role change', async () => {
  scoped()
  const hooks = (from: number, count: number, revokedAt: number | null = null) =>
    Array.from({ length: count }, (_, i) => ({
      ...row,
      id: String(from - i).padStart(26, '0'),
      name: 'Build ' + (from - i),
      revokedAt,
    }))
  vi.mocked(invokeBridge)
    .mockResolvedValueOnce(hooks(100, 50))
    .mockResolvedValueOnce(hooks(50, 10))
    .mockResolvedValueOnce(hooks(100, 50))
    .mockResolvedValueOnce(hooks(50, 10, 2000))
  render(<WebhookManager server="server" view={view} connected close={() => {}} />)
  fireEvent.click(await screen.findByRole('button', { name: 'Load older webhooks' }))
  await screen.findByText('Build 41')
  await accessChanged()
  await waitFor(() => expect(screen.getAllByText('Revoked')).toHaveLength(10))
  expect(screen.getAllByRole('row')).toHaveLength(61)
})
it('creates nothing until the list was read, so an older webhook is not taken for it', async () => {
  vi.mocked(invokeBridge).mockRejectedValueOnce({ code: 'timeout', message: 'Timed out' })
  render(<WebhookManager server="server" view={view} connected close={() => {}} />)
  await screen.findByText('Timed out')
  expect(screen.getByRole('button', { name: 'Create webhook' })).toBeDisabled()
  fireEvent.click(screen.getByRole('button', { name: 'Refresh' }))
  await screen.findByText('Builds')
  expect(screen.getByRole('button', { name: 'Create webhook' })).toBeEnabled()
})

describe('a group that is waiting', () => {
  const group = {
    id: 'ferry',
    name: 'The Last Ferry',
    posts: 7,
    postsAt: new Date(2026, 11, 25, 19, 15).getTime(),
  }
  let waiting: (typeof group)[]
  let post: () => Promise<unknown>
  const show = (connected = true) => (
    <WebhookManager server="server" view={view} connected={connected} close={() => {}} />
  )
  const button = () => screen.findByRole('button', { name: 'Post The Last Ferry now' })
  beforeEach(() => {
    waiting = [group]
    post = async () => void (waiting = [])
    vi.mocked(invokeBridge).mockImplementation(async (command) =>
      command === 'webhook_page'
        ? [{ ...row, waiting }]
        : command === 'post_waiting_group'
          ? post()
          : undefined,
    )
  })
  it('says when it goes out and posts it early', async () => {
    render(show())
    const now = await button()
    expect(screen.getByText(/^7 posts so far\. They go out as one card at /)).toBeInTheDocument()
    fireEvent.click(now)
    await screen.findByText('The Last Ferry was posted in #general.')
    expect(invokeBridge).toHaveBeenCalledWith('post_waiting_group', {
      serverId: 'server',
      webhookId: 'hook',
      groupId: 'ferry',
    })
    await waitFor(() => expect(screen.queryByText(/posts so far/)).toBeNull())
  })
  it('keeps the group when it could not be posted', async () => {
    waiting = [{ ...group, posts: 1 }]
    post = async () => {
      throw { code: 'invalid_post', message: 'Try again in a moment.' }
    }
    render(show())
    fireEvent.click(await button())
    expect(await screen.findByRole('alert')).toHaveTextContent('Try again in a moment.')
    expect(screen.getByText(/^1 post so far\. It goes out at /)).toBeInTheDocument()
  })
  it.each([
    [[], 'The Last Ferry was posted in #general.'],
    [[group], 'The Last Ferry wasn’t posted. It’s still waiting.'],
  ])('finds out what happened when the answer was lost', async (left, words) => {
    post = () => new Promise(() => {})
    const { rerender } = render(show())
    fireEvent.click(await button())
    rerender(show(false))
    waiting = left
    rerender(show())
    await screen.findByText(words)
  })
  it('looks again when a group is due', async () => {
    waiting = [{ ...group, postsAt: Date.now() - 1000 }]
    vi.useFakeTimers({ shouldAdvanceTime: true })
    try {
      render(show())
      await button()
      waiting = []
      await act(() => vi.advanceTimersByTimeAsync(6000))
      await waitFor(() => expect(screen.queryByText(/posts so far/)).toBeNull())
    } finally {
      vi.useRealTimers()
    }
  })
})
