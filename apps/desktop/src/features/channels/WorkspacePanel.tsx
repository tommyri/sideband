import { ArrowLeft, Maximize, MessageSquare, Pin, Search, Users, X } from 'lucide-react'
import {
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
} from 'react'
import type { ServerView } from '../../lib/generated/ServerView'
import { unreadBadge } from '../dm/model'
import { unreadText } from './unread'
import { AppChatButton } from '../apps/AppChat'
import { AppIcon } from '../apps/AppIcon'
import { InstalledPlace } from '../apps/InstalledPlace'
import type { InstalledApp } from '../apps/installed'
import { useVoiceStore } from '../voice/store'
import { PinsPanel } from '../pins/PinsPanel'
import { SearchPanel } from '../search/SearchPanel'
import { PanelDivider } from './PanelDivider'
import { readPanelWidth } from './panelWidth'
import './workspace-panel.css'

const kinds = {
  chat: { title: 'Room chat', icon: MessageSquare, width: 392 },
  pins: { title: 'Pinned', icon: Pin, width: 392 },
  search: { title: 'Search', icon: Search, width: 424 },
  members: { title: 'Members', icon: Users, width: 314 },
}
export type PanelKind = keyof typeof kinds
const names = Object.keys(kinds) as PanelKind[]
const minimum = 280
const maximum = 620

type Controls = {
  panel: PanelKind | null
  setPanel: (next: PanelKind | null) => void
  connected: boolean
}

export function PanelButtons({
  panel,
  setPanel,
  connected,
  roomChat,
  pins,
  resumeDraft = false,
  unread = false,
  mentions = 0,
  drawer = false,
  children,
}: Controls & {
  roomChat: boolean
  /** The channel can have pinned messages. */
  pins: boolean
  resumeDraft?: boolean
  unread?: boolean
  mentions?: number
  drawer?: boolean
  children?: ReactNode
}) {
  return (
    <div className="workspace-panel-buttons" data-drawer={drawer || undefined}>
      {names.map((kind) => {
        if ((kind === 'chat' && !roomChat) || (kind === 'pins' && !pins)) return null
        const { title, icon: Icon } = kinds[kind]
        const label =
          kind === 'search'
            ? 'Search messages'
            : kind === 'pins'
              ? 'Pinned messages'
              : kind === 'chat' && resumeDraft
                ? 'Resume draft'
                : title
        const open = panel === kind
        const marked = kind === 'chat' && !open
        const count = marked ? mentions : 0
        return (
          <button
            className="workspace-panel-toggle"
            data-kind={kind}
            data-resume={(kind === 'chat' && resumeDraft) || undefined}
            id={drawer ? undefined : 'workspace-toggle-' + kind}
            key={kind}
            title={label}
            disabled={(kind === 'search' || kind === 'pins') && !connected}
            aria-label={label}
            aria-description={(marked && unreadText(unread, mentions)) || undefined}
            aria-expanded={open}
            aria-controls="workspace-panel"
            onClick={() => setPanel(open ? null : kind)}
          >
            <Icon size={20} aria-hidden="true" />
            <span className="workspace-panel-label">{kind === 'chat' ? label : title}</span>
            {count > 0 && (
              <span className="workspace-unread" aria-hidden="true">
                {unreadBadge(count)}
              </span>
            )}
            {marked && unread && !count && <span className="unread-marker" aria-hidden="true" />}
          </button>
        )
      })}
      {children}
    </div>
  )
}

type Props = Controls & {
  compact: boolean
  inert?: boolean
  server: string
  view: ServerView
  members: ReactNode
  roomChat: ReactNode
  /** The channel whose pinned messages can be listed. */
  pins?: string
  /** The people or a picture fill the main area. Chat moves beside them by itself. */
  staged?: boolean
  /** The app beside chat. Any other panel covers it for as long as it is open. */
  app?: InstalledApp
  closeApp?: () => void
  openAppRoom?: () => void
}

export function WorkspacePanel(props: Props) {
  // Scope both saved positions and pending requests to the current identity.
  return <PanelHost key={JSON.stringify([props.server, props.view.ownUserId])} {...props} />
}

