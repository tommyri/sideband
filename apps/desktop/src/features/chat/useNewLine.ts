import { type RefObject, useEffect, useLayoutEffect, useRef, useState } from 'react'
import type { BridgeMessage } from '../../lib/generated/BridgeMessage'
import { atBottom, firstNew } from './model'

/** How long the line stays once the reader has seen it and the newest message. */
const SEEN_MS = 3000

const looking = () => document.hasFocus() && document.visibilityState === 'visible'

function lineOnScreen(list: HTMLElement) {
  const line = list.querySelector('.chat-unread')?.getBoundingClientRect()
  const box = list.getBoundingClientRect()
  return !!line && line.top >= box.top && line.bottom <= box.bottom
}

/**
 * The index of the message the “New messages” line is above, or -1.
 *
 * The line marks what arrived while the reader was not looking. A message they
 * watch arrive gets none. It goes away once they have had both the line and
 * the newest message on screen for a moment, or when they post. While they are
 * further up it stays, so nothing they are reading moves.
 *
 * `reading` is the caller's note of where the reader is. The caller must update
 * it in a layout effect of its own, before this hook.
 */
export function useNewLine({
  messages,
  own,
  lastRead,
  latest,
  settled,
  viewing,
  scroll,
  reading,
}: {
  messages: BridgeMessage[]
  own: string | null
  /** The read position, or undefined while it is not known. */
  lastRead: string | null | undefined
  latest: boolean
  /** Connected with no page loading: what arrives now is live. */
  settled: boolean
  viewing: boolean
  scroll: RefObject<HTMLElement | null>
  reading: RefObject<{ end: boolean }>
}) {
  // Everything up to here has been seen. Not the server's read position, which
  // moves as soon as the newest message is on screen.
  const [seen, setSeen] = useState(lastRead)
  if (seen === undefined && lastRead !== undefined) setSeen(lastRead)
  const shown = useRef({ messages, latest })
  const index = seen === undefined ? -1 : firstNew(messages, seen, own)
  useLayoutEffect(() => {
    const before = shown.current
    shown.current = { messages, latest }
    const newest = messages.at(-1)
    if (seen === undefined || !latest || !newest || (seen !== null && newest.id <= seen)) return
    const posted = own !== null && newest.authorId === own
    const watched =
      settled &&
      before.latest &&
      !viewing &&
      reading.current.end &&
      looking() &&
      firstNew(before.messages, seen, own) < 0
    if (posted || watched) setSeen(newest.id)
  }, [messages, own, latest, settled, viewing, reading, seen])
  const line = index >= 0
  useEffect(() => {
    if (!line || viewing) return
    let spotted = false
    let since: number | null = null
    const timer = window.setInterval(() => {
      const list = scroll.current
      if (!list || !looking()) {
        since = null
        return
      }
      spotted ||= lineOnScreen(list)
      if (!spotted || !shown.current.latest || !atBottom(list)) {
        since = null
        return
      }
      since ??= Date.now()
      const newest = shown.current.messages.at(-1)
      if (newest && Date.now() - since >= SEEN_MS) setSeen(newest.id)
    }, 250)
    return () => clearInterval(timer)
  }, [line, viewing, scroll])
  return index
}
