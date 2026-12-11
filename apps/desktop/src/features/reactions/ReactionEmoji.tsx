// A reaction's emoji: a standard emoji as text, a custom emoji as its image
// (its first frame under reduced motion, as `useEmojiSet` gives it), and a
// removed custom emoji, or one whose image fails, as `:name:` text.
import { useState } from 'react'
import type { CustomEmoji } from '../emoji/useEmojiSet'
import { customName } from './model'

export function ReactionEmoji({
  text,
  emoji,
  size = 18,
}: {
  /** The emoji as a message holds it: Unicode, or `:name:`. */
  text: string
  /** The server's custom emoji of that name, if it has one. */
  emoji: CustomEmoji | undefined
  size?: number
}) {
  const [failed, setFailed] = useState<string | null>(null)
  if (customName(text) === null)
    return (
      <span className="reaction-emoji" aria-hidden="true">
        {text}
      </span>
    )
  if (!emoji || failed === emoji.image)
    return (
      <span className="reaction-name" aria-hidden="true">
        {text}
      </span>
    )
  return (
    <img
      className="reaction-image"
      src={emoji.image}
      alt=""
      aria-hidden="true"
      width={size}
      height={size}
      draggable={false}
      onError={() => setFailed(emoji.image)}
    />
  )
}
