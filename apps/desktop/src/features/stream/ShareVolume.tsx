import { Volume2, VolumeX, X } from 'lucide-react'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { message, popupPlayback, viewerSound, type ShareMix, type Sound } from './api'
import './share-volume.css'

interface Props {
  label: string
  primary?: string
  name: string
  fail: (text: string) => void
  sound: Sound
  changed: (sound: Sound | null) => void
}

// A detached player has no access to the main window's server snapshots.
// Read only its own mix and deafen gate. Discard polls overtaken by edits.
export function PopupVolume({
  setPaused,
  ...props
}: Pick<Props, 'label' | 'name' | 'fail'> & { setPaused: (paused: boolean) => void }) {
  const [sound, setSound] = useState<Sound | null>(null)
  const revision = useRef(0)
  const { label, fail } = props
  useEffect(() => {
    let stopped = false
    let timer: ReturnType<typeof setTimeout>
    async function poll() {
      const current = revision.current
      try {
        const next = await popupPlayback(label)
        if (stopped) return
        setPaused(next.paused)
        if (current === revision.current || next.paused) setSound(next.sound)
        timer = setTimeout(() => void poll(), 500)
      } catch (e) {
        if (!stopped) fail(message(e))
      }
    }
    void poll()
    return () => {
      stopped = true
      clearTimeout(timer)
    }
  }, [fail, label, setPaused])
  return (
    sound && (
      <ShareVolume
        {...props}
        sound={sound}
        changed={(value) => {
          revision.current++
          setSound(value)
        }}
      />
    )
  )
}

function place(panel: HTMLElement, trigger: HTMLElement) {
  const anchor = trigger.getBoundingClientRect()
  const tile = trigger.closest('.viewer-float .viewer-tile')?.getBoundingClientRect()
  const thumbnail = trigger.closest('.viewer-strip .viewer-tile')?.getBoundingClientRect()
  if (thumbnail) panel.style.width = thumbnail.width + 'px'
  const width = panel.offsetWidth
  const height = panel.offsetHeight
  let x = anchor.left - 26
  let y = anchor.bottom + 6
  if (thumbnail) x = thumbnail.left
  else if (tile) {
    if (tile.left >= width + 16) x = tile.left - width - 8
    else if (tile.right + width + 16 <= innerWidth) x = tile.right + 8
    else x = tile.left
    y = Math.min(tile.top, tile.bottom - height)
  } else if (trigger.closest('.viewer-full,.viewer-popup')) x = anchor.right - width
  panel.style.left = Math.max(8, Math.min(x, innerWidth - width - 8)) + 'px'
  panel.style.top = Math.max(8, Math.min(y, innerHeight - height - 8)) + 'px'
}

export function ShareVolume({ label, name, sound, fail, changed, primary }: Props) {
  const [open, setOpen] = useState(false)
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
    setOpen(false)
    trigger.current?.focus({ preventScroll: true })
  }
  useLayoutEffect(() => {
    const el = panel.current
    const btn = trigger.current
    if (!open || !el || !btn) return
    const position = () => place(el, btn)
    position()
    const resize = new ResizeObserver(position)
    resize.observe(el)
    resize.observe(btn.closest('.viewer-controls') ?? btn)
    el.querySelector('input')?.focus({ preventScroll: true })
    const outside = (e: Event) => {
      if (e.target instanceof Node && !btn.contains(e.target) && !el.contains(e.target))
        setOpen(false)
    }
    window.addEventListener('resize', position)
    document.addEventListener('focusin', outside, true)
    document.addEventListener('pointerdown', outside, true)
    return () => {
      resize.disconnect()
      window.removeEventListener('resize', position)
      document.removeEventListener('focusin', outside, true)
      document.removeEventListener('pointerdown', outside, true)
    }
  }, [open])
  return (
    <>
      <button
        type="button"
        className="viewer-tool share-speaker"
        data-silent={silent || undefined}
        ref={trigger}
        aria-label={'Volume for ' + title}
        aria-expanded={open}
        aria-haspopup="dialog"
        title={hint}
        onClick={() => setOpen(!open)}
      >
        {silent ? <VolumeX /> : <Volume2 />}
      </button>
      {open &&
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
            <div className="share-volume-heading">
              <strong>{title}</strong>
              <button type="button" aria-label="Close volume controls" onClick={close}>
                <X size={18} />
              </button>
            </div>
            <div className="share-volume-level">
              <button type="button" onClick={() => void edit({ muted: !mix.muted })}>
                {mix.muted ? <VolumeX size={20} /> : <Volume2 size={20} />}
                {mix.muted ? 'Unmute' : 'Mute'}
              </button>
              <span>{mix.muted ? 'Muted' : 'Volume'}</span>
              <strong>{mix.volume}%</strong>
            </div>
            <input
              type="range"
              min="0"
              max="100"
              value={mix.volume}
              aria-label="Volume"
              aria-valuetext={mix.volume + '%'}
              data-muted={mix.muted || undefined}
              onChange={(e) => void edit({ volume: e.currentTarget.valueAsNumber })}
            />
            <label>
              Lower sound during conversation
              <input
                className="settings-switch"
                type="checkbox"
                role="switch"
                checked={mix.lowerDuringSpeech}
                onChange={(e) => void edit({ lowerDuringSpeech: e.currentTarget.checked })}
              />
            </label>
            <small>
              {sound.deafened
                ? hint
                : !primary
                  ? 'Only this share changes for you.'
                  : mix.muted
                    ? 'Unmute to hear ' + name + ' alongside ' + primary + '.'
                    : name + ' stays audible while visible.'}
            </small>
          </div>,
          document.querySelector('dialog.viewer-full') ?? document.body,
        )}
    </>
  )
}
