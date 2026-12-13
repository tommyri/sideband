import '@testing-library/jest-dom/vitest'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { Chat } from '../chat/Chat'
import { receiveChatEvent } from '../chat/api'
import { resetEmojiSets } from '../emoji/useEmojiSet'
import type { EmojiSetView, EmojiView } from '../emoji/api'
import { ToastRegion } from '../../components/Toast'
import { dismissToast, TOAST_MS, useToasts } from '../../components/toast-store'
import { useAppStore } from '../../store/app-store'
import { invokeBridge } from '../../lib/tauri'
import type { BridgeMessage } from '../../lib/generated/BridgeMessage'
import type { BridgeReaction } from '../../lib/generated/BridgeReaction'
import type { ChatSnapshot } from '../../lib/generated/ChatSnapshot'
import type { ReactionPageView } from '../../lib/generated/ReactionPageView'
import type { ReactorView } from '../../lib/generated/ReactorView'
import type { ServerSummary } from '../../lib/generated/ServerSummary'
import {
  counterLabel,
  counters,
  reactionKey,
  spokenEmoji,
  toastText,
  whoReactedText,
} from './model'
import { HOVER_MS } from './ReactionRow'
import { HOLD_MS } from './useReactionChanges'

// jsdom has no layout, so every row is drawn (as in resync-scroll.test.tsx).
vi.mock('@tanstack/react-virtual', () => ({
  useVirtualizer: (options: { count: number; getItemKey: (index: number) => string }) => ({
    getTotalSize: () => 0,
    getVirtualItems: () =>
      Array.from({ length: options.count }, (_, index) => ({
        index,
        key: options.getItemKey(index),
        start: 0,
        end: 0,
        size: 0,
        lane: 0,
      })),
    measureElement: () => {},
    scrollToEnd: () => {},
    scrollToIndex: () => {},
    scrollOffset: 0,
    getVirtualItemForOffset: () => undefined,
  }),
}))
vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
vi.mock('../../lib/api', () => ({ sendMessage: vi.fn() }))
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn(async () => () => {}) }))

const ME = 'me'
const OWEN = 'owen'

const reaction = (emoji: string, count: number, me = false): BridgeReaction => ({
  emoji,
  key: emoji.startsWith(':') ? 'c:id-' + emoji.slice(1, -1) : reactionKey(emoji),
  count,
  ...(emoji.startsWith(':') ? { custom: true } : {}),
  ...(me ? { me: true } : {}),
})
const message = (
  reactions: BridgeReaction[],
  extra: Partial<BridgeMessage> = {},
): BridgeMessage => ({
  deleted: false,
  id: 'm1',
  channelId: 'general',
  authorId: OWEN,
  authorName: 'Owen',
  username: 'owen',
  content: 'Tonight at nine',
  replyTo: null,
  createdAt: Date.now(),
  editedAt: null,
  attachmentCount: 0,
  attachments: [],
  previews: [],
  reactions,
  ...extra,
})
const snapshotOf = (
  messages: BridgeMessage[],
  extra: Partial<ChatSnapshot> = {},
): ChatSnapshot => ({
  messages,
  ownUserId: ME,
  lastRead: null,
  canSend: true,
  canManage: false,
  canAttach: true,
  start: true,
  latest: true,
  reactions: true,
  canReact: true,
  ...extra,
})
const emojiView = (name: string): EmojiView => ({
  id: `id-${name}`,
  name,
  attachmentId: `att-${name}`,
  createdBy: OWEN,
  createdAt: 0,
  mime: 'image/png',
  size: 100,
  width: 64,
  height: 64,
  animated: false,
  src: `sideband-emoji://localhost/s/att-${name}`,
  stillSrc: `sideband-emoji://localhost/s/att-${name}/still`,
})
const emojiSet = (...names: string[]): EmojiSetView => ({
  supported: true,
  current: true,
  emoji: names.map(emojiView),
  limits: null,
  ceilings: null,
})
const reactor = (userId: string, name: string, extra: Partial<ReactorView> = {}): ReactorView => ({
  userId,
  name,
  ...extra,
})

/** The server as the shell sees it: a snapshot, and handlers for commands. */
type Server = {
  snapshot: ChatSnapshot
  react?: (input: { emoji: string; add: boolean }) => Promise<void>
  list?: (input: { emoji: string; cursor?: string; limit?: number }) => Promise<ReactionPageView>
}
let server: Server
const calls = (command: string) =>
  vi.mocked(invokeBridge).mock.calls.filter(([name]) => name === command)

function setUp(snapshot: ChatSnapshot) {
  server = {
    snapshot,
    list: async ({ emoji }) => ({ emoji, key: reactionKey(emoji), count: 0, reactors: [] }),
  }
  vi.mocked(invokeBridge).mockImplementation(async (command, args) => {
    const input = (args as { input?: Record<string, unknown> } | undefined)?.input
    switch (command) {
      case 'chat_snapshot':
        return server.snapshot
      case 'get_emoji':
        return emojiSet('tapeloop')
      case 'react':
        return server.react?.(input as { emoji: string; add: boolean })
      case 'list_reactions':
        return server.list?.(input as { emoji: string })
      default:
        return []
    }
  })
}

async function renderChat(place = '#general') {
  // The window's toast region lives beside the conversation, not in it.
  render(<ToastRegion />)
  const ui = render(<Chat server="s" channel="general" name="general" place={place} connected />)
  await screen.findByText('Tonight at nine')
  return ui
}
const counter = (name: RegExp | string) => screen.getByRole('button', { name })
const changed = () =>
  act(() =>
    receiveChatEvent({
      serverId: 's',
      occurredAtMs: 0,
      event: { kind: 'messagesChanged', channel: 'general' },
    }),
  )

