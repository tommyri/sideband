import { act, renderHook } from '@testing-library/react'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import type { AppsEvent } from '../../lib/generated/AppsEvent'
import type { AppsPayload } from '../../lib/generated/AppsPayload'
import type { ConnectionStatus } from '../../lib/generated/ConnectionStatus'
import type { ServerApp } from '../../lib/generated/ServerApp'
import type { ServerSummary } from '../../lib/generated/ServerSummary'
import { useAppStore } from '../../store/app-store'
import * as api from './api'
import { useApps } from './installed'
import { useLiveApps, useServerApps } from './live'

let heard: (payload: AppsPayload) => void
vi.mock('./api', () => ({
  onAppsEvent: vi.fn((listener: typeof heard) => {
    heard = listener
    return Promise.resolve(() => {})
  }),
  watchApps: vi.fn(() => Promise.resolve()),
  watchApp: vi.fn(() => Promise.resolve()),
  unwatchApp: vi.fn(() => Promise.resolve()),
  changeApp: vi.fn(() => Promise.resolve()),
  appFile: vi.fn((_server: string, _app: string, hash: string) => Promise.resolve(text(hash))),
}))
const mocked = vi.mocked(api)

const text = (hash: string) =>
  JSON.stringify({
    app: JSON.stringify({
      version: hash,
      author: 'Mina',
      rules: { name: 'Krillion', data: { dives: { list: {}, see: 'everyone' } } },
      places: ['line', 'room'],
      code: `code ${hash}`,
    }),
  })
const app = (more: Partial<ServerApp> = {}): ServerApp => ({
  id: 'krillion',
  name: 'Krillion',
  version: '1.0',
  author: 'Mina',
  hash: 'one',
  places: ['line', 'room'],
  canUse: true,
  installedBy: 'owen',
  settings: null,
  ...more,
})
let server = 0
const id = () => `night${server}`
const status = (kind: string) =>
  act(() =>
    useAppStore.setState({
      servers: [{ id: id(), status: { kind } as ConnectionStatus } as ServerSummary],
    }),
  )
const hear = async (event: AppsEvent) => {
  await act(async () => {
    heard({ serverId: id(), event })
    await vi.advanceTimersByTimeAsync(0)
  })
}
const update = (watchId: number, by: string, more = {}): AppsEvent => ({
  kind: 'update',
  update: {
    watchId,
    reset: true,
    more: false,
    round: { day: '2026-12-29', opens: 1, closes: 2, open: true },
    manager: false,
    lists: [
      {
        name: 'dives',
        entries: [{ id: `by ${by}`, by, at: 1, changed: null, item: {} }],
        removed: [],
        facts: null,
      },
    ],
    ...more,
  },
})
const shown = () => useApps.getState().apps[id()] ?? []
const watch = () => mocked.watchApp.mock.lastCall![2]

beforeEach(async () => {
  vi.useFakeTimers()
  vi.spyOn(console, 'warn').mockImplementation(() => {})
  server++
  status('connected')
  renderHook(() => useLiveApps(id(), 'jules'))
  await act(() => vi.advanceTimersByTimeAsync(0))
  vi.clearAllMocks()
})
afterEach(() => {
  status('disconnected')
  vi.useRealTimers()
  vi.restoreAllMocks()
})

test('an app shows when its file and everything it keeps are here', async () => {
  await hear({ kind: 'list', apps: [app()] })
  expect(mocked.appFile).toHaveBeenCalledExactlyOnceWith(id(), 'krillion', 'one')
  expect(shown()).toEqual([])
  await hear(update(watch(), 'mina', { more: true }))
  expect(shown()).toEqual([])
  await hear(update(watch(), 'owen', { reset: false }))
  expect(shown()).toMatchObject([
    { id: 'krillion', name: 'Krillion', code: 'code one', addedBy: 'owen' },
  ])
  expect(shown()[0]!.data).toMatchObject({
    me: 'jules',
    dives: { all: [{ by: 'mina' }, { by: 'owen' }] },
  })

  await shown()[0]!.save([{ add: 'dives', item: {} }])
  expect(mocked.changeApp).toHaveBeenCalledWith(id(), 'krillion', '2026-12-29', [
    { kind: 'add', list: 'dives', item: {} },
  ])
  await expect(shown()[0]!.save([{ set: 'dives' }])).rejects.toThrow()
})

