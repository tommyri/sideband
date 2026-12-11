// Add reaction (#79): the shared emoji picker opened under the message, as
// drawn in “Add reaction · picker from the message”, with focus in Search.
// Choosing reacts, closes the picker and returns focus to where it opened;
// Escape does the same without reacting. A press outside closes it.
import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties } from 'react'
import { createPortal } from 'react-dom'
import { EmojiPicker } from '../emoji/picker/EmojiPicker'
import type { EmojiChoice } from '../emoji/picker/model'

const WIDTH = 352
/** The picker as drawn for the wide window, and for the compact one (frame 35214). */
const HEIGHT = 420
const COMPACT_HEIGHT = 380
/** Search, the tabs, a row of emoji and the footer still fit. */
const MIN_HEIGHT = 200
/** The picker's rows other than the emoji grid: 48 + 49 + 56. */
const CHROME = 153
const GAP = 6
const EDGE = 8

export function AddReactionPicker({
  server,
  opener,
  align,
  hint,
  onChoose,
  onClose,
}: {
  server: string
  /** The control that opened it: the picker sits under it. */
  opener: HTMLElement
  /** `end` lines up with the message toolbar's right edge; `start` with the opener's left. */
  align: 'start' | 'end'
  /** The footer line, such as “Choose an emoji to react to Owen’s message.” */
  hint: string
  onChoose: (choice: EmojiChoice) => void
  /** Closed without a choice; `focus` returns focus to the opener. */
  onClose: (focus: boolean) => void
}) {
  const panel = useRef<HTMLDivElement>(null)
  // Placed on the first render: the picker moves focus to Search as it
  // mounts, which a hidden panel would refuse.
  const [place, setPlace] = useState(() => placeUnder(opener, align))
  useLayoutEffect(() => {
    const measure = () => setPlace(placeUnder(opener, align))
    measure()
    window.addEventListener('resize', measure)
    return () => window.removeEventListener('resize', measure)
  }, [opener, align])
  const close = useRef(onClose)
  useEffect(() => {
    close.current = onClose
  })
  useEffect(() => {
    const outside = (event: Event) => {
      if (
        event.target instanceof Node &&
        !panel.current?.contains(event.target) &&
        !opener.contains(event.target)
      )
        close.current(false)
    }
    document.addEventListener('pointerdown', outside, true)
    return () => document.removeEventListener('pointerdown', outside, true)
  }, [opener])
  return createPortal(
    <div ref={panel} className="reaction-picker-anchor" style={place}>
      <EmojiPicker
        server={server}
        label="Add reaction"
        hint={hint}
        onChoose={onChoose}
        onClose={() => onClose(true)}
      />
    </div>,
    opener.closest('.app-shell') ?? document.body,
  )
}

/**
 * Under the opener, `GAP` px below it, or above when it does not fit. From
 * the message toolbar, the picker lines up with the toolbar's right edge. In
 * a compact window it is 380 px tall, as drawn; when neither side has room
 * for that, it shrinks to the larger side, so it never covers the control
 * that opened it.
 */
function placeUnder(opener: HTMLElement, align: 'start' | 'end') {
  const rect = (
    align === 'end' ? (opener.closest('.chat-actions') ?? opener) : opener
  ).getBoundingClientRect()
  const compact = window.innerWidth < 900 || window.innerHeight < 700
  const wanted = compact ? COMPACT_HEIGHT : HEIGHT
  const below = window.innerHeight - EDGE - (rect.bottom + GAP)
  const above = rect.top - GAP - EDGE
  const left = align === 'end' ? rect.right - WIDTH : rect.left
  let top: number
  let height: number
  if (below >= wanted || (above < wanted && below >= above)) {
    height = Math.max(MIN_HEIGHT, Math.min(wanted, below))
    top = rect.bottom + GAP
  } else {
    height = Math.max(MIN_HEIGHT, Math.min(wanted, above))
    top = rect.top - GAP - height
  }
  return {
    left: Math.max(EDGE, Math.min(left, window.innerWidth - WIDTH - EDGE)),
    // Only a window too short for the smallest picker on either side moves
    // it over the opener.
    top: Math.max(EDGE, Math.min(top, window.innerHeight - height - EDGE)),
    '--emoji-picker-height': `${height}px`,
    '--emoji-picker-grid': `${height - CHROME}px`,
  } as CSSProperties
}
