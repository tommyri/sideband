import { Gamepad2 } from 'lucide-react'
import { useEffect, useId, useRef, useState } from 'react'
import { serverName } from '../../lib/serverName'
import { useAppStore } from '../../store/app-store'
import { friendlyError } from '../onboarding/validation'
import { useTime } from '../display/time'
import { useVoiceStore } from '../voice/store'
import { clearActivity, hideGame, setActivity, shareGames, useOwnActivity } from './api'
import { activityText, clearing, clearsAt, listed, played, type Clears } from './text'
import './activity.css'

/** The longest activity a server takes. */
export const MAX_ACTIVITY = 128

/** Setting and clearing your own activity, in the profile menu. */
export function OwnActivity({ server }: { server: string }) {
  const view = useOwnActivity()
  const servers = useAppStore((s) => s.servers)
  const connected = servers.filter((s) => s.status.kind === 'connected')
  const shown = useVoiceStore((s) => {
    const room = s.views[server]
    return room?.members.find((m) => m.id === room.ownUserId)
  })
  const time = useTime()
  const [now] = useState(() => Date.now())
  const id = useId()
  const input = useRef<HTMLInputElement>(null)
  const status = useRef<HTMLDivElement>(null)
  // What the member is writing. Absent until they start.
  const [text, setText] = useState<string>()
  const [clears, setClears] = useState<Clears>('today')
  const [audience, setAudience] = useState<string[]>()
  const [choosing, setChoosing] = useState(false)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  // What this computer just ended. Members still see it for a moment.
  const [ended, setEnded] = useState<string>()
  // Where focus goes once the control that had it is gone.
  const [focus, setFocus] = useState<{ to: 'input' | 'status' }>()
  useEffect(() => {
    if (!focus) return
    const target = focus.to === 'input' ? input : status
    target.current?.focus()
  }, [focus])
  if (!view) return null

  const { custom, game } = view
  const writing = text !== undefined
  // The first activity shows where the member is now.
  const on = audience ?? (view.servers.length ? view.servers : [server])
  const names = (ids: string[]) =>
    listed(connected.filter((s) => ids.includes(s.id)).map((s) => serverName(s)))
  const where = view.servers.length ? `Shown on ${names(view.servers)}` : 'Not shown on any server'
  const elsewhere = !custom && !game && !!shown?.activity && shown.activity !== ended

  async function run(action: () => Promise<void>, next: 'input' | 'status') {
    if (busy) return
    setBusy(true)
    setError('')
    setEnded(custom?.text ?? game?.name)
    try {
      await action()
      stop()
      setFocus({ to: next })
    } catch (caught) {
      setError(friendlyError(caught))
    } finally {
      setBusy(false)
    }
  }
  function stop() {
    setText(undefined)
    setClears('today')
    setAudience(undefined)
    setChoosing(false)
    setError('')
  }
  function write(value: string, until: Clears) {
    setText(value)
    setClears(until)
    setFocus({ to: 'input' })
  }
  const save = (value: string, until: Clears) =>
    void run(() => setActivity(value, until, clearsAt(until), on), 'status')

  const until = !custom
    ? ''
    : custom.until === null
      ? 'Until you clear it'
      : custom.clears === 'today'
        ? 'Clears tonight'
        : `Clears at ${time.clock.format(custom.until)}`
  const playing = game && played(game.since, now)
  return (
    <form
      className="own-activity"
      aria-label="Your activity"
      onSubmit={(event) => {
        event.preventDefault()
        if (text?.trim() && on.length) save(text, clears)
      }}
    >
      {!writing && (custom || game || elsewhere) && (
        <div className="own-activity-status" ref={status} tabIndex={-1}>
          {custom ? (
            <strong>{custom.text}</strong>
          ) : game ? (
            <strong className="playing">
              <Gamepad2 size={16} aria-hidden="true" />
              <span>Playing {game.name}</span>
            </strong>
          ) : (
            <strong>{shown && activityText(shown)}</strong>
          )}
          <span>
            {elsewhere
              ? 'From another computer. Clear it there.'
              : [custom ? until : playing && `For ${playing}`, where].filter(Boolean).join(' · ')}
          </span>
        </div>
      )}
      {!writing && custom && (
        <div className="own-activity-actions">
          <button
            type="button"
            className="button secondary"
            disabled={busy}
            onClick={() => write(custom.text, custom.clears)}
          >
            Edit
          </button>
          <button
            type="button"
            className="button secondary"
            disabled={busy}
            onClick={() => void run(clearActivity, 'input')}
          >
            Clear
          </button>
        </div>
      )}
      {!writing && !custom && game && (
        <div className="own-activity-actions">
          <button
            type="button"
            className="button secondary"
            disabled={busy}
            onClick={() => void run(() => hideGame(game.name, true), 'input')}
          >
            Hide this game
          </button>
          <button
            type="button"
            className="button secondary"
            disabled={busy}
            onClick={() => void run(() => shareGames(false), 'input')}
          >
            Stop sharing
          </button>
        </div>
      )}
      {(writing || !custom) && (
        <input
          ref={input}
          aria-label="What are you doing?"
          placeholder={game && !writing ? 'Say something else instead' : 'What are you doing?'}
          maxLength={MAX_ACTIVITY}
          autoComplete="off"
          value={text ?? ''}
          readOnly={busy}
          onChange={(event) => (event.target.value || writing ? setText(event.target.value) : null)}
        />
      )}
      {!writing && !custom && !game && view.recent.length > 0 && (
        <div className="own-activity-recent" role="group" aria-labelledby={id}>
          <span id={id}>Recent</span>
          {view.recent.map((recent) => (
            <button
              key={recent.text}
              type="button"
              disabled={busy}
              onClick={() =>
                // With no server turned on, let the member see where it goes.
                view.servers.length
                  ? save(recent.text, recent.clears)
                  : write(recent.text, recent.clears)
              }
            >
              <span>{recent.text}</span>
              <small>{clearing[recent.clears]}</small>
            </button>
          ))}
        </div>
      )}
      {writing && (
        <>
          <label className="own-activity-row">
            Clears
            <select
              value={clears}
              disabled={busy}
              onChange={(event) => setClears(event.target.value as Clears)}
            >
              {Object.entries(clearing).map(([key, label]) => (
                <option key={key} value={key}>
                  {label}
                </option>
              ))}
            </select>
          </label>
          <div className="own-activity-row">
            <span>{on.length ? `Shown on ${names(on)}` : 'Choose a server to show it on'}</span>
            <button
              type="button"
              className="own-activity-change"
              aria-expanded={choosing}
              onClick={() => setChoosing(!choosing)}
            >
              {choosing ? 'Done' : 'Change'}
            </button>
          </div>
          {choosing && (
            <div className="own-activity-servers">
              {connected.map((s) => (
                <label key={s.id}>
                  <span>{serverName(s)}</span>
                  <input
                    type="checkbox"
                    role="switch"
                    className="settings-switch"
                    checked={on.includes(s.id)}
                    disabled={busy}
                    onChange={(event) =>
                      setAudience(
                        event.target.checked ? [...on, s.id] : on.filter((id) => id !== s.id),
                      )
                    }
                  />
                </label>
              ))}
              <p>Everyone on these servers can see it.</p>
            </div>
          )}
          <div className="own-activity-actions">
            <button
              type="button"
              className="button secondary"
              disabled={busy}
              onClick={() => {
                stop()
                setFocus({ to: custom ? 'status' : 'input' })
              }}
            >
              Cancel
            </button>
            <button className="button primary" disabled={busy || !text.trim() || !on.length}>
              Set activity
            </button>
          </div>
        </>
      )}
      {error && <p role="alert">{error}</p>}
    </form>
  )
}
