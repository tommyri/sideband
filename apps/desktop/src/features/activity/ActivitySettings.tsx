import { useEffect, useRef, useState } from 'react'
import { serverName } from '../../lib/serverName'
import { useAppStore } from '../../store/app-store'
import { friendlyError } from '../onboarding/validation'
import { type Game, findGame, hideGame, shareGames, showActivityOn, useOwnActivity } from './api'
import { AddedGames } from './AddedGames'
import { listed } from './text'
import '../display/display.css'
import './activity.css'

/** Settings → Activity: who sees it, and whether it includes games. */
export function ActivitySettings() {
  const view = useOwnActivity()
  const servers = useAppStore((s) => s.servers)
  const toggle = useRef<HTMLInputElement>(null)
  const share = useRef<HTMLButtonElement>(null)
  // What others would see, while the member decides. `null` with no game open.
  const [preview, setPreview] = useState<{ game: Game | null }>()
  const [adding, setAdding] = useState(false)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const asking = !!preview
  useEffect(() => {
    if (asking) share.current?.focus()
  }, [asking])
  if (!view) return null
  const audience = listed(
    servers.filter((s) => view.servers.includes(s.id)).map((s) => serverName(s)),
  )

  async function run(action: () => Promise<void>) {
    if (busy) return
    setBusy(true)
    setError('')
    try {
      await action()
    } catch (caught) {
      setError(friendlyError(caught))
    } finally {
      setBusy(false)
    }
  }
  function decide(action?: () => Promise<void>) {
    void run(async () => {
      await action?.()
      setPreview(undefined)
      toggle.current?.focus()
    })
  }
  return (
    <div className="display-settings activity-settings">
      <section className="display-group" aria-labelledby="activity-servers">
        <h3 id="activity-servers">Show my activity on</h3>
        <p>
          Everyone on a server you turn on can see it. This covers what you type and the game you
          share.
        </p>
        {servers.map((server) =>
          server.status.kind === 'connected' ? (
            <label className="activity-server" key={server.id}>
              <span>{serverName(server)}</span>
              <input
                type="checkbox"
                role="switch"
                className="settings-switch"
                checked={view.servers.includes(server.id)}
                onChange={(event) => {
                  const { checked } = event.target
                  void run(() => showActivityOn(server.id, checked))
                }}
              />
            </label>
          ) : (
            <div className="activity-server" key={server.id}>
              <span>{serverName(server)}</span>
              <small>Connect to change this</small>
            </div>
          ),
        )}
        {!servers.length && <p>Join a server first.</p>}
      </section>
      <section className="display-group activity-games">
        <label className="display-media">
          Share the game I’m playing
          <input
            ref={toggle}
            type="checkbox"
            role="switch"
            className="settings-switch"
            aria-describedby="activity-games"
            checked={view.shareGames}
            disabled={!view.findsGames}
            onChange={(event) => {
              const { checked } = event.target
              if (checked) void run(async () => setPreview({ game: await findGame() }))
              else {
                setAdding(false)
                void run(() => shareGames(false))
              }
            }}
          />
        </label>
        <p id="activity-games">
          {view.findsGames
            ? 'Sideband finds Minecraft and games from Steam, Epic, GOG, Ubisoft, Battle.net and Xbox while they run. It does this on this computer and only sends the game’s name and how long you’ve played. An activity you set yourself is shown instead of the game.'
            : 'This works on Windows so far. You can still set an activity yourself: select your name at the bottom left.'}
        </p>
      </section>
      {preview && (
        <section className="activity-now" aria-label="What others will see">
          <p>{preview.game ? 'This is what others will see' : 'No game is open right now'}</p>
          <strong>
            {preview.game
              ? `Playing ${preview.game.name}`
              : 'When you play, others see the game’s name'}
          </strong>
          <p>{audience ? `Everyone on ${audience}` : 'Nobody yet. Turn on a server above.'}</p>
          <div>
            <button
              ref={share}
              className="button primary"
              disabled={busy}
              onClick={() => decide(() => shareGames(true, preview.game))}
            >
              Share games
            </button>
            <button className="button secondary" disabled={busy} onClick={() => decide()}>
              Cancel
            </button>
          </div>
        </section>
      )}
      {view.shareGames && view.game && !adding && (
        <section className="activity-now" aria-label="Playing now">
          <p>Playing now</p>
          <strong>{view.game.name}</strong>
          <p>
            {view.custom
              ? 'Not shown while you have set an activity yourself'
              : audience
                ? `Shown to everyone on ${audience}`
                : 'Not shown on any server'}
          </p>
          <div>
            <button
              className="button secondary"
              disabled={busy}
              onClick={() => {
                const { name } = view.game!
                decide(() => hideGame(name, true))
              }}
            >
              Hide this game
            </button>
          </div>
        </section>
      )}
      {view.findsGames && view.shareGames && (
        <AddedGames games={view.addedGames} adding={adding} setAdding={setAdding} />
      )}
      {view.hiddenGames.length > 0 && !adding && (
        <section className="display-group" aria-labelledby="activity-hidden">
          <h3 id="activity-hidden">Hidden games</h3>
          {view.hiddenGames.map((name) => (
            <div className="activity-server" key={name}>
              <span>{name}</span>
              <button
                className="button secondary"
                aria-label={`Show ${name} again`}
                disabled={busy}
                onClick={() => decide(() => hideGame(name, false))}
              >
                Show again
              </button>
            </div>
          ))}
        </section>
      )}
      {error && (
        <p role="alert" className="form-error">
          {error}
        </p>
      )}
    </div>
  )
}
