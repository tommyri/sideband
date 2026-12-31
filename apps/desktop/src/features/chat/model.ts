import type { BridgeMessage } from '../../lib/generated/BridgeMessage'
export function day(timestamp: number) {
  return new Date(timestamp).toDateString()
}
export function dayLabel(timestamp: number, format: Intl.DateTimeFormat) {
  const now = new Date()
  const date = day(timestamp)
  if (date === now.toDateString()) return 'Today'
  now.setDate(now.getDate() - 1)
  return date === now.toDateString() ? 'Yesterday' : format.format(timestamp)
}
export function grouped(previous: BridgeMessage | undefined, message: BridgeMessage) {
  return Boolean(
    previous &&
    !previous.deleted &&
    !message.deleted &&
    message.authorId &&
    previous.authorId === message.authorId &&
    !message.replyTo &&
    // Its header says that it is pinned.
    !message.pinned &&
    day(previous.createdAt) === day(message.createdAt) &&
    message.createdAt - previous.createdAt >= 0 &&
    message.createdAt - previous.createdAt < 7 * 60_000,
  )
}
export function canEdit(message: BridgeMessage, own: string | null, now = Date.now()) {
  return (
    !message.deleted &&
    own !== null &&
    message.authorId === own &&
    now - message.createdAt < 7 * 86400_000
  )
}
/** The first message after `seen` that someone else wrote, or -1. */
export function firstNew(
  messages: readonly BridgeMessage[],
  seen: string | null,
  own: string | null,
) {
  return messages.findIndex(
    (m) => !m.deleted && (seen === null || m.id > seen) && (own === null || m.authorId !== own),
  )
}
export function atBottom(element: HTMLElement) {
  return element.scrollHeight - element.scrollTop - element.clientHeight <= 8
}
/**
 * Where a reader last at `top`, in a list `height` high, is without having
 * scrolled. When the list gets taller or its rows shorter, there is less left to
 * scroll. The browser then moves the list up itself and reports that only later.
 */
export function keptTop(element: HTMLElement, { top, height }: { top: number; height: number }) {
  const grown = Math.max(0, element.clientHeight - height)
  return Math.min(top - grown, element.scrollHeight - element.clientHeight)
}
/** Whether the reader scrolled up from there, allowing for rounded positions. */
export function scrolledUp(element: HTMLElement, from: { top: number; height: number }) {
  return element.scrollTop < keptTop(element, from) - 1
}

/**
 * Where the newest run scrolls when it lost its oldest messages under the
 * reader. A resync over its page budget drops older cached messages (T-089,
 * T-107). The virtualizer keeps a row that is still loaded in place, but when
 * the row being read went too it leaves the offset as it was, over rows the
 * reader never saw. Then stay at the end if the reader was there, or else
 * show the oldest message still loaded, with "Load older" above it.
 */
export function afterTrim(
  previous: readonly BridgeMessage[],
  next: readonly BridgeMessage[],
  reading: string | null,
  atEnd: boolean,
): 'end' | 'start' | null {
  const first = previous[0]
  if (!first || !next.length || reading === null) return null
  const kept = new Set(next.map((m) => m.id))
  if (kept.has(reading) || kept.has(first.id)) return null
  return atEnd ? 'end' : 'start'
}

/** Which of the four icon colours a name gets. */
export function iconTone(name: string) {
  return (name.codePointAt(0) ?? 0) % 4
}
