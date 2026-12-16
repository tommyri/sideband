import { FileArchive, FileAudio, FileImage, FileText, FileVideo, File } from 'lucide-react'
import { create } from 'zustand'
import { useContext, useEffect } from 'react'
import type { BridgeAttachment } from '../../lib/generated/BridgeAttachment'
import { errorText } from './api'
import {
  cancelFile,
  DownloadScope,
  errorCode,
  fileSize,
  saveFile,
  savedFile,
  type Receipt,
} from './attachments'

type Transfer = {
  transfer?: string
  percent?: number
  saved?: Receipt
  unavailable?: boolean
  cancelled?: boolean
  status?: string
}

// Rows unmount during ordinary scrolling. Keep user-initiated downloads
// independent of the lifetime of a virtual row or the image viewer.
const useDownloads = create(() => new Map<string, Transfer>())
function update(key: string, state: Transfer) {
  const next = new Map(useDownloads.getState())
  next.delete(key)
  next.set(key, state)
  if (next.size > 256) {
    for (const [id, entry] of next) {
      if (!entry.transfer) {
        next.delete(id)
        break
      }
    }
  }
  useDownloads.setState(next, true)
}

async function download(key: string, server: string, file: BridgeAttachment) {
  if (useDownloads.getState().get(key)?.transfer) return
  const transfer = crypto.randomUUID()
  update(key, { transfer, percent: 0 })
  try {
    const saved = await saveFile(transfer, server, file, (bytes) => {
      if (useDownloads.getState().get(key)?.transfer !== transfer) return
      update(key, {
        transfer,
        percent: Math.min(100, Math.floor((100 * bytes) / Math.max(1, file.size))),
      })
    })
    if (useDownloads.getState().get(key)?.transfer === transfer) update(key, { saved })
  } catch (err) {
    if (useDownloads.getState().get(key)?.transfer !== transfer) return
    const code = errorCode(err)
    update(key, {
      status: code === 'attachment_cancelled' ? 'Download cancelled.' : errorText(err),
      cancelled: code === 'attachment_cancelled',
      unavailable: code === 'attachment_unavailable' || code === 'attachment_forbidden',
    })
  }
}

export type FileProps = { server: string; file: BridgeAttachment }

export function Download({ server, file, label = 'Download' }: FileProps & { label?: string }) {
  const key = useContext(DownloadScope) + '/' + file.id
  const { transfer, percent, saved, status, unavailable, cancelled } =
    useDownloads((s) => s.get(key)) ?? {}
  async function handleSaved(action: 'open' | 'reveal') {
    if (!saved) return
    try {
      await savedFile(saved.id, action)
      update(key, { saved })
    } catch (err) {
      update(key, {
        saved: errorCode(err) === 'attachment_missing' ? undefined : saved,
        status: errorText(err),
      })
    }
  }
  return (
    <>
      <div className="attachment-actions">
        {transfer ? (
          <>
            <span className="attachment-percent">{percent}%</span>
            <button onClick={() => void cancelFile(transfer)}>Cancel</button>
          </>
        ) : saved ? (
          <>
            <span className="sr-only" role="status">
              Saved {file.filename}
            </span>
            {saved.canOpen && <button onClick={() => void handleSaved('open')}>Open</button>}
            <button onClick={() => void handleSaved('reveal')}>Show in folder</button>
          </>
        ) : (
          !unavailable && <button onClick={() => void download(key, server, file)}>{label}</button>
        )}
      </div>
      {transfer && (
        <progress
          className="attachment-progress"
          value={percent}
          max={100}
          aria-label={`Downloading ${file.filename}`}
        />
      )}
      {status && (
        <span className="attachment-status" data-error={cancelled ? undefined : ''} role="status">
          {status}
        </span>
      )}
    </>
  )
}

export function FileCard({ file, server }: FileProps) {
  const extension = /\.([a-z0-9]{1,12})$/i.exec(file.filename)?.[1]?.toUpperCase()
  const type = file.mime.split('/')[0]
  const key = useContext(DownloadScope) + '/' + file.id
  useEffect(() => {
    if (!file.removal) return
    const downloads = useDownloads.getState()
    const entry = downloads.get(key)
    if (!entry) return
    if (entry.transfer) void cancelFile(entry.transfer)
    const next = new Map(downloads)
    next.delete(key)
    useDownloads.setState(next, true)
  }, [file.removal, key])
  return (
    <div className="chat-file" role="group" aria-label={file.filename}>
      <span className="attachment-icon">{fileIcon(type, extension)}</span>
      <div className="attachment-meta" aria-atomic="true">
        <strong>{file.filename}</strong>
        {file.removal ? (
          <span>{file.removal === 'expired' ? 'Expired' : 'Removed by an admin'}</span>
        ) : (
          <span>
            {extension || file.mime} · {fileSize(file.size)}
          </span>
        )}
        {!file.removal && (type === 'video' || type === 'audio') && (
          <span>This {type} can’t play on this device.</span>
        )}
      </div>
      {!file.removal && <Download server={server} file={file} />}
    </div>
  )
}

function fileIcon(type?: string, extension?: string) {
  if (type === 'audio') return <FileAudio size={22} aria-hidden="true" />
  if (type === 'image') return <FileImage size={22} aria-hidden="true" />
  if (type === 'video') return <FileVideo size={22} aria-hidden="true" />
  if (type === 'text' || extension === 'PDF') return <FileText size={22} aria-hidden="true" />
  if (['ZIP', 'TAR', 'GZ', '7Z', 'RAR'].includes(extension ?? ''))
    return <FileArchive size={22} aria-hidden="true" />
  return <File size={22} aria-hidden="true" />
}
