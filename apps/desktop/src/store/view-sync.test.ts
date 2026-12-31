import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { draftKey, readDraftText, updateDraft } from '../features/chat/navigation'
import { refreshVoice, useVoiceStore } from '../features/voice/store'
import type { ServerSummary } from '../lib/bindings'
import type { ServerView } from '../lib/generated/ServerView'
import type { ViewKey } from '../lib/generated/ViewKey'
import type { ViewStamp } from '../lib/generated/ViewStamp'
import { invokeBridge } from '../lib/tauri'
import { onConversationChange, revisions } from '../lib/view-revisions'
import { useAppStore } from './app-store'
import { receiveViewEvent, watchSessions } from './view-sync'

vi.mock('../lib/tauri', () => ({ invokeBridge: vi.fn(), isTauri: () => true }))
const invoke = vi.mocked(invokeBridge)
const chat = { kind: 'conversation', channel: 'general' } as const
const unread = { kind: 'unread' } as const
const call = { kind: 'call' } as const
const active = { serverId: 'a', channelId: 'lobby', muted: false, deafened: false, ready: true }
const stamp = (sequence: number, ...keys: ViewKey[]): ViewStamp => ({
  serverId: 'a',
  accountId: 'river',
  generation: 1,
  sequence,
  views: keys.map((key) => ({ key, revision: sequence })),
})
const server: ServerSummary = {
  id: 'a',
  host: 'a.example',
  label: 'A',
  port: 443,
  httpsPort: 443,
  status: { kind: 'connected' },
  unread: 0,
  stamp: stamp(1, unread, { kind: 'status' }),
}
const view = {
  stamp: stamp(1, call, unread, { kind: 'channels' }),
  ownUserId: 'river',
  channels: [{ id: 'general', kind: 2, name: 'General', unread: false, mentions: 0 }],
  members: [],
  participants: [],
  directMessages: [],
  activeVoice: active,
} as unknown as ServerView
const event = (update: ViewStamp) => receiveViewEvent({ kind: 'server', stamp: update })
const badge = (sequence: number, total: number) => ({
  stamp: stamp(sequence, unread),
  data: [
    {
      kind: 'unread',
      total,
      other: !total,
      badges: [{ id: 'general', unread: !!total, mentions: total, unreadCount: null }],
    },
  ],
})
const settle = () => vi.advanceTimersByTimeAsync(0)
function pendingReply() {
  let resolve!: (value: unknown) => void
  const promise = new Promise<unknown>((done) => {
    resolve = done
  })
  return { promise, resolve }
}
let stop: () => void

beforeEach(() => {
  vi.useFakeTimers()
  invoke.mockReset()
  revisions.install({ servers: [] })
  revisions.install({ directoryRevision: 1, servers: [server] })
  useAppStore.setState({ servers: [server], selectedServerId: 'a' })
  useVoiceStore.setState({ active, views: { a: view }, selected: { a: 'general' }, recovery: null })
  stop = watchSessions()
})
afterEach(() => {
  stop()
  vi.useRealTimers()
})

it('keeps the local label and the latest public icon when an older status arrives last', async () => {
  const status = { kind: 'status' } as const
  const reply = (sequence: number, name: string, hasPublicIcon: boolean) => ({
    stamp: stamp(sequence, status),
    data: [
      {
        kind: 'status',
        status: { kind: 'connected' },
        appearance: { name, hasPublicIcon, revision: `1:${sequence}` },
      },
    ],
  })
  useAppStore.setState({ servers: [{ ...server, localName: 'Friday' }] })
  const slow = pendingReply()
  invoke.mockReturnValueOnce(slow.promise).mockResolvedValueOnce(reply(3, 'Night Shift', false))
  event(stamp(2, status))
  await settle()
  event(stamp(3, status))
  slow.resolve(reply(2, 'Old name', true))
  await settle()
  expect(useAppStore.getState().servers[0]).toMatchObject({
    localName: 'Friday',
    label: 'Night Shift',
    appearance: { name: 'Night Shift', hasPublicIcon: false, revision: '1:3' },
  })
  expect(invoke).toHaveBeenCalledTimes(2)
  expect(invoke).toHaveBeenCalledWith('get_view_updates', { serverId: 'a', keys: [status] })
})

it('updates a mention once, ignores a duplicate and clears it on a remote read', async () => {
  const listener = vi.fn()
  const off = onConversationChange(listener)
  invoke.mockResolvedValueOnce(badge(2, 1)).mockResolvedValueOnce(badge(3, 0))
  event(stamp(2, chat, unread))
  event(stamp(2, chat, unread))
  await settle()
  expect(listener).toHaveBeenCalledExactlyOnceWith('a', 'general', false)
  expect(useAppStore.getState().servers[0]?.unread).toBe(1)
  expect(useVoiceStore.getState().views.a?.channels[0]?.mentions).toBe(1)
  event(stamp(3, unread, chat))
  await settle()
  expect(useAppStore.getState().servers[0]?.unread).toBe(0)
  expect(useVoiceStore.getState().views.a?.channels[0]?.mentions).toBe(0)
  expect(useVoiceStore.getState().views.a?.members).toBe(view.members)
  expect(invoke).toHaveBeenCalledTimes(2)
  expect(invoke).toHaveBeenCalledWith('get_view_updates', { serverId: 'a', keys: [unread] })
  off()
})

