import { Pencil, Plus, Trash2, Upload } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { installSoundPack, removeSoundPack, soundPacks } from './api'
import { soundCount, type SoundPack } from './model'

type Props = {
  packs: SoundPack[]
  setPacks: (packs: SoundPack[]) => void
  chosen?: string
  onChoose: (pack?: string) => void
  /** The pack is gone, also from what is saved. */
  onRemoved: (pack: string) => void
  /** Make a pack, or change one that was made here. */
  onMake: (pack?: string) => void
}

const message = (e: unknown) =>
  e && typeof e === 'object' && 'message' in e ? String(e.message) : String(e)

/** Installing and removing apply at once. The choice waits for Save. */
export function SoundPacks({ packs, setPacks, chosen, onChoose, onRemoved, onMake }: Props) {
  const [removing, setRemoving] = useState<string>()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [status, setStatus] = useState('')
  const install = useRef<HTMLButtonElement>(null)
  /** Where focus goes once the button it was on is gone. */
  const focus = useRef<string>(undefined)

  useEffect(() => {
    if (!focus.current || busy) return
    const target = focus.current === 'install' ? install.current : null
    ;(target ?? document.getElementById(focus.current))?.focus()
    focus.current = undefined
  })

  useEffect(() => {
    let live = true
    soundPacks()
      .then((found) => live && setPacks(found))
      .catch((e) => live && setError(message(e)))
    return () => {
      live = false
    }
  }, [setPacks])

  async function run(work: () => Promise<void>) {
    if (busy) return
    setBusy(true)
    setError('')
    setStatus('')
    try {
      await work()
    } catch (e) {
      setError(message(e))
    } finally {
      setBusy(false)
    }
  }
  const add = () =>
    run(async () => {
      const pack = await installSoundPack()
      if (!pack) return
      setPacks([...packs.filter((p) => p.id !== pack.id), pack])
      onChoose(pack.id)
      setStatus(`${pack.name} is installed. Listen below, then save to use it.`)
    })
  const remove = (pack: SoundPack) =>
    run(async () => {
      await removeSoundPack(pack.id)
      setPacks(packs.filter((p) => p.id !== pack.id))
      onRemoved(pack.id)
      setRemoving(undefined)
      setStatus(`${pack.name} is removed.`)
      focus.current = 'install'
    })

  const row = (id: string | undefined, name: string, detail: string, pack?: SoundPack) => (
    <div className="sound-pack" key={id ?? 'wood'}>
      <label>
        <input
          type="radio"
          name="sound-pack"
          checked={chosen === id}
          onChange={() => onChoose(id)}
        />
        <span>
          {removing && removing === id ? `Remove ${name}?` : name}
          <small>{detail}</small>
        </span>
      </label>
      {pack &&
        (removing === id ? (
          <div className="sound-pack-actions">
            <button
              type="button"
              className="button secondary"
              onClick={() => {
                setRemoving(undefined)
                focus.current = 'remove-' + id
              }}
            >
              Keep
            </button>
            <button
              type="button"
              autoFocus
              className="button primary danger"
              onClick={() => void remove(pack)}
            >
              Remove
            </button>
          </div>
        ) : (
          <>
            {pack.mine && (
              <button
                type="button"
                className="icon-button"
                id={'change-' + id}
                aria-label={'Change ' + name}
                onClick={() => onMake(id)}
              >
                <Pencil aria-hidden size={16} />
              </button>
            )}
            <button
              type="button"
              className="icon-button"
              id={'remove-' + id}
              aria-label={'Remove ' + name}
              onClick={() => setRemoving(id)}
            >
              <Trash2 aria-hidden size={16} />
            </button>
          </>
        ))}
    </div>
  )

  return (
    <div className="sound-packs">
      <div className="sound-pack-list" role="radiogroup" aria-label="Sound pack">
        {row(undefined, 'Wood', 'Comes with Sideband')}
        {packs.map((pack) =>
          row(
            pack.id,
            pack.name,
            [pack.author && `By ${pack.author}`, `${pack.sounds.length} of ${soundCount} sounds`]
              .filter(Boolean)
              .join(' · '),
            pack,
          ),
        )}
      </div>
      <button
        ref={install}
        type="button"
        className="button secondary"
        disabled={busy}
        onClick={() => void add()}
      >
        <Upload aria-hidden size={16} /> Install a sound pack
      </button>
      <button
        type="button"
        id="make-sound-pack"
        className="button secondary"
        disabled={busy}
        onClick={() => onMake()}
      >
        <Plus aria-hidden size={16} /> Make your own
      </button>
      {error ? (
        <p role="alert">{error}</p>
      ) : (
        <p role="status">{status || 'Opens Sideband and TeamSpeak 3 sound packs.'}</p>
      )}
    </div>
  )
}
