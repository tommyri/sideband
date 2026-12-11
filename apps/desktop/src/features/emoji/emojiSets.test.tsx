import '@testing-library/jest-dom/vitest'
import { act, cleanup, render, renderHook, screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { listen } from '@tauri-apps/api/event'
import { invokeBridge } from '../../lib/tauri'
import { useAppStore } from '../../store/app-store'
import { useVoiceStore } from '../voice/store'
import { Composer } from '../chat/Composer'
import { EmojiAdmin } from '../admin/emoji/EmojiAdmin'
import type { ServerSummary } from '../../lib/generated/ServerSummary'
import type { ServerView } from '../../lib/generated/ServerView'
import type { EmojiChangeView, EmojiSetView, EmojiView } from './api'
import { EmojiPicker } from './picker/EmojiPicker'
import {
  LOAD_TIMEOUT_MS,
  resetEmojiSets,
  useEmojiSet,
  useEmojiSetView,
  useManagedEmojiSet,
} from './useEmojiSet'

vi.mock('../../lib/tauri', () => ({ invokeBridge: vi.fn() }))
vi.mock('../../lib/api', () => ({ sendMessage: vi.fn() }))
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }))

const emoji = (name: string): EmojiView => ({
  id: `id-${name}`,
  name,
  attachmentId: `file-${name}`,
  createdBy: 'mina',
  createdAt: 0,
  mime: 'image/png',
  size: 100,
  width: 64,
  height: 64,
  animated: false,
  src: `sideband-emoji://localhost/s/file-${name}`,
  stillSrc: `sideband-emoji://localhost/s/file-${name}/still`,
})
const limits = { imageBytes: 128 * 1024, frames: 50, emoji: 1000, addsPer10Minutes: 30 }
const ceilings = { imageBytes: 512 * 1024, frames: 100, emoji: 5000, addsPer10Minutes: 100 }
const fetched = (...items: EmojiView[]): EmojiSetView => ({
  supported: true,
  current: true,
  emoji: items,
  limits: { ...limits },
  ceilings: { ...ceilings },
})

let handlers: ((event: { payload: unknown }) => void)[]
let reply: (server: string) => Promise<EmojiSetView>
const emit = (serverId: string, change?: EmojiChangeView) =>
  act(() => handlers.forEach((handler) => handler({ payload: { serverId, change } })))
const reads = (server?: string) =>
  vi
    .mocked(invokeBridge)
    .mock.calls.filter(
      ([command, args]) =>
        command === 'get_emoji' &&
        (server === undefined || (args as { serverId: string }).serverId === server),
    ).length
const settle = () => act(async () => {})

beforeEach(() => {
  resetEmojiSets()
  handlers = []
  reply = async () => fetched(emoji('tapeloop'), emoji('lgtm'))
  vi.mocked(listen).mockReset()
  vi.mocked(listen).mockImplementation(async (_name, handler) => {
    handlers.push(handler as (typeof handlers)[number])
    return () => {}
  })
  vi.mocked(invokeBridge)
    .mockReset()
    .mockImplementation(async (command, args) =>
      command === 'get_emoji' ? reply((args as { serverId: string }).serverId) : undefined,
    )
})
afterEach(() => {
  cleanup()
  vi.useRealTimers()
})

