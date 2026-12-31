import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { BridgeMessage } from '../../lib/generated/BridgeMessage'
import type { ClientEventPayload } from '../../lib/generated/ClientEventPayload'
import type { PinnedMessages } from '../../lib/generated/PinnedMessages'
import type { ServerView } from '../../lib/generated/ServerView'
import { invokeBridge } from '../../lib/tauri'
import { conversationChanged } from '../../lib/view-revisions'
import { receiveChatEvent } from '../chat/api'
import { navigateMessage } from '../chat/navigation'
import { PinsPanel } from './PinsPanel'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
vi.mock('../chat/navigation', async (original) => ({
  ...(await original<object>()),
  navigateMessage: vi.fn(),
}))

const view = { ownUserId: 'me', members: [] } as unknown as ServerView
const pin = (id: string, content: string) => ({
  message: {
    id,
    content,
    channelId: 'channel',
    authorId: 'alex',
    authorName: 'Alex',
    username: 'alex',
    createdAt: 1000,
    editedAt: null,
    deleted: false,
    replyTo: null,
    attachmentCount: 0,
    attachments: [],
    previews: [],
  } as BridgeMessage,
  pinnedBy: 'Mina',
})
const answer = (...contents: string[]): PinnedMessages => ({
  canManage: true,
  pins: contents.map((content) => pin(content, content)),
})
let replies: ((value: PinnedMessages) => void)[]
const lists = () =>
  vi.mocked(invokeBridge).mock.calls.filter(([command]) => command === 'pinned_messages').length
const event = (payload: ClientEventPayload) =>
  act(() => receiveChatEvent({ serverId: 'server', occurredAtMs: 0, event: payload }))
const reply = (value: PinnedMessages) => act(async () => replies.shift()!(value))

beforeEach(() => {
  vi.clearAllMocks()
  replies = []
  vi.mocked(invokeBridge).mockImplementation((command) =>
    command === 'pinned_messages'
      ? new Promise((resolve) => replies.push(resolve as (value: PinnedMessages) => void))
      : Promise.resolve(null),
  )
})
afterEach(cleanup)
const show = () =>
  render(<PinsPanel server="server" channel="channel" view={view} onJump={vi.fn()} />)

it('reads the list again for a pin or an edit, and not for a new message', async () => {
  show()
  await reply(answer('rules'))
  expect(screen.getByText('1 pinned message')).toBeInTheDocument()
  expect(screen.getByText('Pinned by Mina')).toBeInTheDocument()

  await event({ kind: 'pinsChanged', channel: 'another' })
  act(() => conversationChanged('server', 'channel'))
  await event({ kind: 'messageRevised', message: 'another' })
  expect(lists()).toBe(1)

  await event({ kind: 'messageRevised', message: 'rules' })
  await reply(answer('new rules'))
  expect(screen.getByText('new rules')).toBeInTheDocument()
  await event({ kind: 'pinsChanged', channel: 'channel' })
  await reply(answer('address', 'new rules'))
  expect(screen.getByText('2 pinned messages · Newest pin first')).toBeInTheDocument()
})

it('drops a reply that a later change overtook', async () => {
  show()
  await event({ kind: 'pinsChanged', channel: 'channel' })
  await reply(answer('old'))
  expect(screen.queryByText('old')).toBeNull()
  await reply(answer('current'))
  expect(screen.getByText('current')).toBeInTheDocument()
})

it('clears the list at once when access is revoked', async () => {
  show()
  await reply(answer('secret'))
  act(() => conversationChanged('server', 'channel', true))
  expect(screen.queryByText('secret')).toBeNull()
})

it('offers a new attempt after a failure', async () => {
  const answers = vi.mocked(invokeBridge).getMockImplementation()!
  vi.mocked(invokeBridge).mockRejectedValue({ code: 'network', message: 'No answer.' })
  show()
  expect(await screen.findByRole('alert')).toHaveTextContent('couldn’t be loaded')
  vi.mocked(invokeBridge).mockImplementation(answers)
  fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
  await reply(answer('rules'))
  expect(screen.getByText('rules')).toBeInTheDocument()
})

it('unpins, jumps, and hides unpinning from members who may not', async () => {
  show()
  await reply(answer('rules'))
  fireEvent.click(screen.getByRole('button', { name: 'Jump to message by Alex' }))
  expect(navigateMessage).toHaveBeenCalledWith('sideband://message/server/channel/rules')
  fireEvent.click(screen.getByRole('button', { name: 'Unpin message by Alex' }))
  expect(invokeBridge).toHaveBeenCalledWith('chat_action', {
    serverId: 'server',
    action: { kind: 'unpin', message: 'rules' },
  })
  await waitFor(() => expect(screen.getByText('No pinned messages yet')).toBeInTheDocument())
  await reply({ ...answer('rules'), canManage: false })
  expect(screen.queryByRole('button', { name: /Unpin/ })).toBeNull()
})