beforeEach(() => {
  globalThis.ResizeObserver ??= class {
    observe() {}
    unobserve() {}
    disconnect() {}
  } as unknown as typeof ResizeObserver
  window.matchMedia ??= vi.fn(() => ({
    matches: false,
    addEventListener: () => {},
    removeEventListener: () => {},
  })) as unknown as typeof window.matchMedia
  HTMLDialogElement.prototype.showModal = function () {
    this.setAttribute('open', '')
  }
  HTMLDialogElement.prototype.close = function () {
    this.removeAttribute('open')
  }
  resetEmojiSets()
  dismissToast()
  vi.mocked(invokeBridge).mockReset()
  useAppStore.setState({
    servers: [{ id: 's', label: 'Sideband HQ', localName: 'Night Shift' } as ServerSummary],
  })
})
afterEach(() => {
  cleanup()
  vi.useRealTimers()
})

describe('reaction model', () => {
  it('keys Unicode emoji without U+FE0F and preserves supplied IDs', () => {
    expect(reactionKey('❤️')).toBe('❤')
    expect(reactionKey('c:01ARZ3NDEKTSV4RRFFQ69G5FAV')).toBe('c:01ARZ3NDEKTSV4RRFFQ69G5FAV')
  })
  it('applies a pending change by the difference from what the server holds', () => {
    const list = [reaction('🔥', 4, true), reaction('🎉', 2)]
    const pending = new Map([
      ['🔥', { emoji: '🔥', want: false }],
      ['🎉', { emoji: '🎉', want: true }],
      ['👍', { emoji: '👍', want: true }],
    ])
    expect(counters(list, pending).map((c) => [c.emoji, c.count, c.me])).toEqual([
      ['🔥', 3, false],
      ['🎉', 3, true],
      ['👍', 1, true],
    ])
    // A change the server already shows does not count twice.
    expect(counters([reaction('🎉', 3, true)], pending)[0]!.count).toBe(3)
    // Removing the only reaction hides the counter.
    const removal = new Map([['🔥', { emoji: '🔥', want: false }]])
    expect(counters([reaction('🔥', 1, true)], removal)).toEqual([])
  })
  it('names counters as the Interaction plan does', () => {
    expect(counterLabel({ ...reaction('🔥', 4, true), me: true }, false)).toBe(
      'fire, 4 reactions, including yours',
    )
    expect(counterLabel({ ...reaction(':old_logo:', 2), me: false }, true)).toBe(
      ':old_logo:, 2 reactions, removed emoji',
    )
  })
  it('speaks standard emoji by their Unicode names, with skin tones', () => {
    expect(['👍', '🎉', '💯', '❤️', '🔥'].map(spokenEmoji)).toEqual([
      'thumbs up',
      'party popper',
      'hundred points',
      'heavy black heart',
      'fire',
    ])
    expect(spokenEmoji('👍🏾')).toBe('thumbs up, medium-dark skin tone')
    expect(spokenEmoji('🤝🏻')).toBe('handshake, light skin tone')
    expect(spokenEmoji('🫱🏻‍🫲🏼')).toBe('handshake, light and medium-light skin tones')
    expect(spokenEmoji(':tapeloop:')).toBe(':tapeloop:')
  })
  it('writes who reacted with you last and the rest as others', () => {
    expect(
      whoReactedText(
        [reactor('me', 'Alex', { you: true }), reactor('a', 'Mina'), reactor('b', 'Owen')],
        3,
        ':tapeloop:',
        'Night Shift',
      ),
    ).toBe('Mina, Owen and you reacted with :tapeloop:')
    const ten = ['Mina', 'Owen', 'Jules', 'Sam', 'Riley', 'Kai', 'Noor', 'Lee', 'Ada', 'Theo']
    expect(
      whoReactedText(
        ten.map((name) => reactor(name, name)),
        24,
        '🎉',
        'Night Shift',
      ),
    ).toBe('Mina, Owen, Jules, Sam, Riley, Kai, Noor, Lee, Ada, Theo and 14 others reacted with 🎉')
    expect(
      whoReactedText(
        [reactor('a', 'Mina'), reactor('r', 'Riley', { left: true })],
        2,
        '🔥',
        'Night Shift',
      ),
    ).toBe('Mina and Riley (left Night Shift) reacted with 🔥')
  })
  it('says why for every refusal, with the approved wording for the drawn three', () => {
    const say = (code: string, limit?: number) =>
      toastText({ code: code as never, limit }, '🎸', true, 'Night Shift', '#general')
    expect(say('message_limit', 50)).toBe(
      'Couldn’t add 🎸. This message already has 50 different reactions, the most Night Shift allows.',
    )
    expect(say('member_limit', 23)).toBe(
      'Couldn’t add 🎸. You’ve added 23 reactions to this message, the most one member can add.',
    )
    expect(say('forbidden')).toBe('Couldn’t add 🎸. You can’t add reactions in #general any more.')
    expect(say('rate_limited')).toBe(
      'Couldn’t add 🎸. You’re reacting too quickly. Wait a moment and try again.',
    )
    expect(say('disconnected')).toBe(
      'Couldn’t add 🎸. Night Shift isn’t connected. Try again when it reconnects.',
    )
    expect(say('message_gone')).toBe('Couldn’t add 🎸. The message was deleted.')
    expect(say('emoji_removed')).toBe(
      'Couldn’t add 🎸. This custom emoji was removed from Night Shift.',
    )
  })
})

