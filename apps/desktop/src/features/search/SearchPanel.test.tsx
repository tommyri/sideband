import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { SearchPanel } from './SearchPanel'
import { invokeBridge } from '../../lib/tauri'
import { navigateMessage } from '../chat/navigation'
import { conversationChanged, revisions } from '../../lib/view-revisions'
import { receiveChatEvent } from '../chat/api'
import type { ServerView } from '../../lib/generated/ServerView'
import type { ClientEventPayload } from '../../lib/generated/ClientEventPayload'
import type { SearchResult } from '../../lib/generated/SearchResult'
vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
vi.mock('../chat/navigation', () => ({ navigateMessage: vi.fn() }))
const view = {
  canModerateMembers: false,
  ownUserId: 'me',
  members: [],
  directMessages: [],
  moreDirectMessages: false,
  channels: [{ id: 'channel', name: 'general', kind: 2 }],
} as unknown as ServerView
const row: SearchResult = {
  id: 'message',
  channelId: 'channel',
  authorId: 'me',
  authorName: 'Alex',
  createdAt: '1000',
  excerpt: '<script> \u0001launch\u0002 details',
}
beforeEach(() => {
  vi.clearAllMocks()
})
afterEach(cleanup)
function search() {
  fireEvent.change(screen.getByLabelText('Search words'), { target: { value: 'launch' } })
  fireEvent.click(screen.getByRole('button', { name: 'Search' }))
}
it('renders safe highlights and navigates to the selected message', async () => {
  vi.mocked(invokeBridge).mockResolvedValue([row])
  const onJump = vi.fn()
  const { container } = render(<SearchPanel server="server" view={view} active onJump={onJump} />)
  expect(screen.getByRole('status')).toHaveTextContent('Newest matches first')
  search()
  await screen.findByText('1 result · Newest first')
  expect(container.querySelector('mark')).toHaveTextContent('launch')
  expect(container.querySelector('script')).toBeNull()
  expect(invokeBridge).toHaveBeenCalledWith('search_messages', {
    serverId: 'server',
    query: { q: 'launch', channel: null, from: null, before: null, after: null, has: null },
  })
  fireEvent.click(screen.getByRole('button', { name: 'Jump to message by Alex' }))
  expect(navigateMessage).toHaveBeenCalledWith('sideband://message/server/channel/message')
  expect(onJump).toHaveBeenCalledWith('channel')
  expect(screen.getByRole('button', { name: 'Jump to message by Alex' })).toHaveAttribute(
    'aria-current',
    'true',
  )
})
it('discards delayed results after permissions change and removes existing matches on deletion', async () => {
  let resolve!: (rows: SearchResult[]) => void
  vi.mocked(invokeBridge).mockReturnValueOnce(
    new Promise((r) => {
      resolve = r
    }),
  )
  render(<SearchPanel server="server" view={view} active onJump={vi.fn()} />)
  search()
  act(() =>
    receiveChatEvent({ serverId: 'server', occurredAtMs: 1, event: { kind: 'channelsChanged' } }),
  )
  await act(async () => {
    resolve([row])
  })
  expect(screen.queryByText('Alex')).not.toBeInTheDocument()
  vi.mocked(invokeBridge).mockResolvedValue([row])
  search()
  await screen.findByText('Alex')
  act(() =>
    receiveChatEvent({
      serverId: 'server',
      occurredAtMs: 1,
      event: { kind: 'messageRevised', message: 'message' },
    }),
  )
  expect(screen.queryByText('Alex')).not.toBeInTheDocument()
  // The only match is gone, but the words may match other messages.
  expect(screen.getByRole('status')).toHaveTextContent('Search again for current results')
})
it('hides revoked conversations on rerender and reports invalid date filters', async () => {
  vi.mocked(invokeBridge).mockResolvedValue([row])
  const props = { server: 'server', view, active: true, onJump: vi.fn() }
  const { rerender } = render(<SearchPanel {...props} />)
  search()
  await screen.findByText('Alex')
  rerender(<SearchPanel {...props} view={{ ...view, channels: [] }} />)
  expect(screen.queryByText('Alex')).not.toBeInTheDocument()
  fireEvent.click(screen.getByRole('button', { name: 'Search filters' }))
  fireEvent.change(screen.getByLabelText('After (UTC)'), { target: { value: '2026-11-10' } })
  fireEvent.change(screen.getByLabelText('Before (UTC)'), { target: { value: '2026-11-01' } })
  search()
  await waitFor(() => expect(screen.getByRole('alert')).toHaveTextContent('After must be earlier'))
  expect(invokeBridge).toHaveBeenCalledTimes(1)
})

