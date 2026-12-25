import { useCallback, useEffect, useEffectEvent, useLayoutEffect, useRef, useState } from 'react'

/** Sent, but the answer was lost. The server may have done it. */
function unanswered(error: unknown) {
  const code = error && typeof error === 'object' && 'code' in error ? error.code : ''
  return code === 'disconnected' || code === 'timeout' || code === 'unanswered'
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

/** After reconnecting, only an interrupted save still needs saying. */
export const stillFailed = (error: string) => (error === interrupted.failed ? error : '')

export const interruption = (connected: boolean) =>
  connected ? interrupted.checking : interrupted.offline

/** One change at a time. When its answer is lost, `lost` keeps the change until
 * the section has compared it with what the server has now. It is never sent
 * again from here, and a late answer is ignored. */
export function useWrite<A>(connected: boolean) {
  const [write, setWrite] = useState<{ change: A; sent: boolean; lost: boolean } | null>(null)
  const current = useRef(0)
  if (!connected && write && !write.lost) setWrite(write.sent ? { ...write, lost: true } : null)
  const drop = useRef<() => void>(undefined)
  useLayoutEffect(() => {
    if (connected) return
    current.current++
    drop.current?.()
  }, [connected])
  /** The answer, or null when it was lost. Rejects when the server refuses.
   * `prepare` runs first when the change needs something else on the server,
   * such as an uploaded image. If that is interrupted, the change itself was
   * never sent: there is nothing to compare, and it rejects. */
  async function send<T>(
    change: A,
    request: (change: A) => Promise<T>,
    prepare?: () => Promise<A>,
  ): Promise<{ answer: T } | null> {
    const id = ++current.current
    const dropped = new Promise<null>((resolve) => {
      drop.current = () => resolve(null)
    })
    const step = async <R>(promise: Promise<R>) => {
      const reply = await Promise.race([promise.then((answer) => ({ answer })), dropped])
      return id === current.current ? reply : null
    }
    setWrite({ change, sent: !prepare, lost: false })
    if (prepare) {
      try {
        const ready = await step(prepare())
        if (!ready) throw new Error(interrupted.failed)
        change = ready.answer
      } catch (error) {
        if (id === current.current) setWrite(null)
        throw unanswered(error) ? new Error(interrupted.failed) : error
      }
      setWrite({ change, sent: true, lost: false })
    }
    try {
      const reply = await step(request(change))
      if (reply) setWrite(null)
      return reply
    } catch (error) {
      if (id !== current.current) return null
      setWrite(unanswered(error) ? { change, sent: true, lost: true } : null)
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

/** A review before a write. It ends when the connection drops: `live` is false
 * from then on, also after reconnecting, and nothing may follow from it. */
export function useReviewing(connected: boolean) {
  const [reviewing, setReviewing] = useState(false)
  const current = useRef(0)
  if (!connected && reviewing) setReviewing(false)
  useLayoutEffect(() => {
    if (!connected) current.current++
  }, [connected])
  const begin = () => {
    const id = ++current.current
    const live = () => id === current.current
    setReviewing(true)
    return { live, end: () => live() && setReviewing(false) }
  }
  return { reviewing, begin }
}

const retryMs = 5000

/** True from the moment the connection drops until `checked`, which the first
 * answer to a read sent after reconnecting calls. `recheck` waits for another
 * read while connected, to find out about a change whose answer was lost.
 * Nothing can be saved meanwhile, so pass `failures` to `useRetry`. */
export function useWaiting(connected: boolean) {
  const [waiting, setWaiting] = useState(!connected)
  const [failures, setFailures] = useState(0)
  if (!connected && !waiting) setWaiting(true)
  if ((!connected || !waiting) && failures) setFailures(0)
  return {
    waiting,
    failures,
    checked: useCallback(() => setWaiting(false), []),
    failed: useCallback(() => setFailures((n) => n + 1), []),
    recheck: useCallback(() => setWaiting(true), []),
  }
}

/** Reads again by itself after a read failed while a section was waiting for it. */
export function useRetry(failures: number, read: () => void) {
  const again = useEffectEvent(read)
  useEffect(() => {
    if (!failures) return
    const timer = setTimeout(() => again(), retryMs)
    return () => clearTimeout(timer)
  }, [failures])
}

/** Compares a lost change with what the server has now, once that was read. */
export function useOutcome<A>(lost: A | null, read: boolean, compare: (change: A) => void) {
  const run = useEffectEvent(compare)
  useLayoutEffect(() => {
    if (lost !== null && read) run(lost)
  }, [lost, read])
}
