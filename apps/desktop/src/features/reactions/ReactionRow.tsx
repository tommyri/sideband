// The reaction counters under a message (#79), as drawn in Chat and voice →
// Reactions · #79 and the Interaction plan: one tab stop after the message,
// Left and Right between counters and Add reaction, Home and End to the
// ends. A counter is a toggle button; without Add reactions, others'
// counters stay focusable for who reacted but are not buttons. Hover (after
// the tooltip delay) or keyboard focus shows who reacted.
import { SmilePlus } from 'lucide-react'
import {
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type FocusEvent,
  type KeyboardEvent,
} from 'react'
import { createPortal } from 'react-dom'
import type { EmojiSet } from '../emoji/useEmojiSet'
import { ReactionEmoji } from './ReactionEmoji'
import { counterLabel, customName, whoReacted, type Counter } from './model'
import { useReactors } from './useReactors'

/** The usual tooltip delay, as for custom emoji in messages (T-124). */
export const HOVER_MS = 500
/** Grace for the pointer to move from a counter onto its popover. */
const LEAVE_MS = 150

type Shown = { key: string; how: 'hover' | 'focus' }

export function ReactionRow({
  server,
  serverName,
  message,
  revision,
  counters,
  canReact,
  adding,
  place,
  emoji,
  onToggle,
  onAdd,
  onShowAll,
}: {
  server: string
  serverName: string
  message: string
  /** The message's reaction revision: moves on every reaction change. */
  revision: number
  counters: readonly Counter[]
  /** Add reactions here: Add reaction, and others' counters are toggles. */
  canReact: boolean
  /** Add reaction's picker is open for this message. */
  adding: boolean
  /** The conversation in copy: “#announcements”. */
  place: string
  emoji: EmojiSet
  onToggle: (counter: Counter) => void
  onAdd: (opener: HTMLElement) => void
  onShowAll: (counter: Counter) => void
}) {
  const row = useRef<HTMLDivElement>(null)
  const [active, setActive] = useState(0)
  const [shown, setShown] = useState<Shown | null>(null)
  // Escape hid who reacted for this counter until focus leaves it.
  const dismissed = useRef<string | null>(null)
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined)
  useEffect(() => () => clearTimeout(timer.current), [])
  const items = counters.length + (canReact ? 1 : 0)
  const current = Math.min(active, items - 1)
  const popoverId = useId()

  // The element in the row that had focus. When it goes away with focus in
  // it (one's last reaction removed, or a counter that stops being a
  // button), focus moves to the counter in its place, else to the message.
  const lastFocused = useRef<HTMLElement | null>(null)
  useLayoutEffect(() => {
    const lost = lastFocused.current
    if (!lost || lost.isConnected || document.activeElement !== document.body) return
    lastFocused.current = null
    const elements = row.current?.querySelectorAll<HTMLElement>('[data-reaction-item]')
    const next = elements?.[Math.min(current, (elements?.length ?? 1) - 1)]
    next?.focus()
  })
  useLayoutEffect(() => {
    const message = row.current?.closest<HTMLElement>('[data-message-id]')
    return () => {
      const lost = lastFocused.current
      // After the row has left the page.
      requestAnimationFrame(() => {
        if (lost && !lost.isConnected && document.activeElement === document.body)
          if (message?.isConnected) message.focus()
      })
    }
  }, [])

  const removed = (counter: Counter) => {
    const name = customName(counter.emoji)
    return name !== null && emoji.supported && !emoji.byName.has(name.toLowerCase())
  }
  const customOf = (counter: Counter) => {
    const name = customName(counter.emoji)
    return name === null ? undefined : emoji.byName.get(name.toLowerCase())
  }
  // One's own counter always toggles; another's only with Add reactions,
  // and never for a removed custom emoji, which the server would refuse.
  const toggles = (counter: Counter) => counter.me || (canReact && !removed(counter))
  const shownCounter = shown ? counters.find((c) => c.key === shown.key) : undefined

  const focusItem = (index: number) => {
    const elements = row.current?.querySelectorAll<HTMLElement>('[data-reaction-item]')
    const target = elements?.[index]
    if (!target) return
    setActive(index)
    target.focus()
  }
  // Escape hides who reacted wherever focus is (WCAG 1.4.13), before
  // anything else hears it. From inside the popover, focus goes back to the
  // counter; elsewhere it stays where it is.
  const shownKey = shown?.key
  useEffect(() => {
    if (shownKey === undefined) return
    const onEscape = (event: globalThis.KeyboardEvent) => {
      if (event.key !== 'Escape') return
      event.preventDefault()
      event.stopPropagation()
      dismissed.current = shownKey
      setShown(null)
      const card = document.getElementById(popoverId)
      if (card?.contains(document.activeElement))
        row.current
          ?.querySelector<HTMLElement>(`[data-reaction-key="${CSS.escape(shownKey)}"]`)
          ?.focus()
    }
    document.addEventListener('keydown', onEscape, true)
    return () => document.removeEventListener('keydown', onEscape, true)
  }, [shownKey, popoverId])

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === 'Tab' && !event.shiftKey && shown && shownCounter) {
      const link = document.getElementById(popoverId)?.querySelector<HTMLElement>('button')
      if (link && (event.target as HTMLElement).dataset.reactionKey === shown.key) {
        event.preventDefault()
        link.focus()
        return
      }
    }
    const next =
      event.key === 'ArrowRight'
        ? current + 1
        : event.key === 'ArrowLeft'
          ? current - 1
          : event.key === 'Home'
            ? 0
            : event.key === 'End'
              ? items - 1
              : null
    if (next === null || next < 0 || next >= items) return
    event.preventDefault()
    focusItem(next)
  }

  const hoverIn = (key: string) => {
    clearTimeout(timer.current)
    if (shown?.key === key) return
    timer.current = setTimeout(() => setShown({ key, how: 'hover' }), HOVER_MS)
  }
  const hoverOut = () => {
    clearTimeout(timer.current)
    timer.current = setTimeout(
      () => setShown((now) => (now?.how === 'hover' ? null : now)),
      LEAVE_MS,
    )
  }

  return (
    <div
      ref={row}
      className="reaction-row"
      role="toolbar"
      aria-label="Reactions"
      onKeyDown={onKeyDown}
      onFocus={(event) => {
        lastFocused.current = event.target
      }}
      onBlur={(event) => {
        // Focus that moved elsewhere is not lost; a removed element blurs to nothing.
        const to = event.relatedTarget as Node | null
        if (to && !row.current?.contains(to)) lastFocused.current = null
      }}
    >
      {counters.map((counter, index) => {
        const label = counterLabel(counter, removed(counter))
        const common = {
          'data-reaction-item': '',
          'data-reaction-key': counter.key,
          tabIndex: index === current ? 0 : -1,
          'aria-describedby': shown?.key === counter.key ? popoverId : undefined,
          className: `reaction-counter${counter.me ? ' mine' : ''}`,
          onFocus: (event: FocusEvent<HTMLElement>) => {
            setActive(index)
            // Keyboard focus shows who reacted at once; a click leaves it to hover.
            if (!keyboardFocus(event.currentTarget)) return
            clearTimeout(timer.current)
            if (dismissed.current !== counter.key) setShown({ key: counter.key, how: 'focus' })
          },
          onBlur: (event: FocusEvent) => {
            dismissed.current = null
            const to = event.relatedTarget as Node | null
            if (to && document.getElementById(popoverId)?.contains(to)) return
            setShown((now) => (now?.key === counter.key && now.how === 'focus' ? null : now))
          },
          onPointerEnter: () => hoverIn(counter.key),
          onPointerLeave: hoverOut,
        }
        const content = (
          <>
            <ReactionEmoji text={counter.emoji} emoji={customOf(counter)} />
            <span className="reaction-count" aria-hidden="true">
              {counter.count}
            </span>
          </>
        )
        return toggles(counter) ? (
          <button
            key={counter.key}
            type="button"
            aria-pressed={counter.me}
            aria-label={label}
            onClick={() => onToggle(counter)}
            {...common}
          >
            {content}
          </button>
        ) : (
          <span key={counter.key} role="img" aria-label={label} {...common}>
            {content}
          </span>
        )
      })}
      {canReact && (
        <button
          type="button"
          data-reaction-item=""
          className="reaction-add"
          aria-label="Add reaction"
          title="Add reaction"
          aria-haspopup="dialog"
          aria-expanded={adding}
          tabIndex={current === counters.length ? 0 : -1}
          onFocus={() => setActive(counters.length)}
          onClick={(event) => onAdd(event.currentTarget)}
        >
          <SmilePlus size={16} aria-hidden="true" />
        </button>
      )}
      {shownCounter && (
        <WhoReacted
          key={shownCounter.key}
          id={popoverId}
          server={server}
          serverName={serverName}
          message={message}
          revision={revision}
          counter={shownCounter}
          removed={removed(shownCounter)}
          cannotReact={!canReact && !shownCounter.me ? place : null}
          anchor={() =>
            row.current?.querySelector<HTMLElement>(
              `[data-reaction-key="${CSS.escape(shownCounter.key)}"]`,
            )
          }
          onPointerEnter={() => clearTimeout(timer.current)}
          onPointerLeave={hoverOut}
          onShowAll={() => {
            setShown(null)
            onShowAll(shownCounter)
          }}
          onBack={() => {
            row.current
              ?.querySelector<HTMLElement>(`[data-reaction-key="${CSS.escape(shownCounter.key)}"]`)
              ?.focus()
          }}
          onLeave={() => {
            setShown(null)
            focusAfter(row.current)
          }}
          onFocusOut={(to) => {
            if (!row.current?.contains(to)) setShown(null)
          }}
        />
      )}
    </div>
  )
}

