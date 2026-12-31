import {
  Component,
  createRef,
  useLayoutEffect,
  useRef,
  useState,
  type PointerEvent,
  type ReactNode,
} from 'react'
import { Ellipsis, Headphones, Info, Mic, MicOff, MonitorUp, TriangleAlert, X } from 'lucide-react'
import { useAppStore } from '../../store/app-store'
import {
  dismissVoiceMessage,
  failureSentence,
  leaveRoom,
  useVoiceStore,
  type FailedJoin,
  type Joining,
} from './store'
import { LeaveButton } from './VoiceButtons'

const inside = (box: DOMRect, { clientX: x, clientY: y }: MouseEvent) =>
  x >= box.left && x <= box.right && y >= box.top && y <= box.bottom

/** A second click on Cancel must not reach whatever took its place. */
function shield(box: DOMRect) {
  const block = (event: MouseEvent) => {
    // A click from the keyboard has no place on the screen.
    if (!event.detail || !inside(box, event)) return
    event.preventDefault()
    event.stopImmediatePropagation()
  }
  window.addEventListener('click', block, true)
  setTimeout(() => window.removeEventListener('click', block, true), 300)
}

type Before = { held: Element | null; cancel: Element | null; box?: DOMRect }

/**
 * Holds everything in the voice bar. When a control goes away while it has the
 * keyboard focus, the focus moves to the next thing to do. It never takes the
 * focus from anywhere else.
 */
export class VoiceBar extends Component<{
  /** The bar shows a room, so the account controls leave out the microphone. */
  inVoice: boolean
  failed: boolean
  children: ReactNode
}> {
  root = createRef<HTMLDivElement>()
  resize?: ResizeObserver

  override componentDidMount() {
    const root = this.root.current!
    if (!('ResizeObserver' in window)) return
    // The prompts above the bar are in the top layer and cannot measure it.
    this.resize = new ResizeObserver(() =>
      root.style.setProperty('--voice-area-height', `${root.offsetHeight}px`),
    )
    this.resize.observe(root)
  }

  override componentWillUnmount() {
    this.resize?.disconnect()
  }

  override getSnapshotBeforeUpdate(): Before {
    const root = this.root.current!
    const cancel = root.querySelector('[data-voice-end="cancel"]')
    const held = root.contains(document.activeElement) ? document.activeElement : null
    return { held, cancel, box: cancel?.getBoundingClientRect() }
  }

  override componentDidUpdate(_props: unknown, _state: unknown, before: Before) {
    const { held, cancel, box } = before
    if (box && !cancel?.isConnected) shield(box)
    if (!held || held.isConnected) return
    if (document.activeElement && document.activeElement !== document.body) return
    const end = held.getAttribute('data-voice-end')
    const places = [
      '.voice-failed button:not(:disabled)',
      end && '.voice-joining [data-voice-end]',
      end === 'leave' && '[data-voice-end="leave"]',
      end === 'cancel' && '.call-identity',
    ].filter((place) => typeof place === 'string')
    const next =
      places.map((place) => this.root.current!.querySelector<HTMLElement>(place)).find(Boolean) ??
      document.querySelector<HTMLElement>('.join-voice:not(:disabled)') ??
      document.querySelector<HTMLElement>('.chat-composer [aria-autocomplete="list"]')
    next?.focus({ preventScroll: true })
  }

  override render() {
    const { inVoice, failed, children } = this.props
    return (
      <div
        ref={this.root}
        className="voice-bar"
        data-in-voice={inVoice || undefined}
        data-failed={failed || undefined}
      >
        {children}
      </div>
    )
  }
}

function CancelButton() {
  // The join can finish between press and release. Cancel still ends voice.
  function press(event: PointerEvent<HTMLButtonElement>) {
    const button = event.currentTarget
    const box = button.getBoundingClientRect()
    const stop = () => {
      window.removeEventListener('pointerup', release)
      window.removeEventListener('pointercancel', stop)
    }
    const release = (up: MouseEvent) => {
      stop()
      const { active, joining } = useVoiceStore.getState()
      if (!button.isConnected && (active || joining) && inside(box, up)) void leaveRoom()
    }
    window.addEventListener('pointerup', release)
    window.addEventListener('pointercancel', stop)
  }
  return (
    <button
      className="button secondary"
      data-voice-end="cancel"
      onPointerDown={press}
      onClick={() => void leaveRoom()}
    >
      Cancel
    </button>
  )
}

