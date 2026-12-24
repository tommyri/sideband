import '@testing-library/jest-dom/vitest'
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { BridgeMessage } from '../../lib/generated/BridgeMessage'
import type { SearchResult } from '../../lib/generated/SearchResult'
import type { ServerView } from '../../lib/generated/ServerView'
import { invokeBridge } from '../../lib/tauri'
import { conversationChanged } from '../../lib/view-revisions'
import { useAppStore } from '../../store/app-store'
import { Chat } from '../chat/Chat'
import { receiveChatEvent } from '../chat/api'
import { useChatNavigation } from '../chat/navigation'
import { useVoiceStore } from '../voice/store'
import { SearchPanel } from './SearchPanel'

// Search beside the real conversation, message link and stores. Only the
// native side is replaced: it announces each loaded page as the app does.
vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))

const general = '01J00000000000000000000001'
const random = '01J00000000000000000000002'
const view = {
  ownUserId: 'me',
  members: [],
  directMessages: [],
  channels: [
    { id: general, name: 'general', kind: 2 },
    { id: random, name: 'random', kind: 2 },
  ],
} as unknown as ServerView
const hit = (id: string, channelId: string, authorName: string): SearchResult => ({
  id,
  channelId,
  authorId: null,
  authorName,
  createdAt: '1000',
  excerpt: `\u0001launch\u0002 by ${authorName}`,
})
const first = hit('01J0000000000000000000000A', general, 'Mina')
const second = hit('01J0000000000000000000000B', random, 'Jules')
const stored = ({ id, channelId, authorName }: SearchResult): BridgeMessage => ({
  deleted: false,
  id,
  channelId,
  authorId: 'author',
  authorName,
  username: 'author',
  content: 'launch',
  replyTo: null,
  createdAt: 1000,
  editedAt: null,
  attachmentCount: 0,
  attachments: [],
  previews: [],
})

let loaded: Map<string, BridgeMessage[]>
function pageLoaded(channel: string) {
  receiveChatEvent({
    serverId: 's',
    occurredAtMs: 1,
    event: { kind: 'messagesChanged', channel },
  })
  conversationChanged('s', channel)
}

function Workspace() {
  const channel = useVoiceStore((s) => s.selected.s)
  return (
    <>
      <main>
        {channel && <Chat key={channel} server="s" channel={channel} name="chat" connected />}
      </main>
      <aside>
        <SearchPanel server="s" view={view} active onJump={() => {}} />
      </aside>
    </>
  )
}

beforeEach(() => {
  globalThis.ResizeObserver ??= class {
    observe() {}
    unobserve() {}
    disconnect() {}
  } as unknown as typeof ResizeObserver
  Element.prototype.scrollTo ??= () => {}
  loaded = new Map()
  useAppStore.setState({
    servers: [{ id: 's', label: 'S', status: { kind: 'connected' }, unread: 0 }] as never,
  })
  vi.mocked(invokeBridge).mockImplementation(async (command, args) => {
    if (command === 'search_messages') return [first, second]
    if (command === 'load_history') {
      pageLoaded((args as { request: { channelId: string } }).request.channelId)
      return []
    }
    if (command === 'message_context') {
      const { channelId, messageId } = args as { channelId: string; messageId: string }
      loaded.set(channelId, [first, second].filter((row) => row.id === messageId).map(stored))
      pageLoaded(channelId)
      return undefined
    }
    if (command === 'chat_snapshot')
      return {
        messages: loaded.get((args as { channelId: string }).channelId) ?? [],
        ownUserId: 'me',
        lastRead: null,
        canSend: true,
        canManage: false,
        canAttach: true,
        start: false,
        latest: true,
      }
    return []
  })
})
afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
  useAppStore.setState({ servers: [] })
  useVoiceStore.setState({ selected: {}, messageDestination: undefined })
  useChatNavigation.setState({ request: null })
})

it('keeps results while two matches load history in different conversations', async () => {
  render(<Workspace />)
  const results = within(screen.getByRole('complementary'))
  const conversation = within(screen.getByRole('main'))
  fireEvent.change(results.getByLabelText('Search words'), { target: { value: 'launch' } })
  fireEvent.click(results.getByRole('button', { name: 'Search' }))
  await results.findByText('2 results · Newest first')

  for (const row of [first, second]) {
    const name = 'Jump to message by ' + row.authorName
    fireEvent.click(results.getByRole('button', { name }))
    await waitFor(() =>
      expect(invokeBridge).toHaveBeenCalledWith('message_context', {
        serverId: 's',
        channelId: row.channelId,
        messageId: row.id,
      }),
    )
    // The conversation holds the match now. jsdom has no layout to draw it in.
    expect(await conversation.findByText(/^Message loaded/)).toBeInTheDocument()
    expect(results.getByText('2 results · Newest first')).toBeVisible()
    expect(results.getByRole('button', { name })).toHaveAttribute('aria-current', 'true')
  }
  expect(vi.mocked(invokeBridge).mock.calls.filter(([c]) => c === 'search_messages')).toHaveLength(
    1,
  )
})