it('rejects an obsolete badge reply and coalesces all newer reads', async () => {
  const slow = pendingReply()
  invoke.mockReturnValueOnce(slow.promise).mockResolvedValueOnce(badge(4, 0))
  const counts: number[] = []
  const off = useAppStore.subscribe((state) => counts.push(state.servers[0]!.unread))
  event(stamp(2, unread))
  await settle()
  event(stamp(3, unread))
  event(stamp(4, unread))
  slow.resolve(badge(2, 1))
  await settle()
  expect(counts).toEqual([0])
  expect(invoke).toHaveBeenCalledTimes(2)
  off()
})

it('keeps the moved seat and draft when an older full view returns after a call update', async () => {
  const key = draftKey('a', 'river', 'general')
  updateDraft(key, { text: 'still here' })
  const slow = pendingReply()
  const moved = { ...active, channelId: 'studio', stamp: stamp(2, call) }
  invoke.mockReturnValueOnce(slow.promise).mockResolvedValueOnce({
    stamp: stamp(2, call),
    data: [{ kind: 'call', participants: [], active: moved }],
  })
  const old = refreshVoice('a')
  event(stamp(2, call))
  await settle()
  slow.resolve(view)
  await old
  expect(useVoiceStore.getState().active).toEqual(moved)
  expect(readDraftText(key)).toBe('still here')
  expect(useVoiceStore.getState().selected.a).toBe('general')
  updateDraft(key, { text: '' })
})

it('keeps the current dock if a full reply includes a separately sampled stale seat', async () => {
  const moved = { ...active, channelId: 'studio', stamp: stamp(2, call) }
  invoke.mockResolvedValueOnce({
    stamp: stamp(2, call),
    data: [{ kind: 'call', participants: [], active: moved }],
  })
  event(stamp(2, call))
  await settle()
  const current = { ...view, stamp: stamp(2, call), activeVoice: moved }
  invoke
    .mockResolvedValueOnce({ ...current, activeVoice: { ...active, stamp: stamp(1, call) } })
    .mockResolvedValueOnce(current)
  await refreshVoice('a')
  expect(useVoiceStore.getState().active).toEqual(moved)
  await vi.advanceTimersByTimeAsync(65)
  expect(useVoiceStore.getState().views.a).toEqual(current)
})

it('keeps a newer view when an earlier full read fails after a scoped reply', async () => {
  const slow = pendingReply()
  invoke
    .mockReturnValueOnce(slow.promise.then(() => Promise.reject({ code: 'disconnected' })))
    .mockResolvedValueOnce(badge(2, 1))
  const old = refreshVoice('a')
  event(stamp(2, unread))
  await settle()
  slow.resolve(undefined)
  await old
  expect(useVoiceStore.getState().views.a?.channels[0]?.mentions).toBe(1)
  expect(useVoiceStore.getState().active).toEqual(active)
})

it('recovers a gap from the directory and server, including the open conversation', async () => {
  const listener = vi.fn()
  const off = onConversationChange(listener)
  const current = { ...view, stamp: stamp(4, unread, call), activeVoice: null }
  invoke
    .mockResolvedValueOnce({
      directoryRevision: 1,
      servers: [{ ...server, stamp: stamp(4, unread), unread: 2 }],
    })
    .mockResolvedValueOnce(current)
  event(stamp(4, chat))
  await vi.advanceTimersByTimeAsync(65)
  expect(invoke.mock.calls.map(([command]) => command)).toEqual(['get_snapshot', 'get_server_view'])
  expect(listener).toHaveBeenCalledWith('a', undefined, false)
  expect(useAppStore.getState().servers[0]?.unread).toBe(2)
  expect(useVoiceStore.getState().views.a).toEqual(current)
  expect(useVoiceStore.getState().active).toBeNull()
  off()
})

it('drops an old account before the replacement arrives and rejects prior-generation replies', async () => {
  const slow = pendingReply()
  const next = { ...stamp(1, unread), generation: 2, accountId: 'other' }
  invoke
    .mockReturnValueOnce(slow.promise)
    .mockResolvedValueOnce({ directoryRevision: 2, servers: [{ ...server, stamp: next }] })
    .mockResolvedValueOnce({ ...view, stamp: next, ownUserId: 'other', activeVoice: null })
  const old = refreshVoice('a')
  receiveViewEvent({ kind: 'directory', revision: 2 })
  await settle()
  expect(useVoiceStore.getState().views.a).toBeUndefined()
  expect(useVoiceStore.getState().selected.a).toBeUndefined()
  slow.resolve(view)
  await old
  event(stamp(100, chat))
  expect(useVoiceStore.getState().views.a).toBeUndefined()
  await vi.advanceTimersByTimeAsync(65)
  expect(useVoiceStore.getState().views.a?.ownUserId).toBe('other')
  expect(revisions.accept('a', stamp(100, chat))).toBe(false)
})

it('removes a revoked channel immediately and rejects a late conversation snapshot', () => {
  event(stamp(2, { kind: 'revoked', channel: 'general' }))
  expect(useVoiceStore.getState().views.a?.channels).toEqual([])
  expect(useVoiceStore.getState().selected.a).not.toBe('general')
  expect(revisions.accept('a', stamp(1, chat))).toBe(false)
})
