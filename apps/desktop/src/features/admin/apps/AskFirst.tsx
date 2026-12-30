import { useLayoutEffect } from 'react'
import { useAdminDialog } from '../../settings/adminSection'

/** Asks before an app is removed or deleted. */
export function AskFirst({
  title,
  text,
  after,
  keep,
  go,
  cancel,
  accept,
}: {
  title: string
  text: string
  after: string
  /** What the two buttons say. */
  keep: string
  go: string
  cancel: () => void
  accept: () => void
}) {
  const dialog = useAdminDialog()
  useLayoutEffect(() => dialog.current?.querySelector('button')?.focus(), [dialog])
  return (
    <dialog
      ref={dialog}
      className="app-ask"
      aria-labelledby="app-ask"
      onCancel={(event) => {
        event.preventDefault()
        event.stopPropagation()
        cancel()
      }}
    >
      <h2 id="app-ask">{title}</h2>
      <p>{text}</p>
      <small>{after}</small>
      <div>
        <button type="button" className="button secondary" onClick={cancel}>
          {keep}
        </button>
        <button type="button" className="button primary" onClick={accept}>
          {go}
        </button>
      </div>
    </dialog>
  )
}
