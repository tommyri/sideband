import { Eye, X } from 'lucide-react'
import { useRef, useState } from 'react'
import type { Share } from './api'
import { useVideoLayout } from './useVideoLayout'
import './local-preview.css'

// Only a placement crosses IPC. The native publisher owns the preview, with a
// fresh identity on every resume, even when the source name stays the same.
export function LocalPreview({ share }: { share: Share }) {
  const trigger = useRef<HTMLButtonElement>(null)
  const [open, setOpen] = useState('')
  const close = () => {
    setOpen('')
    requestAnimationFrame(() => trigger.current?.focus({ preventScroll: true }))
  }
  const [error, setError] = useState('')
  const label = 'preview-' + share.id
  const showing = open === share.id && share.state === 'sharing'
  const failed = error || share.previewError
  const ref = useVideoLayout(showing && !failed ? [label] : [], setError)
  if (share.state !== 'sharing') return null
  if (!showing)
    return (
      <button
        ref={trigger}
        className="local-preview-trigger"
        type="button"
        onClick={() => {
          setError('')
          setOpen(share.id)
        }}
      >
        <Eye size={16} aria-hidden="true" /> Preview
      </button>
    )

  const name = share.display ? share.source.split(' · ')[0] : share.source
  return (
    <div ref={ref} className="local-preview">
      <div className="local-preview-bar">
        <span className="stream-live">LIVE</span>
        <span title={name}>Only you · {name}</span>
        <button
          type="button"
          aria-label="Close preview"
          title="Close preview"
          autoFocus
          onClick={close}
          onKeyDown={(e) => {
            if (e.key === 'Escape') {
              e.preventDefault()
              e.stopPropagation()
              close()
            }
          }}
        >
          <X size={18} />
        </button>
      </div>
      {failed ? (
        <span role="status">{failed}</span>
      ) : (
        <div
          className="viewer-picture"
          role="img"
          aria-label={'Local preview of ' + name}
          data-picture={label}
        />
      )}
    </div>
  )
}
