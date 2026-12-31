import { Play, Square } from 'lucide-react'
import { useEffect, useState } from 'react'
import { previewSound } from './api'
import { createPlayer } from './player'
import { SoundPacks } from './SoundPacks'
import { soundGroups, type Sound, type SoundPack } from './model'

type Props = {
  disabled?: Sound[]
  dnd: boolean
  volumeOff: boolean
  onChange: (disabled: Sound[]) => void
  pack?: string
  onPack: (pack?: string) => void
  onPackRemoved: (pack: string) => void
  onMakePack: (pack?: string) => void
}

export function SoundSettings({
  disabled = [],
  dnd,
  volumeOff,
  onChange,
  pack,
  onPack,
  onPackRemoved,
  onMakePack,
}: Props) {
  const [playing, setPlaying] = useState<Sound>()
  const [failed, setFailed] = useState(false)
  const [packs, setPacks] = useState<SoundPack[]>([])
  const chosen = packs.find((p) => p.id === pack)
  const [player] = useState(() => createPlayer<Sound>(setPlaying, () => setFailed(true)))
  // Nothing on another page can stop it.
  useEffect(() => player.stop, [player])

  function preview(sound: Sound) {
    setFailed(false)
    player.play(sound, () => previewSound(sound, chosen?.id))
  }

  const reason = dnd
    ? 'Do not disturb is on. Turn it off and save to hear previews.'
    : volumeOff
      ? 'Volume is off. Raise Master and Cue volume in Audio settings.'
      : undefined

  return (
    <section className="notification-sounds" aria-labelledby="sound-title">
      <header>
        <h3 id="sound-title">Sounds</h3>
        <span>On this device</span>
      </header>
      <SoundPacks
        packs={packs}
        setPacks={setPacks}
        chosen={chosen?.id}
        onChoose={onPack}
        onRemoved={onPackRemoved}
        onMake={onMakePack}
      />
      {failed && !reason ? (
        <p role="alert">Can’t play a preview. Check your output device in Audio settings.</p>
      ) : (
        <p>{reason ?? 'Preview any sound, even when it’s off. Volume follows Audio settings.'}</p>
      )}
      {soundGroups.map(([group, sounds]) => (
        <div className="sound-group" key={group}>
          <h4>{group}</h4>
          {sounds.map(([sound, label]) => {
            const active = playing === sound
            return (
              <div className="sound-row" key={sound}>
                <label htmlFor={'sound-' + sound}>
                  {label}
                  {chosen && !chosen.sounds.includes(sound) && <small>Plays the Wood sound</small>}
                </label>
                <button
                  type="button"
                  className="sound-preview"
                  aria-label={(active ? 'Stop ' : 'Preview ') + label}
                  disabled={!!reason}
                  data-playing={active || undefined}
                  onClick={() => (active ? player.stop() : preview(sound))}
                >
                  {active ? (
                    <Square aria-hidden size={14} fill="currentColor" />
                  ) : (
                    <Play aria-hidden size={14} fill="currentColor" />
                  )}
                  {active ? 'Stop' : 'Preview'}
                </button>
                <input
                  type="checkbox"
                  role="switch"
                  className="settings-switch"
                  id={'sound-' + sound}
                  checked={!disabled.includes(sound)}
                  onChange={(e) =>
                    onChange(
                      e.target.checked ? disabled.filter((k) => k !== sound) : [...disabled, sound],
                    )
                  }
                />
              </div>
            )
          })}
        </div>
      ))}
    </section>
  )
}
