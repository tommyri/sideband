// The Toast (Design system → Emoji and reactions · components): a short
// message in the bottom-right corner of the window, 24 px from its right
// edge and 16 px above the composer, so it never covers Send. It is
// announced as a status, never takes focus, and leaves after 8 seconds,
// longer while hovered or focused. Close, or Escape while it has focus,
// dismisses it. One shows at a time; a new one replaces it.
import { CircleAlert, X } from 'lucide-react'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { dismissToast, TOAST_MS, useToasts } from './toast-store'
import './toast.css'

/** The open conversation's composer, or the voice bar on a page without one. */
const composer = () =>
  document.querySelector('.chat .chat-composer') ?? document.querySelector('.voice-bar')

/**
 * Where toasts appear, once for the window. `above` finds what the toast sits
 * on: 16 px above the composer, or 24 px above the voice bar. Without either
 * it sits 24 px above the window's bottom.
 */
export function ToastRegion({ above = composer }: { above?: () => Element | null | undefined }) {
  const toast = useToasts((s) => s.toast)
  const region = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    if (!toast) return
    let frame = 0
    // A draft, a voice message or another page can move the composer at any
    // time without resizing it. Follow it for as long as the toast shows.
    const follow = () => {
      const element = above()
      const top = element?.getBoundingClientRect().top ?? window.innerHeight
      const gap = !element || element.matches('.voice-bar') ? 24 : 16
      region.current!.style.bottom = `${Math.max(8, window.innerHeight - top + gap)}px`
      frame = requestAnimationFrame(follow)
    }
    follow()
    return () => cancelAnimationFrame(frame)
  }, [toast, above])
  // The live region is in place before a message arrives, so it is read.
  return (
    <div ref={region} className="toast-region" role="status" aria-live="polite">
      {toast && <ToastCard key={toast.id} message={toast.message} />}
    </div>
  )
}

function ToastCard({ message }: { message: string }) {
  const card = useRef<HTMLDivElement>(null)
  const [hovered, setHovered] = useState(false)
  const [focused, setFocused] = useState(false)
  // Where focus was before it entered the toast, to go back to on close.
  const before = useRef<HTMLElement | null>(null)
  useEffect(() => {
    if (hovered || focused) return
    const timer = setTimeout(dismissToast, TOAST_MS)
    return () => clearTimeout(timer)
  }, [hovered, focused])
  const close = () => {
    const back = before.current
    const inside = card.current?.contains(document.activeElement)
    dismissToast()
    if (inside && back?.isConnected) back.focus({ preventScroll: true })
  }
  return (
    <div
      ref={card}
      className="toast"
      onMouseEnter={() => setHovered(true)}
      onMouseLeave={() => setHovered(false)}
      onFocus={(event) => {
        if (!card.current?.contains(event.relatedTarget as Node | null))
          before.current = event.relatedTarget as HTMLElement | null
        setFocused(true)
      }}
      onBlur={(event) => {
        if (!card.current?.contains(event.relatedTarget as Node | null)) setFocused(false)
      }}
      onKeyDown={(event) => {
        // Keys here never reach the window's voice shortcuts.
        event.stopPropagation()
        if (event.key !== 'Escape') return
        event.preventDefault()
        close()
      }}
    >
      <CircleAlert className="toast-icon" size={16} aria-hidden="true" />
      <p>{message}</p>
      <button type="button" className="toast-close" aria-label="Close" onClick={close}>
        <X size={14} aria-hidden="true" />
      </button>
    </div>
  )
}