const waitingControls = [
  ['Mute', Mic],
  ['Deafen', Headphones],
  ['Share screen', MonitorUp],
  ['More voice actions', Ellipsis],
] as const

/** The voice bar while a join, a switch or a move waits for its server. */
export function JoiningBar({ joining }: { joining: Joining }) {
  const { name, moved, left, slow } = joining
  return (
    <section className="voice-joining" aria-label="Voice controls">
      <span className="voice-tile" aria-hidden="true">
        <MicOff size={20} />
      </span>
      <div className="voice-room">
        <strong title={name}>{name}</strong>
        <span>
          {moved && 'Moved here · '}
          {slow ? 'Taking longer than usual' : 'Joining voice…'} · Mic off
        </span>
      </div>
      {left ? (
        <>
          {waitingControls.map(([label, Icon]) => (
            <button key={label} className="button secondary" aria-label={label} disabled>
              <Icon size={20} />
            </button>
          ))}
          <LeaveButton />
        </>
      ) : (
        <CancelButton />
      )}
    </section>
  )
}

/**
 * Text that scrolls inside the bar when it is too long, so that the buttons
 * and the message box always stay in the window. The keyboard reaches it only
 * then, and hears `label`.
 */
function VoiceText({ label, children }: { label: string; children: ReactNode }) {
  const box = useRef<HTMLDivElement>(null)
  const [long, setLong] = useState(false)
  useLayoutEffect(() => {
    const element = box.current!
    const measure = () => setLong(element.scrollHeight > element.clientHeight + 1)
    measure()
    if (!('ResizeObserver' in window)) return
    const resize = new ResizeObserver(measure)
    resize.observe(element)
    return () => resize.disconnect()
  }, [label])
  return (
    <div
      ref={box}
      className="voice-text"
      {...(long && { role: 'group', 'aria-label': label, tabIndex: 0 })}
    >
      {children}
    </div>
  )
}

const ended = 'No\u00a0longer\u00a0in\u00a0voice'

/** The same bar after a join that failed, with what to do next. */
export function FailedBar({ failed }: { failed: FailedJoin }) {
  const { serverId, channelId, name, moved, left, reason, retry } = failed
  const canJoin = useVoiceStore(
    (s) => s.views[serverId]?.channels.find((c) => c.id === channelId)?.canJoin,
  )
  const connected = useAppStore((s) =>
    s.servers.some((server) => server.id === serverId && server.status.kind === 'connected'),
  )
  return (
    <section className="voice-failed" aria-label="Voice controls">
      <span className="voice-tile" data-off aria-hidden="true">
        <TriangleAlert size={20} />
      </span>
      <div className="voice-room">
        <strong title={name} aria-hidden="true">
          {name}
        </strong>
        <VoiceText label={failureSentence(failed)}>
          <span aria-hidden="true">
            {moved ? 'Couldn’t move you here' : 'Couldn’t join'} · {reason.replace(/\.$/, '')}
            {left && ` · ${ended}`}
          </span>
        </VoiceText>
      </div>
      <span className="sr-only" role="alert">
        {failureSentence(failed)}
        {left && ' You’re no longer in voice.'}
      </span>
      {canJoin && (
        <button className="button secondary" disabled={!connected} onClick={retry}>
          Try again
        </button>
      )}
      <DismissButton />
    </section>
  )
}

function DismissButton() {
  return (
    <button
      className="voice-dismiss"
      aria-label="Dismiss message"
      title="Dismiss message"
      onClick={dismissVoiceMessage}
    >
      <X size={24} aria-hidden="true" />
    </button>
  )
}

/** One voice message, in its own row below the message box. */
export function VoiceMessage({ text, error }: { text: string; error: boolean }) {
  const Icon = error ? TriangleAlert : Info
  return (
    <div className="voice-message" data-error={error || undefined}>
      <Icon size={24} aria-hidden="true" />
      {/* The key makes a new error heard, even in the place of another one.
          VoiceDock says a notice, in a live region that is always there. */}
      <VoiceText label={text}>
        <p key={text} role={error ? 'alert' : undefined} aria-hidden={!error || undefined}>
          {text}
        </p>
      </VoiceText>
      <DismissButton />
    </div>
  )
}