/** Whether `element` has focus the user should see (keyboard, not a click). */
function keyboardFocus(element: HTMLElement) {
  try {
    return element.matches(':focus-visible')
  } catch {
    return true
  }
}

/** Moves focus to the first tab stop after `element`, leaving the row. */
function focusAfter(element: HTMLElement | null) {
  if (!element) return
  const stops = Array.from(
    document.querySelectorAll<HTMLElement>(
      'a[href], button:not([disabled]), input:not([disabled]), textarea:not([disabled]), select:not([disabled]), [tabindex]',
    ),
  ).filter((el) => el.tabIndex >= 0 && !element.contains(el) && el.getClientRects().length)
  const after = stops.find(
    (el) => element.compareDocumentPosition(el) & Node.DOCUMENT_POSITION_FOLLOWING,
  )
  after?.focus()
}

function WhoReacted({
  id,
  server,
  serverName,
  message,
  revision,
  counter,
  removed,
  cannotReact,
  anchor,
  onPointerEnter,
  onPointerLeave,
  onShowAll,
  onBack,
  onLeave,
  onFocusOut,
}: {
  id: string
  server: string
  serverName: string
  message: string
  revision: number
  counter: Counter
  removed: boolean
  /** The conversation, when this member cannot add this reaction there. */
  cannotReact: string | null
  /** Finds the counter the popover belongs to. */
  anchor: () => HTMLElement | null | undefined
  onPointerEnter: () => void
  onPointerLeave: () => void
  onShowAll: () => void
  /** Focus the counter again. */
  onBack: () => void
  onLeave: () => void
  /** Focus left the popover for `to`. */
  onFocusOut: (to: Node | null) => void
}) {
  const card = useRef<HTMLDivElement>(null)
  const [place, setPlace] = useState<{ left: number; top: number } | null>(null)
  const reactors = useReactors(server, message, counter.emoji, counter.count, revision)
  // 10 px below the counter, from its left edge, kept inside the window.
  const find = useRef(anchor)
  useLayoutEffect(() => {
    find.current = anchor
  })
  useLayoutEffect(() => {
    const measure = () => {
      const rect = find.current()?.getBoundingClientRect()
      const width = card.current?.offsetWidth ?? 0
      if (!rect) return
      const left = Math.max(8, Math.min(rect.left, window.innerWidth - width - 8))
      const top = rect.bottom + 10
      setPlace((old) => (old?.left === left && old.top === top ? old : { left, top }))
    }
    measure()
    window.addEventListener('resize', measure)
    document.addEventListener('scroll', measure, true)
    return () => {
      window.removeEventListener('resize', measure)
      document.removeEventListener('scroll', measure, true)
    }
  }, [counter.key, reactors])
  let sentence
  if (reactors.status === 'loading') sentence = <>Loading who reacted with {counter.emoji}…</>
  else if (reactors.status === 'failed')
    sentence = (
      <>
        {counter.count} {counter.count === 1 ? 'reaction' : 'reactions'} with {counter.emoji}. Names
        couldn’t load.
      </>
    )
  else {
    // The count drawn on the counter, which includes this member's own
    // change while it is on its way.
    const { names, others, rest } = whoReacted(
      reactors.reactors,
      counter.count,
      counter.emoji,
      serverName,
    )
    sentence = (
      <>
        {names}
        {others && (
          <button
            type="button"
            className="who-reacted-more"
            onClick={onShowAll}
            onKeyDown={(event) => {
              if (event.key !== 'Tab') return
              event.preventDefault()
              event.stopPropagation()
              if (event.shiftKey) onBack()
              else onLeave()
            }}
          >
            {others}
          </button>
        )}
        {rest}
      </>
    )
  }
  return createPortal(
    <div
      ref={card}
      id={id}
      className="who-reacted"
      style={place ? { left: place.left, top: place.top } : { visibility: 'hidden' }}
      onPointerEnter={onPointerEnter}
      onPointerLeave={onPointerLeave}
      onBlur={(event) => {
        const to = event.relatedTarget as Node | null
        if (!card.current?.contains(to)) onFocusOut(to)
      }}
      onKeyDown={(event) => {
        // Keys here never reach the window's voice shortcuts. Escape is
        // handled for the whole window by the row.
        event.stopPropagation()
      }}
    >
      <p className={reactors.status === 'ready' ? undefined : 'who-reacted-status'}>{sentence}</p>
      {removed && (
        <p className="who-reacted-note">This custom emoji was removed from {serverName}.</p>
      )}
      {cannotReact && <p className="who-reacted-note">You can’t add reactions in {cannotReact}.</p>}
    </div>,
    document.querySelector('.app-shell') ?? document.body,
  )
}
