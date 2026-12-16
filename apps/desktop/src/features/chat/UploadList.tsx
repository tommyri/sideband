import { useEffect, useState } from 'react'
import { formatPeriod, uploadPeriod, type Period } from '../storage/api'
import { onChatEvent } from './api'
import { fileSize } from './attachments'
import type { useUploads } from './useUploads'

function useUploadPeriod(server: string) {
  const [period, setPeriod] = useState<Period | null>(null)
  useEffect(() => {
    let revision = 0
    function refresh() {
      const request = ++revision
      void uploadPeriod(server)
        .catch(() => null)
        .then((value) => {
          if (request === revision) setPeriod(value)
        })
    }
    const stop = onChatEvent(({ serverId, event }) => {
      if (
        serverId === server &&
        (event.kind === 'uploadPeriodChanged' || event.kind === 'resynced')
      )
        refresh()
    })
    refresh()
    return () => {
      revision++
      stop()
    }
  }, [server])
  return period
}

export function UploadList({
  server,
  uploads,
  busy,
  canRetry,
}: {
  server: string
  uploads: ReturnType<typeof useUploads>
  busy: boolean
  canRetry: boolean
}) {
  const period = useUploadPeriod(server)
  return (
    <ul className="chat-upload-list" aria-label="Attachments to send">
      {uploads.items.map(({ key, file, status, error }, index) => {
        const pending = status === 'reading' || status === 'uploading'
        return (
          <li key={key}>
            <div>
              <strong id={`upload-${key}`}>
                {file.name}
                {'   ·   '}
                {fileSize(file.size)}
              </strong>
              {status !== 'ready' && (
                <span role="status">
                  {status === 'reading'
                    ? 'Preparing…'
                    : status === 'uploading'
                      ? 'Uploading…'
                      : error}
                </span>
              )}
              {index === 0 && (
                <span role="status">
                  {period && `Files expire ${formatPeriod(period)} after upload.`}
                </span>
              )}
            </div>
            {pending && <progress aria-label={`Uploading ${file.name}`} />}
            {status === 'error' && (
              <button
                type="button"
                aria-describedby={`upload-${key}`}
                disabled={!canRetry}
                onClick={() => uploads.retry(key)}
              >
                Retry upload
              </button>
            )}
            <button
              type="button"
              aria-describedby={`upload-${key}`}
              disabled={busy}
              onClick={() => uploads.remove(key)}
            >
              {pending ? 'Cancel upload' : 'Remove'}
            </button>
          </li>
        )
      })}
    </ul>
  )
}
