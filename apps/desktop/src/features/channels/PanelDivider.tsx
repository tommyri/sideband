import { useLayoutEffect, useRef, useState } from 'react'
import { savePanelWidth } from './panelWidth'
import './panel-divider.css'

export function PanelDivider({
  edge,
  label,
  storageKey,
  width,
  min,
  max,
  onWidth,
}: {
  edge: 'left' | 'right'
  label: string
  storageKey: string
  width: number
  min: number
  max: number
  onWidth: (width: number) => void
}) {
  const separator = useRef<HTMLDivElement>(null)
  const [measured, setMeasured] = useState<number>()
  useLayoutEffect(() => {
    const pane = separator.current?.parentElement
    if (!pane || typeof ResizeObserver === 'undefined') return
    const observer = new ResizeObserver(() => {
      const current = Math.round(pane.getBoundingClientRect().width)
      if (current) setMeasured(current)
    })
    observer.observe(pane)
    return () => observer.disconnect()
  }, [])
  const drag = useRef<{ id: number; x: number; start: number; last: number } | null>(null)
  const direction = edge === 'right' ? 1 : -1
  const clamp = (value: number) => Math.min(max, Math.max(min, Math.round(value)))
  // CSS may fit a wide saved preference into a smaller window. Resize from
  // the *visible* edge without persisting that fit on an ordinary resize.
  const actual = (el: HTMLElement) => el.parentElement?.getBoundingClientRect().width || width
  return (
    <div
      ref={separator}
      className="panel-divider"
      data-edge={edge}
      role="separator"
      aria-label={label + ' width'}
      aria-orientation="vertical"
      aria-valuenow={measured ?? width}
      aria-valuemin={min}
      aria-valuemax={max}
      aria-valuetext={(measured ?? width) + ' pixels'}
      tabIndex={0}
      onKeyDown={(event) => {
        const step = event.shiftKey ? 40 : 10
        const from = actual(event.currentTarget)
        const options = {
          ArrowLeft: from - step * direction,
          ArrowRight: from + step * direction,
          Home: min,
          End: max,
        }
        if (!Object.hasOwn(options, event.key)) return
        event.preventDefault()
        const next = clamp(options[event.key as keyof typeof options])
        onWidth(next)
        savePanelWidth(storageKey, next)
      }}
      onPointerDown={(event) => {
        if (event.button !== 0 || drag.current) return
        event.currentTarget.setPointerCapture(event.pointerId)
        drag.current = {
          id: event.pointerId,
          x: event.clientX,
          start: actual(event.currentTarget),
          last: width,
        }
      }}
      onPointerMove={(event) => {
        const grip = drag.current
        if (grip?.id !== event.pointerId) return
        grip.last = clamp(grip.start + (event.clientX - grip.x) * direction)
        onWidth(grip.last)
      }}
      onLostPointerCapture={(event) => {
        if (drag.current?.id !== event.pointerId) return
        savePanelWidth(storageKey, drag.current.last)
        drag.current = null
      }}
    />
  )
}