describe('reaction counters in chat', () => {
  it('draws the server’s counters in its order, own ones pressed', async () => {
    setUp(snapshotOf([message([reaction('🎉', 3), reaction('🔥', 4, true)])]))
    await renderChat()
    const row = screen.getByRole('toolbar', { name: 'Reactions' })
    const buttons = within(row).getAllByRole('button')
    expect(buttons.map((b) => b.getAttribute('aria-label'))).toEqual([
      'party popper, 3 reactions',
      'fire, 4 reactions, including yours',
      'Add reaction',
    ])
    expect(buttons[0]).toHaveAttribute('aria-pressed', 'false')
    expect(buttons[1]).toHaveAttribute('aria-pressed', 'true')
    expect(buttons[1]).toHaveClass('mine')
    // One tab stop: the first counter.
    expect(buttons.map((b) => b.tabIndex)).toEqual([0, -1, -1])
  })

  it('moves between counters with the arrow keys, Home and End', async () => {
    setUp(snapshotOf([message([reaction('🎉', 3), reaction('🔥', 4, true)])]))
    await renderChat()
    const party = counter(/^party popper/)
    party.focus()
    fireEvent.keyDown(party, { key: 'ArrowRight' })
    expect(counter(/^fire/)).toHaveFocus()
    fireEvent.keyDown(document.activeElement!, { key: 'End' })
    expect(document.querySelector('.reaction-add')).toHaveFocus()
    fireEvent.keyDown(document.activeElement!, { key: 'Home' })
    expect(party).toHaveFocus()
    expect(party.tabIndex).toBe(0)
  })

  it('adds at once, keeps it after the server agrees, and announces it', async () => {
    setUp(snapshotOf([message([reaction('🎉', 3)])]))
    let answer!: () => void
    server.react = () => new Promise((resolve) => (answer = resolve))
    await renderChat()
    fireEvent.click(counter(/^party popper/))
    expect(counter('party popper, 4 reactions, including yours')).toHaveAttribute(
      'aria-pressed',
      'true',
    )
    expect(calls('react')[0]![1]).toEqual({
      input: { serverId: 's', messageId: 'm1', emoji: '🎉', add: true },
    })
    // The event arrives first, then the reply: the count does not jump.
    server.snapshot = snapshotOf([message([reaction('🎉', 4, true)])])
    await changed()
    expect(counter('party popper, 4 reactions, including yours')).toBeInTheDocument()
    await act(async () => answer())
    await waitFor(() => expect(screen.getByText('Added party popper')).toBeInTheDocument())
    expect(counter('party popper, 4 reactions, including yours')).toBeInTheDocument()
  })

  it('removes one’s own reaction even without Add reactions', async () => {
    setUp(snapshotOf([message([reaction('🔥', 1, true), reaction('🎉', 2)])], { canReact: false }))
    server.react = async () => {
      server.snapshot = snapshotOf([message([reaction('🎉', 2)])], { canReact: false })
    }
    await renderChat('#announcements')
    // No Add reaction anywhere, and others' counters are not buttons.
    expect(screen.queryByRole('button', { name: 'Add reaction' })).toBeNull()
    expect(screen.queryByRole('button', { name: /^party popper/ })).toBeNull()
    const others = screen.getByRole('img', { name: 'party popper, 2 reactions' })
    expect(others).toHaveAttribute('tabindex', '-1')
    fireEvent.keyDown(others, { key: 'Enter' })
    expect(calls('react')).toHaveLength(0)
    fireEvent.click(counter(/^fire/))
    await waitFor(() => expect(screen.queryByRole('button', { name: /^fire/ })).toBeNull())
    expect(calls('react')[0]![1]).toMatchObject({ input: { emoji: '🔥', add: false } })
    await screen.findByText('Removed fire')
  })

  it('keeps focus in the row when the focused counter goes away, else on the message', async () => {
    setUp(snapshotOf([message([reaction('🔥', 1, true), reaction('🎉', 1, true)])]))
    server.react = async () => {
      server.snapshot = snapshotOf([message([reaction('🎉', 1, true)])])
    }
    await renderChat()
    const fire = counter(/^fire/)
    act(() => fire.focus())
    fireEvent.click(fire)
    await waitFor(() => expect(screen.queryByRole('button', { name: /^fire/ })).toBeNull())
    expect(counter('party popper, 1 reaction, including yours')).toHaveFocus()
    // The last one: focus goes to the message.
    server.react = async () => {
      server.snapshot = snapshotOf([message([])])
    }
    fireEvent.click(counter('party popper, 1 reaction, including yours'))
    await waitFor(() => expect(screen.queryByRole('toolbar', { name: 'Reactions' })).toBeNull())
    await waitFor(() =>
      expect(document.activeElement).toBe(document.querySelector('[data-message-id="m1"]')),
    )
  })

  const refusals: [string, Record<string, unknown>, string][] = [
    [
      'message_limit',
      { limit: 50 },
      'Couldn’t add 🎉. This message already has 50 different reactions, the most Night Shift allows.',
    ],
    [
      'member_limit',
      { limit: 23 },
      'Couldn’t add 🎉. You’ve added 23 reactions to this message, the most one member can add.',
    ],
    ['forbidden', {}, 'Couldn’t add 🎉. You can’t add reactions in #general any more.'],
    [
      'rate_limited',
      {},
      'Couldn’t add 🎉. You’re reacting too quickly. Wait a moment and try again.',
    ],
    [
      'disconnected',
      {},
      'Couldn’t add 🎉. Night Shift isn’t connected. Try again when it reconnects.',
    ],
    ['message_gone', {}, 'Couldn’t add 🎉. The message was deleted.'],
  ]
  it.each(refusals)('rolls back on %s and says why in a toast', async (code, extra, text) => {
    setUp(snapshotOf([message([reaction('🎉', 3)])]))
    server.react = () => Promise.reject({ code, message: 'refused', ...extra })
    await renderChat()
    fireEvent.click(counter(/^party popper/))
    expect(counter('party popper, 4 reactions, including yours')).toBeInTheDocument()
    const toast = await screen.findByText(text)
    expect(toast.closest('[role="status"]')).not.toBeNull()
    expect(counter('party popper, 3 reactions')).toHaveAttribute('aria-pressed', 'false')
    // The toast never takes focus.
    expect(document.activeElement).not.toBe(screen.getByRole('button', { name: 'Close' }))
  })

  it('rolls back a new custom emoji that was removed', async () => {
    setUp(snapshotOf([message([reaction('🎉', 3)])]))
    server.react = () => Promise.reject({ code: 'emoji_removed', message: 'unknown custom emoji' })
    await renderChat()
    fireEvent.click(screen.getAllByRole('button', { name: 'Add reaction' })[0]!)
    const picker = await screen.findByRole('dialog', { name: 'Add reaction' })
    fireEvent.click(await within(picker).findByRole('gridcell', { name: /^:tapeloop:/ }))
    await screen.findByText(
      'Couldn’t add :tapeloop:. This custom emoji was removed from Night Shift.',
    )
    expect(screen.queryByRole('button', { name: /^:tapeloop:/ })).toBeNull()
  })

  it('dismisses the toast with Close and after 8 seconds', async () => {
    setUp(snapshotOf([message([reaction('🎉', 3)])]))
    server.react = () => Promise.reject({ code: 'forbidden', message: 'refused' })
    await renderChat()
    fireEvent.click(counter(/^party popper/))
    await screen.findByText(/You can’t add reactions/)
    fireEvent.click(screen.getByRole('button', { name: 'Close' }))
    expect(screen.queryByText(/You can’t add reactions/)).toBeNull()

    vi.useFakeTimers({ shouldAdvanceTime: true })
    fireEvent.click(counter(/^party popper/))
    await screen.findByText(/You can’t add reactions/)
    act(() => vi.advanceTimersByTime(TOAST_MS - 100))
    expect(screen.getByText(/You can’t add reactions/)).toBeInTheDocument()
    act(() => vi.advanceTimersByTime(200))
    expect(screen.queryByText(/You can’t add reactions/)).toBeNull()
  })

  it('follows other members’ reactions live, for any message on screen', async () => {
    setUp(snapshotOf([message([reaction('🎉', 3)])]))
    await renderChat()
    server.snapshot = snapshotOf([message([reaction('🎉', 4), reaction('🔥', 1)])])
    await changed()
    await waitFor(() => expect(counter('party popper, 4 reactions')).toBeInTheDocument())
    expect(counter('fire, 1 reaction')).toBeInTheDocument()
    // Others' changes are not announced.
    expect(screen.queryByText(/^Added/)).toBeNull()
    server.snapshot = snapshotOf([message([reaction('🔥', 1)])])
    await changed()
    await waitFor(() => expect(screen.queryByRole('button', { name: /^party popper/ })).toBeNull())
  })

  it('draws a removed custom emoji as its name, and says so', async () => {
    setUp(snapshotOf([message([reaction(':old_logo:', 2), reaction(':tapeloop:', 1)])]))
    await renderChat()
    await waitFor(() => expect(document.querySelector('.reaction-image')).not.toBeNull())
    // Not a button for others: the server would refuse to add it.
    expect(
      screen.getByRole('img', { name: ':old_logo:, 2 reactions, removed emoji' }),
    ).toHaveTextContent(':old_logo:2')
    expect(counter(':tapeloop:, 1 reaction')).toContainElement(
      document.querySelector('.reaction-image') as HTMLElement,
    )
  })

  it('keeps old, uncertain and active reactions separate after name reuse', async () => {
    const own = reaction(':tapeloop:', 1, true)
    setUp(
      snapshotOf([
        message([
          { ...own, key: 'c:retired' },
          { ...own, key: 'l:uncertain', me: false, count: 2 },
          reaction(':tapeloop:', 3),
        ]),
      ]),
    )
    await renderChat()
    const retired = await screen.findByRole('button', {
      name: ':tapeloop:, 1 reaction, including yours, removed emoji',
    })
    expect(retired).toHaveTextContent(':tapeloop:')
    expect(
      screen.getByRole('img', { name: ':tapeloop:, 2 reactions, removed emoji' }),
    ).toHaveTextContent(':tapeloop:')
    expect(counter(':tapeloop:, 3 reactions')).toContainElement(
      document.querySelector('.reaction-image') as HTMLElement,
    )
    fireEvent.click(retired)
    expect(calls('react')[0]![1]).toMatchObject({ input: { emoji: 'c:retired', add: false } })
  })

  it('hides everything without the reactions feature', async () => {
    setUp(snapshotOf([message([reaction('🎉', 3)])], { reactions: undefined, canReact: undefined }))
    await renderChat()
    expect(screen.queryByRole('toolbar', { name: 'Reactions' })).toBeNull()
    expect(screen.queryByRole('button', { name: 'Add reaction' })).toBeNull()
  })

  it('puts Add reaction first in the message menu, and only with the permission', async () => {
    setUp(snapshotOf([message([])]))
    const ui = await renderChat()
    fireEvent.click(screen.getByRole('button', { name: 'More actions' }))
    expect(screen.getAllByRole('menuitem')[0]).toHaveTextContent('Add reaction')
    ui.unmount()
    setUp(snapshotOf([message([])], { canReact: false }))
    await renderChat()
    fireEvent.click(screen.getByRole('button', { name: 'More actions' }))
    expect(screen.queryByRole('menuitem', { name: 'Add reaction' })).toBeNull()
  })
})

