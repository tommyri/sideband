// A message that shows an app as a card (#244). The card shows how its round is
// now, and keeps its height so that the chat doesn't jump.
import { useEffect, useLayoutEffect, useRef, type ReactNode } from 'react'
import { InstalledPlace } from './InstalledPlace'
import { roundIn, type InstalledApp } from './installed'

/** The list takes away what scrolls out of view, so the sizes are kept here. */
const sizes = new Map<string, { width: number; height: number }>()

export function AppPost({
  server,
  message,
  app,
  day,
  children,
}: {
  server: string
  message: string
  app: InstalledApp
  /** The round that the card shows. */
  day: string
  /** The words of the message, until the round is here. */
  children: ReactNode
}) {
  const { hold } = app
  useEffect(() => hold?.(day), [hold, day])
  if (!roundIn(app, day)) return children
  return <PostCard {...{ server, message, app, day }} />
}

function PostCard({
  server,
  message,
  app,
  day,
}: {
  server: string
  message: string
  app: InstalledApp
  day: string
}) {
  const root = useRef<HTMLDivElement>(null)
  const key = JSON.stringify([server, message])
  useLayoutEffect(() => {
    const place = root.current!
    const card = place.firstElementChild as HTMLElement
    const keep = () => {
      // Not rounded, or the card would grow by a part of a pixel and be measured again.
      const { width, height } = card.getBoundingClientRect()
      if (!width) return
      const old = sizes.get(key)
      if (old?.width === width) {
        if (height > old.height) old.height = height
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
      <InstalledPlace server={server} app={app} where="card" day={day} />
    </div>
  )
}
