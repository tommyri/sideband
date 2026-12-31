import { ArrowLeft, Music, Play, Square } from 'lucide-react'
import { Fragment, useEffect, useRef, useState, type DragEvent } from 'react'
import { useStore } from 'zustand'
import { soundGroups, type Sound, type SoundPack } from '../model'
import { PartPicker } from './PartPicker'
import { lengthOf } from './model'
import { createMaker } from './store'
import './maker.css'

const ACCEPT = '.mp3,.wav,.m4a,.ogg,.opus,.flac'

type Props = {
  /** The installed pack to change, or null to make a new one. */
  pack: string | null
  onClose: () => void
  onSaved: (pack: SoundPack) => void
}

export function SoundPackMaker({ pack, onClose, onSaved }: Props) {
  const [maker] = useState(() => createMaker(pack))
  const { draft, name, author, sources, editing, playing, saving, busy, error, status } = useStore(
    maker.store,
  )
  const [asking, setAsking] = useState(false)
  const [over, setOver] = useState<string>()
  const input = useRef<HTMLInputElement>(null)
  const inputFor = useRef<Sound>(undefined)

  useEffect(() => {
    void maker.open()
    document.querySelector<HTMLElement>('.settings-content h2[tabindex]')?.focus()
    return () => maker.close()
  }, [maker])

  function choose(cue?: Sound) {
    inputFor.current = cue
    input.current!.multiple = !cue
    input.current!.click()
  }
  const focusLater = (id: string) =>
    requestAnimationFrame(() => document.getElementById(id)?.focus())
  const of = (cue: Sound) => sources.find((source) => source.cue === cue && !source.error)

  const dropOn = (key: string, cue?: Sound) => ({
    onDragOver: (event: DragEvent) => {
      if (!event.dataTransfer.types.includes('Files')) return
      event.preventDefault()
      event.stopPropagation()
      setOver(key)
    },
    onDragLeave: () => setOver(undefined),
    onDrop: (event: DragEvent) => {
      event.preventDefault()
      event.stopPropagation()
      setOver(undefined)
      if (!busy) maker.add([...event.dataTransfer.files], cue)
    },
  })

  const waiting = sources.filter((source) => !source.cue || source.error)
  const reading = sources.some((source) => !source.done && !source.error)
  const count = Object.keys(draft?.sounds ?? {}).length
  const free = soundGroups.map(
    ([group, sounds]) =>
      [group, sounds.filter(([cue]) => !draft?.sounds[cue] && !of(cue))] as const,
  )
  const hear = (cue: Sound) => (playing === cue ? maker.stop() : maker.listen(cue))
  const playIcon = (key: Sound | number) =>
    playing === key ? (
      <Square aria-hidden size={14} fill="currentColor" />
    ) : (
      <Play aria-hidden size={14} fill="currentColor" />
    )

  return (
    <section className="notification-settings settings-form sound-maker" {...dropOn('page')}>
      <div className="notification-body">
        <div className="maker-top">
          <button type="button" className="button secondary" onClick={onClose} disabled={busy}>
            <ArrowLeft aria-hidden size={16} /> Notifications
          </button>
          {draft?.started &&
            (asking ? (
              <span className="maker-ask">
                Discard this draft?
                <button type="button" className="button secondary" onClick={() => setAsking(false)}>
                  Keep
                </button>
                <button
                  type="button"
                  autoFocus
                  className="button primary danger"
                  onClick={() => void maker.discard(onClose)}
                >
                  Discard
                </button>
              </span>
            ) : (
              <button type="button" className="button secondary" onClick={() => setAsking(true)}>
                Discard draft
              </button>
            ))}
        </div>
        <fieldset disabled={!draft || busy}>
          <div className="maker-names">
            <label>
              Name
              <input
                value={name}
                maxLength={50}
                onChange={(event) => maker.type({ name: event.target.value })}
                onBlur={maker.keepNames}
              />
            </label>
            <label>
              Made by
              <input
                value={author}
                maxLength={50}
                onChange={(event) => maker.type({ author: event.target.value })}
                onBlur={maker.keepNames}
              />
            </label>
          </div>
          <div className="maker-drop" data-over={over === 'page' || undefined}>
            <Music aria-hidden size={24} />
            <div>
              <strong>Drop audio files here</strong>
              <small>MP3, WAV, M4A, Ogg or FLAC. Sounds you leave out play Wood.</small>
            </div>
            <button type="button" className="button secondary" onClick={() => choose()}>
              Choose files
            </button>
          </div>
          <input
            ref={input}
            type="file"
            hidden
            multiple
            accept={ACCEPT}
            aria-label="Audio files"
            onChange={(event) => {
              maker.add([...(event.target.files ?? [])], inputFor.current)
              event.target.value = ''
            }}
          />
          {waiting.length > 0 && (
            <div className="maker-waiting" role="group" aria-labelledby="maker-waiting">
              <strong id="maker-waiting">
                {waiting.length === 1
                  ? '1 file needs a look'
                  : `${waiting.length} files need a look`}
              </strong>
              {waiting.map((source) => (
                <div className="maker-row" key={source.id}>
                  <span className="maker-name">
                    {source.file.name}
                    {source.error ? (
                      <small role="alert">{source.error}</small>
                    ) : (
                      <small>{source.length ? lengthOf(source.length) : 'Reading…'}</small>
                    )}
                  </span>
                  {source.error ? (
                    <button
                      type="button"
                      className="button secondary"
                      aria-label={'Dismiss ' + source.file.name}
                      onClick={() => void maker.drop(source.id)}
                    >
                      Dismiss
                    </button>
                  ) : (
                    <>
                      <button
                        type="button"
                        className="icon-button"
                        aria-label={(playing === source.id ? 'Stop ' : 'Play ') + source.file.name}
                        disabled={!source.part}
                        data-playing={playing === source.id || undefined}
                        onClick={() =>
                          playing === source.id ? maker.stop() : maker.listenTo(source)
                        }
                      >
                        {playIcon(source.id)}
                      </button>
                      <select
                        aria-label={'Use ' + source.file.name + ' for'}
                        value=""
                        onChange={(event) => {
                          if (event.target.value === 'drop') void maker.drop(source.id)
                          else maker.place(source.id, event.target.value as Sound)
                        }}
                      >
                        <option value="" disabled>
                          Use for…
                        </option>
                        {free.map(
                          ([group, sounds]) =>
                            sounds.length > 0 && (
                              <optgroup key={group} label={group}>
                                {sounds.map(([cue, label]) => (
                                  <option key={cue} value={cue}>
                                    {label}
                                  </option>
                                ))}
                              </optgroup>
                            ),
                        )}
                        <option value="drop">Don’t use it</option>
                      </select>
                    </>
                  )}
                </div>
              ))}
            </div>
          )}
          {soundGroups.map(([group, sounds]) => (
            <Fragment key={group}>
              <h3>{group}</h3>
              {sounds.map(([cue, label]) => {
                const source = of(cue)
                const sound = draft?.sounds[cue]
                const open = editing === cue
                return (
                  <div
                    key={cue}
                    className="maker-sound"
                    data-over={over === cue || undefined}
                    {...dropOn(cue, cue)}
                  >
                    <div className="maker-row">
                      <span className="maker-name">
                        {label}
                        <small>
                          {source && !source.part
                            ? `Reading ${source.file.name}…`
                            : sound
                              ? [
                                  sound.file,
                                  source && source.length > sound.length + 0.1
                                    ? `plays ${lengthOf(sound.length)} of ${lengthOf(source.length)}`
                                    : lengthOf(sound.length),
                                ]
                                  .filter(Boolean)
                                  .join(' · ')
                              : source
                                ? source.file.name
                                : 'Plays the Wood sound'}
                        </small>
                      </span>
                      {sound || source ? (
                        <>
                          <button
                            type="button"
                            className="button secondary maker-play"
                            aria-label={(playing === cue ? 'Stop ' : 'Preview ') + label}
                            data-playing={playing === cue || undefined}
                            disabled={!sound && !source?.part}
                            onClick={() => hear(cue)}
                          >
                            {playIcon(cue)}
                            <span>{playing === cue ? 'Stop' : 'Preview'}</span>
                          </button>
                          <button
                            type="button"
                            id={'edit-' + cue}
                            className="button secondary"
                            aria-label={'Edit ' + label}
                            aria-expanded={open}
                            onClick={() => maker.edit(open ? undefined : cue)}
                          >
                            Edit
                          </button>
                        </>
                      ) : (
                        <button
                          type="button"
                          id={'sound-file-' + cue}
                          className="button secondary"
                          aria-label={'Choose a file for ' + label}
                          onClick={() => choose(cue)}
                        >
                          Choose file
                        </button>
                      )}
                    </div>
                    {open && (sound || source) && (
                      <div className="maker-edit">
                        {source?.part ? (
                          <PartPicker
                            wave={source.wave}
                            length={source.length}
                            read={source.done ? 1 : source.read / source.length}
                            part={source.part}
                            onChange={(part) => maker.choose(source.id, part)}
                            onDone={() => maker.commit(source.id)}
                          >
                            <button
                              type="button"
                              className="button secondary maker-listen"
                              data-playing={playing === cue || undefined}
                              onClick={() => hear(cue)}
                            >
                              {playIcon(cue)} {playing === cue ? 'Stop' : 'Listen'}
                            </button>
                          </PartPicker>
                        ) : (
                          <p>
                            {source
                              ? 'Reading the file…'
                              : 'To play another part of the file, choose the file again.'}
                          </p>
                        )}
                        <div className="maker-edit-actions">
                          <button
                            type="button"
                            className="button secondary"
                            onClick={() => choose(cue)}
                          >
                            Replace file
                          </button>
                          <button
                            type="button"
                            className="button secondary"
                            onClick={() => {
                              maker.remove(cue)
                              focusLater('sound-file-' + cue)
                            }}
                          >
                            {source && !source.done ? 'Cancel' : 'Remove'}
                          </button>
                          <button
                            type="button"
                            className="button secondary"
                            onClick={() => {
                              maker.edit()
                              document.getElementById('edit-' + cue)?.focus()
                            }}
                          >
                            Done
                          </button>
                        </div>
                      </div>
                    )}
                  </div>
                )
              })}
            </Fragment>
          ))}
        </fieldset>
      </div>
      <footer>
        {error ? (
          <p role="alert" className="form-error">
            {error}
          </p>
        ) : (
          <p role="status">
            {status ||
              (saving
                ? 'Saving…'
                : reading
                  ? 'Reading…'
                  : draft?.started
                    ? 'Draft saved'
                    : 'Add at least one sound')}
          </p>
        )}
        <button
          type="button"
          className="button secondary"
          disabled={busy || !count || !name.trim()}
          onClick={() => void maker.share()}
        >
          Share as file
        </button>
        <button
          type="button"
          className="button primary"
          disabled={busy || !count || !name.trim()}
          onClick={() => void maker.save(onSaved)}
        >
          Save and use
        </button>
      </footer>
    </section>
  )
}
