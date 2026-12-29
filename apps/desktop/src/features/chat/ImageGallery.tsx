import { useState } from 'react'
import type { BridgeAttachment } from '../../lib/generated/BridgeAttachment'
import { cancelFile, fileSize, previewLimits } from './attachments'
import { GifImage } from './GifMedia'
import { Download } from './FileDownload'
import { ImageViewer } from './ImageViewer'
import { usePreviews, useVisibleMedia, type Previews } from './useMedia'
import { fitWindow } from './viewer-frame'

type Images = { server: string; files: BridgeAttachment[] }

function Tile({
  file,
  previews,
  open,
  grouped,
  server,
}: {
  file: BridgeAttachment
  previews: Previews
  open?: () => void
  grouped?: boolean
  server: string
}) {
  const { container, automatic } = useVisibleMedia(file, previews, !!open)
  const item = previews.media[file.id]
  const large = file.size > previewLimits.image * 1024 * 1024
  if (item?.url && file.mime === 'image/gif')
    return (
      <div className="chat-image-tile" ref={container}>
        <GifImage
          url={item.url}
          label={file.filename}
          open={open}
          onError={() => previews.unsupported(file.id, 'image')}
        />
      </div>
    )
  const picture = item?.url && (
    <img
      src={item.url}
      alt={file.filename}
      onError={() => previews.unsupported(file.id, 'image')}
    />
  )
  return (
    <div className="chat-image-tile" ref={container}>
      {picture ? (
        open ? (
          <button
            className="chat-image-button"
            aria-label={`Enlarge ${file.filename}`}
            onClick={open}
          >
            {picture}
          </button>
        ) : (
          picture
        )
      ) : (
        <div className="chat-image-prompt" role="group" aria-label={file.filename}>
          {automatic || item?.loading ? (
            <>
              <span role="status">Loading…</span>
              {!automatic && item?.loading && (
                <button onClick={() => void cancelFile(item.loading!)}>Cancel</button>
              )}
            </>
          ) : (
            <>
              {item?.error ? (
                <span role="status">{item.error}</span>
              ) : (
                large &&
                !grouped && (
                  <span>
                    {fileSize(file.size)} · Above the {previewLimits.image} MiB automatic preview
                    limit
                  </span>
                )
              )}
              {!item?.unavailable && !item?.unsupported && (
                <button onClick={() => void previews.load(file)}>Load image</button>
              )}
              {grouped && item?.error && !item.unavailable && (
                <Download server={server} file={file} />
              )}
            </>
          )}
        </div>
      )}
    </div>
  )
}

function Viewer({
  server,
  files,
  previews,
  index,
  select,
  close,
}: Images & {
  previews: Previews
  index: number
  select: (id: string) => void
  close: () => void
}) {
  const file = files[index]!
  const ratio = file.width && file.height ? file.width / file.height : null
  return (
    <ImageViewer
      title={file.filename}
      details={
        <span>
          {index + 1} of {files.length}
        </span>
      }
      action={
        !previews.media[file.id]?.unavailable && (
          <Download file={file} server={server} label="Save" />
        )
      }
      index={index}
      count={files.length}
      select={(next) => select(files[next]!.id)}
      loaded={!!previews.media[file.id]?.url}
      frame={ratio ? fitWindow(ratio) : undefined}
      close={close}
    >
      <Tile key={file.id} server={server} file={file} previews={previews} />
    </ImageViewer>
  )
}

export function ImageGallery({ server, files }: Images) {
  const previews = usePreviews(server)
  const [selected, select] = useState<string | null>(null)
  const index = files.findIndex((file) => file.id === selected)
  const single = files.length === 1 ? files[0] : null
  const ratio = single?.width && single.height ? single.width / single.height : 16 / 9
  return (
    <div className="chat-pictures">
      <div
        className="chat-gallery"
        data-count={files.length}
        style={single ? { aspectRatio: Math.max(0.6, Math.min(3, ratio)) } : undefined}
      >
        {files.map((file) => (
          <Tile
            key={file.id}
            server={server}
            file={file}
            grouped={!single}
            previews={previews}
            open={() => select(file.id)}
          />
        ))}
      </div>
      {single && (
        <div className="chat-media-footer">
          <span>
            {single.filename} · {fileSize(single.size)}
          </span>
          {!previews.media[single.id]?.unavailable && <Download file={single} server={server} />}
        </div>
      )}
      {index >= 0 && (
        <Viewer
          server={server}
          files={files}
          index={index}
          select={select}
          previews={previews}
          close={() => select(null)}
        />
      )}
    </div>
  )
}