describe('add reaction', () => {
  it('opens the picker from Add reaction in the message menu', async () => {
    setUp(snapshotOf([message([])]))
    server.react = async () => {}
    await renderChat()
    fireEvent.click(screen.getByRole('button', { name: 'More actions' }))
    fireEvent.click(screen.getByRole('menuitem', { name: 'Add reaction' }))
    const picker = await screen.findByRole('dialog', { name: 'Add reaction' })
    expect(
      within(picker).getByText('Choose an emoji to react to Owen’s message.'),
    ).toBeInTheDocument()
    fireEvent.click(await within(picker).findByRole('gridcell', { name: /^:tapeloop:/ }))
    expect(calls('react')[0]![1]).toMatchObject({ input: { emoji: 'c:id-tapeloop', add: true } })
  })

  it('opens the picker from the toolbar and reacts with the choice', async () => {
    setUp(snapshotOf([message([])]))
    server.react = async () => {}
    await renderChat()
    const add = screen.getByRole('button', { name: 'Add reaction' })
    fireEvent.click(add)
    const picker = await screen.findByRole('dialog', { name: 'Add reaction' })
    await waitFor(() => expect(within(picker).getByPlaceholderText('Search emoji')).toHaveFocus())
    expect(
      within(picker).getByText('Choose an emoji to react to Owen’s message.'),
    ).toBeInTheDocument()
    fireEvent.click(await within(picker).findByRole('gridcell', { name: /^:tapeloop:/ }))
    expect(screen.queryByRole('dialog', { name: 'Add reaction' })).toBeNull()
    expect(add).toHaveFocus()
    expect(calls('react')[0]![1]).toMatchObject({ input: { emoji: 'c:id-tapeloop', add: true } })
    expect(counter(':tapeloop:, 1 reaction, including yours')).toBeInTheDocument()
  })

  it('leaves an emoji already added as it is, and Escape adds nothing', async () => {
    setUp(snapshotOf([message([reaction(':tapeloop:', 2, true)])]))
    await renderChat()
    const add = screen.getAllByRole('button', { name: 'Add reaction' })[0]!
    fireEvent.click(add)
    let picker = await screen.findByRole('dialog', { name: 'Add reaction' })
    fireEvent.click(await within(picker).findByRole('gridcell', { name: /^:tapeloop:/ }))
    expect(calls('react')).toHaveLength(0)
    expect(counter(':tapeloop:, 2 reactions, including yours')).toBeInTheDocument()
    fireEvent.click(add)
    picker = await screen.findByRole('dialog', { name: 'Add reaction' })
    fireEvent.keyDown(within(picker).getByPlaceholderText('Search emoji'), { key: 'Escape' })
    expect(screen.queryByRole('dialog', { name: 'Add reaction' })).toBeNull()
    expect(add).toHaveFocus()
    expect(calls('react')).toHaveLength(0)
  })
})

