// The Add emoji crop (#78): a square at first (“Keep square” on), and with
// it off every edge moves on its own so the emoji keeps that shape, centred
// in a square. Drag the crop to move it, a handle to resize it; from the
// keyboard, arrows move it by 1 px (10 with Shift) and + and − resize it.
import { useRef, type PointerEvent as ReactPointerEvent } from 'react'
import type { Rect } from './image'
import { AREA, all, clampRect, corners, cropKey, resize, type Handle } from './crop-model'

export function Crop({
  src,
  width,
  height,
  crop,
  square,
  onChange,
  describedBy,
}: {
  src: string
  width: number
  height: number
  crop: Rect
  square: boolean
  onChange: (crop: Rect) => void
  describedBy: string
}) {
  const area = useRef<HTMLDivElement>(null)
  const scale = Math.min(AREA / width, AREA / height)
  const shown = { width: width * scale, height: height * scale }
  const offset = { x: (AREA - shown.width) / 2, y: (AREA - shown.height) / 2 }
  const box = {
    left: offset.x + crop.x * scale,
    top: offset.y + crop.y * scale,
    width: crop.width * scale,
    height: crop.height * scale,
  }
  const toImage = (event: { clientX: number; clientY: number }) => {
    const rect = area.current!.getBoundingClientRect()
    return {
      x: (event.clientX - rect.left - offset.x) / scale,
      y: (event.clientY - rect.top - offset.y) / scale,
    }
  }
  const drag = (event: ReactPointerEvent, handle: Handle | null) => {
    event.preventDefault()
    event.stopPropagation()
    const start = toImage(event)
    const from = crop
    const target = event.currentTarget as HTMLElement
    target.setPointerCapture?.(event.pointerId)
    const moveTo = (next: PointerEvent) => {
      const point = toImage(next)
      onChange(
        handle
          ? resize(from, handle, point.x, point.y, width, height, square)
          : clampRect(
              {
                ...from,
                x: Math.round(from.x + point.x - start.x),
                y: Math.round(from.y + point.y - start.y),
              },
              width,
              height,
            ),
      )
    }
    const end = () => {
      target.removeEventListener('pointermove', moveTo)
      target.removeEventListener('pointerup', end)
      target.removeEventListener('pointercancel', end)
    }
    target.addEventListener('pointermove', moveTo)
    target.addEventListener('pointerup', end)
    target.addEventListener('pointercancel', end)
  }
  return (
    <div
      ref={area}
      className="emoji-crop"
      role="group"
      aria-label="Crop"
      aria-describedby={describedBy}
      tabIndex={0}
      onKeyDown={(event) => {
        const next = cropKey(crop, event.key, event.shiftKey, width, height, square)
        if (!next) return
        event.preventDefault()
        onChange(next)
      }}
    >
      <img
        src={src}
        alt=""
        draggable={false}
        style={{ left: offset.x, top: offset.y, width: shown.width, height: shown.height }}
      />
      <span className="emoji-crop-shade" style={{ left: 0, top: 0, right: 0, height: box.top }} />
      <span
        className="emoji-crop-shade"
        style={{ left: 0, right: 0, top: box.top + box.height, bottom: 0 }}
      />
      <span
        className="emoji-crop-shade"
        style={{ left: 0, top: box.top, width: box.left, height: box.height }}
      />
      <span
        className="emoji-crop-shade"
        style={{ left: box.left + box.width, right: 0, top: box.top, height: box.height }}
      />
      <span className="emoji-crop-box" style={box} onPointerDown={(event) => drag(event, null)}>
        {(square ? corners : all).map((handle) => (
          <span
            key={handle}
            className="emoji-crop-handle"
            data-handle={handle}
            onPointerDown={(event) => drag(event, handle)}
          />
        ))}
      </span>
    </div>
  )
}

/** The crop at `size`, centred in a square box without stretching. */
export function CropPreview({
  src,
  width,
  height,
  crop,
  size,
}: {
  src: string
  width: number
  height: number
  crop: Rect
  size: number
}) {
  const scale = size / Math.max(crop.width, crop.height)
  return (
    <span className="emoji-crop-preview" style={{ width: size, height: size }} aria-hidden="true">
      <span style={{ width: crop.width * scale, height: crop.height * scale }}>
        <img
          src={src}
          alt=""
          draggable={false}
          style={{
            width: width * scale,
            height: height * scale,
            left: -crop.x * scale,
            top: -crop.y * scale,
          }}
        />
      </span>
    </span>
  )
}
