// A modal `<dialog>` for the picker's dialogs. Escape (or the dialog's own
// cancel) calls `onClose` and goes no further, so it never also closes the
// picker underneath.
import { useLayoutEffect, useRef, type ReactNode, type RefObject } from 'react'

export function Modal({
  className,
  labelledBy,
  describedBy,
  initialFocus,
  onClose,
  children,
}: {
  className: string
  labelledBy: string
  describedBy?: string
  initialFocus: RefObject<HTMLElement | null>
  onClose: () => void
  children: ReactNode
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  useLayoutEffect(() => {
    const element = dialog.current
    if (element && !element.open) element.showModal()
    initialFocus.current?.focus()
    return () => element?.close()
    // Opened once; focus starts where the design puts it.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])
  return (
    <dialog
      ref={dialog}
      className={className}
      aria-labelledby={labelledBy}
      aria-describedby={describedBy}
      onCancel={(event) => {
        event.preventDefault()
        onClose()
      }}
      onKeyDown={(event) => {
        event.stopPropagation()
        if (event.key !== 'Escape') return
        event.preventDefault()
        onClose()
      }}
    >
      {children}
    </dialog>
  )
}
