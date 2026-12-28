import { useEffect, useState } from 'react'
import type { BridgePreview } from '../../lib/generated/BridgePreview'
import { errorText, openChatLink } from './api'
import { fit, type Fit } from './artwork'
import { previewImage, mediaBlob } from './attachments'
import { ImageViewer } from './ImageViewer'
import { address, thumbnailBounds, viewerBounds } from './link-model'
import { fitWindow } from './viewer-frame'

/** An image on one of a message's link cards. */
export type LinkImage = {
  key: string
  preview: BridgePreview
  slot: number
  alone: boolean
  title: string
  /** Where its card leads. */
  url: string
  /** How many photos the album has, when the card shows only some. */
  photos?: number
}

/** A picture that is ready to show, at its own size in pixels. */
export type Copy = { url: string; width: number; height: number; fit?: Fit }

type Loaded = { url: string; mime: string }
type Attempt = { request: string; blob?: Loaded; copy?: Copy; failed?: boolean }

/** The larger copy of an image, requested from the Sideband server while it is open. */
function useLargerCopy(server: string, message: string, image: LinkImage) {
  const { slot, alone } = image
  const { url: page, imageUrl } = image.preview
  const [tries, setTries] = useState(0)
  const request = JSON.stringify([server, message, page, imageUrl, slot, alone, tries])
  const [state, setState] = useState<Attempt>({ request })
  useEffect(() => {
    const controller = new AbortController()
    const { signal } = controller
    let dispose = () => controller.abort()
    void previewImage(signal, server, {
      message,
      url: page,
      ...(slot ? { slot } : {}),
      ...(alone ? { alone } : {}),
      size: 'viewer',
    })
      .then(({ data, mime }) => {
        if (signal.aborted) return
        const url = mediaBlob(data, mime)
        dispose = () => URL.revokeObjectURL(url)
        setState({ request, blob: { url, mime } })
      })
      .catch(() => {
        if (!signal.aborted) setState({ request, failed: true })
      })
    return () => dispose()
  }, [server, message, page, slot, alone, request])
  const current: Attempt = state.request === request ? state : { request }
  return {
    ...current,
    measure: (node: HTMLImageElement) =>
      setState({
        ...current,
        copy: {
          url: current.blob!.url,
          width: node.naturalWidth,
          height: node.naturalHeight,
          fit: fit(node, current.blob!.mime === 'image/webp'),
        },
      }),
    fail: () => setState({ request, failed: true }),
    retry: () => setTries((n) => n + 1),
  }
}

/** The size to give a card's copy until the larger one takes its place. */
function expected({ width, height }: Copy) {
  // A copy that fills its limit was made from something larger.
  const limited = Object.values(thumbnailBounds).some(([w, h]) => width === w || height === h)
  if (!limited) return { width, height }
  const scale = Math.max(1, Math.min(viewerBounds[0] / width, viewerBounds[1] / height))
  return { width: width * scale, height: height * scale }
}

export function LinkViewer({
  server,
  message,
  images,
  index,
  copy,
  select,
  close,
}: {
  server: string
  message: string
  images: LinkImage[]
  index: number
  /** What the card shows, if it has loaded. */
  copy?: Copy
  select: (index: number) => void
  close: () => void
}) {
  const image = images[index]!
  const larger = useLargerCopy(server, message, image)
  const [problem, setProblem] = useState({ key: '', text: '' })
  // A tall picture can already be larger on its card.
  const shown = larger.copy && !(copy && copy.width >= larger.copy.width) ? larger.copy : copy
  const waiting = !larger.copy && !larger.failed
  const size = shown && (waiting ? expected(shown) : shown)
  return (
    <ImageViewer
      title={image.title}
      details={
        <span className="link-viewer-details">
          {images.length > 1 && (
            <span>
              {index + 1} of {images.length}
            </span>
          )}
          <span title={image.url}>{address(image.url)}</span>
          {image.photos && <span>{image.photos} photos in the album</span>}
        </span>
      }
      action={
        <>
          <button
            className="link-viewer-open"
            onClick={() => {
              setProblem({ key: '', text: '' })
              void openChatLink(image.url).catch((e) =>
                setProblem({ key: image.key, text: errorText(e) }),
              )
            }}
          >
            Open link&nbsp;<span aria-hidden>↗</span>
          </button>
          {problem.key === image.key && (
            <span className="attachment-status" data-error role="alert">
              {problem.text}
            </span>
          )}
        </>
      }
      index={index}
      count={images.length}
      select={select}
      loaded={!!shown}
      frame={size ? fitWindow(size.width / size.height, size) : fitWindow(16 / 9)}
      close={close}
    >
      {shown ? (
        <div className="chat-image-tile" data-fit={shown.fit}>
          <img key={shown.url} src={shown.url} alt={image.title} draggable={false} />
        </div>
      ) : (
        <div className="link-viewer-notice">
          {larger.failed ? (
            <>
              <div role="status">
                <strong>Image unavailable</strong>
                <p>The link still works.</p>
              </div>
              <button onClick={larger.retry}>Try again</button>
            </>
          ) : (
            <span role="status">Loading image…</span>
          )}
        </div>
      )}
      {larger.blob && !larger.copy && (
        // Decoded out of sight, so it replaces the card's copy without a gap.
        <img
          hidden
          alt=""
          src={larger.blob.url}
          onLoad={(event) => larger.measure(event.currentTarget)}
          onError={larger.fail}
        />
      )}
    </ImageViewer>
  )
}
