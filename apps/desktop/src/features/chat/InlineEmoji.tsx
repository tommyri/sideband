import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import type { CustomEmoji } from '../emoji/useEmojiSet'

// Images that loaded once in this window. A row the list mounts again shows
// its image at once.
const loaded = new Set<string>()
const TOOLTIP_DELAY_MS = 500
// A failed image is tried again after 2, 4, 8… seconds, at most a minute
// apart, and at once when the set changes or the row is shown again.
const RETRY_FIRST_MS = 2000
const RETRY_MAX_MS = 60_000
const EDGE = 8

/**
 * A custom emoji on the text line (#78): 22 px, `:name:` as its text
 * alternative. While its image loads its place is kept empty; if it fails
 * it shows `:name:` as text until a retry succeeds. Hovering shows the name
 * and who added it; it is not a tab stop. `text` is the name as typed,
 * which copying gives back.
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
  const [attempt, setAttempt] = useState(0)
  const [shownFor, setShownFor] = useState(emoji)
  if (shownFor !== emoji) {
    // The set changed: the still image replaced the animated one or the
    // reverse, or a failed image gets another try.
    setShownFor(emoji)
    if (shownFor.image !== emoji.image || state === 'failed') {
      setState(loaded.has(emoji.image) ? 'loaded' : 'loading')
      setAttempt(0)
    }
  }
  const image = useRef<HTMLImageElement>(null)
  useEffect(() => {
    const element = image.current
    if (element?.complete && element.naturalWidth > 0) {
      loaded.add(emoji.image)
      setState('loaded')
    }
  }, [emoji.image, attempt])
  const [failures, setFailures] = useState(0)
  useEffect(() => {
    if (state !== 'failed') return
    const retry = window.setTimeout(
      () => {
        setAttempt((n) => n + 1)
        setState('loading')
      },
      Math.min(RETRY_MAX_MS, RETRY_FIRST_MS * 2 ** Math.max(0, failures - 1)),
    )
    return () => window.clearTimeout(retry)
  }, [state, failures])
  const box = useRef<HTMLSpanElement>(null)
  const card = useRef<HTMLSpanElement>(null)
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
  useLayoutEffect(() => {
    // 20 px left of the emoji, kept 8 px inside the window on both sides.
    const element = card.current
    if (!tip || !element) return
    const right =
      document.documentElement.clientWidth - EDGE - element.getBoundingClientRect().width
    element.style.left = `${Math.max(EDGE, Math.min(tip.left - 20, right))}px`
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
      {state === 'failed' ? (
        <span className="chat-emoji-text">{text}</span>
      ) : (
        <img
          key={attempt}
          ref={image}
          src={emoji.image}
          alt={name}
          width={22}
          height={22}
          loading="lazy"
          draggable={false}
          onLoad={() => {
            loaded.add(emoji.image)
            setState('loaded')
            setFailures(0)
          }}
          onError={() => {
            setState('failed')
            setFailures((n) => n + 1)
          }}
        />
      )}
      {tip &&
        createPortal(
          <span
            ref={card}
            className="chat-emoji-tooltip"
            aria-hidden="true"
            style={{ left: Math.max(EDGE, tip.left - 20), top: tip.top }}
          >
            <strong>{name}</strong>
            {addedBy && <span>{addedBy}</span>}
          </span>,
          document.body,
        )}
    </span>
  )
}
