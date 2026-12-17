import { useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import {
  ArrowLeft,
  ChevronDown,
  ExternalLink,
  GripVertical,
  LayoutGrid,
  Maximize,
  Minimize,
  Pause,
  SquareSquare,
  X,
} from 'lucide-react'
import type { MemberView } from '../../lib/generated/MemberView'
import { useVoiceStore } from '../voice/store'
import { control, message, type Watching, type ViewerAction } from './api'
import { locateViewer, updateWatching, useStreams } from './store'
import { useVideoLayout } from './useVideoLayout'
import './viewer.css'
import { PopupVolume, ShareVolume } from './ShareVolume'
import { PlaybackMenu } from './QualityMenu'

type Picture = Watching & { name: string; channel: string }
type Corner = { left: boolean; top: boolean }

function Tool({
  label,
  children,
  action,
  kind,
}: {
  label: string
  children: ReactNode
  action: () => void
  kind?: string
}) {
  return (
    <button
      type="button"
      className="viewer-tool"
      data-tool={kind}
      aria-label={label}
      title={label}
      onClick={action}
    >
      {children}
    </button>
  )
}

function PrivacySlate() {
  return (
    <span className="privacy-slate" role="status">
      <Pause size={20} fill="currentColor" aria-hidden="true" />
      Sharing paused
    </span>
  )
}

function Video({ picture }: { picture: Picture }) {
  const paused = picture.state === 'private'
  const waiting = picture.state === 'reconnecting'
  return (
    <div
      className="viewer-picture"
      role="img"
      aria-label={picture.name + '’s screen' + (paused ? ', sharing paused' : '')}
      data-picture={picture.label}
      data-waiting={paused || waiting || undefined}
    >
      {paused && <PrivacySlate />}
      {waiting && <span role="status">Reconnecting to {picture.name}’s screen…</span>}
    </div>
  )
}

function Grip({ move }: { move: (fn: (c: Corner) => Corner) => void }) {
  const start = useRef<{ x: number; y: number } | null>(null)
  return (
    <button
      type="button"
      aria-label="Move mini player"
      title="Drag or use arrow keys to move"
      className="viewer-grip"
      onKeyDown={(e) => {
        if (!['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight'].includes(e.key)) return
        e.preventDefault()
        const key = e.key
        move((c) => ({
          left: key === 'ArrowLeft' || (key !== 'ArrowRight' && c.left),
          top: key === 'ArrowUp' || (key !== 'ArrowDown' && c.top),
        }))
      }}
      onPointerDown={(e) => {
        if (e.button !== 0) return
        e.currentTarget.setPointerCapture(e.pointerId)
        start.current = { x: e.clientX, y: e.clientY }
      }}
      onPointerMove={(e) => {
        const pos = start.current
        const tile = e.currentTarget.closest<HTMLElement>('.viewer-tile')
        const area = tile?.parentElement
        if (!pos || !area || !tile) return
        const clamp = (value: number, limit: number, reverse: boolean) =>
          reverse ? Math.max(-limit, Math.min(0, value)) : Math.min(limit, Math.max(0, value))
        const x = clamp(
          e.clientX - pos.x,
          area.clientWidth - tile.clientWidth,
          !area.hasAttribute('data-left'),
        )
        const y = clamp(
          e.clientY - pos.y,
          area.clientHeight - tile.clientHeight,
          !area.hasAttribute('data-top'),
        )
        tile.style.translate = x + 'px ' + y + 'px'
      }}
      onLostPointerCapture={(e) => {
        const tile = e.currentTarget.closest<HTMLElement>('.viewer-tile')
        if (!tile || !start.current) return
        start.current = null
        const bounds = tile.parentElement!.getBoundingClientRect()
        const rect = tile.getBoundingClientRect()
        tile.style.translate = ''
        move(() => ({
          left: rect.left + rect.width / 2 < bounds.left + bounds.width / 2,
          top: rect.top + rect.height / 2 < bounds.top + bounds.height / 2,
        }))
      }}
    >
      <GripVertical />
    </button>
  )
}

function Chooser({
  pictures,
  selected,
  choose,
}: {
  pictures: Picture[]
  selected: Picture
  choose: (label: string) => void
}) {
  const [open, setOpen] = useState(false)
  const button = useRef<HTMLButtonElement>(null)
  const menu = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    if (!open) return
    menu.current?.querySelector<HTMLElement>('[aria-checked="true"]')?.focus()
    function outside(e: PointerEvent) {
      if (e.target instanceof Node && !button.current?.parentElement?.contains(e.target))
        setOpen(false)
    }
    document.addEventListener('pointerdown', outside, true)
    return () => document.removeEventListener('pointerdown', outside, true)
  }, [open])
  const close = () => {
    setOpen(false)
    button.current?.focus()
  }
  return (
    <div
      className="viewer-choose"
      onBlur={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget)) setOpen(false)
      }}
    >
      <button
        ref={button}
        type="button"
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={'Choose share, watching ' + selected.name}
        onClick={() => setOpen(!open)}
      >
        <span>{selected.name}</span>
        <ChevronDown />
      </button>
      {open && (
        <div
          ref={menu}
          role="menu"
          aria-label="Watched shares"
          onKeyDown={(e) => {
            const buttons = Array.from(e.currentTarget.querySelectorAll('button'))
            if (e.key === 'Escape') {
              e.preventDefault()
              e.stopPropagation()
              close()
            }
            if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
              e.preventDefault()
              const index = buttons.findIndex((b) => b === document.activeElement)
              buttons[
                (index + (e.key === 'ArrowDown' ? 1 : -1) + buttons.length) % buttons.length
              ]?.focus()
            }
          }}
        >
          {pictures.map((p) => (
            <button
              type="button"
              role="menuitemradio"
              aria-checked={p.label === selected.label}
              key={p.label}
              onClick={() => {
                choose(p.label)
                close()
              }}
            >
              <span>{p.name}’s screen</span>
              <small>{p.label === selected.label ? 'Playing' : 'Paused'}</small>
            </button>
          ))}
        </div>
      )}
    </div>
  )
}

