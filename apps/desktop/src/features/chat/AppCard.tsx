import {
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from 'react'
import { createPortal } from 'react-dom'
import { ArrowUpRight } from 'lucide-react'
import type { BridgeCardPart } from '../../lib/generated/BridgeCardPart'
import type { BridgeGroup } from '../../lib/generated/BridgeGroup'
import { useDisplay } from '../display/preferences'
import { errorText, openChatLink } from './api'
import { previewImage } from './attachments'
import { foldText } from './card-fold'
import { safeLink } from './rich-model'
import { useVisibleBlob } from './useMedia'
import './app-card.css'

type Part<K extends BridgeCardPart['kind']> = Extract<BridgeCardPart, { kind: K }>
type Source = {
  server: string
  message: string
  /** Loads a picture of a post that has no message yet. */
  picture?: (signal: AbortSignal, index: number) => ReturnType<typeof previewImage>
}

// What this reader opened. The list unmounts rows that scroll away, so the
// choice is kept outside them until the app restarts.
const opened = new Set<string>()
function useOpened(key: string) {
  const [open, setOpen] = useState(() => opened.has(key))
  const change = (next: boolean) => {
    if (next) opened.add(key)
    else opened.delete(key)
    setOpen(next)
  }
  return [open, change] as const
}

/**
 * A card in a post from a bot or webhook (#89). The author chose the words,
 * pictures and links; how they look is decided here.
 */
export function AppCard({
  server,
  message,
  author,
  parts,
  picture,
  group,
  children,
}: Source & {
  author: string
  parts: BridgeCardPart[]
  /** The posts the card stands for. */
  group?: BridgeGroup | null
  /** What Sideband adds at the bottom of the card. */
  children?: ReactNode
}) {
  const root = useRef<HTMLDivElement>(null)
  const [open, setOpen] = useOpened(JSON.stringify([server, message]))
  const [error, setError] = useState('')
  const folded = useFold(root, open, parts)
  const follow = (link: string) => {
    setError('')
    void openChatLink(link).catch((e) => setError(errorText(e)))
  }
  return (
    <div className="app-card-place">
      <div
        className="app-card card-parts"
        role="group"
        aria-label={`Card from ${author}`}
        ref={root}
      >
        {parts.flatMap((part, index) => {
          const drawn = (
            <CardPart key={index} {...{ server, message, picture, part, follow }} place={index} />
          )
          if (index !== folded) return [drawn]
          return [
            drawn,
            <button
              key="more"
              type="button"
              className="card-more"
              aria-expanded={open}
              onClick={() => setOpen(!open)}
            >
              {open ? 'Show less' : 'Show more'}
            </button>,
          ]
        })}
        {error && <p role="alert">{error}</p>}
        {group && <GroupLines group={group} name={JSON.stringify([server, message, 'group'])} />}
        {children}
      </div>
    </div>
  )
}

const FEW_LINES = 3

/** The count and one line for each post. The sender gives the words. */
function GroupLines({ group, name }: { group: BridgeGroup; name: string }) {
  const { count, label, lines } = group
  const [open, setOpen] = useOpened(name)
  const heading = useId()
  const long = lines.length > FEW_LINES
  const hidden = count - lines.length
  return (
    <div className="card-group">
      {count > 1 && (
        <strong id={heading} dir="auto">
          {count} {label}
        </strong>
      )}
      <ul aria-labelledby={count > 1 ? heading : undefined}>
        {(open ? lines : lines.slice(0, FEW_LINES)).map((line, index) => (
          <li key={index} dir="auto">
            {line}
          </li>
        ))}
        {hidden > 0 && (open || !long) && <li data-more>and {hidden} more</li>}
      </ul>
      {long && (
        <button
          type="button"
          className="card-more"
          aria-expanded={open}
          onClick={() => setOpen(!open)}
        >
          {open ? 'Show less' : `Show all ${count}`}
        </button>
      )}
    </div>
  )
}

/** The top-level part whose text is cut last, or -1 when all of it shows. */
function useFold(root: RefObject<HTMLDivElement | null>, open: boolean, parts: BridgeCardPart[]) {
  const [folded, setFolded] = useState(-1)
  useLayoutEffect(() => {
    const card = root.current
    if (!card) return
    let width = -1
    const fold = () => {
      if (card.clientWidth === width) return
      width = card.clientWidth
      setFolded(foldText(card, open))
    }
    fold()
    const observer = new ResizeObserver(fold)
    observer.observe(card)
    return () => observer.disconnect()
  }, [root, open, parts])
  return folded
}

type PartProps = Source & { follow: (link: string) => void; place?: number }

function CardPart({ part, place, ...rest }: PartProps & { part: BridgeCardPart }) {
  switch (part.kind) {
    case 'text':
      return (
        <div className="card-text" data-style={part.style} data-place={place} dir="auto">
          {part.text}
        </div>
      )
    case 'picture':
      return (
        <CardPicture key={`${part.index}:${part.source}`} part={part} place={place} {...rest} />
      )
    case 'button':
      return <CardButton part={part} place={place} {...rest} />
    case 'row':
    case 'column':
      return (
        <div
          className={part.kind === 'row' ? 'card-row' : 'card-column card-parts'}
          data-place={place}
          data-buttons={part.parts.every((inner) => inner.kind === 'button') || undefined}
        >
          {part.parts.map((inner, index) => (
            <CardPart key={index} part={inner} {...rest} />
          ))}
        </div>
      )
  }
}

function CardPicture({
  part,
  place,
  server,
  message,
  picture,
}: PartProps & { part: Part<'picture'> }) {
  const enabled = useDisplay((s) => s.linkPreviews)
  const [asked, setAsked] = useOpened(JSON.stringify([server, message, part.index, part.source]))
  const [focus, setFocus] = useState(false)
  if (enabled || asked)
    return <LoadedPicture {...{ part, place, server, message, picture, focus }} />
  return (
    <div className="card-picture" data-shape={part.shape} data-state="off" data-place={place}>
      <span dir="auto" title={part.shape === 'wide' ? undefined : part.alt}>
        {part.alt}
      </span>
      <button
        type="button"
        onClick={() => {
          setFocus(true)
          setAsked(true)
        }}
      >
        Show picture
      </button>
    </div>
  )
}

function LoadedPicture({
  part,
  place,
  server,
  message,
  picture,
  focus,
}: Source & { part: Part<'picture'>; place?: number; focus: boolean }) {
  const { index, alt, shape } = part
  const wide = shape === 'wide'
  const load = useCallback(
    (signal: AbortSignal) =>
      picture?.(signal, index) ?? previewImage(signal, server, { message, picture: index }),
    [server, message, index, picture],
  )
  const { container, media, fail, retry } = useVisibleBlob(load)
  // The button that asked for the picture is gone, so its place takes over.
  useEffect(() => {
    if (focus) container.current?.focus({ preventScroll: true })
  }, [focus, container])
  const again = (
    <button
      type="button"
      className={wide ? 'button secondary' : undefined}
      onClick={() => {
        container.current?.focus({ preventScroll: true })
        retry()
      }}
    >
      Try again
    </button>
  )
  return (
    <div
      className="card-picture"
      data-shape={shape}
      data-state={media?.url ? 'shown' : media?.failed ? 'failed' : 'loading'}
      data-place={place}
      ref={container}
      tabIndex={-1}
    >
      {media?.url ? (
        <img src={media.url} alt={alt} draggable={false} onError={fail} />
      ) : (
        <>
          <span className="sr-only">{alt}. </span>
          {media?.failed ? (
            <>
              <div role="status">
                {wide ? (
                  <>
                    <strong>Picture unavailable</strong>
                    <span>Everything else in the card still works.</span>
                  </>
                ) : (
                  'No picture'
                )}
              </div>
              {again}
            </>
          ) : (
            <span role="status">{wide ? 'Loading picture…' : 'Loading…'}</span>
          )}
        </>
      )}
    </div>
  )
}

const TOOLTIP_DELAY_MS = 500
const EDGE = 8

export function CardButton({
  part,
  place,
  follow,
}: Pick<PartProps, 'follow' | 'place'> & { part: { label: string; link: string } }) {
  const link = safeLink(part.link)
  const button = useRef<HTMLButtonElement>(null)
  const [tip, setTip] = useState(false)
  const timer = useRef<number | undefined>(undefined)
  const address = useId()
  useEffect(() => () => window.clearTimeout(timer.current), [])
  const hide = () => {
    window.clearTimeout(timer.current)
    setTip(false)
  }
  if (!link) return null
  return (
    <>
      <button
        ref={button}
        type="button"
        role="link"
        className="card-button"
        data-place={place}
        aria-describedby={address}
        onClick={() => follow(link)}
        onMouseEnter={() => {
          window.clearTimeout(timer.current)
          timer.current = window.setTimeout(() => setTip(true), TOOLTIP_DELAY_MS)
        }}
        onMouseLeave={hide}
        onFocus={(e) => {
          if (e.currentTarget.matches(':focus-visible')) setTip(true)
        }}
        onBlur={hide}
      >
        <span className="card-button-label">{part.label}</span>{' '}
        <span className="card-button-site">{new URL(link).host}</span>
        <ArrowUpRight size={14} aria-hidden />
        <span id={address} hidden>
          {link}
        </span>
      </button>
      {tip && <Address button={button} link={link} />}
    </>
  )
}

/** The full address, below the button and always inside the window. */
function Address({ button, link }: { button: RefObject<HTMLElement | null>; link: string }) {
  const box = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const move = () => {
      const from = button.current
      const element = box.current
      if (!from || !element) return
      const at = from.getBoundingClientRect()
      const list = from.closest('.chat-scroll')?.getBoundingClientRect()
      const { width, height } = element.getBoundingClientRect()
      const { clientWidth, clientHeight } = document.documentElement
      const below = at.bottom + 20
      element.style.left = `${Math.max(EDGE, Math.min(at.left, clientWidth - EDGE - width))}px`
      element.style.top = `${below + height + EDGE > clientHeight ? at.top - height - 4 : below}px`
      element.style.visibility =
        list && (at.bottom <= list.top || at.top >= list.bottom) ? 'hidden' : 'visible'
    }
    // Follow the button while the address shows. Scrolling, a new message or
    // the bar above the messages can all move it, and not all of them say so.
    let frame = 0
    const follow = () => {
      move()
      frame = requestAnimationFrame(follow)
    }
    follow()
    return () => cancelAnimationFrame(frame)
  }, [button])
  return createPortal(
    <div ref={box} className="card-address" aria-hidden="true">
      {link}
    </div>,
    // A dialog covers everything outside it.
    button.current?.closest('dialog') ?? document.body,
  )
}