function PanelHost({
  panel,
  setPanel,
  connected,
  compact,
  inert = false,
  server,
  view,
  members,
  roomChat,
  pins,
  staged = false,
  app,
  closeApp,
  openAppRoom,
}: Props) {
  const shown = panel ?? (app ? 'app' : null)
  const title = panel ? kinds[panel].title : (app?.name ?? '')
  const [widths, setWidths] = useState(() => ({
    chat: readPanelWidth('chat', kinds.chat.width, minimum, maximum),
    members: readPanelWidth('members', kinds.members.width, minimum, maximum),
    pins: readPanelWidth('pins', kinds.pins.width, minimum, maximum),
    search: readPanelWidth('search', kinds.search.width, minimum, maximum),
    app: readPanelWidth('app', 386, minimum, maximum),
  }))
  const dismiss = useEffectEvent(() => setPanel(null))
  useEffect(() => {
    if ((!connected && panel === 'search') || (panel === 'pins' && !(connected && pins))) dismiss()
  }, [connected, panel, pins])
  const [visited, setVisited] = useState(false)
  if (panel === 'search' && !visited) setVisited(true)
  // The list a small window left for the message, and that message's channel.
  const [back, setBack] = useState<{ channel: string; list: 'pins' | 'search' } | null>(null)
  const [lastPin, setLastPin] = useState<string>()
  const selected = useVoiceStore((state) => state.selected[server])
  if (back && (selected !== back.channel || panel || !connected)) setBack(null)
  const aside = useRef<HTMLElement>(null)
  const close = useRef<HTMLButtonElement>(null)
  const previous = useRef<PanelKind | null>(null)
  const previousStage = useRef(staged)
  const roster = useRef<HTMLDivElement>(null)
  const positions = useRef(new Map<string, number>())
  const rosterKey = view.directMessages.find((dm) => dm.id === selected)?.id ?? 'server'
  useLayoutEffect(() => {
    if (roster.current) roster.current.scrollTop = positions.current.get(rosterKey) ?? 0
  }, [panel, rosterKey])

  useLayoutEffect(() => {
    const before = previous.current
    previous.current = panel
    const moved = previousStage.current !== staged
    previousStage.current = staged
    // Keep focus on what moved the chat.
    if (moved && (panel === 'chat' || before === 'chat')) return
    if (panel) {
      const field =
        panel === 'search'
          ? (aside.current?.querySelector<HTMLButtonElement>(
              '.search-results button[aria-current]',
            ) ?? aside.current?.querySelector<HTMLInputElement>('.search-words input'))
          : null
      const initial = field ?? close.current
      initial?.focus({ preventScroll: true })
    } else if (before && !back && !document.querySelector('dialog[open]')) {
      document.getElementById('workspace-toggle-' + before)?.focus({ preventScroll: true })
    }
  }, [panel, back, staged])

  useEffect(() => {
    if (!panel) return
    function escape(event: KeyboardEvent) {
      if (
        event.key !== 'Escape' ||
        event.defaultPrevented ||
        event.isComposing ||
        document.querySelector('dialog[open], [role="menu"], [data-channels-open]')
      )
        return
      event.preventDefault()
      dismiss()
    }
    document.addEventListener('keydown', escape)
    return () => document.removeEventListener('keydown', escape)
  }, [panel])

  return (
    <>
      {back && (
        <button className="workspace-back button secondary" onClick={() => setPanel(back.list)}>
          <ArrowLeft size={16} />
          {back.list === 'pins' ? 'Back to pinned' : 'Back to results'}
        </button>
      )}
      {compact && panel && panel !== 'chat' && (
        <div aria-hidden="true" className="workspace-panel-scrim" onClick={() => setPanel(null)} />
      )}
      <aside
        className="workspace-panel"
        id="workspace-panel"
        data-panel={shown}
        ref={aside}
        hidden={!shown}
        inert={inert}
        aria-labelledby="workspace-panel-title"
        style={
          { '--workspace-panel-width': shown ? widths[shown] + 'px' : undefined } as CSSProperties
        }
      >
        {shown && (
          <>
            {!compact && (
              <PanelDivider
                key={shown}
                edge="left"
                storageKey={shown}
                label={title}
                min={minimum}
                max={maximum}
                width={widths[shown]}
                onWidth={(value) => setWidths((prev) => ({ ...prev, [shown]: value }))}
              />
            )}
            <header className="workspace-panel-heading">
              {!panel && <AppIcon app={app!} />}
              <h2 id="workspace-panel-title">{title}</h2>
              {!panel && <AppChatButton server={server} app={app!} where="beside" />}
              {!panel && openAppRoom && (
                <button
                  type="button"
                  aria-label={`Open ${title}’s room`}
                  title={`Open ${title}’s room`}
                  onClick={openAppRoom}
                >
                  <Maximize size={20} aria-hidden="true" />
                </button>
              )}
              {compact && panel && panel !== 'chat' && (
                <PanelButtons
                  panel={panel}
                  setPanel={setPanel}
                  connected={connected}
                  roomChat={!!roomChat}
                  pins={!!pins}
                  drawer
                />
              )}
              <button
                ref={close}
                type="button"
                aria-label={'Close ' + (panel ? title.toLowerCase() : title)}
                onClick={() => (panel ? setPanel(null) : closeApp?.())}
              >
                <X size={20} />
              </button>
            </header>
          </>
        )}
        {visited && connected && (
          <SearchPanel
            server={server}
            view={view}
            active={panel === 'search'}
            onJump={(channel) => {
              if (compact) {
                setBack({ channel, list: 'search' })
                setPanel(null)
              }
            }}
          />
        )}
        {panel === 'pins' && pins && connected && (
          <PinsPanel
            key={pins}
            server={server}
            channel={pins}
            view={view}
            selected={lastPin}
            onJump={(message) => {
              setLastPin(message)
              if (compact) {
                setBack({ channel: pins, list: 'pins' })
                setPanel(null)
              }
            }}
          />
        )}
        {panel === 'members' && (
          <div
            className="chat-members-list"
            ref={roster}
            onScroll={(event) => positions.current.set(rosterKey, event.currentTarget.scrollTop)}
          >
            {members}
          </div>
        )}
        {panel === 'chat' && roomChat}
        {app && (
          // It keeps running while something else covers it for a moment.
          <div className="app-beside" hidden={!!panel}>
            <InstalledPlace key={app.id} server={server} app={app} where="beside" />
          </div>
        )}
      </aside>
    </>
  )
}
