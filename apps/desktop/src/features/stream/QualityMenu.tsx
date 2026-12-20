import { Check, ChevronDown, X } from 'lucide-react'
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import * as api from './api'
import { updateWatching } from './store'
import './quality.css'

interface Option<T extends string> {
  value: T
  label: string
  description: string
  disabled?: boolean
  cost?: string
  recommended?: boolean
}

function Menu<T extends string>({
  label,
  title,
  value,
  choices,
  note,
  subtitle,
  triggerText,
  fixed,
  disabled,
  choose,
}: {
  label: string
  title: string
  value: T | null
  choices: Option<T>[]
  note: string
  subtitle?: ReactNode
  triggerText?: string
  fixed?: boolean
  disabled?: boolean
  choose: (next: T) => void
}) {
  const [open, setOpen] = useState(false)
  const trigger = useRef<HTMLButtonElement>(null)
  const panel = useRef<HTMLDivElement>(null)
  const playback = !!subtitle
  const selected = choices.find((c) => c.value === value)
  function close() {
    setOpen(false)
    trigger.current?.focus({ preventScroll: true })
  }
  useLayoutEffect(() => {
    const el = panel.current
    const button = trigger.current
    if (!open || !el || !button) return
    const position = () => {
      const rect = button.getBoundingClientRect()
      const left = playback ? rect.right - el.offsetWidth : rect.left
      const top = playback ? rect.bottom + 6 : rect.top - el.offsetHeight - 8
      el.style.left = Math.max(8, Math.min(left, innerWidth - el.offsetWidth - 8)) + 'px'
      el.style.top = Math.max(8, Math.min(top, innerHeight - el.offsetHeight - 8)) + 'px'
    }
    position()
    const checked =
      el.querySelector<HTMLElement>('[aria-checked="true"]') ??
      el.querySelector<HTMLElement>('[role="menuitemradio"]:enabled')
    checked?.focus({ preventScroll: true })
    function outside(e: Event) {
      if (e.target instanceof Node && !button!.contains(e.target) && !el!.contains(e.target))
        setOpen(false)
    }
    window.addEventListener('resize', position)
    document.addEventListener('scroll', position, true)
    document.addEventListener('pointerdown', outside, true)
    document.addEventListener('focusin', outside, true)
    return () => {
      window.removeEventListener('resize', position)
      document.removeEventListener('scroll', position, true)
      document.removeEventListener('pointerdown', outside, true)
      document.removeEventListener('focusin', outside, true)
    }
  }, [open, playback])
  return (
    <div className="quality-control" data-playback={!!subtitle || undefined}>
      <button
        type="button"
        className="quality-toggle"
        aria-label={label}
        aria-haspopup={fixed ? undefined : 'menu'}
        aria-expanded={fixed ? undefined : open}
        aria-disabled={disabled || undefined}
        ref={trigger}
        title={selected?.label}
        onClick={() => {
          if (!disabled) setOpen(!open)
        }}
        onKeyDown={(e) => {
          if (!disabled && ['ArrowDown', 'ArrowUp'].includes(e.key)) {
            e.preventDefault()
            setOpen(true)
          }
        }}
      >
        <span>{triggerText ?? selected?.label ?? 'Recommended'}</span>
        {!fixed && <ChevronDown size={16} />}
      </button>
      {open && (
        <div
          className="quality-menu"
          role="menu"
          aria-label={title}
          ref={panel}
          onKeyDown={(e) => {
            if (e.key === 'Escape') {
              e.preventDefault()
              e.stopPropagation()
              close()
              return
            }
            if (!['Home', 'End', 'ArrowUp', 'ArrowDown'].includes(e.key)) return
            e.preventDefault()
            const enabled = Array.from(
              e.currentTarget.querySelectorAll<HTMLButtonElement>('[role="menuitemradio"]:enabled'),
            )
            const at = enabled.findIndex((b) => b === document.activeElement)
            const index =
              e.key === 'Home'
                ? 0
                : e.key === 'End'
                  ? enabled.length - 1
                  : (at + (e.key === 'ArrowUp' ? -1 : 1) + enabled.length) % enabled.length
            enabled[index]?.focus()
          }}
        >
          <div className="quality-heading">
            <span>{title}</span>
            {subtitle ? (
              <>
                <small>{subtitle}</small>
                <button aria-label="Close playback quality" type="button" onClick={close}>
                  <X size={16} />
                </button>
              </>
            ) : (
              <small>Target upload</small>
            )}
          </div>
          {choices.map((c) => (
            <button
              type="button"
              disabled={c.disabled}
              key={c.value}
              role="menuitemradio"
              aria-checked={value === c.value}
              tabIndex={-1}
              onClick={() => {
                close()
                if (value !== c.value) choose(c.value)
              }}
            >
              {value === c.value && <Check size={16} aria-hidden="true" />}
              <span>{c.label}</span>
              <small data-recommended={c.recommended || undefined}>{c.description}</small>
              {c.cost && <small>{c.cost}</small>}
            </button>
          ))}
          <div className="quality-note">{note}</div>
        </div>
      )}
    </div>
  )
}

