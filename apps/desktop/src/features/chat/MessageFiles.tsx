import { useState } from 'react'
import type { BridgeAttachment } from '../../lib/generated/BridgeAttachment'
import type { BridgePreview } from '../../lib/generated/BridgePreview'
import { DownloadScope, mediaKind } from './attachments'
import { FileCard } from './FileDownload'
import { ImageGallery } from './ImageGallery'
import { Playable } from './Playable'
import { errorText, openChatLink } from './api'
import { safeLink } from './rich-model'
import './attachments.css'

const hidden = new Set<string>()
function Preview({ preview, identity }: { preview: BridgePreview; identity: string }) {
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
      {preview.imageUrl && safeLink(preview.imageUrl).startsWith('https:') && (
        <div>
          <small>External image · loading shares your IP with the image host.</small>
          <ImageGallery
            key={preview.imageUrl}
            server=""
            external={preview.imageUrl}
            files={[
              {
                id: '',
                filename: preview.title || 'Preview image',
                mime: 'image/png',
                size: 0,
              },
            ]}
          />
        </div>
      )}
      <button
        aria-label="Hide link preview"
        onClick={() => {
          hidden.add(identity)
          setHide(true)
        }}
      >
        Hide preview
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
  const images = attachments.filter((file) => mediaKind(file.mime) === 'image')
  return (
    <>
      {attachments.length > 0 && (
        <DownloadScope value={conversation}>
          <div className="chat-files">
            {attachments.map((file) => {
              const kind = mediaKind(file.mime)
              const key = server + '/' + file.id
              if (kind === 'image')
                return file === images[0] ? (
                  <ImageGallery
                    key={server + '/' + images.map((i) => i.id).join('/')}
                    server={server}
                    files={images}
                  />
                ) : null
              if (kind) return <Playable key={key} server={server} file={file} kind={kind} />
              return <FileCard key={key} server={server} file={file} />
            })}
          </div>
        </DownloadScope>
      )}
      {previews.map((preview, i) => (
        <Preview
          key={`${preview.url}:${i}`}
          preview={preview}
          identity={JSON.stringify([server, message, preview.url])}
        />
      ))}
    </>
  )
}
