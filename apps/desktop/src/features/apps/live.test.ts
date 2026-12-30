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
    chat: null,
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

test('an earlier day is asked for apart, and today goes on', async () => {
  const today = { day: '2026-12-29', opens: 1, closes: 2, open: true }
  const then = { day: '2026-12-28', opens: 0, closes: 1, open: false }
  await hear({ kind: 'list', apps: [app()] })
  const open = watch()
  await hear(update(open, 'mina'))
  const go = (day: string | null) => act(async () => shown()[0]!.goTo!(day))
  // There is nothing after today.
  await go(today.day)
  expect(mocked.watchApp).toHaveBeenCalledOnce()

  await go(then.day)
  const look = watch()
  expect(mocked.watchApp).toHaveBeenLastCalledWith(id(), 'krillion', look, then.day)
  expect(shown()[0]!.earlier).toBeUndefined()
  await hear(update(look, 'owen', { round: then }))
  await hear(update(open, 'alex'))
  expect(shown()[0]).toMatchObject({
    data: { round: today, dives: { all: [{ by: 'alex' }] } },
    earlier: { data: { round: then, dives: { all: [{ by: 'owen' }] } } },
  })
  await shown()[0]!.earlier!.save([{ remove: 'dives', id: 'a' }])
  expect(mocked.changeApp.mock.lastCall![2]).toBe(then.day)

  // The day before stays until the next one is here.
  await go('2026-12-27')
  expect(mocked.unwatchApp).toHaveBeenLastCalledWith(id(), look)
  expect(shown()[0]!.earlier!.data.round).toEqual(then)

  // A new connection asks for both again.
  await hear({ kind: 'again' })
  mocked.watchApp.mockClear()
  await hear({ kind: 'list', apps: [app()] })
  expect(mocked.watchApp.mock.calls.map(([, , , day]) => day).sort()).toEqual(['2026-12-27', null])

  await go(null)
  expect(shown()[0]!.earlier).toBeUndefined()
  expect(mocked.unwatchApp).toHaveBeenCalledTimes(2)
})

test('a card keeps its own round, also when the next one starts', async () => {
  const round = (day: string, open: boolean) => ({ day, opens: 1, closes: 2, open })
  const [today, tomorrow] = ['2026-12-29', '2026-12-30']
  await hear({ kind: 'list', apps: [app()] })
  const open = watch()
  await hear(update(open, 'mina'))
  const { hold } = shown()[0]!
  let release = () => {}
  await act(async () => void (release = hold!(today)))
  const again = hold!(today)
  // The open round is here already.
  expect(mocked.watchApp).toHaveBeenCalledOnce()

  await hear(update(open, 'alex', { round: round(tomorrow, true) }))
  const card = watch()
  expect(mocked.watchApp).toHaveBeenLastCalledWith(id(), 'krillion', card, today)
  expect(shown()[0]!.hold).toBe(hold)
  const dives = (by: string) => ({ data: { dives: { all: [{ by }] } } })
  expect(shown()[0]).toMatchObject({ ...dives('alex'), rounds: { [today]: dives('mina') } })
  await hear(update(card, 'owen', { round: round(today, false) }))
  expect(shown()[0]).toMatchObject({ ...dives('alex'), rounds: { [today]: dives('owen') } })

  // A new connection asks for it again, and the last card lets it go.
  await hear({ kind: 'again' })
  mocked.watchApp.mockClear()
  await hear({ kind: 'list', apps: [app()] })
  expect(mocked.watchApp.mock.calls.map(([, , , day]) => day).sort()).toEqual([today, null])
  await act(async () => again())
  expect(mocked.unwatchApp).not.toHaveBeenCalled()
  await act(async () => release())
  expect(mocked.unwatchApp).toHaveBeenCalledExactlyOnceWith(id(), card)
  expect(shown()[0]!.rounds).toEqual({})
})