describe('who reacted', () => {
  it('shows up to 10 names on focus and hides with Escape, keeping focus', async () => {
    setUp(snapshotOf([message([reaction('🎉', 24, true)])]))
    const names = ['Mina', 'Owen', 'Jules', 'Sam', 'Riley', 'Kai', 'Noor', 'Lee', 'Ada', 'Theo']
    server.list = async () => ({
      emoji: '🎉',
      key: '🎉',
      count: 24,
      reactors: names.map((name) => reactor(name, name)),
      next: 'more',
    })
    await renderChat()
    const party = counter(/^party popper/)
    act(() => party.focus())
    await screen.findByText(/Mina, Owen, Jules, Sam, Riley, Kai, Noor, Lee, Ada, Theo/)
    expect(calls('list_reactions')[0]![1]).toMatchObject({ input: { emoji: '🎉', limit: 10 } })
    const more = screen.getByRole('button', { name: 'and 14 others' })
    expect(party).toHaveAttribute('aria-describedby')
    // Tab from the counter goes to the link first.
    fireEvent.keyDown(party, { key: 'Tab' })
    expect(more).toHaveFocus()
    fireEvent.keyDown(more, { key: 'Escape' })
    expect(party).toHaveFocus()
    expect(screen.queryByRole('button', { name: 'and 14 others' })).toBeNull()
  })

  it('shows on hover after the tooltip delay', async () => {
    setUp(snapshotOf([message([reaction('🔥', 2)])]))
    server.list = async () => ({
      emoji: '🔥',
      key: '🔥',
      count: 2,
      reactors: [reactor('a', 'Mina'), reactor('r', 'Riley', { left: true })],
    })
    await renderChat()
    vi.useFakeTimers({ shouldAdvanceTime: true })
    fireEvent.pointerEnter(counter(/^fire/))
    act(() => vi.advanceTimersByTime(HOVER_MS - 50))
    expect(screen.queryByText(/reacted with/)).toBeNull()
    act(() => vi.advanceTimersByTime(100))
    expect(
      await screen.findByText('Mina and Riley (left Night Shift) reacted with 🔥'),
    ).toBeVisible()
  })

  it('says when names could not load, and that a member cannot react here', async () => {
    setUp(snapshotOf([message([reaction('🎉', 24)])], { canReact: false }))
    server.list = () => Promise.reject(new Error('offline'))
    await renderChat('#announcements')
    act(() => screen.getByRole('img', { name: /^party popper/ }).focus())
    await screen.findByText('24 reactions with 🎉. Names couldn’t load.')
    expect(screen.getByText('You can’t add reactions in #announcements.')).toBeInTheDocument()
  })

  it('lists everyone grouped by emoji, page by page, and returns focus on close', async () => {
    setUp(snapshotOf([message([reaction('🎉', 12, true), reaction('🔥', 1)])]))
    const people = Array.from({ length: 11 }, (_, i) => reactor(`u${i}`, `Member ${i}`))
    server.list = async ({ emoji, cursor, limit }) => {
      if (emoji === '🔥')
        return { emoji, key: emoji, count: 1, reactors: [reactor('r', 'Riley', { left: true })] }
      const all = [reactor(ME, 'Alex', { you: true }), ...people]
      const size = limit ?? 100
      const from = cursor ? Number(cursor) : 0
      const page = size >= 100 ? all.slice(from, from + 6) : all.slice(0, size)
      const next = size >= 100 && from + 6 < all.length ? String(from + 6) : undefined
      return { emoji, key: emoji, count: 12, reactors: page, ...(next ? { next } : {}) }
    }
    await renderChat()
    const party = counter(/^party popper/)
    act(() => party.focus())
    fireEvent.click(await screen.findByRole('button', { name: 'and 2 others' }))
    const dialog = await screen.findByRole('dialog', { name: 'Reactions' })
    expect(
      within(dialog).getByText('Owen’s message in #general · 13 reactions'),
    ).toBeInTheDocument()
    await within(dialog).findByText('Member 10')
    expect(within(dialog).getByText('Alex (you)')).toBeInTheDocument()
    expect(within(dialog).getByText('Riley (left Night Shift)')).toHaveClass('left')
    const headings = within(dialog).getAllByRole('heading', { level: 3 })
    expect(headings.map((h) => h.getAttribute('aria-label'))).toEqual([
      'party popper, 12 reactions',
      'fire, 1 reaction',
    ])
    expect(headings[0]).toHaveFocus()
    fireEvent.keyDown(headings[0]!, { key: 'ArrowDown' })
    expect(headings[1]).toHaveFocus()
    fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }))
    expect(screen.queryByRole('dialog', { name: 'Reactions' })).toBeNull()
    expect(counter(/^party popper/)).toHaveFocus()
  })
})

