// The Add emoji crop's geometry (#78), in image pixels: a square at first,
// and with “Keep square” off every edge moves on its own. Arrow keys move the
// crop by 1 px (10 with Shift); + and − resize it.
import type { Rect } from './image'

export const AREA = 200

export type Handle = 'n' | 's' | 'e' | 'w' | 'ne' | 'nw' | 'se' | 'sw'
export const corners: Handle[] = ['nw', 'ne', 'sw', 'se']
export const all: Handle[] = ['nw', 'n', 'ne', 'w', 'e', 'sw', 's', 'se']

/** Smallest side of a crop: 32 px, or the image's side if it is smaller. */
const minimum = (side: number) => Math.min(32, side)

export const clampRect = (rect: Rect, width: number, height: number): Rect => {
  const w = Math.min(Math.max(rect.width, minimum(width)), width)
  const h = Math.min(Math.max(rect.height, minimum(height)), height)
  return {
    x: Math.min(Math.max(0, rect.x), width - w),
    y: Math.min(Math.max(0, rect.y), height - h),
    width: w,
    height: h,
  }
}

/** The largest square centred in the image, or in `within`. */
export function squareIn(width: number, height: number, within?: Rect): Rect {
  const box = within ?? { x: 0, y: 0, width, height }
  const side = Math.min(box.width, box.height)
  return {
    x: Math.round(box.x + (box.width - side) / 2),
    y: Math.round(box.y + (box.height - side) / 2),
    width: side,
    height: side,
  }
}

/** `rect` after dragging `handle` to the image point (`px`, `py`). */
export function resize(
  rect: Rect,
  handle: Handle,
  px: number,
  py: number,
  width: number,
  height: number,
  square: boolean,
): Rect {
  let { x, y } = rect
  let right = rect.x + rect.width
  let bottom = rect.y + rect.height
  if (square) {
    // The opposite corner stays; the side follows the farther of the two axes.
    const ax = handle.includes('w') ? right : x
    const ay = handle.includes('n') ? bottom : y
    const roomX = handle.includes('w') ? ax : width - ax
    const roomY = handle.includes('n') ? ay : height - ay
    const side = Math.round(
      Math.min(
        Math.max(Math.abs(px - ax), Math.abs(py - ay), minimum(Math.min(width, height))),
        roomX,
        roomY,
      ),
    )
    x = handle.includes('w') ? ax - side : ax
    y = handle.includes('n') ? ay - side : ay
    return { x, y, width: side, height: side }
  }
  const minW = minimum(width)
  const minH = minimum(height)
  if (handle.includes('w')) x = Math.round(Math.min(Math.max(0, px), right - minW))
  if (handle.includes('e')) right = Math.round(Math.max(Math.min(width, px), x + minW))
  if (handle.includes('n')) y = Math.round(Math.min(Math.max(0, py), bottom - minH))
  if (handle.includes('s')) bottom = Math.round(Math.max(Math.min(height, py), y + minH))
  return { x, y, width: right - x, height: bottom - y }
}

/** `rect` after a crop key, or null for other keys. */
export function cropKey(
  rect: Rect,
  key: string,
  shift: boolean,
  width: number,
  height: number,
  square: boolean,
): Rect | null {
  const step = shift ? 10 : 1
  const moves: Record<string, [number, number]> = {
    ArrowLeft: [-step, 0],
    ArrowRight: [step, 0],
    ArrowUp: [0, -step],
    ArrowDown: [0, step],
  }
  const by = moves[key]
  if (by) return clampRect({ ...rect, x: rect.x + by[0], y: rect.y + by[1] }, width, height)
  const grow = key === '+' || key === '=' ? step : key === '-' || key === '−' ? -step : 0
  if (!grow) return null
  let w = rect.width + 2 * grow
  let h = rect.height + 2 * grow
  if (square) {
    const side = Math.min(Math.max(w, minimum(Math.min(width, height))), width, height)
    w = side
    h = side
  }
  return clampRect(
    { x: rect.x - (w - rect.width) / 2, y: rect.y - (h - rect.height) / 2, width: w, height: h },
    width,
    height,
  )
}
