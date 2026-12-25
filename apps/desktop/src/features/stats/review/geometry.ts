import type { CSSProperties } from 'react'

/** Where a scene is drawn. All sizes are the design's. */
export type Stage = {
  width: number
  height: number
  compact: boolean
  /** The left and right margin. */
  left: number
  /** Where the street begins. */
  base: number
}

export type Windows = {
  columns: number
  rows: number
  width?: number
  height?: number
  gap?: number
  pitch?: number
}
export function towerSize({ columns, rows, width = 4, gap = 3, pitch = 13 }: Windows) {
  return { wide: columns * width + (columns + 1) * gap, tall: rows * pitch + gap + 2 }
}
export const wall = (x: number, base: number, wide: number, tall: number, r = 3) =>
  `M${x} ${base}v${r - tall}a${r} ${r} 0 0 1 ${r} ${-r}h${wide - 2 * r}a${r} ${r} 0 0 1 ${r} ${r}v${tall - r}z`
/** The outline of one window, counted from the ground up. */
export function pane(x: number, base: number, at: number, size: Windows) {
  const { columns, width = 4, height = 9, gap = 3, pitch = 13 } = size
  const left = x + gap + (at % columns) * (width + gap)
  const top = base - (Math.floor(at / columns) + 1) * pitch
  return `M${left} ${top}h${width}v${height}h${-width}z`
}

/** The arc of the longest night. */
export function arcOf({ width, base, compact }: Stage) {
  const [left, right] = compact ? [width - 396, width - 56] : [width - 636, width - 86]
  return {
    left,
    right,
    middle: (left + right) / 2,
    ground: base - (compact ? 172 : 226),
    high: compact ? 160 : 300,
    moon: compact ? 32 : 60,
  }
}

export const at = (left: number, top: number, width?: number, height?: number): CSSProperties => ({
  left,
  top,
  width,
  height,
})
