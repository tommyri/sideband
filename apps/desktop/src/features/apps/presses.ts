// What someone pressed in an app, from the press until it's settled (#244).
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import type { Action, OpensForm } from './check'

/** Most presses are done before this, and then nothing extra shows. */
const QUIET_MS = 300
export const FAILED = 'That didn’t go through. Try again.'

export type PressState = 'sent' | 'waiting' | 'failed' | undefined
export interface Presses {
  /** Does nothing while the same press is on its way, or while offline. */
  press: (at: string, action: Action | OpensForm) => void
  state: (at: string) => PressState
  /** Whether pressing it would do nothing. */
  blocked: (at: string) => boolean
}

/**
 * `send` settles when the server has taken the press, and fails if it didn't. A
 * new `view` can have something else in the same place, so it clears failures.
 */
export function usePresses(
  view: unknown,
  send: (action: Action | OpensForm) => Promise<void>,
  offline: boolean,
): Presses {
  const [states, setStates] = useState<Record<string, PressState>>({})
  const [seen, setSeen] = useState(view)
  if (seen !== view) {
    setSeen(view)
    setStates((all) =>
      Object.fromEntries(Object.entries(all).filter(([, state]) => state !== 'failed')),
    )
  }
  const busy = useRef(new Set<string>())
  const timers = useRef(new Set<number>())
  useEffect(() => {
    const all = timers.current
    return () => all.forEach((timer) => window.clearTimeout(timer))
  }, [])

  const press = useCallback(
    (at: string, action: Action | OpensForm) => {
      if (offline || busy.current.has(at)) return
      busy.current.add(at)
      const set = (state: PressState) => setStates((all) => ({ ...all, [at]: state }))
      set('sent')
      const timer = window.setTimeout(() => set('waiting'), QUIET_MS)
      timers.current.add(timer)
      const settle = (state: PressState) => {
        window.clearTimeout(timer)
        timers.current.delete(timer)
        busy.current.delete(at)
        set(state)
      }
      send(action).then(
        () => settle(undefined),
        () => settle('failed'),
      )
    },
    [send, offline],
  )
  return useMemo(() => {
    const state = (at: string) => states[at]
    const blocked = (at: string) => offline || states[at] === 'sent' || states[at] === 'waiting'
    return { press, state, blocked }
  }, [press, states, offline])
}