function Fullscreen({ children, leave }: { children: ReactNode; leave: () => void }) {
  const ref = useRef<HTMLDialogElement>(null)
  useLayoutEffect(() => {
    const modal = ref.current!
    modal.showModal()
    return () => modal.close()
  }, [])
  return (
    <dialog
      ref={ref}
      className="viewer-full"
      aria-label="Fullscreen share"
      onCancel={(e) => {
        e.preventDefault()
        leave()
      }}
    >
      {children}
    </dialog>
  )
}

function Frame({
  picture,
  children,
  tools,
}: {
  picture: Picture
  children: ReactNode
  tools: ReactNode
}) {
  return (
    <section
      className="viewer-tile"
      aria-label={picture.name + '’s screen'}
      data-paused={picture.state === 'private' || undefined}
      data-viewer={picture.label}
    >
      <div className="viewer-controls">
        {children}
        <div className="viewer-tools">{tools}</div>
      </div>
      <Video picture={picture} />
    </section>
  )
}

function Name({ picture }: { picture: Picture }) {
  return <strong title={picture.name + '’s screen'}>{picture.name}’s screen</strong>
}

export function ViewerPopup({ label }: { label: string }) {
  const [title, setTitle] = useState('')
  const [paused, setPaused] = useState(false)
  const [error, setError] = useState('')
  const [full, setFull] = useState(false)
  const ref = useVideoLayout([label], false, setError)
  useEffect(() => {
    void control(label, 'title')
      .then(setTitle)
      .catch((e) => setError(message(e)))
  }, [label])
  async function run(action: ViewerAction) {
    try {
      await control(label, action)
      if (action === 'fullscreen' || action === 'exitFullscreen') setFull(action === 'fullscreen')
    } catch (e) {
      setError(message(e))
    }
  }
  useEffect(() => {
    if (!full) return
    const exit = (e: KeyboardEvent) => {
      if (e.key === 'Escape') void run('exitFullscreen')
    }
    window.addEventListener('keydown', exit)
    return () => window.removeEventListener('keydown', exit)
  })
  return (
    <div className="viewer-popup" ref={ref}>
      <div className="viewer-controls">
        <strong>{title}</strong>
        <div className="viewer-tools">
          <PopupVolume
            setPaused={setPaused}
            label={label}
            name={title.replace(/’s screen$/, '')}
            fail={setError}
          />
          <button type="button" className="viewer-return" onClick={() => void run('return')}>
            Return to room
          </button>
          <Tool
            label={full ? 'Exit fullscreen' : 'Fullscreen'}
            action={() => void run(full ? 'exitFullscreen' : 'fullscreen')}
          >
            {full ? <Minimize /> : <Maximize />}
          </Tool>
          <Tool label="Stop watching" kind="stop" action={() => void run('stop')}>
            <X />
          </Tool>
        </div>
      </div>
      {error && <p role="alert">{error}</p>}
      <div
        data-picture={label}
        className="viewer-picture"
        role="img"
        aria-label={paused ? 'Sharing paused' : title || 'Screen share'}
        data-waiting={paused || undefined}
      >
        {paused && <PrivacySlate />}
      </div>
    </div>
  )
}
type StageProps = {
  server: string
  channel?: string
  members: Map<string, MemberView>
  connected: boolean
}
export function ViewerStage({ server, channel, members, connected }: StageProps) {
  const view = useStreams((s) => s.views[server])
  const request = useStreams((s) => (s.request?.server === server ? s.request : null))
  const failure = useStreams((s) => s.failure)
  const seat = useVoiceStore((s) =>
    s.active?.serverId === server && s.active.ready ? s.active.channelId : null,
  )
  const [selection, setSelection] = useState({ label: '', focus: false, sequence: 0 })
  const [corner, setCorner] = useState<Corner>({ left: false, top: false })
  const [full, setFull] = useState('')
  const [error, setError] = useState('')
  const [notice, setNotice] = useState('')
  const last = useRef<Picture[]>([])
  const channels = useVoiceStore((s) => s.views[server]?.channels)
  const watched = useMemo(() => {
    const watched: Picture[] = []
    for (const v of view?.watching ?? []) {
      const track = view?.tracks.find((t) => t.track === v.track)
      if (!connected || !track || seat !== track.channel) continue
      const member = members.get(track.user)
      watched.push({
        ...v,
        name: member?.displayName || member?.username || 'Member',
        channel: track.channel,
      })
    }
    return watched
  }, [view, connected, seat, members])
  const pictures = watched.filter((p) => !p.popped)
  const detached = watched.find((p) => p.popped)
  const current = pictures.find((p) => p.label === selection.label) ?? pictures.at(-1)
  const fullscreen = pictures.find((p) => p.label === full)
  const floating = !!current && !fullscreen && channel !== current.channel
  const focused = selection.focus && pictures.length > 1
  const shown = fullscreen ? [fullscreen] : current && (floating || focused) ? [current] : pictures
  const stage = useVideoLayout(
    pictures.map((p) => p.label),
    floating,
    setError,
  )
  const requested = request && pictures.find((p) => p.track === request.track)?.label
  if (request && requested && request.sequence !== selection.sequence) {
    setSelection({ label: requested, focus: request.focus, sequence: request.sequence })
  }
  function choose(label: string, focus = true) {
    setSelection((s) => ({ ...s, label, focus }))
  }
  async function run(p: Picture, action: ViewerAction) {
    setError('')
    try {
      if (full && action !== 'fullscreen') {
        await control(full, 'exitFullscreen')
        setFull('')
        requestAnimationFrame(() =>
          stage.current
            ?.querySelector<HTMLElement>(
              '[data-viewer="' + CSS.escape(p.label) + '"] [data-tool=fullscreen]',
            )
            ?.focus(),
        )
        if (action === 'exitFullscreen') return
      }
      await control(p.label, action, p.name)
      if (action === 'fullscreen') setFull(p.label)
      if (action === 'stop')
        updateWatching(server, (items) => items.filter((v) => v.label !== p.label))
      if (action === 'popOut')
        updateWatching(server, (items) =>
          items.map((v) => (v.label === p.label ? { ...v, popped: true } : v)),
        )
    } catch (e) {
      setError(message(e))
    }
  }
  useLayoutEffect(() => {
    if (!request || !requested || request.sequence !== selection.sequence) return
    const button = stage.current?.querySelector<HTMLElement>(
      '[data-viewer="' + CSS.escape(requested) + '"] button',
    )
    button?.focus({ preventScroll: true })
  }, [request, selection.sequence, requested, stage])
  useEffect(() => {
    if (!notice) return
    const timer = setTimeout(() => setNotice(''), 4000)
    return () => clearTimeout(timer)
  }, [notice])
  useLayoutEffect(() => {
    const removed = last.current.find((p) => !watched.some((v) => v.label === p.label))
    last.current = watched
    if (!removed) return
    const failed = failure?.label === removed.label
    const reason = failed
      ? failure.message
      : !connected
        ? 'Disconnected. Screen sharing stopped.'
        : !channels?.some((c) => c.id === removed.channel && c.canJoin)
          ? 'You no longer have access to this voice room.'
          : !seat || seat !== removed.channel
            ? 'You left the voice room.'
            : !view?.tracks.some((t) => t.track === removed.track)
              ? removed.name + ' stopped sharing.'
              : 'You stopped watching ' + removed.name + '’s screen.'
    if (removed.label === full) {
      void control(full, 'exitFullscreen').catch(() => {})
      setFull('')
    }
    setNotice(reason)
    if (document.activeElement === document.body) {
      const target =
        stage.current?.querySelector<HTMLElement>('button') ??
        document.querySelector<HTMLElement>('.conversation-title h1')
      target?.focus({ preventScroll: true })
    }
  }, [watched, failure, connected, seat, channels, view, full, stage])
  function tile(p: Picture) {
    const name = p.name + '’s screen'
    const grid = !focused && !fullscreen && !floating
    const tools = (
      <>
        {p.state !== 'private' && p.sound && (
          <ShareVolume
            key={p.label}
            label={p.label}
            name={p.name}
            sound={p.sound}
            fail={setError}
            changed={(sound) =>
              updateWatching(server, (items) =>
                items.map((item) => (item.label === p.label ? { ...item, sound } : item)),
              )
            }
          />
        )}
        {p.state !== 'private' && !floating && (
          <PlaybackMenu server={server} picture={p} fail={setError} />
        )}
        {!floating && !fullscreen && pictures.length > 1 && (
          <Tool label={grid ? 'Focus ' + name : 'Grid'} action={() => choose(p.label, grid)}>
            {grid ? <SquareSquare /> : <LayoutGrid />}
          </Tool>
        )}
        {floating ? (
          <button
            type="button"
            className="viewer-return"
            aria-label="Return to room"
            title="Return to room"
            onClick={() => locateViewer(server, p.track)}
          >
            <ArrowLeft />
            <span>Return to room</span>
          </button>
        ) : (
          <Tool
            kind="fullscreen"
            label={fullscreen ? 'Exit fullscreen' : 'Fullscreen ' + name}
            action={() => void run(p, fullscreen ? 'exitFullscreen' : 'fullscreen')}
          >
            {fullscreen ? <Minimize /> : <Maximize />}
          </Tool>
        )}
        <Tool label={'Pop out ' + name} action={() => void run(p, 'popOut')}>
          <ExternalLink />
        </Tool>
        <Tool kind="stop" label={'Stop watching ' + name} action={() => void run(p, 'stop')}>
          <X />
        </Tool>
      </>
    )
    return (
      <Frame key={grid ? p.label : 'selected'} picture={p} tools={tools}>
        {floating && <Grip move={setCorner} />}
        {floating && pictures.length > 1 ? (
          <Chooser pictures={pictures} selected={p} choose={choose} />
        ) : !floating && !fullscreen && focused ? (
          <div className="viewer-tabs">
            {pictures.map((item) => (
              <button
                type="button"
                key={item.label}
                aria-pressed={p.label === item.label}
                title={item.name}
                onClick={() => choose(item.label)}
              >
                {item.name}
              </button>
            ))}
          </div>
        ) : (
          <Name picture={p} />
        )}
      </Frame>
    )
  }
  if (!watched.length && !notice && !error) return null
  return (
    <>
      {pictures.length > 0 && (
        <div
          ref={stage}
          className={fullscreen ? 'viewer-expanded' : floating ? 'viewer-float' : 'viewer-grid'}
          data-left={corner.left || undefined}
          data-top={corner.top || undefined}
          data-count={shown.length}
        >
          {fullscreen ? (
            <Fullscreen leave={() => void run(fullscreen, 'exitFullscreen')}>
              {tile(fullscreen)}
            </Fullscreen>
          ) : (
            shown.map(tile)
          )}
        </div>
      )}
      {error ? (
        <div className="viewer-notice" role="alert">
          {error}
          <button onClick={() => setError('')}>Dismiss</button>
        </div>
      ) : notice ? (
        <div className="viewer-notice" role="status">
          {notice}
        </div>
      ) : (
        detached &&
        !current &&
        channel === detached.channel && (
          <div className="viewer-notice" role="status">
            {detached.name}’s screen is in a separate window.
            <button className="viewer-return" onClick={() => void run(detached, 'return')}>
              Return to room
            </button>
          </div>
        )
      )}
    </>
  )
}
