// The apps that run in this window, and what each of their places shows (#244).
import { useCallback, useEffect, useRef, useState, useSyncExternalStore } from 'react'
import { flushSync } from 'react-dom'
import type { Action, Data } from './check'
import { AppStopped, AppUnavailable, startApp, type RunningApp } from './runner'

export interface Stopped {
  why: 'time' | 'memory' | 'fault' | 'unavailable'
  /** What would help, when no app can run here. */
  help: string
  /** It stopped before, not long ago. */
  again: boolean
}

/** Two stops within this time are worth telling someone about. */
const SOON_MS = 10 * 60_000
/** The most often a place gets a new picture, and the most of the time it may take. */
export const FASTEST_MS = 100
const SHARE = 0.1
/** A slow computer still gets one this often, unless drawing takes this long. */
const SLOWEST_MS = 1000
const HEAVY_MS = 250

/** One app, shared by all of its places. It stops everywhere, and starts everywhere. */
class SharedApp {
  users = 0
  stopped: Stopped | null = null
  running: RunningApp
  private last = -Infinity
  private readonly watching = new Set<() => void>()
  constructor(private readonly code: string) {
    this.running = startApp(code)
  }
  watch = (changed: () => void) => {
    this.watching.add(changed)
    return () => void this.watching.delete(changed)
  }
  /** Ends it if it went wrong. A press that failed inside the app doesn't count. */
  fail(from: RunningApp, error: unknown, fault: boolean) {
    if (from !== this.running || this.stopped) return
    let why: Stopped['why'] = 'fault'
    if (error instanceof AppStopped) why = error.why
    else if (error instanceof AppUnavailable) why = 'unavailable'
    else if (!fault) return
    // Members only hear that something went wrong. This is for whoever makes the app.
    console.warn('An app was stopped:', error)
    const now = Date.now()
    const help = why === 'unavailable' ? (error as Error).message : ''
    this.stopped = { why, help, again: now - this.last < SOON_MS }
    this.last = now
    from.stop()
    this.watching.forEach((changed) => changed())
  }
  startAgain = () => {
    if (!this.stopped) return
    this.stopped = null
    this.running = startApp(this.code)
    this.watching.forEach((changed) => changed())
  }
}

const shared = new Map<string, SharedApp>()

/** `id` is the app on one server. It runs for as long as it has a place. */
function useSharedApp(id: string, code: string) {
  const key = JSON.stringify([id, code])
  const hold = useCallback(() => {
    const app = shared.get(key) ?? new SharedApp(code)
    shared.set(key, app)
    app.users++
    return () => {
      if (--app.users) return
      shared.delete(key)
      if (!app.stopped) app.running.stop()
    }
  }, [key, code])
  return useSyncExternalStore(hold, () => shared.get(key) ?? null)
}

/**
 * Asks for pictures one at a time and only for the newest data. An app that
 * needs many, or whose pictures take long to draw, gets fewer of them. It isn't
 * stopped.
 */
export function pictures<T>(
  ask: (data: Data) => Promise<T>,
  /** Draws it, and returns when that is done. */
  draw: (shown: T) => void,
  fail: (error: unknown) => void,
) {
  let wanted: { data: Data } | null = null
  let busy = false
  let seen = true
  let next = 0
  let opened = false
  let timer: ReturnType<typeof setTimeout> | undefined
  let ended = false

  const go = async () => {
    // Nobody sees the change, so it can wait. The first one gives the place its size.
    if (busy || ended || !wanted || (!seen && next)) return
    clearTimeout(timer)
    const early = next - performance.now()
    if (early > 0) {
      timer = setTimeout(() => void go(), early)
      return
    }
    const { data } = wanted
    wanted = null
    busy = true
    const asked = performance.now()
    try {
      const shown = await ask(data)
      if (ended) return
      const from = performance.now()
      draw(shown)
      const now = performance.now()
      let rest = (now - from) * (1 / SHARE - 1)
      // Opening takes longer than most changes after it, so it doesn't count.
      if (now - from < HEAVY_MS) rest = opened ? Math.min(SLOWEST_MS, rest) : 0
      next = Math.max(asked + FASTEST_MS, now + rest)
      opened = true
    } catch (error) {
      if (!ended) fail(error)
    } finally {
      busy = false
    }
    void go()
  }
  return {
    want(data: Data) {
      wanted = { data }
      void go()
    },
    see(visible: boolean) {
      seen = visible
      void go()
    },
    end() {
      ended = true
      clearTimeout(timer)
    },
  }
}

/**
 * What one place of an app shows. `ask` is what the place needs from the app,
 * and stays the same function for as long as the place exists.
 */
export function useApp<T>(
  { id, code, data }: { id: string; code: string; data: Data },
  visible: boolean,
  ask: (app: RunningApp, data: Data) => Promise<T>,
) {
  const app = useSharedApp(id, code)
  const watch = useCallback((changed: () => void) => app?.watch(changed) ?? (() => {}), [app])
  const stopped = useSyncExternalStore(watch, () => app?.stopped ?? null)
  const running = useSyncExternalStore(watch, () => app?.running ?? null)
  const [shown, setShown] = useState<T | null>(null)
  const feed = useRef<ReturnType<typeof pictures> | null>(null)

  useEffect(() => {
    if (!app || !running || stopped) return
    const own = pictures(
      (data) => ask(running, data),
      // At once, so that the time it takes is known.
      (shown) => flushSync(() => setShown(() => shown)),
      (error) => app.fail(running, error, true),
    )
    feed.current = own
    return () => {
      own.end()
      feed.current = null
    }
  }, [app, running, stopped, ask])
  useEffect(() => feed.current?.see(visible), [visible, running, stopped, app])
  useEffect(() => feed.current?.want(data), [data, running, stopped, app])

  /** Asks the app something else, outside its pictures. */
  const question = useCallback(
    async <A>(ask: (app: RunningApp) => Promise<A>) => {
      if (!app || !running) throw new Error('The app hasn’t started.')
      try {
        return await ask(running)
      } catch (error) {
        app.fail(running, error, false)
        throw error
      }
    },
    [app, running],
  )
  /** The changes the app wants after a press. */
  const act = useCallback(
    ({ name, value }: Action) => question((running) => running.act(name, data, value)),
    [question, data],
  )
  return { shown, stopped, act, question, startAgain: app?.startAgain }
}
