// Who reacted with one emoji, for the popover: the first 10 names. Read each
// time the popover shows, and again while it shows when the counter's count
// or the message's reaction revision moves: who reacted can change while
// every count stays the same (one member takes theirs back as another adds
// the same emoji). Nothing is kept between showings.
import { useEffect, useState } from 'react'
import { listReactions } from './api'
import type { ReactorView } from '../../lib/generated/ReactorView'

/** Names the popover shows before “and N others”. */
export const POPOVER_NAMES = 10

export type Reactors =
  { status: 'loading' } | { status: 'failed' } | { status: 'ready'; reactors: ReactorView[] }

export function useReactors(
  server: string,
  message: string,
  emoji: string,
  count: number,
  revision: number,
): Reactors {
  const id = [server, message, emoji, count, revision].join('\n')
  const [read, setRead] = useState<{ id: string; value: Reactors } | null>(null)
  useEffect(() => {
    let active = true
    listReactions(server, message, emoji, { limit: POPOVER_NAMES }).then(
      (page) => active && setRead({ id, value: { status: 'ready', reactors: page.reactors } }),
      () => active && setRead({ id, value: { status: 'failed' } }),
    )
    return () => {
      active = false
    }
  }, [id, server, message, emoji])
  // Names read for an earlier count stay until the new ones arrive.
  if (read?.id === id || read?.value.status === 'ready') return read.value
  return { status: 'loading' }
}
