import { useState } from 'react'
import type { EmojiView } from '../../emoji/api'
import { useReducedMotion } from '../../emoji/useEmojiSet'

/**
 * A custom emoji at list size, centred in its square box without stretching;
 * its first frame under reduced motion. Decorative: the row names the emoji
 * in text. If the image fails the box stays empty.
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
