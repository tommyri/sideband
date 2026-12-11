// Add reaction (#79): the shared emoji picker opened under the message, as
// drawn in “Add reaction · picker from the message”, with focus in Search.
// Choosing reacts, closes the picker and returns focus to where it opened;
// Escape does the same without reacting. A press outside closes it.
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { EmojiPicker } from '../emoji/picker/EmojiPicker'
import type { EmojiChoice } from '../emoji/picker/model'

const WIDTH = 352
const HEIGHT = 420
const GAP = 6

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
 * the message toolbar, the picker lines up with the toolbar's right edge.
 */
function placeUnder(opener: HTMLElement, align: 'start' | 'end') {
  const rect = (
    align === 'end' ? (opener.closest('.chat-actions') ?? opener) : opener
  ).getBoundingClientRect()
  const left = align === 'end' ? rect.right - WIDTH : rect.left
  const below = rect.bottom + GAP
  const above = rect.top - GAP - HEIGHT
  // Below when it fits, else above when that fits, else as low as it can go.
  const top = below + HEIGHT <= window.innerHeight - 8 || above < 8 ? below : above
  return {
    left: Math.max(8, Math.min(left, window.innerWidth - WIDTH - 8)),
    top: Math.max(8, Math.min(top, window.innerHeight - HEIGHT - 8)),
  }
}
