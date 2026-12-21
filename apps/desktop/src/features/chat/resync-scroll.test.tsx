import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { BridgeMessage } from '../../lib/generated/BridgeMessage'

// jsdom has no layout, so the virtualizer is replaced by one that reports the
// row being read and records where Chat asks it to scroll.
const virtual = vi.hoisted(() => {
  const state = {
    count: 0,
    key: (index: number): string => String(index),
    scrollOffset: 0,
    reading: '02',
    scrollToEnd: vi.fn(),
    scrollToIndex: vi.fn(),
    getTotalSize: () => 0,
    getVirtualItems: () =>
      Array.from({ length: state.count }, (_, index) => ({
        index,
        key: state.key(index),
        start: 0,
        end: 0,
        size: 0,
        lane: 0,
      })),
    measureElement: () => {},
    getVirtualItemForOffset: () => ({ key: state.reading }),
  }
  return state
})
vi.mock('@tanstack/react-virtual', () => ({
  useVirtualizer: (options: { count: number; getItemKey: (index: number) => string }) => {
    virtual.count = options.count
    virtual.key = options.getItemKey
    return virtual
  },
}))
vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
vi.mock('../../lib/api', () => ({ sendMessage: vi.fn() }))
import { invokeBridge } from '../../lib/tauri'
import { Chat } from './Chat'
import { receiveChatEvent } from './api'
import { useDisplay } from '../display/preferences'
import { resetEmojiSets } from '../emoji/useEmojiSet'

const run = (...ids: string[]): BridgeMessage[] =>
  ids.map((id) => ({
    deleted: false,
    id,
    channelId: 'c',
    authorId: 'owner',
    authorName: 'Owner',
    username: 'owner',
    content: `message ${id}`,
    replyTo: null,
    createdAt: 0,
    editedAt: null,
    attachmentCount: 0,
    attachments: [],
    previews: [],
  }))
let messages = run('01', '02', '03')
beforeEach(() => {
  globalThis.ResizeObserver ??= class {
    observe() {}
    unobserve() {}
    disconnect() {}
  } as unknown as typeof ResizeObserver
  messages = run('01', '02', '03')
  virtual.reading = '02'
  vi.mocked(invokeBridge).mockImplementation(async (command) =>
    command === 'chat_snapshot'
      ? {
          messages,
          ownUserId: 'owner',
          lastRead: null,
          canSend: true,
          canManage: false,
          canAttach: true,
          start: false,
          latest: true,
        }
      : [],
  )
})
afterEach(() => {
  cleanup()
  useDisplay.setState({ clock: '24-hour' })
  vi.clearAllMocks()
})

async function resync(next: BridgeMessage[]) {
  messages = next
  act(() => receiveChatEvent({ serverId: 's', occurredAtMs: 0, event: { kind: 'resynced' } }))
  await waitFor(() =>
    expect(invokeBridge).toHaveBeenLastCalledWith('chat_snapshot', expect.anything()),
  )
}

it('reformats timestamps in place without moving the reader or changing message instants', async () => {
  const date = new Date(2001, 11, 18, 18, 7)
  messages = run('02').map((m) => ({ ...m, createdAt: date.getTime() }))
  render(<Chat server="s" channel="c" name="general" connected />)
  const stamp = await screen.findByText('18:07')
  expect(screen.getByText('18/12/2001')).toBeVisible()
  virtual.scrollToEnd.mockClear()
  virtual.scrollToIndex.mockClear()
  act(() => useDisplay.setState({ clock: '12-hour' }))
  expect(stamp).toHaveTextContent('6:07 PM')
  expect(stamp).toHaveAttribute('datetime', date.toISOString())
  expect(screen.getByText('12/18/2001')).toBeVisible()
  expect(virtual.scrollToEnd).not.toHaveBeenCalled()
  expect(virtual.scrollToIndex).not.toHaveBeenCalled()
})