describe('one set for every reader', () => {
  const summary = (id: string) =>
    ({ id, label: 'Night Shift', status: { kind: 'connected' } }) as ServerSummary
  const view = {
    ownUserId: 'me',
    canManageEmoji: true,
    canCreateEmoji: true,
    members: [{ id: 'mina', displayName: 'Mina', username: 'mina' }],
  } as unknown as ServerView
  const everyReader = (server: string) => (
    <>
      <Composer
        server={server}
        channel="c"
        disabled={false}
        target={null}
        cancel={vi.fn()}
        sent={vi.fn()}
      />
      <EmojiPicker server={server} onChoose={vi.fn()} onClose={vi.fn()} />
      <EmojiAdmin server={summary(server)} view={view} back={vi.fn()} />
    </>
  )

  it('reads as often for chat, the picker and the Manage emoji page as for chat alone, with one listener', async () => {
    useAppStore.setState({ servers: [summary('s'), summary('t')] })
    useVoiceStore.setState({ views: { s: view, t: view } })
    const { rerender } = render(everyReader('s'))
    await screen.findByText(/^2 of /)
    expect(screen.getByRole('gridcell', { name: /^:tapeloop:/ })).toBeInTheDocument()
    // As for chat alone: one read on the first reader and one once the
    // listener is in place, so a change made before then is not missed.
    expect(reads('s')).toBe(2)
    expect(listen).toHaveBeenCalledOnce()
    // An event is applied once for all three; `replaced` reads once.
    emit('s', { kind: 'created', emoji: emoji('mic_drop') })
    expect(await screen.findByText(/^3 of /)).toBeInTheDocument()
    expect(screen.getByRole('gridcell', { name: /^:mic_drop:/ })).toBeInTheDocument()
    expect(reads('s')).toBe(2)
    emit('s', { kind: 'replaced' })
    await settle()
    expect(reads('s')).toBe(3)
    // With the listener in place, another server costs one read.
    rerender(everyReader('t'))
    await settle()
    expect(reads('t')).toBe(1)
    expect(listen).toHaveBeenCalledOnce()
  })

  it('shows a later reader the set already held, without reading again', async () => {
    const chat = renderHook(() => useEmojiSet('s'))
    await settle()
    expect(reads()).toBe(2)
    const picker = renderHook(() => useEmojiSetView('s'))
    expect(picker.result.current.loading).toBe(false)
    expect(picker.result.current.set?.emoji.map((e) => e.name)).toEqual(['tapeloop', 'lgtm'])
    const page = renderHook(() => useManagedEmojiSet('s'))
    expect(page.result.current.emoji.state).toBe('ready')
    await settle()
    expect(reads()).toBe(2)
    expect(chat.result.current.list).toHaveLength(2)
  })
})

describe('events', () => {
  it('applies limits from the event, keeping the emoji and byName as they were', async () => {
    const chat = renderHook(() => useEmojiSet('s'))
    const page = renderHook(() => useManagedEmojiSet('s'))
    await settle()
    const before = chat.result.current
    const ready = page.result.current.emoji
    if (ready.state !== 'ready') throw new Error(ready.state)
    emit('s', { kind: 'limits', limits: { ...limits, emoji: 2 }, ceilings })
    const after = page.result.current.emoji
    if (after.state !== 'ready') throw new Error(after.state)
    expect(after.set.limits.emoji).toBe(2)
    expect(after.set.emoji).toBe(ready.set.emoji)
    expect(after.revision).toBeGreaterThan(ready.revision)
    expect(chat.result.current).toBe(before)
    expect(chat.result.current.byName).toBe(before.byName)
    expect(reads()).toBe(2)
  })

  it('reads the whole set again for an event it cannot apply', async () => {
    renderHook(() => useEmojiSetView('s'))
    await settle()
    emit('s')
    await settle()
    expect(reads()).toBe(3)
  })

  it('counts a read that changes nothing, so Emoji limits drops the reply to a save', async () => {
    const page = renderHook(() => useManagedEmojiSet('s'))
    await settle()
    const before = page.result.current.emoji
    if (before.state !== 'ready') throw new Error(before.state)
    emit('s', { kind: 'replaced' })
    await settle()
    const after = page.result.current.emoji
    if (after.state !== 'ready') throw new Error(after.state)
    expect(after.set).toBe(before.set)
    expect(after.revision).toBeGreaterThan(before.revision)
  })
})

