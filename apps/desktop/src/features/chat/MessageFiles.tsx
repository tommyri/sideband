import type { BridgeAttachment } from '../../lib/generated/BridgeAttachment'
import type { BridgePreview } from '../../lib/generated/BridgePreview'
import { LinkCards } from './LinkCards'
import { DownloadScope, mediaKind } from './attachments'
import { FileCard } from './FileDownload'
import { ImageGallery } from './ImageGallery'
import { Playable } from './Playable'
import { AppFile, isAppFile } from '../apps/InSideband'
import './attachments.css'

export function MessageFiles({
  server,
  conversation,
  message,
  attachments,
  previews,
  content,
}: {
  server: string
  conversation: string
  message: string
  attachments: BridgeAttachment[]
  previews: BridgePreview[]
  content?: string
}) {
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
              if (isAppFile(file)) return <AppFile key={key} server={server} file={file} />
              if (kind) return <Playable key={key} server={server} file={file} kind={kind} />
              return <FileCard key={key} server={server} file={file} />
            })}
          </div>
        </DownloadScope>
      )}
      <LinkCards {...{ server, message, conversation, content, previews }} />
    </>
  )
}
