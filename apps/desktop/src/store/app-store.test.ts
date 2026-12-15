import { afterEach, beforeAll, beforeEach, expect, it, vi } from 'vitest'
import type { AppEvent, AppSnapshot, ServerSummary } from '../lib/bindings'
import { subscribeToClientEvents } from '../lib/events'
import { liveIdentity, serverName } from '../lib/serverName'
import { invokeBridge } from '../lib/tauri'
import { refreshServers, useAppStore } from './app-store'

const handlers = vi.hoisted(() => new Map<string, (event: { payload: unknown }) => void>())
vi.mock('@tauri-apps/api/event', () => ({
  listen: async (name: string, handler: (event: { payload: unknown }) => void) => {
    handlers.set(name, handler)
    return () => handlers.delete(name)
  },
}))
vi.mock('../lib/tauri', () => ({ isTauri: () => true, invokeBridge: vi.fn() }))

function emit(event: AppEvent['event']) {
  const payload: AppEvent = { serverId: 'a', occurredAtMs: 0, event }
  handlers.get('ss://event')!({ payload })
}

const a: ServerSummary = {
  id: 'a',
  host: 'a.example',
  label: 'A',
  port: 443,
  httpsPort: 443,
  status: { kind: 'connected' },
  unread: 3,
}
const b = { ...a, id: 'b', host: 'b.example', label: 'B' }
const reads: { resolve: (reply: AppSnapshot) => void; reject: (error: Error) => void }[] = []
const commits: ServerSummary[][] = []
let unsubscribe: () => void

beforeAll(async () => {
  await subscribeToClientEvents()
})
beforeEach(() => {
  vi.useFakeTimers()
  reads.length = commits.length = 0
  vi.mocked(invokeBridge).mockImplementation(async (command) => {
    if (command !== 'get_snapshot') throw new Error(command)
    return new Promise<AppSnapshot>((resolve, reject) => reads.push({ resolve, reject }))
  })
  useAppStore.setState({ servers: [a, b], selectedServerId: b.id })
  unsubscribe = useAppStore.subscribe((state, previous) => {
    if (state.servers !== previous.servers) commits.push(state.servers)
  })
})
afterEach(() => {
  unsubscribe()
  vi.useRealTimers()
})

it('refreshes public appearance without scoped views only for identity changes', async () => {
  emit({ kind: 'reactionLimitsChanged' })
  expect(reads).toHaveLength(0)
  emit({ kind: 'serverSettingsChanged' })
  const next = {
    ...a,
    label: 'Renamed',
    localName: 'Friends',
    appearance: { name: 'Renamed', hasPublicIcon: true, revision: '1:2' },
  }
  reads[0]!.resolve({ servers: [next, b] })
  await vi.advanceTimersByTimeAsync(0)
  expect(useAppStore.getState().servers).toEqual([next, b])
  expect(useAppStore.getState().selectedServerId).toBe('b')
  expect(serverName(next)).toBe('Friends')
  const probe = { name: 'A', hasPublicIcon: false, trusted: true }
  expect(liveIdentity([next], a, probe)).toEqual({
    ...probe,
    name: 'Renamed',
    hasPublicIcon: true,
    iconRevision: '1:2',
  })
  expect(liveIdentity([next], { ...a, httpsPort: 8443 }, probe)).toBe(probe)
  expect(liveIdentity([{ ...next, status: { kind: 'disconnected' } }], a, probe)).toBe(probe)
  expect(liveIdentity([a], a, probe)).toBe(probe)
})

it('never commits an old connected snapshot after disconnect, even while the next reply waits', async () => {
  emit({ kind: 'messagesChanged', channel: 'c' })
  emit({ kind: 'connection', status: { kind: 'disconnected' } })
  reads[0]!.resolve({ servers: [a, b] })
  await vi.advanceTimersByTimeAsync(0)
  expect(commits.map((servers) => servers[0]?.status.kind)).toEqual(['disconnected'])
  expect(reads).toHaveLength(2)
  reads[1]!.resolve({ servers: [{ ...a, status: { kind: 'disconnected' } }, b] })
  await vi.advanceTimersByTimeAsync(0)
  expect(useAppStore.getState().selectedServerId).toBe(b.id)
})

