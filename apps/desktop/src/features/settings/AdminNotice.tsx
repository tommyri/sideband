import type { ReactNode } from 'react'

/** Says once that something was removed or replaced here. */
export function AdminNotice({
  title,
  children,
  action = 'Dismiss',
  dismiss,
}: {
  title: string
  children: ReactNode
  action?: string
  dismiss?: () => void
}) {
  return (
    <div className="admin-notice">
      <div role="status">
        <strong>{title}</strong>
        <p>{children}</p>
      </div>
      {dismiss && (
        <button type="button" className="button secondary" onClick={dismiss}>
          {action}
        </button>
      )}
    </div>
  )
}
