// A message that shows an app as a card (#244). The card shows how things are
// now, and keeps its height so that the chat doesn't jump.
import { useEffectEvent, useLayoutEffect, useRef } from 'react'
import { InstalledPlace } from './InstalledPlace'
import type { InstalledApp } from './installed'

/** The list takes away what scrolls out of view, so the sizes are kept here. */
const sizes = new Map<string, { width: number; height: number }>()

export function AppPost({
  server,
  message,
  app,
  onGrow,
}: {
  server: string
  message: string
  app: InstalledApp
  /** It got higher, as when it draws for the first time. */
  onGrow: () => void
}) {
  const root = useRef<HTMLDivElement>(null)
  const key = JSON.stringify([server, message])
  const grew = useEffectEvent(onGrow)
  useLayoutEffect(() => {
    const place = root.current!
    const card = place.firstElementChild as HTMLElement
    const keep = () => {
      // Not rounded, or the card would grow by a part of a pixel and be measured again.
      const { width, height } = card.getBoundingClientRect()
      if (!width) return
      const old = sizes.get(key)
      if (old?.width === width) {
        if (height > old.height) {
          old.height = height
          grew()
        }
      } else {
        // Another width gives another height, so start over.
        place.style.minHeight = ''
        sizes.set(key, { width, height: card.getBoundingClientRect().height })
      }
      // An app that hasn't drawn yet, or takes away a button, keeps its room.
      place.style.minHeight = `${sizes.get(key)!.height}px`
    }
    keep()
    const observer = new ResizeObserver(keep)
    observer.observe(card)
    return () => observer.disconnect()
  }, [key])
  return (
    <div ref={root} className="app-post" role="group" aria-label={`Card from ${app.name}`}>
      <InstalledPlace server={server} app={app} where="card" />
    </div>
  )
}