it('coalesces a burst into one follow-up, including profile and resync invalidations', async () => {
  emit({ kind: 'resynced' })
  for (let i = 0; i < 100; i++) emit({ kind: 'messagesChanged', channel: 'c' })
  handlers.get('ss://profile-defaults')!({ payload: null })
  expect(reads).toHaveLength(1)
  reads[0]!.resolve({ servers: [a] })
  await vi.advanceTimersByTimeAsync(0)
  expect(commits).toHaveLength(0)
  expect(reads).toHaveLength(2)
  const latest = [b, { ...a, unread: 7, profileUsername: 'new' }]
  reads[1]!.resolve({ servers: latest })
  await vi.advanceTimersByTimeAsync(0)
  expect(reads).toHaveLength(2)
  expect(commits).toEqual([latest])
})

it('waits for the current directory at startup even if the invalidated read fails', async () => {
  useAppStore.setState({ servers: [], selectedServerId: null })
  const startup = refreshServers()
  emit({ kind: 'readStatesChanged' })
  reads[0]!.reject(new Error('stale failure'))
  await vi.advanceTimersByTimeAsync(0)
  reads[1]!.resolve({ servers: [a] })
  await startup
  expect(useAppStore.getState().selectedServerId).toBe(a.id)
})

it('does not report a successful startup when the replacement failed before the old reply', async () => {
  const startup = refreshServers()
  const replacement = refreshServers()
  reads[1]!.reject(new Error('unavailable'))
  await expect(replacement).rejects.toThrow('unavailable')
  reads[0]!.resolve({ servers: [] })
  await expect(startup).rejects.toThrow('unavailable')
  expect(commits).toHaveLength(0)
})

it('preserves the renamed, reordered list and new profile when replies arrive in reverse', async () => {
  const old = refreshServers()
  const saved = refreshServers()
  const latest = [b, { ...a, localName: 'New name', profileUsername: 'river', unread: 10 }]
  reads[1]!.resolve({ servers: latest })
  await saved
  useAppStore.getState().selectServer(a.id)
  reads[0]!.resolve({ servers: [a, b] })
  await old
  expect(commits).toEqual([latest])
  expect(useAppStore.getState().selectedServerId).toBe(a.id)
})

it('does not bring back a removed membership after rejoining the same server', async () => {
  emit({ kind: 'readStatesChanged' })
  const removal = refreshServers()
  reads[1]!.resolve({ servers: [a] })
  await removal
  expect(useAppStore.getState().selectedServerId).toBe(a.id)
  useAppStore
    .getState()
    .addConnection(
      { serverId: b.id, status: b.status, label: b.label },
      { host: b.host, port: b.port, httpsPort: b.httpsPort },
    )
  reads[0]!.resolve({ servers: [a, { ...b, profileUsername: 'old' }] })
  await vi.advanceTimersByTimeAsync(0)
  const latest = [a, { ...b, profileUsername: 'new', unread: 0 }]
  reads[2]!.resolve({ servers: latest })
  await vi.advanceTimersByTimeAsync(0)
  expect(commits).toEqual([[a], [a, { ...b, unread: 0 }], latest])
  expect(useAppStore.getState().selectedServerId).toBe(b.id)
})

it('protects a reconnect result and recovers after a failed refresh', async () => {
  const waiting = refreshServers()
  useAppStore.getState().applyReconnectResult({
    serverId: a.id,
    label: 'Renamed',
    status: { kind: 'connected' },
  })
  reads[0]!.resolve({ servers: [{ ...a, status: { kind: 'disconnected' } }] })
  await vi.advanceTimersByTimeAsync(0)
  reads[1]!.reject(new Error('unavailable'))
  await expect(waiting).rejects.toThrow('unavailable')
  expect(commits).toEqual([[{ ...a, label: 'Renamed' }, b]])
  emit({ kind: 'resynced' })
  reads[2]!.resolve({ servers: [] })
  await vi.advanceTimersByTimeAsync(0)
  expect(useAppStore.getState().servers).toEqual([])
  expect(useAppStore.getState().selectedServerId).toBeNull()
})
