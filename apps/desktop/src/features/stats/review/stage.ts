import { useLayoutEffect, useRef, useState } from 'react'
import { useAppStore } from '../../../store/app-store'
import { returnFromStats } from '../returning'
import type { Stage } from './geometry'

/** The two sizes of the design. The stage grows or shrinks to the window. */
const sizes = {
  desktop: { width: 1216, height: 800, left: 56, street: 88, most: 1.5 },
  compact: { width: 696, height: 600, left: 24, street: 72, most: 1.35 },
}

function stageFor(width: number, height: number): { stage: Stage; scale: number } {
  const compact = width < 1000 || height < 680
  const size = compact ? sizes.compact : sizes.desktop
  const scale = Math.min(width / size.width, height / size.height, size.most)
  const tall = height / scale
  return {
    scale,
    stage: {
      width: width / scale,
      height: tall,
      compact,
      left: size.left,
      base: tall - size.street,
    },
  }
}

export function useStage() {
  const ref = useRef<HTMLElement>(null)
  const [size, setSize] = useState({ width: sizes.desktop.width, height: sizes.desktop.height })
  useLayoutEffect(() => {
    const el = ref.current
    if (!el || typeof ResizeObserver === 'undefined') return
    const measure = () => {
      if (el.clientWidth && el.clientHeight)
        setSize({ width: el.clientWidth, height: el.clientHeight })
    }
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(el)
    return () => observer.disconnect()
  }, [])
  return [ref, stageFor(size.width, size.height)] as const
}

/** Back to Home or Your stats, where the review was opened. */
export function leaveReview(toStats = false) {
  const { statsOpen, closeReview } = useAppStore.getState()
  if (!statsOpen && !toStats) returnFromStats()
  closeReview(toStats)
}
