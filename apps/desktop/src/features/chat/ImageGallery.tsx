import { ChevronLeft, ChevronRight, Minus, Plus } from 'lucide-react'
import { useLayoutEffect, useRef, useState } from 'react'
import type { BridgeAttachment } from '../../lib/generated/BridgeAttachment'
import { cancelFile, fileSize, previewLimits } from './attachments'
import { GifImage } from './GifMedia'
import { Download } from './FileDownload'
import { usePreviews, useVisibleMedia, type Previews } from './useMedia'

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
  const dialog = useRef<HTMLDialogElement>(null)
  const stage = useRef<HTMLDivElement>(null)
  const [zoom, setZoom] = useState(100)
  const file = files[index]!
  const ratio = file.width && file.height ? file.width / file.height : null
  const canMove = files.length > 1
  const loaded = !!previews.media[file.id]?.url
  useLayoutEffect(() => {
    const node = dialog.current!
    node.showModal()
    return () => node.close()
  }, [])
  useLayoutEffect(() => {
    const view = stage.current!
    view.scrollLeft = (view.scrollWidth - view.clientWidth) / 2
    view.scrollTop = (view.scrollHeight - view.clientHeight) / 2
  }, [index, zoom])
  function move(by: number) {
    select(files[(index + by + files.length) % files.length]!.id)
    setZoom(100)
  }
  function resize(by: number) {
    if (loaded) setZoom((z) => Math.min(400, Math.max(100, z + by)))
  }
  return (
    <dialog
      ref={dialog}
      className="chat-lightbox"
      aria-label="Image viewer"
      onCancel={(event) => {
        event.stopPropagation()
        event.preventDefault()
        close()
      }}
      onKeyDown={(event) => {
        event.stopPropagation()
        if (event.altKey || event.ctrlKey || event.metaKey) return
        switch (event.key) {
          case 'Escape':
            close()
            break
          case 'ArrowLeft':
            move(-1)
            break
          case 'ArrowRight':
            move(1)
            break
          case '=':
          case '+':
            resize(50)
            break
          case '-':
            resize(-50)
            break
          default:
            return
        }
        event.preventDefault()
      }}
    >
      <div className="image-viewer-bar">
        <div aria-live="polite" className="image-viewer-name">
          <strong title={file.filename}>{file.filename}</strong>
          <span>
            {index + 1} of {files.length}
          </span>
        </div>
        {!previews.media[file.id]?.unavailable && (
          <Download file={file} server={server} label="Save" />
        )}
        <button autoFocus onClick={close}>
          Close
        </button>
      </div>
      <div className="image-viewer-content">
        {canMove && (
          <button aria-label="Previous" onClick={() => move(-1)}>
            <ChevronLeft />
          </button>
        )}
        <div
          className="image-viewer-stage"
          ref={stage}
          style={
            ratio
              ? {
                  maxWidth: `calc((100vh - 180px) * ${ratio})`,
                  maxHeight: `calc((100vw - 158px) / ${ratio})`,
                }
              : undefined
          }
        >
          <div style={{ width: zoom + '%', height: zoom + '%' }}>
            <Tile key={file.id} server={server} file={file} previews={previews} />
          </div>
        </div>
        {canMove && (
          <button aria-label="Next" onClick={() => move(1)}>
            <ChevronRight />
          </button>
        )}
      </div>
      <div className="image-viewer-tools">
        <button aria-label="Zoom out" disabled={zoom === 100} onClick={() => resize(-50)}>
          <Minus size={18} />
        </button>
        <button title="Fit" onClick={() => setZoom(100)}>
          {zoom === 100 ? 'Fit' : zoom + '%'}
        </button>
        <button aria-label="Zoom in" disabled={!loaded || zoom === 400} onClick={() => resize(50)}>
          <Plus size={18} />
        </button>
      </div>
    </dialog>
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
