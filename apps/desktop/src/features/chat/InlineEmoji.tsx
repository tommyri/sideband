import { useEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import type { CustomEmoji } from '../emoji/useEmojiSet'

// Images that loaded once in this window. A row the list mounts again shows
// its image at once instead of `:name:` first.
const loaded = new Set<string>()
const TOOLTIP_DELAY_MS = 500

/**
 * A custom emoji on the text line (#78): 22 px, `:name:` as its text
 * alternative. Until its image loads, and if it fails, it shows `:name:` as
 * text. Hovering shows the name and who added it; it is not a tab stop.
 * `text` is the name as typed, which copying gives back.
 */
export function InlineEmoji({
  emoji,
  text,
  addedBy,
}: {
  emoji: CustomEmoji
  text: string
  addedBy: string | null
}) {
  const name = `:${emoji.name}:`
  const [state, setState] = useState<'loading' | 'loaded' | 'failed'>(() =>
    loaded.has(emoji.image) ? 'loaded' : 'loading',
  )
  const [shownFor, setShownFor] = useState(emoji.image)
  if (shownFor !== emoji.image) {
    // The still image replaced the animated one, or the reverse.
    setShownFor(emoji.image)
    setState(loaded.has(emoji.image) ? 'loaded' : 'loading')
  }
  const image = useRef<HTMLImageElement>(null)
  useEffect(() => {
    const element = image.current
    if (element?.complete && element.naturalWidth > 0) {
      loaded.add(emoji.image)
      setState('loaded')
    }
  }, [emoji.image])
  const box = useRef<HTMLSpanElement>(null)
  const [tip, setTip] = useState<{ left: number; top: number } | null>(null)
  const timer = useRef<number | undefined>(undefined)
  useEffect(() => () => window.clearTimeout(timer.current), [])
  useEffect(() => {
    if (!tip) return
    const hide = () => setTip(null)
    window.addEventListener('scroll', hide, true)
    window.addEventListener('blur', hide)
    return () => {
      window.removeEventListener('scroll', hide, true)
      window.removeEventListener('blur', hide)
    }
  }, [tip])
  return (
    <span
      ref={box}
      className="chat-emoji"
      data-emoji={text}
      data-state={state}
      onMouseEnter={() => {
        window.clearTimeout(timer.current)
        timer.current = window.setTimeout(() => {
          const rect = box.current?.getBoundingClientRect()
          if (rect) setTip({ left: rect.left, top: rect.bottom + 8 })
        }, TOOLTIP_DELAY_MS)
      }}
      onMouseLeave={() => {
        window.clearTimeout(timer.current)
        setTip(null)
      }}
    >
      {state !== 'failed' && (
        <img
          ref={image}
          src={emoji.image}
          alt={state === 'loaded' ? name : ''}
          width={22}
          height={22}
          loading="lazy"
          draggable={false}
          onLoad={() => {
            loaded.add(emoji.image)
            setState('loaded')
          }}
          onError={() => setState('failed')}
        />
      )}
      {state !== 'loaded' && <span className="chat-emoji-text">{text}</span>}
      {tip &&
        createPortal(
          <span
            className="chat-emoji-tooltip"
            aria-hidden="true"
            style={{ left: Math.max(8, tip.left - 20), top: tip.top }}
          >
            <strong>{name}</strong>
            {addedBy && <span>{addedBy}</span>}
          </span>,
          document.body,
        )}
    </span>
  )
}
