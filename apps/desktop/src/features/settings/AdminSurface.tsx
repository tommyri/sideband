import type { ReactNode } from 'react'
import { useAdminEdits, useAdminDialog, type Status } from './adminSection'

type Props = Partial<Status> & {
  title: string
  className: string
  header?: ReactNode
  children: ReactNode
  close: () => void
  onEscape?: () => void
}

/** Direct actions can still open a standalone dialog. Inside administration
 * the same body shares the window's heading, focus boundary and close guard. */
export function AdminSurface({
  title,
  className,
  children,
  busy = false,
  dirty = false,
  secret = false,
  waiting = false,
  told = false,
  header,
  close,
  onEscape,
}: Props) {
  const embedded = useAdminEdits({ dirty, busy, secret, waiting, told })
  const dialog = useAdminDialog()
  if (embedded)
    return (
      <section
        className={'admin-panel ' + className}
        aria-label={title}
        onKeyDown={(e) => {
          if (!e.defaultPrevented && e.key === 'Escape' && onEscape) {
            e.preventDefault()
            onEscape()
          }
        }}
      >
        {children}
      </section>
    )
  return (
    <dialog
      ref={dialog}
      onKeyDown={(e) => {
        if (e.key === 'Escape' && onEscape) {
          e.preventDefault()
          onEscape()
        }
      }}
      aria-label={title}
      className={className}
      onCancel={(e) => {
        if (e.currentTarget !== e.target) return
        e.preventDefault()
        e.stopPropagation()
        if (!busy) (onEscape ?? close)()
      }}
    >
      {header ?? (
        <header>
          <h2>{title}</h2>
          <button className="button secondary" disabled={busy} onClick={close}>
            Close
          </button>
        </header>
      )}
      {children}
    </dialog>
  )
}