it('shows the oldest kept message when a resync dropped the row being read', async () => {
  render(<Chat server="s" channel="c" name="general" connected />)
  const list = screen.getByLabelText('Message history')
  await screen.findByText('message 02')
  // Scrolled up, reading message 02.
  Object.defineProperties(list, {
    scrollHeight: { value: 1000, configurable: true },
    clientHeight: { value: 200, configurable: true },
  })
  list.scrollTop = 100
  fireEvent.scroll(list)
  virtual.scrollToEnd.mockClear()
  await resync(run('07', '08', '09'))
  await screen.findByText('message 07')
  expect(virtual.scrollToIndex).toHaveBeenCalledWith(0, { align: 'start' })
  expect(virtual.scrollToEnd).not.toHaveBeenCalled()
})

it('stays at the newest message when a resync replaced the whole run', async () => {
  render(<Chat server="s" channel="c" name="general" connected />)
  await screen.findByText('message 03')
  virtual.reading = '03'
  virtual.scrollToEnd.mockClear()
  await resync(run('07', '08'))
  await screen.findByText('message 07')
  expect(virtual.scrollToEnd).toHaveBeenCalled()
  expect(virtual.scrollToIndex).not.toHaveBeenCalled()
})

it('leaves the position to the virtualizer when the row being read is kept', async () => {
  render(<Chat server="s" channel="c" name="general" connected />)
  await screen.findByText('message 02')
  virtual.scrollToEnd.mockClear()
  await resync(run('02', '03', '04'))
  await screen.findByText('message 04')
  expect(virtual.scrollToEnd).not.toHaveBeenCalled()
  expect(virtual.scrollToIndex).not.toHaveBeenCalled()
})

it('updates the quoted author and excerpt with the original and hides them when unavailable', async () => {
  const original = { ...messages[0]!, authorName: 'Ole', username: 'ole1', content: 'Paninis' }
  const reply = { ...messages[1]!, replyTo: original.id, authorId: 'other', content: 'test' }
  messages = [original, reply]
  render(<Chat server="s" channel="c" name="general" connected />)
  const preview = (name: string) => screen.findByRole('button', { name })
  expect(await preview('Reply to Ole Paninis')).toBeVisible()
  await resync([{ ...original, authorName: null, content: '', gifId: 'gif' }, reply])
  expect(await preview('Reply to ole1 GIF')).toBeVisible()
  await resync([{ ...original, deleted: true }, reply])
  expect(await preview('Reply to an earlier message')).toBeVisible()
  await resync([reply])
  expect(await preview('Reply to an earlier message')).toBeVisible()
})

it('keeps Reply direct and returns focus to the originating row after Escape or copying', async () => {
  messages = [
    { ...run('01')[0]!, createdAt: Date.now() },
    { ...run('02')[0]!, authorId: 'someone-else' },
  ]
  const writeText = vi.fn().mockResolvedValue(undefined)
  Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText } })
  try {
    render(<Chat server="s" channel="c" name="general" connected />)
    const [own, other] = await screen.findAllByRole('listitem')
    expect(
      within(own!)
        .getAllByRole('button')
        .map((button) => button.getAttribute('aria-label') ?? button.textContent),
    ).toEqual(['Reply', 'More actions'])
    const trigger = within(own!).getByRole('button', { name: 'More actions' })
    fireEvent.keyDown(trigger, { key: 'ArrowDown' })
    expect(screen.getByRole('menuitem', { name: 'Edit' })).toHaveFocus()
    fireEvent.keyDown(screen.getByRole('menu'), { key: 'Escape' })
    expect(own).toHaveFocus()
    fireEvent.click(within(other!).getByRole('button', { name: 'More actions' }))
    expect(screen.queryByRole('menuitem', { name: 'Edit' })).toBeNull()
    expect(screen.queryByRole('menuitem', { name: 'Delete' })).toBeNull()
    fireEvent.click(screen.getByRole('menuitem', { name: 'Copy ID' }))
    expect(writeText).toHaveBeenCalledWith('02')
    expect(await screen.findByText('Message ID copied.')).toBeInTheDocument()
    expect(other).toHaveFocus()
    fireEvent.click(trigger)
    fireEvent.click(screen.getByRole('menuitem', { name: 'Delete' }))
    const cancel = screen.getByRole('button', { name: 'Cancel' })
    expect(cancel).toHaveFocus()
    fireEvent.click(cancel)
    await waitFor(() => expect(own).toHaveFocus())
  } finally {
    Reflect.deleteProperty(navigator, 'clipboard')
  }
})

