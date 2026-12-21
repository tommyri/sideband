import { useCallback, useState } from 'react'
import type { BridgeAttachment } from '../../lib/generated/BridgeAttachment'
import type { BridgePreview } from '../../lib/generated/BridgePreview'
import { X } from 'lucide-react'
import { useDisplay } from '../display/preferences'
import { useVisibleBlob } from './useMedia'
import { DownloadScope, mediaKind, cancelFile, transferFile } from './attachments'
import { FileCard } from './FileDownload'
import { ImageGallery } from './ImageGallery'
import { Playable } from './Playable'
import { errorText, openChatLink } from './api'
import { safeLink } from './rich-model'
import './attachments.css'

function Thumbnail({
  server,
  message,
  preview,
}: {
  server: string
  message: string
  preview: BridgePreview
}) {
  const { url, title } = preview
  const load = useCallback(
    async (signal: AbortSignal) => {
      const transfer = crypto.randomUUID()
      signal.addEventListener('abort', () => void cancelFile(transfer), { once: true })
      const response = await transferFile({
        transfer,
        server,
        filename: 'thumbnail',
        save: false,
        preview: { message, url },
      })
      const image: { data: string; mime: string } = JSON.parse(response)
      if (!['image/png', 'image/jpeg', 'image/webp'].includes(image.mime))
        throw new Error('Unsupported thumbnail')
      return image
    },
    [server, message, url],
  )
  const { container, media, fail, retry } = useVisibleBlob(load)
  return (
    <div className="link-thumbnail" ref={container}>
      {media?.url ? (
        <img src={media.url} alt={title || 'Preview image'} onError={fail} />
      ) : media?.failed ? (
        <>
          <div role="status">
            Image unavailable<p>The link still works.</p>
          </div>
          <button type="button" className="button secondary" onClick={retry}>
            Try again
          </button>
        </>
      ) : (
        <span role="status">Loading image…</span>
      )}
    </div>
  )
}

const hidden = new Set<string>()
function Preview({
  preview,
  identity,
  server,
  message,
}: {
  preview: BridgePreview
  identity: string
  server: string
  message: string
}) {
  const [hide, setHide] = useState(() => hidden.has(identity))
  const [error, setError] = useState('')
  const url = safeLink(preview.url)
  if (!url || !/^https?:/.test(url)) return null
  if (hide)
    return (
      <button
        className="chat-preview-show"
        onClick={() => {
          hidden.delete(identity)
          setHide(false)
        }}
      >
        Show link preview
      </button>
    )
  const open = (value: string) => void openChatLink(value).catch((e) => setError(errorText(e)))
  return (
    <aside className="chat-link-card" aria-label="Link preview">
      <small>{preview.siteName || new URL(url).hostname}</small>
      <button className="chat-inline-link" onClick={() => open(url)}>
        {preview.title || url}
      </button>
      {preview.description && <p>{preview.description}</p>}
      {preview.imageUrl && (
        <Thumbnail key={preview.imageUrl} server={server} message={message} preview={preview} />
      )}
      <button
        aria-label="Hide link preview"
        onClick={() => {
          hidden.add(identity)
          setHide(true)
        }}
      >
        <X size={16} aria-hidden="true" />
      </button>
      {error && <p role="alert">{error}</p>}
    </aside>
  )
}
export function MessageFiles({
  server,
  conversation,
  message,
  attachments,
  previews,
}: {
  server: string
  conversation: string
  message: string
  attachments: BridgeAttachment[]
  previews: BridgePreview[]
}) {
  const showLinks = useDisplay((s) => s.linkPreviews)
  const images = attachments.filter((file) => !file.removal && mediaKind(file.mime) === 'image')
  return (
    <>
      {attachments.length > 0 && (
        <DownloadScope value={conversation}>
          <div className="chat-files" aria-live="polite">
            {attachments.map((file) => {
              const kind = !file.removal && mediaKind(file.mime)
              const key = server + '/' + file.id
              if (kind === 'image')
                return file === images[0] ? (
                  <ImageGallery key={server + '/gallery'} server={server} files={images} />
                ) : null
              if (kind) return <Playable key={key} server={server} file={file} kind={kind} />
              return <FileCard key={key} server={server} file={file} />
            })}
          </div>
        </DownloadScope>
      )}
      {showLinks &&
        previews.map((preview, i) => (
          <Preview
            key={JSON.stringify([server, message, preview.url, i])}
            server={server}
            message={message}
            preview={preview}
            identity={JSON.stringify([server, message, preview.url])}
          />
        ))}
    </>
  )
}