it('preserves query and UTC filters on a hidden response, then purges a revoked match', async () => {
  let respond!: (rows: SearchResult[]) => void
  vi.mocked(invokeBridge).mockReturnValueOnce(
    new Promise((r) => {
      respond = r
    }),
  )
  const props = { server: 'server', view, onJump: vi.fn() }
  const { rerender } = render(<SearchPanel {...props} active />)
  fireEvent.click(screen.getByRole('button', { name: 'Search filters' }))
  fireEvent.change(screen.getByLabelText('Channel'), { target: { value: 'channel' } })
  fireEvent.change(screen.getByLabelText('After (UTC)'), { target: { value: '2026-12-18' } })
  fireEvent.change(screen.getByLabelText('Contains'), { target: { value: 'image' } })
  search()
  expect(invokeBridge).toHaveBeenCalledWith('search_messages', {
    serverId: 'server',
    query: {
      q: 'launch',
      channel: 'channel',
      from: null,
      before: null,
      after: Date.UTC(2026, 11, 18),
      has: 'image',
    },
  })
  expect(screen.getByRole('status')).toHaveTextContent('Searching')
  rerender(<SearchPanel {...props} active={false} />)
  await act(async () => respond([row]))
  expect(props.onJump).not.toHaveBeenCalled()
  expect(screen.queryByRole('button', { name: 'Jump to message by Alex' })).toBeNull()
  rerender(<SearchPanel {...props} active />)
  expect(screen.getByLabelText('Channel')).toHaveValue('channel')
  expect(screen.getByLabelText('After (UTC)')).toHaveValue('2026-12-18')
  expect(screen.getByRole('button', { name: 'Jump to message by Alex' })).toBeVisible()
  rerender(<SearchPanel {...props} active={false} />)
  act(() => conversationChanged('server', 'channel', true))
  rerender(<SearchPanel {...props} active />)
  expect(screen.queryByText('Alex')).not.toBeInTheDocument()
  expect(screen.getByLabelText('Search words')).toHaveValue('launch')
})
it('supports retry and returning to an empty query without retyping', async () => {
  vi.mocked(invokeBridge).mockRejectedValueOnce(new Error('Offline')).mockResolvedValueOnce([])
  render(<SearchPanel server="server" view={view} active onJump={vi.fn()} />)
  search()
  expect(await screen.findByRole('alert')).toHaveTextContent('Offline')
  fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
  fireEvent.click(await screen.findByRole('button', { name: 'Edit search' }))
  expect(screen.getByLabelText('Search words')).toHaveFocus()
  expect(screen.getByLabelText('Search words')).toHaveValue('launch')
  expect(screen.getByRole('status')).toHaveTextContent('No results')
})

it('keeps results through scoped presence changes and hides them on a permission change', async () => {
  const scoped = vi.spyOn(revisions, 'scoped').mockReturnValue(true)
  try {
    vi.mocked(invokeBridge).mockResolvedValueOnce([row])
    render(<SearchPanel server="server" view={view} active onJump={vi.fn()} />)
    search()
    const result = await screen.findByRole('button', { name: 'Jump to message by Alex' })
    expect(result).toHaveFocus()
    act(() =>
      receiveChatEvent({ serverId: 'server', occurredAtMs: 1, event: { kind: 'membersChanged' } }),
    )
    expect(result).toBeVisible()
    act(() => conversationChanged('server'))
    expect(result).not.toBeInTheDocument()
  } finally {
    scoped.mockRestore()
  }
})
it('ignores a late response for a superseded query', async () => {
  let respond!: (rows: SearchResult[]) => void
  vi.mocked(invokeBridge)
    .mockReturnValueOnce(
      new Promise((r) => {
        respond = r
      }),
    )
    .mockResolvedValueOnce([])
  render(<SearchPanel server="server" view={view} active onJump={vi.fn()} />)
  search()
  fireEvent.change(screen.getByLabelText('Search words'), { target: { value: 'other' } })
  fireEvent.click(screen.getByRole('button', { name: 'Search' }))
  await screen.findByText('No results for “other”')
  await act(async () => respond([row]))
  expect(screen.queryByRole('button', { name: 'Jump to message by Alex' })).toBeNull()
})

