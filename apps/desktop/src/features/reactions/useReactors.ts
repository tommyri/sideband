// Who reacted with one emoji, for the popover: the first 10 names and the
// count. Read when the popover shows, again when the count changes, and kept
// meanwhile so hovering back does not ask again.
import { useEffect, useState } from 'react'
import { listReactions } from './api'
import type { ReactorView } from '../../lib/generated/ReactorView'

/** Names the popover shows before “and N others”. */
export const POPOVER_NAMES = 10

export type Reactors =
  | { status: 'loading' }
  | { status: 'failed' }
  | { status: 'ready'; reactors: ReactorView[]; count: number }

// One list per message and emoji, for the count it was read at.
const held = new Map<string, { count: number; value: Reactors & { status: 'ready' } }>()

/** Forget every list read. For tests. */
export function resetReactors() {
  held.clear()
}

export function useReactors(
  server: string,
  message: string,
  emoji: string,
  key: string,
  count: number,
  enabled: boolean,
): Reactors {
  const slot = [server, message, key].join('\n')
  const id = `${slot}\n${count}`
  const cached = held.get(slot)
  const fresh = cached?.count === count ? cached.value : undefined
  const [read, setRead] = useState<{ id: string; value: Reactors } | null>(null)
  useEffect(() => {
    if (!enabled || held.get(slot)?.count === count) return
    let active = true
    listReactions(server, message, emoji, { limit: POPOVER_NAMES }).then(
      (page) => {
        const value = { status: 'ready' as const, reactors: page.reactors, count: page.count }
        // A list read while this member's own change is on its way has
        // another count: shown, but not kept for the count drawn.
        if (page.count === count) held.set(slot, { count, value })
        if (active) setRead({ id, value })
      },
      () => {
        if (active) setRead({ id, value: { status: 'failed' } })
      },
    )
    return () => {
      active = false
    }
  }, [enabled, id, slot, count, server, message, emoji])
  return fresh ?? (read?.id === id ? read.value : { status: 'loading' })
}
