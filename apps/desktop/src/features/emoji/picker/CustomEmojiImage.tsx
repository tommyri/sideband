// A custom emoji's image in a square box, centred without stretching. While
// it loads the box is a Raised square; if it fails, the image icon in Muted.
// The image is only requested once its row is on screen (the grid renders
// visible rows only) and the webview's lazy loading agrees.
import { ImageIcon } from 'lucide-react'
import type { EmojiView } from '../api'

import type { ImageStatus } from './useImageStatus'

export function CustomEmojiImage({
  emoji,
  size,
  still,
  status,
  onStatus,
}: {
  emoji: EmojiView
  size: number
  /** Show the first frame (reduced motion). */
  still: boolean
  status: ImageStatus | undefined
  onStatus?: (status: ImageStatus) => void
}) {
  return (
    <span
      className="custom-emoji"
      data-status={status ?? 'loading'}
      style={{ width: size, height: size }}
    >
      {status === 'failed' ? (
        <ImageIcon size={Math.round(size * 0.6)} aria-hidden="true" />
      ) : (
        <img
          src={still ? emoji.stillSrc : emoji.src}
          alt=""
          loading="lazy"
          decoding="async"
          draggable={false}
          width={emoji.width}
          height={emoji.height}
          onLoad={() => onStatus?.('loaded')}
          onError={() => onStatus?.('failed')}
        />
      )}
    </span>
  )
}
