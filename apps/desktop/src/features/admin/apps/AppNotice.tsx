import type { ReactNode } from 'react'

export interface Notice {
  good: boolean
  title: string
  text: string
  /** The app that members can be told about. */
  tell?: string
}

/** How it went, above the page it's about. */
export function AppNotice({ notice, children }: { notice: Notice; children?: ReactNode }) {
  return (
    <div className="app-notice" data-good={notice.good}>
      <div role={notice.good ? 'status' : 'alert'}>
        <strong>{notice.title}</strong>
        <p>{notice.text}</p>
      </div>
      {children}
    </div>
  )
}
