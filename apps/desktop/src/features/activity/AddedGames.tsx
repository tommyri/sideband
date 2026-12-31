import { useEffect, useRef, useState, type FormEvent } from 'react'
import { friendlyError } from '../onboarding/validation'
import { addGame, openPrograms, removeGame, type OpenProgram, type OwnActivityView } from './api'

const fileName = (program: string) => program.split(/[\\/]/).at(-1)

/** Settings → Activity: games that no store knows, which the member names. */
export function AddedGames({
  games,
  adding,
  setAdding,
}: {
  games: OwnActivityView['addedGames']
  adding: boolean
  setAdding: (adding: boolean) => void
}) {
  const [programs, setPrograms] = useState<OpenProgram[]>()
  const [program, setProgram] = useState<OpenProgram>()
  const [name, setName] = useState('')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const add = useRef<HTMLButtonElement>(null)
  const heading = useRef<HTMLHeadingElement>(null)
  const field = useRef<HTMLInputElement>(null)
  const returning = useRef(false)
  const loaded = !!programs
  useEffect(() => {
    if (program) field.current?.select()
    else if (adding && loaded) {
      heading.current?.focus()
      heading.current?.parentElement?.scrollIntoView({ block: 'nearest' })
    } else if (!adding && returning.current) add.current?.focus()
    returning.current = adding
  }, [adding, loaded, program])

  // The buttons that keep the focus stay enabled: this ignores a second press.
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
  const look = () =>
    run(async () => {
      setPrograms(await openPrograms())
      setAdding(true)
    })
  function stop() {
    setAdding(false)
    setProgram(undefined)
    setPrograms(undefined)
    setError('')
  }
  function save(event: FormEvent) {
    event.preventDefault()
    if (!program || !name.trim()) return
    void run(async () => {
      await addGame(name, program.program)
      stop()
    })
  }
  const problem = error && (
    <p role="alert" className="form-error">
      {error}
    </p>
  )

  if (adding && program)
    return (
      <form className="activity-now" aria-labelledby="activity-name" onSubmit={save}>
        <h3 id="activity-name">What should others see?</h3>
        <label className="activity-name">
          Name of the game
          <input
            ref={field}
            value={name}
            maxLength={128}
            onChange={(event) => setName(event.target.value)}
          />
        </label>
        <p>
          Others see <b>Playing {name.trim() || '…'}</b> while {program.file} is open. The file name
          is never sent.
        </p>
        {problem}
        <div>
          <button className="button primary" disabled={busy || !name.trim()}>
            Add game
          </button>
          <button
            type="button"
            className="button secondary"
            disabled={busy}
            onClick={() => {
              setProgram(undefined)
              setError('')
            }}
          >
            Back
          </button>
        </div>
      </form>
    )
  if (adding)
    return (
      <section className="activity-now" aria-labelledby="activity-pick">
        <h3 ref={heading} tabIndex={-1} id="activity-pick">
          Which one is your game?
        </h3>
        <p>
          {programs?.length
            ? 'Start the game first. This list stays on this computer.'
            : 'No open programs found. Start the game, then look again.'}
        </p>
        {!!programs?.length && (
          <ul>
            {programs.map((open) => (
              <li key={open.program}>
                <button
                  title={open.program}
                  onClick={() => {
                    setName(open.name)
                    setProgram(open)
                  }}
                >
                  <span>{open.name}</span>
                  <small>{open.file}</small>
                </button>
              </li>
            ))}
          </ul>
        )}
        {problem}
        <div>
          <button className="button secondary" onClick={stop}>
            Cancel
          </button>
          <button className="button secondary" onClick={() => void look()}>
            Look again
          </button>
        </div>
      </section>
    )
  return (
    <section className="display-group" aria-labelledby="activity-added">
      <div className="activity-added">
        <div>
          <h3 id="activity-added">Games you added</h3>
          <p>For games Sideband doesn’t find by itself.</p>
        </div>
        <button ref={add} className="button secondary" onClick={() => void look()}>
          Add a game…
        </button>
      </div>
      {games.map((game) => (
        <div className="activity-server" key={game.program}>
          <span title={game.program}>
            {game.name}
            <small>{fileName(game.program)}</small>
          </span>
          <button
            className="button secondary"
            aria-label={`Remove ${game.name}`}
            disabled={busy}
            onClick={() =>
              void run(async () => {
                await removeGame(game.program)
                add.current?.focus()
              })
            }
          >
            Remove
          </button>
        </div>
      ))}
      {problem}
    </section>
  )
}
