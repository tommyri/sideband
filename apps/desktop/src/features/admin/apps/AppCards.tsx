// The apps on this server, and those that were removed not long ago.
import { useLayoutEffect, useRef, type ReactNode } from 'react'
import type { AppRole } from '../../../lib/generated/AppRole'
import type { ServerApp } from '../../../lib/generated/ServerApp'
import { AppIcon } from '../../apps/AppIcon'
import { useInstalled, type InstalledApp } from '../../apps/installed'
import { useAppFile } from '../../apps/live'
import { useAppLine } from '../../apps/useAppLine'
import { useTime } from '../../display/time'
import { Dotted } from './AppParts'
import { rolesOf, whoCanUse } from './words'

export interface CardActions {
  open: (app: ServerApp) => void
  manage: (app: ServerApp) => void
  restore: (app: ServerApp) => void
  erase: (app: ServerApp) => void
}

export function AppCards({
  server,
  apps,
  roles,
  channels,
  edited,
  nameOf,
  paused,
  choose,
  from,
  notice,
  ...actions
}: {
  server: string
  apps: ServerApp[]
  roles: AppRole[]
  channels: { id: string; name: string }[]
  /** Apps with changes here that aren't saved. */
  edited: (app: string) => boolean
  nameOf: (user: string) => string
  paused: boolean
  /** Asks for a file. */
  choose: () => void
  /** The app that someone comes back from. */
  from: string | null
  notice: ReactNode
} & CardActions) {
  const root = useRef<HTMLDivElement>(null)
  const first = useRef(from)
  useLayoutEffect(() => {
    if (first.current === null) return
    const app = [...root.current!.querySelectorAll<HTMLElement>('[data-manage]')].find(
      ({ dataset }) => dataset.manage === first.current,
    )
    const target = app ?? root.current!.querySelector<HTMLElement>('.app-list-head p')
    target?.focus({ preventScroll: !app })
  }, [])
  const here = apps.filter(({ settings }) => settings && settings.removedAt === null)
  const removed = apps.filter(({ settings }) => settings && settings.removedAt !== null)
  return (
    <div ref={root} className="app-cards">
      <header className="app-list-head">
        <p tabIndex={-1}>Each app gets a room of its own, below the channels.</p>
        {here.length > 0 && (
          <button type="button" className="button primary" disabled={paused} onClick={choose}>
            Install from a file
          </button>
        )}
      </header>
      {notice}
      {here.length > 0 && (
        <ul>
          {here.map((app) => (
            <Card
              key={app.id}
              {...{ server, app, paused, actions }}
              choices={
                edited(app.id)
                  ? ['Not saved yet']
                  : [
                      whoCanUse(rolesOf(app.settings!), roles),
                      ...channels
                        .filter(({ id }) => id === app.settings!.postChannel)
                        .map(({ name }) => `Posts in #${name}`),
                    ]
              }
              addedBy={nameOf(app.installedBy)}
            />
          ))}
        </ul>
      )}
      {removed.length > 0 && (
        <ul>
          {removed.map((app) => (
            <Removed key={app.id} {...{ app, paused, actions }} />
          ))}
        </ul>
      )}
      {!here.length && (
        <section className="app-empty">
          <h3>{removed.length ? 'No other apps' : 'No apps yet'}</h3>
          <p>
            Drop an app file here, or choose one from your computer.
            <br />
            You’ll see what it asks for before anything is installed.
          </p>
          <button type="button" className="button primary" disabled={paused} onClick={choose}>
            Choose a file
          </button>
        </section>
      )}
    </div>
  )
}

function Card({
  server,
  app,
  choices,
  addedBy,
  paused,
  actions,
}: {
  server: string
  app: ServerApp
  choices: string[]
  addedBy: string
  paused: boolean
  actions: CardActions
}) {
  const file = useAppFile(app)
  const running = useInstalled(server).find(({ id }) => id === app.id)
  return (
    <li className="app-entry" data-picture={!!file?.picture}>
      {file?.picture && <img src={file.picture} alt="" draggable={false} />}
      <div className="app-entry-about">
        <div>
          <AppIcon app={{ name: app.name, icon: file?.icon }} />
          <div>
            <h3 dir="auto">{app.name}</h3>
            {running?.places.includes('line') && <Line server={server} app={running} />}
          </div>
        </div>
        <p>
          <Dotted>{choices}</Dotted>
        </p>
        <small>
          <Dotted>{[`Version ${app.version} by ${app.author}`, `Added by ${addedBy}`]}</Dotted>
        </small>
      </div>
      <div className="app-entry-buttons">
        {app.canUse && (
          <button
            type="button"
            className="button secondary"
            aria-label={`Open ${app.name}`}
            onClick={() => actions.open(app)}
          >
            Open
          </button>
        )}
        <button
          type="button"
          className="button secondary"
          data-manage={app.id}
          aria-label={`Manage ${app.name}`}
          disabled={paused}
          onClick={() => actions.manage(app)}
        >
          Manage
        </button>
      </div>
    </li>
  )
}

/** What the app says about itself, as in the list of channels. */
function Line({ server, app }: { server: string; app: InstalledApp }) {
  const place = useRef<HTMLParagraphElement>(null)
  const line = useAppLine(server, app, place)
  return (
    <p ref={place} className="app-entry-line" dir="auto">
      {line?.text}
    </p>
  )
}

function Removed({
  app,
  paused,
  actions,
}: {
  app: ServerApp
  paused: boolean
  actions: CardActions
}) {
  const { nearDay } = useTime()
  const file = useAppFile(app)
  return (
    <li className="app-removed">
      <AppIcon app={{ name: app.name, icon: file?.icon }} />
      <div>
        <strong dir="auto">{app.name} is removed</strong>
        <p>Everything in it is deleted for good on {nearDay.format(app.settings!.deletesAt!)}.</p>
      </div>
      <button
        type="button"
        className="button secondary"
        aria-label={`Delete ${app.name} now`}
        disabled={paused}
        onClick={() => actions.erase(app)}
      >
        Delete now
      </button>
      <button
        type="button"
        className="button secondary"
        aria-label={`Bring ${app.name} back`}
        disabled={paused}
        onClick={() => actions.restore(app)}
      >
        Bring it back
      </button>
    </li>
  )
}