describe('changes in flight and changing lists', () => {
  it('sends quick clicks one after another and ends as last wanted', async () => {
    setUp(snapshotOf([message([reaction('🎉', 3)])]))
    const answers: (() => void)[] = []
    server.react = ({ add }) =>
      new Promise<void>((resolve) =>
        answers.push(() => {
          server.snapshot = snapshotOf([message([reaction('🎉', add ? 4 : 3, add)])])
          resolve()
        }),
      )
    await renderChat()
    for (let i = 0; i < 4; i++) fireEvent.click(counter(/^party popper/)) // add, remove, add, remove
    expect(calls('react')).toHaveLength(1)
    expect(counter('party popper, 3 reactions')).toHaveAttribute('aria-pressed', 'false')
    await act(async () => answers[0]!())
    await waitFor(() => expect(calls('react')).toHaveLength(2))
    expect(calls('react')[1]![1]).toMatchObject({ input: { add: false } })
    await act(async () => answers[1]!())
    await screen.findByText('Removed party popper')
    expect(calls('react')).toHaveLength(2)
    expect(counter('party popper, 3 reactions')).toHaveAttribute('aria-pressed', 'false')
  })

  it('keeps an accepted change until the snapshot shows it, or for a while', async () => {
    setUp(snapshotOf([message([reaction('🎉', 3)])]))
    // The reply comes first; the snapshot has not seen the event yet.
    server.react = async () => {}
    await renderChat()
    fireEvent.click(counter(/^party popper/))
    await screen.findByText('Added party popper')
    await changed()
    expect(counter('party popper, 4 reactions, including yours')).toHaveAttribute(
      'aria-pressed',
      'true',
    )
    server.snapshot = snapshotOf([message([reaction('🎉', 4, true)])])
    await changed()
    expect(counter('party popper, 4 reactions, including yours')).toBeInTheDocument()

    // An event that never comes: after HOLD_MS the server's state shows.
    vi.useFakeTimers({ shouldAdvanceTime: true })
    fireEvent.click(counter(/^party popper/))
    await screen.findByText('Removed party popper')
    expect(counter('party popper, 3 reactions')).toHaveAttribute('aria-pressed', 'false')
    await act(async () => vi.advanceTimersByTime(HOLD_MS + 10))
    await waitFor(() =>
      expect(counter('party popper, 4 reactions, including yours')).toHaveAttribute(
        'aria-pressed',
        'true',
      ),
    )
  })

  it('drops a click back while the first change is refused, without a toast', async () => {
    setUp(snapshotOf([message([reaction('🎉', 3)])]))
    let refuse!: () => void
    server.react = () =>
      new Promise((_, reject) => (refuse = () => reject({ code: 'member_limit', limit: 3 })))
    await renderChat()
    fireEvent.click(counter(/^party popper/)) // add: on its way
    fireEvent.click(counter(/^party popper/)) // back: what the server holds
    await act(async () => refuse())
    await waitFor(() => expect(counter('party popper, 3 reactions')).toBeInTheDocument())
    expect(calls('react')).toHaveLength(1)
    expect(useToasts.getState().toast).toBeNull()
  })

  it('still says why after the conversation closed', async () => {
    setUp(snapshotOf([message([reaction('🎉', 3)])]))
    let refuse!: () => void
    server.react = () =>
      new Promise((_, reject) => (refuse = () => reject({ code: 'member_limit', limit: 3 })))
    const ui = await renderChat()
    fireEvent.click(counter(/^party popper/))
    ui.unmount()
    await act(async () => refuse())
    expect(useToasts.getState().toast?.message).toBe(
      'Couldn’t add 🎉. You’ve added 3 reactions to this message, the most one member can add.',
    )
    // Shown by the window's region, with no conversation open.
    expect(
      await screen.findByText(
        'Couldn’t add 🎉. You’ve added 3 reactions to this message, the most one member can add.',
      ),
    ).toBeInTheDocument()
  })

  it('draws one counter per emoji and none at 0, whatever arrives', () => {
    expect(
      counters([reaction('🎉', 1), reaction('🔥', 0), reaction('🎉', 2, true)], undefined),
    ).toEqual([{ ...reaction('🎉', 3, true), me: true }])
  })

  it('reads who reacted again when the names change at the same count', async () => {
    setUp(snapshotOf([message([reaction('🔥', 1)], { reactionsRevision: 1 })]))
    let who = 'Alice'
    server.list = async ({ emoji }) => ({
      emoji,
      key: emoji,
      count: 1,
      reactors: [reactor(who.toLowerCase(), who)],
    })
    await renderChat()
    act(() => counter(/^fire/).focus())
    await screen.findByText('Alice reacted with 🔥')
    // Alice takes hers back and Bob adds his while the popover shows.
    who = 'Bob'
    server.snapshot = snapshotOf([message([reaction('🔥', 1)], { reactionsRevision: 3 })])
    await changed()
    await screen.findByText('Bob reacted with 🔥')
    // And it reads afresh the next time it shows.
    act(() => (document.activeElement as HTMLElement).blur())
    who = 'Cleo'
    act(() => counter(/^fire/).focus())
    await screen.findByText('Cleo reacted with 🔥')
  })

  it('finishes every group of the full list when counts move while it reads', async () => {
    setUp(snapshotOf([message([reaction('🎉', 12, true), reaction('🔥', 2)])]))
    const waiting: Record<string, ((page: ReactionPageView) => void)[]> = {}
    server.list = ({ emoji, limit }) => {
      if (limit === 10)
        return Promise.resolve({
          emoji,
          key: reactionKey(emoji),
          count: emoji === '🎉' ? 12 : 2,
          reactors: [reactor('a', 'A'), reactor('b', 'B')],
          next: 'more',
        })
      return new Promise((resolve) => (waiting[emoji] ??= []).push(resolve))
    }
    await renderChat()
    act(() => counter(/^party popper/).focus())
    fireEvent.click(await screen.findByRole('button', { name: /and \d+ others/ }))
    const dialog = await screen.findByRole('dialog', { name: 'Reactions' })
    await waitFor(() => expect(waiting['🎉']?.length).toBe(1))
    await act(async () =>
      waiting['🎉']![0]!({ emoji: '🎉', key: '🎉', count: 12, reactors: [reactor('a', 'Alpha')] }),
    )
    await within(dialog).findByText('Alpha')
    await waitFor(() => expect(waiting['🔥']?.length).toBe(1))
    // 🎉 moves while 🔥 is being read: the list starts over.
    server.snapshot = snapshotOf([
      message([reaction('🎉', 13, true), reaction('🔥', 2)], { reactionsRevision: 1 }),
    ])
    await changed()
    await waitFor(() => expect(waiting['🎉']?.length).toBe(2))
    // The first read of 🔥 finishes late: not shown, and not taken as read.
    await act(async () =>
      waiting['🔥']![0]!({ emoji: '🔥', key: '🔥', count: 2, reactors: [reactor('f', 'Late')] }),
    )
    await act(async () =>
      waiting['🎉']![1]!({ emoji: '🎉', key: '🎉', count: 13, reactors: [reactor('a', 'Alpha')] }),
    )
    await waitFor(() => expect(waiting['🔥']?.length).toBe(2))
    await act(async () =>
      waiting['🔥']![1]!({ emoji: '🔥', key: '🔥', count: 2, reactors: [reactor('f', 'Foxtrot')] }),
    )
    await within(dialog).findByText('Foxtrot')
    expect(within(dialog).queryByText(/Loading who reacted/)).toBeNull()
    expect(within(dialog).queryByText('Late')).toBeNull()
  })

  it('reads at most enough pages for the count, and none after closing', async () => {
    setUp(snapshotOf([message([reaction('🎉', 12, true)])]))
    let pages = 0
    // A server whose pages never end.
    server.list = async ({ emoji, limit }) => {
      if (!limit) pages += 1
      return {
        emoji,
        key: emoji,
        count: 12,
        reactors: [reactor(`u${pages}`, `Member ${pages}`)],
        next: `p${pages}`,
      }
    }
    await renderChat()
    act(() => counter(/^party popper/).focus())
    fireEvent.click(await screen.findByRole('button', { name: /and \d+ others/ }))
    const dialog = await screen.findByRole('dialog', { name: 'Reactions' })
    await within(dialog).findByText('Member 2')
    // 12 names fit on one page; one more is allowed, then the reading stops.
    expect(pages).toBe(2)
    fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }))
    await new Promise((resolve) => setTimeout(resolve, 20))
    expect(pages).toBe(2)
  })

  it('closes the picker and the full list when their message goes away', async () => {
    setUp(snapshotOf([message([reaction('🎉', 12, true)])]))
    server.list = async ({ emoji }) => ({
      emoji,
      key: emoji,
      count: 12,
      reactors: [reactor('a', 'Alpha')],
      next: undefined,
    })
    await renderChat()
    fireEvent.click(screen.getAllByRole('button', { name: 'Add reaction' })[0]!)
    await screen.findByRole('dialog', { name: 'Add reaction' })
    server.snapshot = snapshotOf([])
    await changed()
    await waitFor(() => expect(screen.queryByRole('dialog', { name: 'Add reaction' })).toBeNull())
    // Back again: the picker stays closed.
    server.snapshot = snapshotOf([message([reaction('🎉', 12, true)])])
    await changed()
    await screen.findByText('Tonight at nine')
    expect(screen.queryByRole('dialog', { name: 'Add reaction' })).toBeNull()
    // The same for the full list.
    act(() => counter(/^party popper/).focus())
    fireEvent.click(await screen.findByRole('button', { name: /and \d+ others/ }))
    await screen.findByRole('dialog', { name: 'Reactions' })
    server.snapshot = snapshotOf([])
    await changed()
    await waitFor(() => expect(screen.queryByRole('dialog', { name: 'Reactions' })).toBeNull())
    server.snapshot = snapshotOf([message([reaction('🎉', 12, true)])])
    await changed()
    await screen.findByText('Tonight at nine')
    expect(screen.queryByRole('dialog', { name: 'Reactions' })).toBeNull()
  })

  it('says “this conversation” in a direct message', async () => {
    setUp(snapshotOf([message([reaction('🎉', 12), reaction('🔥', 1, true)])], { canReact: false }))
    server.list = async ({ emoji }) => ({
      emoji,
      key: emoji,
      count: emoji === '🎉' ? 12 : 1,
      reactors: [reactor('m', 'Mina')],
    })
    await renderChat('this conversation')
    act(() => screen.getByRole('img', { name: /^party popper/ }).focus())
    expect(
      await screen.findByText('You can’t add reactions in this conversation.'),
    ).toBeInTheDocument()
    fireEvent.click(await screen.findByRole('button', { name: /and \d+ others/ }))
    const dialog = await screen.findByRole('dialog', { name: 'Reactions' })
    expect(
      within(dialog).getByText('Owen’s message in this conversation · 13 reactions'),
    ).toBeInTheDocument()
    expect(toastText({ code: 'forbidden' }, '🎸', true, 'Night Shift', 'this conversation')).toBe(
      'Couldn’t add 🎸. You can’t add reactions in this conversation any more.',
    )
    expect(toastText({ code: 'forbidden' }, '🎸', false, 'Night Shift', 'this conversation')).toBe(
      'Couldn’t remove 🎸. Try again.',
    )
  })

  it('refuses in a direct message with “this conversation” in the toast', async () => {
    setUp(snapshotOf([message([reaction('🎉', 3)])]))
    server.react = () => Promise.reject({ code: 'forbidden', message: 'missing add reactions' })
    await renderChat('this conversation')
    fireEvent.click(counter(/^party popper/))
    expect(
      await screen.findByText(
        'Couldn’t add 🎉. You can’t add reactions in this conversation any more.',
      ),
    ).toBeInTheDocument()
    expect(counter('party popper, 3 reactions')).toHaveAttribute('aria-pressed', 'false')
  })

  it('keeps “removed emoji” in the full list and says when the chip’s picker is open', async () => {
    setUp(snapshotOf([message([reaction('🎉', 12), reaction(':old_logo:', 2)])]))
    server.list = async ({ emoji, limit }) => ({
      emoji,
      key: reactionKey(emoji),
      count: emoji === '🎉' ? 12 : 2,
      reactors: [reactor('a', 'Alpha')],
      ...(limit ? { next: 'more' } : {}),
    })
    await renderChat()
    await waitFor(() => expect(document.querySelector('.reaction-image')).toBeNull())
    const chip = document.querySelector<HTMLElement>('.reaction-add')!
    expect(chip).toHaveAttribute('aria-expanded', 'false')
    fireEvent.click(chip)
    await screen.findByRole('dialog', { name: 'Add reaction' })
    expect(chip).toHaveAttribute('aria-expanded', 'true')
    fireEvent.keyDown(document.activeElement!, { key: 'Escape' })
    await waitFor(() => expect(chip).toHaveAttribute('aria-expanded', 'false'))
    act(() => counter(/^party popper/).focus())
    fireEvent.click(await screen.findByRole('button', { name: /and \d+ others/ }))
    const dialog = await screen.findByRole('dialog', { name: 'Reactions' })
    expect(
      within(dialog)
        .getAllByRole('heading', { level: 3 })
        .map((h) => h.getAttribute('aria-label')),
    ).toEqual(['party popper, 12 reactions', ':old_logo:, 2 reactions, removed emoji'])
  })

  it('hides who reacted with Escape wherever focus is', async () => {
    setUp(snapshotOf([message([reaction('🔥', 2)])]))
    server.list = async () => ({
      emoji: '🔥',
      key: '🔥',
      count: 2,
      reactors: [reactor('a', 'Mina')],
    })
    await renderChat()
    vi.useFakeTimers({ shouldAdvanceTime: true })
    fireEvent.pointerEnter(counter(/^fire/))
    act(() => vi.advanceTimersByTime(HOVER_MS + 10))
    await screen.findByText(/reacted with 🔥/)
    act(() => screen.getByRole('textbox').focus())
    fireEvent.keyDown(document.activeElement!, { key: 'Escape' })
    expect(screen.queryByText(/reacted with 🔥/)).toBeNull()
    expect(screen.getByRole('textbox')).toHaveFocus()
  })
})