describe('a failed read', () => {
  it('keeps the set held for chat and the picker', async () => {
    const chat = renderHook(() => useEmojiSet('s'))
    const picker = renderHook(() => useEmojiSetView('s'))
    await settle()
    const list = chat.result.current
    const set = picker.result.current.set
    reply = async () => Promise.reject({ code: 'disconnected', message: 'Not connected.' })
    emit('s', { kind: 'replaced' })
    await settle()
    expect(chat.result.current).toBe(list)
    expect(picker.result.current).toEqual({ set, loading: false })
  })

  it('leaves the picker no set and not loading when nothing was read', async () => {
    reply = async () => Promise.reject(new Error('offline'))
    const picker = renderHook(() => useEmojiSetView('s'))
    expect(picker.result.current).toEqual({ set: null, loading: true })
    await settle()
    expect(picker.result.current).toEqual({ set: null, loading: false })
  })

  it('fails the Manage emoji page even after a set was shown, until a read succeeds', async () => {
    vi.useFakeTimers()
    const page = renderHook(() => useManagedEmojiSet('s'))
    await settle()
    expect(page.result.current.emoji.state).toBe('ready')
    reply = async () => Promise.reject({ code: 'invalid_server', message: 'Unknown server.' })
    emit('s', { kind: 'replaced' })
    await settle()
    expect(page.result.current.emoji).toEqual({ state: 'failed', error: 'Unknown server.' })
    // The read tried again a second later, while the page is open, succeeds.
    reply = async () => fetched(emoji('tapeloop'))
    await act(() => vi.advanceTimersByTimeAsync(1000))
    expect(page.result.current.emoji.state).toBe('ready')
  })

  it('shows Loading to a page arriving at a failed set and reads again at once', async () => {
    vi.useFakeTimers()
    reply = async () => Promise.reject({ code: 'disconnected', message: 'Not connected.' })
    renderHook(() => useEmojiSet('s'))
    await settle()
    expect(reads()).toBe(2)
    reply = async () => fetched(emoji('tapeloop'))
    const page = renderHook(() => useManagedEmojiSet('s'))
    expect(page.result.current.emoji).toEqual({ state: 'loading' })
    expect(reads()).toBe(3)
    await settle()
    expect(page.result.current.emoji.state).toBe('ready')
  })
})

describe('the Manage emoji page', () => {
  it('fails with no message when no fetched set arrives in time, and Retry starts again', async () => {
    vi.useFakeTimers()
    reply = async () => ({ ...fetched(), current: false, limits: null, ceilings: null })
    const page = renderHook(() => useManagedEmojiSet('s'))
    await act(() => vi.advanceTimersByTimeAsync(LOAD_TIMEOUT_MS - 1))
    expect(page.result.current.emoji).toEqual({ state: 'loading' })
    await act(() => vi.advanceTimersByTimeAsync(1))
    expect(page.result.current.emoji).toEqual({ state: 'failed', error: null })
    const before = reads()
    act(() => page.result.current.retry())
    expect(reads()).toBe(before + 1)
    expect(page.result.current.emoji).toEqual({ state: 'loading' })
    await act(() => vi.advanceTimersByTimeAsync(LOAD_TIMEOUT_MS - 1))
    expect(page.result.current.emoji).toEqual({ state: 'loading' })
    await act(() => vi.advanceTimersByTimeAsync(1))
    expect(page.result.current.emoji).toEqual({ state: 'failed', error: null })
  })

  it('keeps the set it showed when a later answer has no limits', async () => {
    const page = renderHook(() => useManagedEmojiSet('s'))
    await settle()
    const before = page.result.current.emoji
    expect(before.state).toBe('ready')
    reply = async () => ({ ...fetched(emoji('lgtm')), supported: false, limits: null })
    emit('s', { kind: 'replaced' })
    await settle()
    expect(page.result.current.emoji).toEqual(before)
  })

  it('shows Loading after Retry until the read answers, even with a set held', async () => {
    const page = renderHook(() => useManagedEmojiSet('s'))
    await settle()
    reply = async () => Promise.reject({ code: 'invalid_server', message: 'Unknown server.' })
    emit('s', { kind: 'replaced' })
    await settle()
    expect(page.result.current.emoji.state).toBe('failed')
    let answer!: (set: EmojiSetView) => void
    reply = () => new Promise((resolve) => (answer = resolve))
    act(() => page.result.current.retry())
    expect(page.result.current.emoji).toEqual({ state: 'loading' })
    await act(async () => answer(fetched(emoji('lgtm'))))
    const ready = page.result.current.emoji
    expect(ready.state === 'ready' && ready.set.emoji.map((e) => e.name)).toEqual(['lgtm'])
  })
})
