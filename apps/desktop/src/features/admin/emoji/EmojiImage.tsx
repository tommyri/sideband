import { useState, useSyncExternalStore } from 'react'
import type { EmojiView } from '../../emoji/api'

const query = '(prefers-reduced-motion: reduce)'
const media = () => (typeof window.matchMedia === 'function' ? window.matchMedia(query) : null)

function subscribe(changed: () => void) {
  const list = media()
  list?.addEventListener('change', changed)
  return () => list?.removeEventListener('change', changed)
}

/** Whether the OS asks for reduced motion; animated emoji then show their first frame. */
const useReducedMotion = () => useSyncExternalStore(subscribe, () => media()?.matches ?? false)

/**
 * A custom emoji at list size, centred in its square box without stretching.
 * Decorative: the row names the emoji in text.
 */
export function EmojiImage({ emoji }: { emoji: EmojiView }) {
  const reduced = useReducedMotion()
  const src = reduced ? emoji.stillSrc : emoji.src
  const [failed, setFailed] = useState<string | null>(null)
  return (
    <span className="emoji-admin-image" aria-hidden="true">
      {failed !== src && (
        <img src={src} alt="" loading="lazy" draggable={false} onError={() => setFailed(src)} />
      )}
    </span>
  )
}
