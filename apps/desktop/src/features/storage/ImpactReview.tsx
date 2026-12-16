import { useLayoutEffect, useRef } from 'react'
import { formatBytes, type Confirmation } from './api'

export function ImpactReview({
  options: { title, description, usage, retention },
  answer,
}: {
  options: Confirmation
  answer: (confirm: boolean) => void
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  const cancel = useRef<HTMLButtonElement>(null)
  useLayoutEffect(() => {
    const element = dialog.current!
    element.showModal()
    cancel.current?.focus()
    return () => element.close()
  }, [])
  return (
    <dialog
      ref={dialog}
      className="storage-review"
      aria-labelledby="impact-title"
      aria-describedby="impact-summary impact-usage impact-warning"
      onCancel={(event) => {
        event.preventDefault()
        answer(false)
      }}
    >
      <div className="storage-content">
        <h2 id="impact-title">{title}</h2>
        <p id="impact-summary">{description}</p>
        <dl id="impact-usage">
          <dt>Files affected</dt>
          <dd>
            {usage.files} · {formatBytes(usage.bytes)}
          </dd>
          <dt>Private uploads included</dt>
          <dd>
            {usage.privateFiles
              ? `${usage.privateFiles} · ${formatBytes(usage.privateBytes)}`
              : '0'}
          </dd>
          <dt>Estimated space freed</dt>
          <dd>{formatBytes(usage.reclaimableBytes)}</dd>
        </dl>
        <p>Shared copies stay on disk while another upload uses them.</p>
        <p>
          {retention
            ? usage.files
              ? 'Older files will expire now. This also applies to future uploads.'
              : 'No files will expire now. This also applies to future uploads.'
            : 'Messages and filenames will stay. Existing download links will stop working.'}
        </p>
        <strong id="impact-warning">File removal cannot be undone.</strong>
      </div>
      <footer className="storage-footer">
        <button ref={cancel} className="storage-button" onClick={() => answer(false)}>
          Cancel
        </button>
        <button className="storage-button primary" onClick={() => answer(true)}>
          {retention
            ? usage.files
              ? 'Save and expire'
              : 'Save retention'
            : usage.files === 1
              ? 'Remove file'
              : 'Remove files'}
        </button>
      </footer>
    </dialog>
  )
}
