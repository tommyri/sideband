import { ChevronLeft, ChevronRight, Minus, Plus } from 'lucide-react'
import {
  useContext,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
} from 'react'
import { ViewerOpen } from './viewer-frame'

/** The window-sized viewer for attached pictures and the images of links. */
export function ImageViewer({
  title,
  details,
  action,
  index,
  count,
  select,
  loaded,
  frame,
  close,
  children,
}: {
  title: string
  /** The line below the title. */
  details: ReactNode
  /** What can be done with this picture, before Close. */
  action: ReactNode
  index: number
  count: number
  select: (index: number) => void
  loaded: boolean
  /** The size of the picture at Fit. */
  frame?: CSSProperties
  close: () => void
  children: ReactNode
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  const stage = useRef<HTMLDivElement>(null)
  const closing = useRef<HTMLButtonElement>(null)
  const [zoom, setZoom] = useState(100)
  const canMove = count > 1
  const setOpen = useContext(ViewerOpen)
  useLayoutEffect(() => {
    const node = dialog.current!
    node.showModal()
    // The dialog starts at its first button, which acts on the picture.
    closing.current!.focus()
    setOpen(true)
    return () => {
      node.close()
      setOpen(false)
    }
  }, [setOpen])
  useLayoutEffect(() => {
    const view = stage.current!
    view.scrollLeft = (view.scrollWidth - view.clientWidth) / 2
    view.scrollTop = (view.scrollHeight - view.clientHeight) / 2
  }, [index, zoom])
  useEffect(() => {
    // The focused button can go away with its picture, or be disabled at the
    // last zoom step. Keep the keys working, without choosing another button.
    const { activeElement: active } = document
    if (!dialog.current!.contains(active) || active!.matches(':disabled')) dialog.current!.focus()
  })
  function move(by: number) {
    select((index + by + count) % count)
    setZoom(100)
  }
  function resize(by: number) {
    if (loaded) setZoom((z) => Math.min(400, Math.max(100, z + by)))
  }
  return (
    <dialog
      ref={dialog}
      className="chat-lightbox"
      tabIndex={-1}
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
          <strong title={title}>{title}</strong>
          {details}
        </div>
        {action}
        <button ref={closing} onClick={close}>
          Close
        </button>
      </div>
      <div className="image-viewer-content">
        {canMove && (
          <button aria-label="Previous" onClick={() => move(-1)}>
            <ChevronLeft />
          </button>
        )}
        <div className="image-viewer-stage" ref={stage} style={frame}>
          <div style={{ width: zoom + '%', height: zoom + '%' }}>{children}</div>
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