const receive = (event: ClientEventPayload) =>
  receiveChatEvent({ serverId: 'server', occurredAtMs: 1, event })
const matches = (count: number): SearchResult[] =>
  Array.from({ length: count }, (_, i) => ({
    ...row,
    id: 'message-' + i,
    authorName: 'Author ' + i,
    excerpt: 'excerpt ' + i,
  }))

it('keeps results through new messages, reactions and changes to other messages', async () => {
  vi.mocked(invokeBridge).mockResolvedValueOnce(matches(2))
  render(<SearchPanel server="server" view={view} active onJump={vi.fn()} />)
  search()
  await screen.findByText('2 results · Newest first')
  // A new message, a reaction and a loaded page are all the same event.
  act(() => {
    receive({ kind: 'messagesChanged', channel: 'channel' })
    conversationChanged('server', 'channel')
    receive({ kind: 'messageRevised', message: 'not listed' })
    receiveChatEvent({
      serverId: 'another server',
      occurredAtMs: 1,
      event: { kind: 'messageRevised', message: 'message-0' },
    })
  })
  expect(screen.getByText('2 results · Newest first')).toBeVisible()
  expect(screen.getAllByRole('listitem')).toHaveLength(2)
})

it('removes only the edited or deleted matches, also several at once', async () => {
  vi.mocked(invokeBridge).mockResolvedValueOnce(matches(4))
  render(<SearchPanel server="server" view={view} active onJump={vi.fn()} />)
  search()
  await screen.findByText('4 results · Newest first')
  fireEvent.click(screen.getByRole('button', { name: 'Jump to message by Author 3' }))
  // Both arrive before the list is drawn again.
  act(() => {
    receive({ kind: 'messageRevised', message: 'message-0' })
    receive({ kind: 'messageRevised', message: 'message-2' })
  })
  expect(screen.queryByText('excerpt 0')).toBeNull()
  expect(screen.queryByText('excerpt 2')).toBeNull()
  expect(screen.getByText('excerpt 1')).toBeVisible()
  expect(screen.getByText('2 results · Newest first')).toBeVisible()
  expect(screen.getByRole('button', { name: 'Jump to message by Author 3' })).toHaveAttribute(
    'aria-current',
    'true',
  )
})

it('still says that there can be more matches after one of the newest 50 is removed', async () => {
  vi.mocked(invokeBridge).mockResolvedValueOnce(matches(50))
  render(<SearchPanel server="server" view={view} active onJump={vi.fn()} />)
  search()
  await screen.findByText('Newest 50 results. Narrow your filters to find more.')
  act(() => receive({ kind: 'messageRevised', message: 'message-0' }))
  expect(screen.getByText('Newest 49 results. Narrow your filters to find more.')).toBeVisible()
})

it('leaves out a match that was edited or deleted while the search was running', async () => {
  let respond!: (rows: SearchResult[]) => void
  vi.mocked(invokeBridge).mockReturnValueOnce(
    new Promise((r) => {
      respond = r
    }),
  )
  render(<SearchPanel server="server" view={view} active onJump={vi.fn()} />)
  search()
  act(() => {
    receive({ kind: 'messagesChanged', channel: 'channel' })
    receive({ kind: 'messageRevised', message: 'message-0' })
  })
  await act(async () => respond(matches(2)))
  expect(screen.getByText('1 result · Newest first')).toBeVisible()
  expect(screen.queryByText('excerpt 0')).toBeNull()
  // A later search has the current text of the same message.
  vi.mocked(invokeBridge).mockResolvedValueOnce(matches(2))
  search()
  expect(await screen.findByText('excerpt 0')).toBeVisible()
})

it('does not bring results back when access returns', async () => {
  vi.mocked(invokeBridge).mockResolvedValueOnce([row])
  const props = { server: 'server', active: true, onJump: vi.fn() }
  const { rerender } = render(<SearchPanel {...props} view={view} />)
  search()
  await screen.findByText('Alex')
  act(() => conversationChanged('server', 'channel', true))
  expect(screen.queryByText('Alex')).toBeNull()
  rerender(<SearchPanel {...props} view={{ ...view, channels: [] }} />)
  rerender(<SearchPanel {...props} view={view} />)
  act(() => receive({ kind: 'channelsChanged' }))
  expect(screen.queryByText('Alex')).toBeNull()
  expect(screen.getByRole('status')).toHaveTextContent('Search again for current results')
})