it('copies a message with custom emoji as its :name: text from the message menu', async () => {
  messages = [
    {
      ...run('01')[0]!,
      emojiRefs: [{ start: 4, length: 10, emojiId: 'e1' }],
      content: 'Mix :tapeloop: is up',
    },
  ]
  const emoji = {
    id: 'e1',
    name: 'tapeloop',
    attachmentId: 'a1',
    createdBy: 'owner',
    createdAt: 0,
    mime: 'image/png',
    size: 1,
    width: 64,
    height: 64,
    animated: false,
    src: 'sideband-emoji://localhost/s/a1',
    stillSrc: 'sideband-emoji://localhost/s/a1',
  }
  const snapshot = vi.mocked(invokeBridge).getMockImplementation()!
  vi.mocked(invokeBridge).mockImplementation(async (command, args) =>
    command === 'get_emoji'
      ? { supported: true, current: true, emoji: [emoji], limits: null, ceilings: null }
      : snapshot(command, args),
  )
  const writeText = vi.fn().mockResolvedValue(undefined)
  Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText } })
  try {
    render(<Chat server="s" channel="c" name="general" connected />)
    await waitFor(() =>
      expect(document.querySelector('.chat-emoji img')).toHaveAttribute(
        'src',
        'sideband-emoji://localhost/s/a1',
      ),
    )
    const [row] = screen.getAllByRole('listitem')
    fireEvent.click(within(row!).getByRole('button', { name: 'More actions' }))
    fireEvent.click(screen.getByRole('menuitem', { name: 'Copy' }))
    expect(writeText).toHaveBeenCalledWith('Mix :tapeloop: is up')
  } finally {
    Reflect.deleteProperty(navigator, 'clipboard')
  }
})

it('shows each server’s own custom emoji when the conversation moves to another server', async () => {
  resetEmojiSets()
  messages = [
    {
      ...run('01')[0]!,
      emojiRefs: [
        { start: 4, length: 10, emojiId: 'e-tapeloop' },
        { start: 19, length: 12, emojiId: 'e-nightshift' },
      ],
      content: 'Mix :tapeloop: and :nightshift:',
    },
  ]
  const emoji = (name: string, server: string) => ({
    id: `e-${name}`,
    name,
    attachmentId: `a-${name}`,
    createdBy: 'owner',
    createdAt: 0,
    mime: 'image/png',
    size: 1,
    width: 64,
    height: 64,
    animated: false,
    src: `sideband-emoji://localhost/${server}/a-${name}`,
    stillSrc: `sideband-emoji://localhost/${server}/a-${name}`,
  })
  const sets: Record<string, unknown[]> = {
    s: [emoji('tapeloop', 's')],
    t: [emoji('nightshift', 't')],
  }
  const snapshot = vi.mocked(invokeBridge).getMockImplementation()!
  vi.mocked(invokeBridge).mockImplementation(async (command, args) =>
    command === 'get_emoji'
      ? {
          supported: true,
          current: true,
          emoji: sets[(args as { serverId: string }).serverId],
          limits: null,
          ceilings: null,
        }
      : snapshot(command, args),
  )
  const emojiIn = () =>
    [...document.querySelectorAll<HTMLElement>('.chat-emoji')].map((e) => e.dataset.emoji)
  const { rerender } = render(<Chat server="s" channel="c" name="general" connected />)
  await waitFor(() => expect(emojiIn()).toEqual([':tapeloop:']))
  expect(screen.getByText(/:nightshift:/)).toBeInTheDocument()
  rerender(<Chat server="t" channel="c" name="general" connected />)
  await waitFor(() => expect(emojiIn()).toEqual([':nightshift:']))
  expect(document.querySelector('.chat-emoji img')).toHaveAttribute(
    'src',
    'sideband-emoji://localhost/t/a-nightshift',
  )
  expect(screen.getByText(/:tapeloop:/)).toBeInTheDocument()
})