test('an update runs beside the old version until it is ready', async () => {
  await hear({ kind: 'list', apps: [app()] })
  const old = watch()
  await hear(update(old, 'mina'))
  await hear({ kind: 'list', apps: [app({ hash: 'two' })] })
  expect(watch()).not.toBe(old)
  await hear(update(old, 'owen'))
  expect(shown()).toMatchObject([{ code: 'code one', data: { dives: { all: [{ by: 'owen' }] } } }])
  expect(mocked.unwatchApp).not.toHaveBeenCalled()
  await hear(update(watch(), 'alex'))
  expect(shown()).toMatchObject([{ code: 'code two', data: { dives: { all: [{ by: 'alex' }] } } }])
  expect(mocked.unwatchApp).toHaveBeenCalledExactlyOnceWith(id(), old)
})

test('someone who only manages an app gets its file but doesn’t run it', async () => {
  await hear({ kind: 'list', apps: [app({ canUse: false, hash: 'managed' })] })
  expect(mocked.appFile).toHaveBeenCalledOnce()
  expect(mocked.watchApp).not.toHaveBeenCalled()
  expect(shown()).toEqual([])
})

test('an app goes when it is removed, and when its watch ends', async () => {
  await hear({ kind: 'list', apps: [app()] })
  await hear(update(watch(), 'mina'))
  await hear({ kind: 'ended', watchId: watch() })
  expect(shown()).toEqual([])
  await hear({ kind: 'list', apps: [app()] })
  await hear(update(watch(), 'mina'))
  expect(shown()).toHaveLength(1)
  await hear({ kind: 'list', apps: [] })
  expect(shown()).toEqual([])
})

test('an app that was removed can come back', async () => {
  await hear({ kind: 'list', apps: [app({ hash: 'back' })] })
  await hear(update(watch(), 'mina'))
  await hear({ kind: 'list', apps: [] })
  await hear({ kind: 'list', apps: [app({ hash: 'back' })] })
  await hear(update(watch(), 'mina'))
  expect(shown()).toMatchObject([{ code: 'code back' }])
})

test('while offline everything stays, and afterwards it is asked for again', async () => {
  const { result } = renderHook(() => useServerApps(id()))
  await hear({ kind: 'list', apps: [app()] })
  await hear(update(watch(), 'mina'))
  expect(result.current.current).toBe(true)
  status('reconnecting')
  expect(result.current.current).toBe(false)
  expect(shown()).toHaveLength(1)
  status('connected')
  await hear({ kind: 'again' })
  expect(mocked.watchApps).toHaveBeenCalledOnce()
  await hear({ kind: 'list', apps: [app()] })
  expect(result.current.current).toBe(true)
  expect(mocked.watchApp).toHaveBeenCalledTimes(2)
  expect(mocked.appFile).toHaveBeenCalledOnce()
  status('disconnected')
  expect(result.current.apps).toEqual([])
  expect(shown()).toEqual([])
})

test('what fails is asked for again, less and less often', async () => {
  mocked.appFile.mockRejectedValueOnce({ code: 'timeout' }).mockRejectedValueOnce({})
  await hear({ kind: 'list', apps: [app({ hash: 'late' })] })
  await hear(update(watch(), 'mina'))
  await act(() => vi.advanceTimersByTimeAsync(2000))
  expect(mocked.appFile).toHaveBeenCalledTimes(2)
  await act(() => vi.advanceTimersByTimeAsync(3999))
  expect(shown()).toEqual([])
  await act(() => vi.advanceTimersByTimeAsync(1))
  expect(shown()).toHaveLength(1)
})
