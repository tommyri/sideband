import {
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from 'react'
import {
  ArrowLeft,
  ChevronDown,
  ExternalLink,
  GripVertical,
  LayoutGrid,
  Maximize,
  Minimize,
  Pause,
  PanelRight,
  PanelsTopLeft,
  Square,
  UsersRound,
  SquareSquare,
  X,
} from 'lucide-react'
import type { MemberView } from '../../lib/generated/MemberView'
import { ParticipantAvatar } from '../channels/ParticipantAvatar'
import { initials } from '../../lib/initials'
import { useVoiceStore } from '../voice/store'
import {
  control,
  message,
  privacy,
  stop,
  popupPlayback,
  type Sound,
  type ViewerAction,
  type ViewerPlayback,
  type Watching,
} from './api'
import {
  locateViewer,
  openViewer,
  refreshPlayers,
  replaceShare,
  updateWatching,
  useStreams,
} from './store'
import { ViewerPeople } from './ViewerPeople'
import { useVideoLayout } from './useVideoLayout'
import './viewer.css'
import { ShareVolume } from './ShareVolume'
import { PlaybackMenu } from './QualityMenu'

type Picture = Watching & { name: string; channel: string; server: string; user: string }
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

function Video({
  picture,
  toggle,
  activate,
}: {
  picture: Pick<Picture, 'name' | 'state' | 'pictureReady' | 'label'> &
    Partial<Pick<Picture, 'server' | 'user'>>
  toggle?: () => void
  activate?: () => void
}) {
  const { state, name, user, server } = picture
  const paused = state === 'private'
  const waiting = state === 'connecting' || state === 'reconnecting'
  return (
    <div
      className="viewer-picture"
      role={paused || waiting ? 'group' : 'img'}
      aria-label={name + '’s screen'}
      data-picture={picture.label}
      onDoubleClick={toggle}
      onClick={activate}
      data-waiting={paused || state === 'paused' || (waiting && !picture.pictureReady) || undefined}
    >
      {paused && (
        <span className="privacy-slate" role="status">
          <Pause size={20} fill="currentColor" aria-hidden="true" />
          Sharing paused
        </span>
      )}
      {waiting && (
        <span className="viewer-waiting" role="status">
          {server && user ? (
            <ParticipantAvatar name={name} user={user} server={server} />
          ) : (
            <span className="participant-avatar" data-color="sage" aria-hidden="true">
              {initials(name)}
            </span>
          )}
          {state === 'connecting' ? 'Connecting' : 'Reconnecting'} to {name}’s stream…
        </span>
      )}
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

function Expanded({
  children,
  leave,
  cinema,
}: {
  children: ReactNode
  leave: () => void
  cinema: boolean
}) {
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
      data-cinema={cinema || undefined}
      aria-label={cinema ? 'Cinema' : 'Fullscreen share'}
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
  slot,
  toggle,
}: {
  picture: Picture
  children: ReactNode
  tools: ReactNode
  slot?: RefObject<HTMLDivElement | null>
  toggle?: () => void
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
      <Video picture={picture} toggle={toggle} />
      {slot && <div className="viewer-mix-slot" ref={slot} />}
    </section>
  )
}

function Name({ picture }: { picture: Picture }) {
  return <strong title={picture.name + '’s screen'}>{picture.name}</strong>
}

// A detached player has no access to the main window's server snapshots.
// Read only its own playback state and mix. Discard polls overtaken by edits.
function usePopupPlayback(label: string, fail: (message: string) => void) {
  const [playback, setPlayback] = useState<ViewerPlayback | null>(null)
  const revision = useRef(0)
  useEffect(() => {
    let stopped = false
    let timer: ReturnType<typeof setTimeout>
    async function poll() {
      const current = revision.current
      try {
        const next = await popupPlayback(label)
        if (stopped) return
        if (current === revision.current || next.state === 'private') setPlayback(next)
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
  }, [fail, label])
  function changed(sound: Sound | null) {
    revision.current++
    setPlayback((current) =>
      current && current.state !== 'private' ? { ...current, sound } : current,
    )
  }
  return { playback, changed }
}

export function ViewerPopup({ label }: { label: string }) {
  const [title, setTitle] = useState('')
  const slot = useRef<HTMLDivElement>(null)
  const [error, setError] = useState('')
  const [full, setFull] = useState(false)
  const ref = useVideoLayout([label], setError)
  const { playback, changed } = usePopupPlayback(label, setError)
  const name = title.replace(/’s screen$/, '') || 'Member'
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
          {playback?.sound && playback.state !== 'private' && (
            <ShareVolume
              label={label}
              name={name}
              sound={playback.sound}
              changed={changed}
              fail={setError}
              slot={slot}
            />
          )}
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
      {playback && <Video picture={{ ...playback, label, name }} />}
      <div className="viewer-mix-slot" ref={slot} />
    </div>
  )
}
type StageProps = {
  server: string
  channel?: string
  members: Map<string, MemberView>
  connected: boolean
  onMember: (user: string) => void
}
// Resizing either sidebar can leave a desktop viewer with no space for
// thumbnails. Cinema measures the full window, independently of those widths.
function useThumbnailSpace(
  stage: RefObject<HTMLDivElement | null>,
  active: boolean,
  cinema: boolean,
) {
  const [fits, setFits] = useState(false)
  useLayoutEffect(() => {
    const node = stage.current
    if (!active || !node) return
    const media = window.matchMedia('(min-width: 901px) and (min-height: 681px)')
    const sync = () => setFits(media.matches && (cinema || node.clientWidth >= 560))
    sync()
    const resize = new ResizeObserver(sync)
    resize.observe(node)
    media.addEventListener('change', sync)
    return () => {
      resize.disconnect()
      media.removeEventListener('change', sync)
    }
  }, [stage, active, cinema])
  return fits
}

export function ViewerStage({ server, channel, members, connected, onMember }: StageProps) {
  const view = useStreams((s) => s.views[server])
  const request = useStreams((s) => (s.request?.server === server ? s.request : null))
  const failure = useStreams((s) => s.failure)
  const retry = useStreams((s) => (s.retry?.server === server ? s.retry : undefined))
  const seat = useVoiceStore((s) =>
    s.active?.serverId === server && s.active.ready ? s.active.channelId : null,
  )
  const [selection, setSelection] = useState({
    label: '',
    focus: false,
    sequence: 0,
    restore: false,
  })
  const [thumbnails, setThumbnails] = useState(true)
  const [corner, setCorner] = useState<Corner>({ left: false, top: false })
  const [full, setFull] = useState('')
  const [people, setPeople] = useState(true)
  const [cinema, setCinema] = useState(false)
  const [error, setError] = useState('')
  const [notice, setNotice] = useState('')
  const last = useRef<Picture[]>([])
  const slot = useRef<HTMLDivElement>(null)
  const channels = useVoiceStore((s) => s.views[server]?.channels)
  const watched = useMemo(() => {
    const watched: Picture[] = []
    for (const v of view?.watching ?? []) {
      const track = view?.tracks.find((t) => t.track === v.track)
      if (!connected || !track || seat !== track.channel) continue
      const member = members.get(track.user)
      watched.push({
        ...v,
        server,
        user: track.user,
        state: track.paused ? 'private' : v.state,
        name: member?.displayName || member?.username || 'Member',
        channel: track.channel,
      })
    }
    return watched
  }, [server, view, connected, seat, members])
  const retryTrack =
    connected && retry && view?.tracks.find((t) => t.track === retry.track && t.channel === seat)
  const retryMember = retryTrack ? members.get(retryTrack.user) : undefined
  useEffect(() => {
    if (retry && !retryTrack) useStreams.setState({ retry: undefined })
  }, [retry, retryTrack])
  const pictures = watched.filter((p) => !p.popped)
  const detached = watched.find((p) => p.popped)
  const selected = pictures.find((p) => p.label === selection.label)
  const current = selected ?? pictures.at(-1)
  const fullscreen = pictures.find((p) => p.label === full)
  const floating = !!current && !fullscreen && channel !== current.channel
  if (cinema && (!current || floating)) setCinema(false)
  const focused = selection.focus && !!selected && pictures.length > 1
  const canToggle = !floating && !fullscreen && pictures.length > 1
  const stage = useVideoLayout(
    pictures.map((p) => p.label),
    setError,
  )
  const desktop = useThumbnailSpace(stage, canToggle, cinema)
  const strip = canToggle && focused && desktop && thumbnails
  const names = canToggle && focused && !strip
  const shown = fullscreen ? [fullscreen] : current && (floating || focused) ? [current] : pictures
  const requested = request && pictures.find((p) => p.track === request.track)?.label
  if (request && requested && request.sequence !== selection.sequence) {
    setNotice('')
    setSelection({
      label: requested,
      focus: request.focus,
      sequence: request.sequence,
      restore: false,
    })
  }
  function toggleCinema() {
    setCinema(!cinema)
    requestAnimationFrame(() => {
      if (!stage.current?.querySelector('.share-volume'))
        stage.current
          ?.querySelector<HTMLButtonElement>('[data-tool=cinema]')
          ?.focus({ preventScroll: true })
    })
  }
  function choose(label: string, focus = true) {
    setSelection((s) => ({ ...s, label, focus: floating ? s.focus : focus, restore: !floating }))
  }
  // Losing a player never selects another person's audio. A pop-out owns
  // its mix separately and Grid retains the most recent deliberate choice.
  const listen = fullscreen?.label ?? (focused || floating ? selected?.label : undefined)
  useLayoutEffect(() => {
    if (listen)
      void control(listen, 'select')
        .then(() => refreshPlayers(server))
        .catch((e) => setError(message(e)))
  }, [listen, server])
  useLayoutEffect(() => {
    if (!names) return
    const tabs = stage.current?.querySelector('.viewer-tabs')
    if (!tabs) return
    const reveal = () =>
      tabs
        .querySelector('[aria-pressed="true"]')
        ?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    reveal()
    const resize = new ResizeObserver(reveal)
    resize.observe(tabs)
    return () => resize.disconnect()
  }, [stage, names, selection.label])
  useLayoutEffect(() => {
    if (!selection.restore) return
    const tab = stage.current?.querySelector<HTMLButtonElement>(
      '.viewer-tabs [aria-pressed="true"]',
    )
    const tool = stage.current?.querySelector<HTMLButtonElement>(
      '[data-viewer="' + CSS.escape(selection.label) + '"] [data-tool=focus]',
    )
    ;(tab ?? tool)?.focus({ preventScroll: true })
  }, [selection, stage])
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
      if (action === 'fullscreen') {
        setSelection((s) => ({ ...s, label: p.label, restore: false }))
        setFull(p.label)
      }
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
    const canRetry =
      failed &&
      removed.state === 'connecting' &&
      seat === removed.channel &&
      view?.tracks.some((t) => t.track === removed.track)
    if (canRetry) useStreams.setState({ retry: { server, track: removed.track } })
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
    setNotice(canRetry ? '' : reason)
    if (document.activeElement === document.body) {
      const target =
        stage.current?.querySelector<HTMLElement>('button') ??
        document.querySelector<HTMLElement>('.conversation-title h1')
      target?.focus({ preventScroll: true })
    }
  }, [watched, failure, connected, seat, channels, view, full, stage, server])
  function speaker(p: Picture) {
    return (
      p.state !== 'private' &&
      p.sound && (
        <ShareVolume
          key={p.label}
          label={p.label}
          name={p.name}
          slot={slot}
          sound={p.sound}
          fail={setError}
          changed={(sound) =>
            updateWatching(server, (items) =>
              items.map((item) => (item.label === p.label ? { ...item, sound } : item)),
            )
          }
        />
      )
    )
  }
  function thumbnail(p: Picture) {
    const activate = () => choose(p.label)
    return (
      <section
        className="viewer-tile"
        data-viewer={p.label}
        key={p.label}
        data-paused={p.state === 'private' || undefined}
      >
        <div className="viewer-controls">
          <button
            type="button"
            className="viewer-thumbnail"
            aria-label={'Focus ' + p.name + '’s screen'}
            onClick={activate}
          >
            <Name picture={p} />
            {p.state !== 'private' && p.received && p.received.fps > 0 && (
              <span>
                {p.received.height}p · {p.received.fps} FPS
              </span>
            )}
          </button>
          {speaker(p)}
        </div>
        <Video picture={p} activate={activate} />
      </section>
    )
  }
  function tile(p: Picture) {
    const name = p.name + '’s screen'
    const grid = !focused && !fullscreen && !floating
    const toggle = () => choose(p.label, grid)
    const primary = !floating && !fullscreen && shown[0]?.label === p.label
    const tools = (
      <>
        {p.state !== 'private' && !floating && (
          <PlaybackMenu server={server} picture={p} fail={setError} />
        )}
        {canToggle && focused && desktop && (
          <Tool
            label={strip ? 'Hide thumbnails' : 'Show thumbnails'}
            kind="strip"
            action={() => setThumbnails(!thumbnails)}
          >
            <PanelRight />
          </Tool>
        )}
        {canToggle && (
          <Tool kind="focus" label={grid ? 'Focus ' + name : 'Grid'} action={toggle}>
            {grid ? <SquareSquare /> : <LayoutGrid />}
            <span>{grid ? 'Focus' : 'Grid'}</span>
          </Tool>
        )}
        {primary && !cinema && (
          <Tool
            kind="people"
            label={people ? 'Hide people' : 'Show people'}
            action={() => setPeople(!people)}
          >
            <UsersRound />
          </Tool>
        )}
        {primary && (
          <Tool kind="cinema" label={cinema ? 'Exit cinema' : 'Cinema'} action={toggleCinema}>
            <PanelsTopLeft />
            <span>{cinema ? 'Exit cinema' : 'Cinema'}</span>
          </Tool>
        )}
        {!fullscreen && !floating && (
          <Tool kind="popout" label={'Pop out ' + name} action={() => void run(p, 'popOut')}>
            <ExternalLink />
          </Tool>
        )}
        {floating ? (
          <button
            type="button"
            className="viewer-return"
            aria-label="Return to room"
            title="Return to room"
            onClick={() => locateViewer(server, p.track, focused)}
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
            {fullscreen ? (
              <>
                <Minimize />
                <span>Exit fullscreen</span>
              </>
            ) : (
              <Maximize />
            )}
          </Tool>
        )}
        {floating && (
          <Tool label={'Pop out ' + name} action={() => void run(p, 'popOut')}>
            <ExternalLink />
          </Tool>
        )}
        <Tool kind="stop" label={'Stop watching ' + name} action={() => void run(p, 'stop')}>
          <X />
        </Tool>
      </>
    )
    return (
      <Frame
        key={grid ? p.label : 'selected'}
        picture={p}
        slot={floating || fullscreen ? slot : undefined}
        tools={tools}
        toggle={canToggle ? toggle : undefined}
      >
        {floating && <Grip move={setCorner} />}
        {floating && pictures.length > 1 ? (
          <Chooser pictures={pictures} selected={p} choose={choose} />
        ) : names ? (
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
        {speaker(p)}
      </Frame>
    )
  }
  if (!watched.length && !notice && !error && !retryTrack) return null
  const grid = !floating && !fullscreen && current && (
    <div className="viewer-grid" data-count={shown.length} data-strip={strip || undefined}>
      {shown.map(tile)}
      {strip && (
        <div className="viewer-strip" aria-label="Other shares">
          {pictures.filter((p) => p.label !== current.label).map(thumbnail)}
        </div>
      )}
    </div>
  )
  const share = view?.share
  return (
    <>
      {pictures.length > 0 && (
        <div
          ref={stage}
          className={
            fullscreen || cinema ? 'viewer-expanded' : floating ? 'viewer-float' : 'viewer-stage'
          }
          data-left={corner.left || undefined}
          data-top={corner.top || undefined}
        >
          {fullscreen || cinema ? (
            <Expanded
              cinema={!fullscreen}
              leave={() => (fullscreen ? void run(fullscreen, 'exitFullscreen') : toggleCinema())}
            >
              {fullscreen ? tile(fullscreen) : grid}
              {!fullscreen && <div className="viewer-mix-slot" ref={slot} />}
              {share && (share.state === 'sharing' || share.state === 'paused') && (
                <div className="viewer-privacy">
                  {share.state === 'sharing' && (
                    <Tool
                      label="Pause sharing"
                      action={() =>
                        void privacy(share.id, true)
                          .then((next) => replaceShare(share.id, next))
                          .catch((e) => setError(message(e)))
                      }
                    >
                      <Pause />
                    </Tool>
                  )}
                  <Tool
                    kind="stop"
                    label="Stop sharing"
                    action={() => void stop().catch((e) => setError(message(e)))}
                  >
                    <Square />
                  </Tool>
                </div>
              )}
              {error && <div role="alert">{error}</div>}
            </Expanded>
          ) : floating ? (
            shown.map(tile)
          ) : (
            <>
              {grid}
              <div className="viewer-mix-slot" ref={slot} />
              {people && current && (
                <ViewerPeople
                  server={server}
                  channel={current.channel}
                  members={members}
                  onMember={onMember}
                  fail={setError}
                />
              )}
            </>
          )}
        </div>
      )}
      {error ? (
        <div className="viewer-notice" role="alert">
          {error}
          <button onClick={() => setError('')}>Dismiss</button>
        </div>
      ) : retryTrack ? (
        <div className="viewer-notice viewer-outcome" role="alert">
          <span>
            Couldn’t open {retryMember?.displayName || retryMember?.username || 'Member'}’s stream.
          </span>
          <button
            type="button"
            onClick={() =>
              void openViewer(server, retryTrack.track).catch((e) => setError(message(e)))
            }
          >
            Try again
          </button>
        </div>
      ) : notice ? (
        <div className="viewer-notice viewer-outcome" role="status">
          <span>{notice}</span>
          <button type="button" onClick={() => setNotice('')}>
            Close
          </button>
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