const presets = [
  ['720p30', 'Lower upload', 2],
  ['1080p30', 'Everyday sharing', 4],
  ['1080p60', 'Smooth motion', 8],
  ['1440p30', 'Fine detail', 8],
  ['1440p60', 'Detail and motion', 16],
] as const

export function ShareQuality({
  quality,
  value,
  disabled,
  live,
  preparing,
  choose,
}: {
  quality?: api.Advice
  value: api.Preset | null
  disabled?: boolean
  live?: boolean
  preparing?: boolean
  choose: (value: api.Preset) => void
}) {
  const choices = presets.map(([preset, desc, mbps]) => {
    const unavailable = !quality?.available.includes(preset)
    const recommended = quality?.recommended === preset
    return {
      value: preset,
      label: api.caption(preset),
      description: unavailable ? 'Unavailable' : recommended ? 'Recommended' : desc,
      cost: mbps + ' Mb/s',
      recommended,
      disabled: unavailable,
    }
  })
  const note = choices.some((c) => c.disabled)
    ? 'Only available options can be selected.'
    : live
      ? 'Changing quality keeps your viewers connected.'
      : quality?.uploadBps
        ? (quality.recommended?.endsWith('60')
            ? 'Smooth motion fits your estimated '
            : 'Estimated upload · ') +
          Number((quality.uploadBps / 1e6).toFixed(1)) +
          (quality.recommended?.endsWith('60') ? ' Mb/s upload.' : ' Mb/s')
        : 'Upload speed is unknown. Start with the recommended quality.'
  return (
    <Menu
      label="Quality"
      title="Share quality"
      choices={choices}
      note={note}
      value={value}
      triggerText={
        live
          ? disabled
            ? 'Applying…'
            : 'Quality'
          : preparing
            ? 'Preparing…'
            : quality && !quality.available.length
              ? 'Unavailable'
              : undefined
      }
      fixed={!live && (preparing || (quality?.available.length ?? 0) <= 1)}
      disabled={disabled || !quality?.available.length || (!live && quality.available.length === 1)}
      choose={choose}
    />
  )
}

function level(r: api.Level) {
  return r.height + 'p · ' + r.fps + ' FPS'
}

export function PlaybackMenu({
  server,
  picture,
  fail,
}: {
  server: string
  picture: api.Watching & { name: string }
  fail: (msg: string) => void
}) {
  const [busy, setBusy] = useState(false)
  const { full, low, quality, received, name, label } = picture
  const actual = received && received.fps > 0 ? level(received) : 'Measuring…'
  const small = !!(low && received && picture.receivingLow)
  const sized = quality === 'auto' && picture.tileLimited
  const reduced = small && !sized && quality !== 'dataSaver'
  // A promoted tile can still show the previous rendition until the next keyframe.
  const [slow, setSlow] = useState(false)
  useEffect(() => {
    if (!reduced) return
    const timer = setTimeout(() => setSlow(true), 1500)
    return () => {
      clearTimeout(timer)
      setSlow(false)
    }
  }, [label, reduced])
  if (!full) return null
  async function choose(next: api.Playback) {
    setBusy(true)
    try {
      await api.playback(label, next)
      updateWatching(server, (items) =>
        items.map((v) => (v.label === label ? { ...v, quality: next } : v)),
      )
    } catch (e) {
      fail(api.message(e))
    } finally {
      setBusy(false)
    }
  }
  return (
    <>
      {reduced && slow && (
        <span className="quality-slow" role="status">
          <span className="desktop-note">Your connection slowed down. Retrying full quality.</span>
          <span className="compact-note">Slow connection · retrying full quality</span>
        </span>
      )}
      <span className="quality-received">{actual}</span>
      {low && (
        <Menu<api.Playback>
          label="Playback quality"
          title="Playback quality"
          subtitle={
            'Receiving ' +
            actual +
            (small && sized
              ? ' for this tile size'
              : small && quality === 'dataSaver'
                ? ' with Data saver'
                : '')
          }
          note={'Only changes how you watch ' + name + '’s screen.'}
          value={quality}
          disabled={busy}
          choose={(next) => void choose(next)}
          choices={[
            {
              value: 'auto',
              label: 'Auto',
              description: 'Adjust to picture size and connection speed.',
            },
            {
              value: 'dataSaver',
              label: 'Data saver',
              description: 'Stay at ' + level(low) + ' to use less data.',
            },
            {
              value: 'preferFull',
              label: 'Prefer full quality',
              description: 'Try ' + level(full) + ' first, even in small tiles.',
            },
          ]}
        />
      )}
    </>
  )
}
