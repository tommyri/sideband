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

/** The open conversation's composer, if one shows. */
const composer = () => document.querySelector('.chat .chat-composer')

/**
 * Where toasts appear, once for the window. `above` finds the composer
 * (the open conversation's by default): the toast sits 16 px above its top
 * edge, or 24 px above the window's bottom without one.
 */
export function ToastRegion({ above = composer }: { above?: () => Element | null | undefined }) {
  const toast = useToasts((s) => s.toast)
  const [bottom, setBottom] = useState(24)
  useLayoutEffect(() => {
    if (!toast) return
    const measure = () => {
      const element = above()
      const top = element?.isConnected ? element.getBoundingClientRect().top : null
      setBottom(top === null ? 24 : Math.max(8, window.innerHeight - top + 16))
    }
    measure()
    window.addEventListener('resize', measure)
    return () => window.removeEventListener('resize', measure)
  }, [toast, above])
  // The live region is in place before a message arrives, so it is read.
  return (
    <div className="toast-region" role="status" aria-live="polite" style={{ bottom }}>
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
