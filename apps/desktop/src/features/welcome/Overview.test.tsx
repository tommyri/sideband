import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import type { ServerView } from '../../lib/generated/ServerView'
import { invokeBridge } from '../../lib/tauri'
import { useStreams } from '../stream/store'
import { Overview } from './Overview'

vi.mock(import('../../lib/tauri'), async (original) => ({
  ...(await original()),
  invokeBridge: vi.fn(),
}))

const view = {
  channels: [
    { id: 'general', kind: 2, name: 'general' },
    { id: 'music', kind: 2, name: 'music' },
    { id: 'room', kind: 3, roomChat: true, name: 'Green Room' },
  ],
  members: [
    { id: 'a', displayName: 'Alex' },
    { id: 'b', displayName: 'Sam', deleted: true },
  ],
  participants: ['a', 'a', 'b', 'unknown'].map((userId) => ({ userId, channelId: 'room' })),
  ownUserId: 'me',
} as unknown as ServerView
const message = {
  id: '1',
  channelId: 'general',
  excerpt: 'See you tonight',
  authorId: 'a',
  authorName: 'Alex',
  createdAt: '1000',
}
const bridge = vi.mocked(invokeBridge)

afterEach(() => {
  cleanup()
  useStreams.setState({ broadcasting: false })
  bridge.mockReset()
})

it('offers available channels on first visit and opens room chat without joining voice', async () => {
  bridge.mockResolvedValue([])
  const openChat = vi.fn()
  await act(async () => {
    render(
      <Overview
        server="s"
        view={view}
        connected
        openChat={openChat}
        publishedShortcuts={['general', 'room']}
      />,
    )
  })
  fireEvent.click(screen.getByText('Say hello in #music.'))
  fireEvent.click(screen.getByRole('button', { name: 'Green Room Alex' }))
  expect(openChat.mock.calls).toEqual([['music'], ['room']])
  expect(screen.queryByRole('button', { name: 'Open #general' })).toBeNull()
  expect(screen.queryByRole('button', { name: 'Green Room chat' })).toBeNull()
  expect(bridge.mock.calls).toEqual([['recent_channels', { serverId: 's' }]])
})

it('isolates previews by current channel access and discards old results across sharing sessions', async () => {
  bridge.mockResolvedValueOnce([
    message,
    message,
    { ...message, channelId: 'dm', excerpt: 'private' },
  ])
  const { rerender } = render(<Overview server="s" view={view} connected />)
  expect(await screen.findAllByText(/See you tonight/)).toHaveLength(1)
  expect(screen.queryByText(/private/)).toBeNull()
  act(() => useStreams.setState({ broadcasting: true }))
  expect(screen.queryByText(/See you tonight/)).toBeNull()
  expect(screen.getAllByText('Previews hidden while sharing')).toHaveLength(2)
  expect(bridge).toHaveBeenCalledTimes(1)
  let resolve!: (value: unknown) => void
  bridge
    .mockReturnValueOnce(
      new Promise((done) => {
        resolve = done
      }),
    )
    .mockResolvedValue([])
  act(() => useStreams.setState({ broadcasting: false }))
  expect(screen.queryByText(/See you tonight/)).toBeNull()
  rerender(<Overview server="s" view={{ ...view, channels: view.channels.slice(1) }} connected />)
  await act(async () => resolve([message, { ...message, channelId: 'music' }]))
  expect(screen.queryByText(/See you tonight/)).toBeNull()
  expect(screen.getByText('Say hello in #music.')).toBeVisible()
})
