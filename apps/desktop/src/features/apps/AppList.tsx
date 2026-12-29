// The apps in the channel list, each with one line of its own (#244).
import { useRef } from 'react'
import { AppIcon } from './AppIcon'
import type { InstalledApp } from './installed'
import { useAppLine } from './useAppLine'

interface RowProps {
  app: InstalledApp
  selected: boolean
  open: () => void
}

export function AppList({
  server,
  apps,
  selected,
  open,
}: {
  server: string
  apps: InstalledApp[]
  /** The app whose room shows. */
  selected?: string
  open: (app: InstalledApp) => void
}) {
  const shown = apps.filter(({ places }) => places.includes('room') || places.includes('beside'))
  if (!shown.length) return null
  return (
    <>
      <h3 className="channels-label">Apps</h3>
      {shown.map((app) => {
        const row = { app, selected: app.id === selected, open: () => open(app) }
        return app.places.includes('line') ? (
          <RowWithLine key={app.id} server={server} {...row} />
        ) : (
          <Row key={app.id} {...row} />
        )
      })}
    </>
  )
}

function RowWithLine({ server, ...row }: RowProps & { server: string }) {
  const place = useRef<HTMLDivElement>(null)
  const line = useAppLine(server, row.app, place)
  return (
    <div ref={place} className="app-row">
      <Row {...row} waits={line?.waits} says={line?.text} />
      {line?.text && (
        <p className="app-line" aria-hidden="true" dir="auto">
          {line.text}
        </p>
      )}
    </div>
  )
}

function Row({ app, selected, open, waits, says }: RowProps & { waits?: boolean; says?: string }) {
  return (
    <button
      type="button"
      className={`live-channel app-link ${selected ? 'selected' : ''}`}
      aria-current={selected ? 'page' : undefined}
      aria-description={[says, waits && 'Waiting for you'].filter(Boolean).join('. ') || undefined}
      onClick={open}
    >
      <AppIcon app={app} />
      <span className="channel-name" dir="auto">
        {app.name}
      </span>
      {waits && <span className="app-waits" />}
    </button>
  )
}
