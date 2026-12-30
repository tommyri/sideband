// Tabs in an app (#244). The app gives every tab at once, and which one shows
// is this member's own choice. The app isn't told.
import { useId, useState, type KeyboardEvent, type ReactNode } from 'react'

export function AppTabs({
  labels,
  start,
  end,
  children,
}: {
  labels: string[]
  /** What stands before the tabs. */
  start: ReactNode
  /** What stands at the other end of the bar. */
  end: ReactNode
  /** Draws the tab that shows. */
  children: (index: number) => ReactNode
}) {
  const [chosen, setChosen] = useState('')
  const id = useId()
  // An app can take a tab away.
  const now = Math.max(0, labels.indexOf(chosen))
  const keys = (event: KeyboardEvent) => {
    const last = labels.length - 1
    const next = {
      ArrowLeft: now ? now - 1 : last,
      ArrowRight: now < last ? now + 1 : 0,
      Home: 0,
      End: last,
    }[event.key]
    if (next === undefined) return
    event.preventDefault()
    event.stopPropagation()
    setChosen(labels[next]!)
    document.getElementById(`${id}${next}`)?.focus()
  }
  return (
    <div className="app-tabs">
      <div className="app-bar">
        {start}
        {/* One tab leaves nothing to choose. */}
        <div role="tablist" hidden={labels.length < 2} onKeyDown={keys}>
          {labels.map((label, index) => (
            <button
              key={label}
              type="button"
              role="tab"
              id={`${id}${index}`}
              aria-selected={index === now}
              aria-controls={`${id}panel`}
              tabIndex={index === now ? 0 : -1}
              dir="auto"
              onClick={() => setChosen(label)}
            >
              {label}
            </button>
          ))}
        </div>
        {end}
      </div>
      <div
        // Each tab starts at its own top, with nothing left of the one before.
        key={labels[now]}
        role="tabpanel"
        id={`${id}panel`}
        aria-labelledby={`${id}${now}`}
        className="app-parts card-parts"
      >
        {children(now)}
      </div>
    </div>
  )
}
