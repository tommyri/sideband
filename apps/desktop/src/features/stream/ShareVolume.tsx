import { Volume2, VolumeX, X } from 'lucide-react'
import { useLayoutEffect, useRef, useState, type RefObject, type CSSProperties } from 'react'
import { createPortal } from 'react-dom'
import { message, viewerSound, type ShareMix, type Sound } from './api'
import './share-volume.css'

interface Props {
  label: string
  slot: RefObject<HTMLDivElement | null>
  name: string
  fail: (text: string) => void
  sound: Sound
  changed: (sound: Sound | null) => void
}

// Keep the native child clear of the controls, including in a grid or
// thumbnail strip. The whole player reserves a single row for the mix.
export function ShareVolume({ label, name, sound, fail, changed, slot }: Props) {
  const [strip, setStrip] = useState<HTMLDivElement | null>(null)
  const trigger = useRef<HTMLButtonElement>(null)
  const panel = useRef<HTMLDivElement>(null)
  const [pending, setPending] = useState<ShareMix | null>(null)
  const latest = useRef<ShareMix | null>(null)
  const mix = pending ?? sound
  const silent = sound.deafened || mix.muted || !mix.volume
  const title = name + '’s share'
  const hint = sound.deafened ? 'Deafened · All shares are silent' : 'Volume for ' + title
  // Serialize slider writes and skip intermediate values while IPC is busy.
  async function edit(patch: Partial<ShareMix>) {
    const busy = !!latest.current
    const { volume, muted, lowerDuringSpeech } = latest.current ?? sound
    latest.current = { volume, muted, lowerDuringSpeech, ...patch }
    setPending(latest.current)
    if (busy) return
    try {
      while (latest.current) {
        const sent: ShareMix = latest.current
        const result = await viewerSound(label, sent)
        if (latest.current === sent) {
          changed(result)
          break
        }
      }
    } catch (e) {
      fail(message(e))
    } finally {
      latest.current = null
      setPending(null)
    }
  }
  function close() {
    setStrip(null)
    trigger.current?.focus({ preventScroll: true })
  }
  useLayoutEffect(() => {
    const el = panel.current
    const btn = trigger.current
    if (!strip || !el || !btn) return
    el.querySelector('input')?.focus({ preventScroll: true })
    const outside = (e: Event) => {
      const target = e.target
      if (!(target instanceof Element) || btn.contains(target) || el.contains(target)) return
      // Closing the strip moves the mini player toolbar. Wait for pointer
      // activation to finish, so the clicked control stays under the pointer.
      if (e.type === 'click' || target.matches(':focus-visible')) setStrip(null)
    }
    document.addEventListener('focusin', outside, true)
    document.addEventListener('click', outside, true)
    return () => {
      document.removeEventListener('focusin', outside, true)
      document.removeEventListener('click', outside, true)
    }
  }, [strip])
  return (
    <>
      <button
        type="button"
        className="viewer-tool share-speaker"
        data-silent={silent || undefined}
        ref={trigger}
        aria-label={'Volume for ' + title}
        aria-expanded={!!strip}
        aria-haspopup="dialog"
        title={hint}
        onClick={() => setStrip(strip ? null : slot.current)}
      >
        {silent ? <VolumeX /> : <Volume2 />}
      </button>
      {strip &&
        createPortal(
          <div
            className="share-volume"
            role="dialog"
            aria-label={title}
            ref={panel}
            onKeyDown={(e) => {
              if (e.key === 'Escape') {
                e.preventDefault()
                e.stopPropagation()
                close()
              }
            }}
          >
            <input
              type="range"
              min="0"
              max="100"
              value={mix.volume}
              aria-label="Volume"
              aria-valuetext={mix.volume + '%'}
              style={{ '--level': mix.volume + '%' } as CSSProperties}
              data-muted={mix.muted || undefined}
              onChange={(e) => void edit({ volume: e.currentTarget.valueAsNumber })}
            />
            <strong>{mix.volume}%</strong>
            <button
              type="button"
              className="share-mute"
              onClick={() => void edit({ muted: !mix.muted })}
            >
              {mix.muted ? 'Unmute' : 'Mute'}
            </button>
            <label>
              <span>
                <span className="share-long">Lower sound during conversation</span>
                <span className="share-short">Lower during speech</span>
                {sound.deafened && <small>{hint}</small>}
              </span>
              <input
                className="settings-switch"
                type="checkbox"
                role="switch"
                checked={mix.lowerDuringSpeech}
                onChange={(e) => void edit({ lowerDuringSpeech: e.currentTarget.checked })}
              />
            </label>
            <button
              type="button"
              className="share-close"
              aria-label="Close volume controls"
              onClick={close}
            >
              <X size={20} />
            </button>
          </div>,
          strip,
        )}
    </>
  )
}
