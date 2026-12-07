// The right-click menu on a custom emoji in the picker (#78, #99): “Copy
// :name:” on every custom emoji, then “Remove :name:” in Alert on an emoji
// the member added while they have Create emoji. Opened from the keyboard or
// the pointer, focus starts on the first item.
import { Copy, Trash2 } from 'lucide-react'
import { useLayoutEffect, useRef } from 'react'
import type { EmojiView } from '../api'
import { useDismiss } from './useDismiss'

export function EmojiMenu({
  emoji,
  position,
  canRemove,
  onCopy,
  onRemove,
  onClose,
}: {
  emoji: EmojiView
  /** The cell's top-left corner in the picker. */
  position: { left: number; top: number }
  canRemove: boolean
  onCopy: () => void
  onRemove: () => void
  onClose: () => void
}) {
  const menu = useRef<HTMLDivElement>(null)
  // Focus starts on the first item, and goes back to it if Remove goes away
  // under it (Create emoji taken away while the menu is open).
  useLayoutEffect(() => {
    if (!menu.current?.contains(document.activeElement))
      menu.current?.querySelector('button')?.focus()
  }, [canRemove])
  useDismiss(menu, onClose)
  const height = canRemove ? 92 : 52
  // Below the cell and 20 px in, as drawn; above it near the footer.
  const below = position.top + 36
  const top = below + height <= 364 ? below : Math.max(8, position.top + 4 - height)
  const left = Math.min(Math.max(8, position.left + 20), 352 - 8 - 220)
  return (
    <div
      ref={menu}
      className="emoji-menu"
      role="menu"
      aria-label={`:${emoji.name}:`}
      style={{ top, left }}
      onKeyDown={(event) => {
        const items = Array.from(menu.current?.querySelectorAll('button') ?? [])
        const at = items.indexOf(document.activeElement as HTMLButtonElement)
        if (event.key === 'Escape' || event.key === 'Tab') {
          event.preventDefault()
          onClose()
          return
        }
        const next =
          event.key === 'ArrowDown'
            ? (at + 1) % items.length
            : event.key === 'ArrowUp'
              ? (at + items.length - 1) % items.length
              : event.key === 'Home'
                ? 0
                : event.key === 'End'
                  ? items.length - 1
                  : null
        if (next === null) return
        event.preventDefault()
        items[next]?.focus()
      }}
    >
      <button type="button" role="menuitem" tabIndex={-1} onClick={onCopy}>
        <Copy size={16} aria-hidden="true" />
        Copy :{emoji.name}:
      </button>
      {canRemove && (
        <button type="button" role="menuitem" tabIndex={-1} className="danger" onClick={onRemove}>
          <Trash2 size={16} aria-hidden="true" />
          Remove :{emoji.name}:
        </button>
      )}
    </div>
  )
}
