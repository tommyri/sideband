import { createContext, type CSSProperties } from 'react'

/** Tells the conversation that a viewer is open, so it keeps the reader's place. */
export const ViewerOpen = createContext<(open: boolean) => void>(() => {})

/**
 * Fits a picture of this shape beside the viewer's controls. With `own`, it is
 * never shown larger than its own size.
 */
export function fitWindow(ratio: number, own?: { width: number; height: number }): CSSProperties {
  const width = `calc((100vh - 180px) * ${ratio})`
  const height = `calc((100vw - 158px) / ${ratio})`
  return own
    ? { maxWidth: `min(${own.width}px, ${width})`, maxHeight: `min(${own.height}px, ${height})` }
    : { maxWidth: width, maxHeight: height }
}
