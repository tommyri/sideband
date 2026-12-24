import { useCallback, useEffectEvent, useLayoutEffect, useRef, useState } from 'react'

/** Sent, but the answer was lost. The server may have done it. */
function unanswered(error: unknown) {
  const code = error && typeof error === 'object' && 'code' in error ? error.code : ''
  return code === 'disconnected' || code === 'timeout'
}

/** Equal whatever order their keys are in. The server sorts some of them. */
export function sameValue(a: unknown, b: unknown): boolean {
  if (a === b) return true
  if (!a || !b || typeof a !== 'object' || typeof b !== 'object') return false
  const [left, right] = [a as Record<string, unknown>, b as Record<string, unknown>]
  const keys = Object.keys(left)
  return (
    Array.isArray(a) === Array.isArray(b) &&
    keys.length === Object.keys(right).length &&
    keys.every((key) => Object.hasOwn(right, key) && sameValue(left[key], right[key]))
  )
}

export const interrupted = {
  offline:
    'The connection dropped while saving. Your changes may have been saved. Sideband checks when you’re back online.',
  checking: 'Checking whether your changes were saved…',
  failed: 'Couldn’t save. Your changes are still here.',
  /** For an action that has no edits to keep. */
  refused: 'Couldn’t save.',
}

export const interruption = (connected: boolean) =>
  connected ? interrupted.checking : interrupted.offline

/** One change at a time. When its answer is lost, `lost` keeps the change until
 * the section has compared it with what the server has now. It is never sent
 * again from here, and a late answer is ignored. */
export function useWrite<A>(connected: boolean) {
  const [write, setWrite] = useState<{ change: A; lost: boolean } | null>(null)
  const current = useRef(0)
  if (!connected && write && !write.lost) setWrite({ ...write, lost: true })
  const drop = useRef<() => void>(undefined)
  useLayoutEffect(() => {
    if (connected) return
    current.current++
    drop.current?.()
  }, [connected])
  /** The answer, or null when it was lost. Rejects when the server refuses.
   * A request with several steps calls `live` before each, which stops it from
   * going on by itself after the connection dropped. */
  async function send<T>(
    change: A,
    request: (live: () => void) => Promise<T>,
  ): Promise<{ answer: T } | null> {
    const id = ++current.current
    setWrite({ change, lost: false })
    try {
      const dropped = new Promise<null>((resolve) => {
        drop.current = () => resolve(null)
      })
      const sent = request(() => {
        if (id !== current.current) throw new Error('Interrupted')
      })
      const reply = await Promise.race([sent.then((answer) => ({ answer })), dropped])
      if (!reply || id !== current.current) return null
      setWrite(null)
      return reply
    } catch (error) {
      if (id !== current.current) return null
      setWrite(unanswered(error) ? { change, lost: true } : null)
      if (unanswered(error)) return null
      throw error
    }
  }
  return {
    send,
    saving: !!write && !write.lost,
    lost: write?.lost ? write.change : null,
    settle: useCallback(() => setWrite(null), []),
  }
}

/** True from the moment the connection drops until `checked`, which the first
 * answer to a read sent after reconnecting calls. `recheck` waits for another
 * read while connected, to find out about a change whose answer was lost. */
export function useWaiting(connected: boolean) {
  const [waiting, setWaiting] = useState(!connected)
  if (!connected && !waiting) setWaiting(true)
  return {
    waiting,
    checked: useCallback(() => setWaiting(false), []),
    recheck: useCallback(() => setWaiting(true), []),
  }
}

/** Compares a lost change with what the server has now, once that was read. */
export function useOutcome<A>(lost: A | null, read: boolean, compare: (change: A) => void) {
  const run = useEffectEvent(compare)
  useLayoutEffect(() => {
    if (lost !== null && read) run(lost)
  }, [lost, read])
}
