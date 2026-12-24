import type { ReactNode } from 'react'

/** Says once that something was removed from this section. */
export function AdminNotice({
  title,
  children,
  dismiss,
}: {
  title: string
  children: ReactNode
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
          Dismiss
        </button>
      )}
    </div>
  )
}
