import { openAdmin, useAdmin } from '../settings/useAdmin'
import { RetentionPrompt } from '../storage/RetentionPrompt'
import { adminTools, type AdminTool } from '../settings/adminPermissions'
import {
  House,
  LayoutGrid,
  TriangleAlert,
  Check,
  ChevronDown,
  Hash,
  MessageCircle,
  PanelLeft,
  Plus,
  PanelLeftClose,
  PanelRight,
  ArrowRight,
  SlidersHorizontal,
  Volume2,
} from 'lucide-react'
import { People } from './People'
import { draftKey, useChatDraft } from '../chat/navigation'
import { hasUploadDraft } from '../chat/useUploads'
import { RoomPreview } from './RoomPreview'
import { MemberAccess } from './memberAccess'
import { UnreadMark } from './UnreadMark'
import { marked, unreadIn } from './unread'
import { usePreferences } from '../notifications/api'
import { isMuted } from '../notifications/model'
import { PanelButtons, WorkspacePanel, type PanelKind } from './WorkspacePanel'
import { PanelDivider } from './PanelDivider'
import { readPanelWidth } from './panelWidth'
import './participant-avatar.css'
import './workspace.css'
import { ActionMenu } from '../../components/ActionMenu'
import { disconnect } from '../../lib/api'
import { hasRoomViewer, useStreamPolling, useStreams } from '../stream/store'
import { ViewerStage } from '../stream/ViewerStage'
import { loadOlderDms } from '../dm/api'
import { DmList } from '../dm/DmList'
import { DmDialog, type DmMode } from '../dm/DmDialog'
import { RoomSettings } from './RoomSettings'
import { CreateChannelDialog } from './CreateChannelDialog'
import { ChatMembers } from './ChatMembers'
import { DmHeader } from '../dm/DmHeader'
import {
  dmBot,
  dmName,
  dmDetail,
  isOwnDm,
  inboxUnread,
  unreadLabel,
  unreadBadge,
} from '../dm/model'
import { appPage, inboxPage, pageApp } from './workspace'
import { useChannelDrag } from './useChannelDrag'
import { Chat, type ReadingPosition } from '../chat/Chat'
import { iconTone } from '../chat/model'
import { MemberPhoto } from '../profile/MemberPhoto'
import { AppIcon } from '../apps/AppIcon'
import { AppChatButton } from '../apps/AppChat'
import { AppList } from '../apps/AppList'
import { useLiveApps } from '../apps/live'
import { InstalledPlace } from '../apps/InstalledPlace'
import { putBeside, useBeside, useInstalled, type InstalledApp } from '../apps/installed'
import { OpenProfile } from '../apps/profile'
import { createRef, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { useAppStore } from '../../store/app-store'
import { useMediaQuery } from '../../lib/mediaQuery'
import type { ChannelView } from '../../lib/generated/ChannelView'
import type { ParticipantView } from '../../lib/generated/ParticipantView'
import { ChannelActions, JoinButton, JoinGuidance } from './RoomActions'
import { ServerWelcome } from './ServerLanding'
import { currentVoice, disconnectFrom, refreshVoice, seated, useVoiceStore } from '../voice/store'
import { MemberRow } from './MemberRow'
import { dropMember, dropVerdict, type MemberDrag } from './memberDrag'
import { usePostingStatus } from './usePostingStatus'
import { MemberMenu } from './MemberMenu'
import { DefaultProfileDialog } from '../onboarding/ServerProfiles'
import { RenameServerDialog } from '../onboarding/RenameServerDialog'
import { serverName as displayName } from '../../lib/serverName'
import { ServerHome } from '../onboarding/ServerHome'
import { ServerNotices } from '../onboarding/ServerNotices'

export function ChannelWorkspace({ server }: { server: string }) {
  useStreamPolling(server)
  const view = useVoiceStore((s) => s.views[server])
  const preferences = usePreferences()
  const selected = useVoiceStore((s) => s.selected[server])
  const select = useVoiceStore((s) => s.select)
  const busy = useVoiceStore((s) => s.busy)
  const activeRoom = useVoiceStore((s) => {
    const active = currentVoice(s)
    return active?.serverId === server ? active.channelId : undefined
  })
  const vacated = useVoiceStore((s) => s.vacated)
  const current = view?.channels.find((c) => c.id === selected && (c.kind === 2 || c.roomChat))
  const currentDm = view?.directMessages.find((dm) => dm.id === selected)
  const inbox = selected === inboxPage || !!currentDm
  const chatChannel = currentDm ?? current
  const user = view?.ownUserId
  useLiveApps(server, user)
  const apps = useInstalled(server)
  const currentApp = apps.find(
    ({ id, places }) => id === pageApp(selected) && places.includes('room'),
  )
  const beside = useBeside(server, user)
  // It follows you between channels, but its own room already shows it.
  const besideApp = (current || currentApp) && beside?.id !== currentApp?.id ? beside : undefined
  const summary = useAppStore((s) => s.servers.find((item) => item.id === server))
  const status = summary?.status
  const label = summary && displayName(summary)
  const recoveringVoice = useVoiceStore((s) => s.recovery?.serverId === server)
  const [dmDialog, setDmDialog] = useState<DmMode | null>(null)
  const [dmWarning, setDmWarning] = useState('')
  const [collapsed, setCollapsed] = useState(new Set<string>())
  const [creation, setCreation] = useState<{
    user: string
    opener: HTMLButtonElement
    category?: Pick<ChannelView, 'id' | 'name'>
  } | null>(null)
  const [roomSettings, setRoomSettings] = useState<{
    user: string
    room: Pick<ChannelView, 'id' | 'name'>
    opener: HTMLButtonElement
  } | null>(null)
  const [menu, setMenu] = useState<string | null>(null)
  const [drag, setDrag] = useState<MemberDrag | null>(null)
  const [dropRoom, setDropRoom] = useState<string | null>(null)
  useEffect(() => {
    if (!drag) return
    // dragleave fires for every child, so track the room under the pointer
    // from the drag position instead. A drop or a cancelled drag ends it.
    const over = (event: DragEvent) => {
      const room =
        event.target instanceof Element
          ? event.target.closest<HTMLElement>('[data-drop-room]')?.dataset.dropRoom
          : undefined
      setDropRoom(room ?? null)
    }
    const end = () => setDrag(null)
    window.addEventListener('dragover', over)
    window.addEventListener('drop', end)
    window.addEventListener('dragend', end)
    return () => {
      window.removeEventListener('dragover', over)
      window.removeEventListener('drop', end)
      window.removeEventListener('dragend', end)
      setDropRoom(null)
    }
  }, [drag])
  const firstTool = adminTools(view)[0]?.tool
  const administering = useAdmin((s) => !!s.open)
  const administer = (initial: AdminTool) => {
    if (view) openAdmin({ server, selected: server, view, initial })
  }
  const [channelWidth, setChannelWidth] = useState(() => readPanelWidth('channels', 256, 220, 420))
  const compact = useMediaQuery('(max-width: 900px)')
  // Too narrow for the list and a conversation, so the list comes first.
  const narrow = useMediaQuery('(max-width: 600px)')
  const [folded, setFolded] = useState(() => {
    try {
      return localStorage.getItem('sideband.channels.collapsed') === 'true'
    } catch {
      return false
    }
  })
  const [showChannels, setShowChannels] = useState(narrow)
  const restoreChannelsFocus = useRef(false)
  function dismissChannels() {
    restoreChannelsFocus.current = true
    setShowChannels(false)
  }
  const workspace = useRef<HTMLElement>(null)
  useLayoutEffect(() => {
    const shell = workspace.current?.closest<HTMLElement>('.app-shell')
    shell?.style.setProperty('--saved-channels-width', channelWidth + 'px')
    return () => {
      shell?.style.removeProperty('--saved-channels-width')
    }
  }, [channelWidth])
  function toggleChannels(open: boolean) {
    if (drawer) setShowChannels(open)
    else {
      setFolded(!open)
      try {
        localStorage.setItem('sideband.channels.collapsed', String(!open))
      } catch {
        /* Session only. */
      }
      requestAnimationFrame(() => (open ? navigationButton : channelsButton).current?.focus())
    }
  }
  const readingLink = useVoiceStore(
    (s) => s.messageDestination?.server === server && s.messageDestination.channel === selected,
  )
  const inRoom = !!activeRoom && activeRoom === current?.id && !readingLink
  const draftId = draftKey(server, user ?? '', activeRoom ?? '')
  const hasDraft = useChatDraft(
    draftId,
    (draft) => !!(draft.text.trim() || draft.reply || draft.gif),
  )
  const viewing = useStreams((s) => !!activeRoom && hasRoomViewer(s.views[server], activeRoom))
  const watching = inRoom && viewing
  const [roomPanel, setRoomPanel] = useState<PanelKind | null>('chat')
  const [otherPanel, setOtherPanel] = useState<PanelKind | null>(null)
  // The joined room shows its chat like any other channel. The people and a
  // shared picture take the main area when asked for. Chat can be beside them.
  // Next to Channels, a small window has room for only one of them.
  const [people, setPeople] = useState(false)
  const staged = inRoom && (people || viewing)
  const crowded = narrow || (compact && !folded)
  const chatBeside = staged && (viewing || !crowded)
  const panel = !inRoom ? otherPanel : roomPanel === 'chat' && !chatBeside ? null : roomPanel
  // Channels stays beside the conversation, except where a picture or an app
  // needs its space in a small window. There it opens over the conversation.
  const drawer = narrow || (compact && ((watching && !!panel) || !!besideApp))
  const [layout, setLayout] = useState({ drawer, narrow })
  if (layout.drawer !== drawer || layout.narrow !== narrow) {
    setLayout({ drawer, narrow })
    setShowChannels(narrow)
  }
  const isCollapsed = !drawer && folded
  const channelsOpen = drawer && showChannels
  function setPanel(next: PanelKind | null) {
    if (inRoom) setRoomPanel(next)
    else setOtherPanel(next)
    if (next) setShowChannels(false)
  }
  // The people view and its panel belong to a single voice visit. Reading
  // another channel does not end that visit. Never carry a previous account's
  // panels over.
  const [visit, setVisit] = useState({ activeRoom, user, reading: createRef<ReadingPosition>() })
  if (visit.activeRoom !== activeRoom || visit.user !== user) {
    setVisit({ activeRoom, user, reading: createRef<ReadingPosition>() })
    setPeople(false)
    setRoomPanel('chat')
    if (visit.user !== user) {
      setOtherPanel(null)
      setMenu(null)
      setDmDialog(null)
      setDmWarning('')
    }
  }
  // A small window has no room for chat beside the picture's own controls.
  // Chat opened while watching stays, also after reading another channel.
  const [wasViewing, setWasViewing] = useState(false)
  if (wasViewing !== viewing) {
    setWasViewing(viewing)
    if (viewing && compact && roomPanel === 'chat') setRoomPanel(null)
  }
  const [reading, setReading] = useState({ selected, readingLink })
  if (reading.selected !== selected || reading.readingLink !== readingLink) {
    setReading({ selected, readingLink })
    // A list stays beside the message that was opened from it.
    const before = activeRoom === reading.selected && !reading.readingLink ? roomPanel : otherPanel
    const stays = before === 'search' || (before === 'pins' && reading.selected === selected)
    setOtherPanel(readingLink && stays && !compact ? before : null)
  }
  const [defaultOpen, setDefaultOpen] = useState(false)
  const [renameOpen, setRenameOpen] = useState(false)
  const [details, setDetails] = useState(false)
  const navigationButton = useRef<HTMLButtonElement>(null)
  const previousDetails = useRef(details)
  useEffect(() => {
    if (previousDetails.current !== details) navigationButton.current?.focus()
    previousDetails.current = details
  }, [details])
  useLayoutEffect(
    () =>
      useStreams.subscribe((next, previous) => {
        if (next.request !== previous.request && next.request?.server === server) {
          setShowChannels(false)
          setDetails(false)
        }
      }),
    [server],
  )
  const channelsButton = useRef<HTMLButtonElement>(null)
  const channelTree = useRef<HTMLElement>(null)
  const destinationHeading = useRef<HTMLHeadingElement>(null)
  const destination =
    chatChannel?.id ?? (inbox ? inboxPage : currentApp ? appPage(currentApp.id) : undefined)
  const connectOpen = useAppStore((s) => s.connectOpen)
  const arrived = useRef<string | undefined>(undefined)
  // Wait for the join dialog to restore focus before announcing the destination.
  useEffect(() => {
    if (!user || connectOpen || arrived.current === user) return
    arrived.current = user
    if (!destination && !document.querySelector('dialog[open]')) {
      destinationHeading.current?.focus({ preventScroll: true })
    }
  }, [user, connectOpen, destination])
  const previousSelection = useRef(destination)
  const dmOpener = useRef<HTMLButtonElement | null>(null)
  useLayoutEffect(() => {
    if (!showChannels && restoreChannelsFocus.current) {
      restoreChannelsFocus.current = false
      channelsButton.current?.focus()
    } else if (showChannels) {
      const tree = channelTree.current
      const target =
        tree?.querySelector<HTMLElement>('[aria-current="page"]') ??
        tree?.querySelector<HTMLElement>('.live-channel')
      target?.focus()
    } else if (
      previousSelection.current !== destination &&
      !document.querySelector('dialog[open]')
    ) {
      const target =
        destination === inboxPage && dmOpener.current?.isConnected
          ? dmOpener.current
          : destinationHeading.current
      target?.focus({ preventScroll: true })
    }
    previousSelection.current = destination
  }, [showChannels, destination])
  // Joining the room you are reading removes the Join button. Typing goes on.
  const previousRoom = useRef(activeRoom)
  useLayoutEffect(() => {
    if (previousRoom.current === activeRoom) return
    previousRoom.current = activeRoom
    if (
      inRoom &&
      !showChannels &&
      document.activeElement === document.body &&
      !document.querySelector('dialog[open]')
    )
      destinationHeading.current?.focus({ preventScroll: true })
  }, [activeRoom, inRoom, showChannels])
  function startCreation(button: HTMLButtonElement, category?: ChannelView) {
    if (!user) return
    button.focus()
    setCreation({ user, opener: button, category })
  }
  useLayoutEffect(
    () =>
      useVoiceStore.subscribe((next, prev) => {
        if (
          next.selected !== prev.selected &&
          next.active?.serverId === server &&
          next.selected[server] === next.active.channelId
        ) {
          setShowChannels(false)
          setDetails(false)
        }
      }),
    [server],
  )
  function openDestination(id: string, message = false) {
    setShowChannels(false)
    setDmDialog(null)
    setDmWarning('')
    select(server, id, message ? { message: true } : undefined)
    if (selected === id) destinationHeading.current?.focus({ preventScroll: true })
  }
  function openRoomChat(id: string) {
    openDestination(id)
    if (id !== activeRoom) return
    setPeople(false)
    setRoomPanel('chat')
  }
  // Where an app goes when it moves from its room to beside chat.
  const lastChannel = useRef<string>(undefined)
  useEffect(() => {
    if (current?.kind === 2) lastChannel.current = current.id
  }, [current])
  function openApp(app: InstalledApp) {
    if (app.places.includes('room')) openDestination(appPage(app.id))
    else showBeside(app)
  }
  function showBeside(app: InstalledApp) {
    if (!view || !user) return
    putBeside(server, user, app.id)
    setPanel(null)
    const texts = view.channels.filter((channel) => channel.kind === 2)
    const channel = texts.find(({ id }) => id === lastChannel.current) ?? texts[0]
    if (current) setShowChannels(false)
    else if (channel) openDestination(channel.id)
  }
  useEffect(() => {
    void refreshVoice(server)
    return () => {
      if (useAppStore.getState().selectedServerId !== server) select(server, '')
    }
  }, [server, select])
  const members = useMemo(() => new Map(view?.members.map((m) => [m.id, m])), [view?.members])
  const participantsByRoom = useMemo(() => {
    const rooms = new Map<string, ParticipantView[]>()
    for (const participant of view ? seated(view, server, vacated) : []) {
      const room = rooms.get(participant.channelId)
      if (room) room.push(participant)
      else rooms.set(participant.channelId, [participant])
    }
    return rooms
  }, [view, server, vacated])
  const connected = status?.kind === 'connected'
  const posting = usePostingStatus(server, connected ? user : undefined, {
    channel: current?.id,
    interval: current?.slowModeSeconds,
  })
  const timedOut = !!posting.timeoutUntil
  const reorder = useChannelDrag(server, view, connected && !details, collapsed)
  // A remote read of an unloaded DM invalidates the subtotal. One page
  // refreshes it without downloading the rest of the inbox or opening chat.
  const stale = !!view?.moreDirectMessages && view.olderDmUnread === undefined
  useEffect(() => {
    if (stale && connected && user)
      void loadOlderDms(server, user).catch(() => {
        // Keep the dot until the next successful page or reconnection.
      })
  }, [stale, connected, server, user])
  const unread = useMemo(
    () => (stale ? null : view && inboxUnread(view.directMessages, view.olderDmUnread)),
    [view, stale],
  )
  if (details)
    return (
      <section className="live-workspace details-view">
        <button
          ref={navigationButton}
          className="button secondary"
          onClick={() => setDetails(false)}
        >
          Back to channels
        </button>
        <ServerHome />
      </section>
    )
  const canCreate = view?.canManageChannels || view?.canCreateChannels
  function manageRoom(room: ChannelView, opener: HTMLButtonElement) {
    if (connected && user && room.canManageRoom) setRoomSettings({ user, room, opener })
  }
  const serverHeader = (
    <header>
      <h2>
        <ActionMenu
          ref={navigationButton}
          className="server-menu-trigger"
          menuClassName="server-channel-menu"
          label={`Server menu for ${label ?? 'server'}`}
          actions={[
            { label: 'Rename…', onSelect: () => setRenameOpen(true) },
            { label: 'Default profile…', onSelect: () => setDefaultOpen(true) },
            { label: 'Server details', onSelect: () => setDetails(true) },
            {
              label: 'Create channel',
              hidden: !canCreate,
              divider: true,
              disabled: !connected,
              onSelect: () => {
                if (navigationButton.current) startCreation(navigationButton.current)
              },
            },
            {
              label: 'Invite a friend',
              hidden: !view?.canCreateInvites,
              disabled: !connected,
              onSelect: () => administer('invites'),
            },
            {
              label: 'Server administration',
              hidden: !firstTool,
              disabled: !connected,
              onSelect: () => firstTool && administer(firstTool),
            },
            {
              label: 'Disconnect from server',
              divider: true,
              disabled: busy,
              onSelect: () => void disconnectFrom(server, () => disconnect(server)),
            },
          ]}
        >
          <span>{label ?? 'Server'}</span>
          <ChevronDown size={16} aria-hidden="true" />
        </ActionMenu>
      </h2>
      <button
        type="button"
        className="icon-button channels-collapse"
        title={drawer ? 'Close Channels' : 'Collapse Channels'}
        aria-label={drawer ? 'Close Channels' : 'Collapse Channels'}
        onClick={() => (drawer ? dismissChannels() : toggleChannels(false))}
      >
        <PanelLeftClose size={19} />
      </button>
      {defaultOpen && summary && (
        <DefaultProfileDialog server={summary} close={() => setDefaultOpen(false)} />
      )}
      {renameOpen && summary && (
        <RenameServerDialog server={summary} close={() => setRenameOpen(false)} />
      )}
    </header>
  )
  if (!view)
    return (
      <section className="live-workspace">
        <aside className="live-channels" aria-label="Channel tree">
          {serverHeader}
        </aside>
        <main className="live-channel-main">
          <p role="status">Loading channels…</p>
          <button className="button secondary" onClick={() => void refreshVoice(server)}>
            Retry
          </button>
        </main>
      </section>
    )
  // A member moved or gone mid-drag unmounts the dragged row, so its dragend
  // never arrives. The drag is over once they are no longer where it began.
  const liveDrag =
    drag &&
    view.participants.some((seat) => seat.userId === drag.user && seat.channelId === drag.from)
      ? drag
      : null
  const title = currentDm
    ? dmName(currentDm, members, view.ownUserId)
    : (current?.name ?? currentApp?.name)
  const welcome = !inbox && !chatChannel && !currentApp
  const bot = currentDm && dmBot(currentDm, members, view.ownUserId)
  const chosenMember = view.members.find((m) => m.id === menu && !m.deleted)
  const voiceRoom = current?.kind === 3 ? current : undefined
  const showJoin = voiceRoom && activeRoom !== voiceRoom.id
  const managedRoom = view.channels.find((room) => room.id === roomSettings?.room.id)
  const parent = creation?.category
  const liveParent =
    parent && view.channels.find((channel) => channel.id === parent.id && channel.kind === 1)
  const occupants = activeRoom ? (participantsByRoom.get(activeRoom) ?? []) : []
  const invite =
    connected && view.canCreateInvites && !voiceRoom?.inviteOnly
      ? () => administer('invites')
      : undefined
  // The folded list still says that something in it is new.
  const rows = marked(view.channels, (channel) => isMuted(preferences, server, channel))
  const waiting = !channelsOpen && (unread !== 0 || rows.some((c) => c.unread || c.mentions))
  const channelToggle = (drawer || isCollapsed) && (
    <button
      ref={channelsButton}
      className="button secondary room-channels-toggle"
      aria-label="Channels"
      title="Channels"
      aria-description={waiting ? 'Unread messages' : undefined}
      aria-controls="channel-tree"
      aria-expanded={channelsOpen}
      onClick={() => toggleChannels(!showChannels)}
    >
      <PanelLeft size={18} aria-hidden="true" />
      {waiting && <span className="unread-marker" aria-hidden="true" />}
    </button>
  )
  const chat = chatChannel && (
    <Chat
      position={inRoom ? visit.reading : undefined}
      acceptingSends={connected || status?.kind === 'restoring'}
      key={`${server}:${view.ownUserId}:${chatChannel.id}`}
      server={server}
      channel={chatChannel.id}
      direct={!!currentDm}
      pins={!!current}
      posting={posting}
      slowMode={!!current?.slowModeSeconds}
      name={title ?? 'Conversation'}
      // Reactions name a DM “this conversation”, not by its people.
      place={
        currentDm ? 'this conversation' : voiceRoom ? voiceRoom.name : `#${title ?? 'channel'}`
      }
      ownConversation={!!currentDm && isOwnDm(currentDm, view.ownUserId)}
      connected={connected}
    />
  )
  return (
    <MemberAccess value={!connected ? 'offline' : timedOut ? 'existing' : 'all'}>
      <OpenProfile value={setMenu}>
        <section
          ref={workspace}
          data-compact={compact || undefined}
          data-inbox={inbox || undefined}
          data-dm-thread={!!currentDm || undefined}
          onKeyDown={(event) => {
            if (
              compact &&
              currentDm &&
              !panel &&
              !showChannels &&
              event.key === 'Escape' &&
              !event.nativeEvent.isComposing &&
              !(event.target as Element).closest('.chat-composer') &&
              !event.defaultPrevented &&
              !document.querySelector('dialog[open], [role=menu]')
            ) {
              event.preventDefault()
              openDestination(inboxPage)
            }
          }}
          className="live-workspace has-chat"
          data-channels-drawer={drawer || undefined}
          data-channels-open={channelsOpen || undefined}
          data-collapsed={isCollapsed || undefined}
          data-watching={watching || undefined}
        >
          {channelsOpen && (
            <div className="channels-curtain" aria-hidden="true" onClick={dismissChannels} />
          )}
          {roomSettings && roomSettings.user === view.ownUserId && (
            <RoomSettings
              key={roomSettings.room.id}
              server={server}
              channel={roomSettings.room.id}
              name={managedRoom?.name ?? roomSettings.room.name}
              label={label ?? 'This server'}
              inviteOnly={managedRoom?.inviteOnly}
              manager={view.canManageChannels}
              members={view.members.filter((m) => !m.deleted)}
              unavailable={
                !connected
                  ? 'Reconnect to manage channels.'
                  : !managedRoom?.canManageRoom
                    ? 'You no longer manage this room.'
                    : ''
              }
              close={() => {
                const { opener, room } = roomSettings
                setRoomSettings(null)
                requestAnimationFrame(() => {
                  // Native dialog close may already have restored focus. Don't
                  // take it back from a menu opened by Shift+F10 in this frame.
                  if (document.activeElement !== document.body) return
                  const row = document.getElementById(`room-row-${room.id}`)
                  for (const target of [
                    opener,
                    row,
                    navigationButton.current,
                    channelsButton.current,
                  ]) {
                    if (!target?.isConnected || target.closest('[inert]')) continue
                    target.focus()
                    if (document.activeElement === target) break
                  }
                })
              }}
            />
          )}
          {creation && creation.user === view.ownUserId && (
            <CreateChannelDialog
              supportsPrivateRooms={view.supportsPrivateRooms}
              server={server}
              parentId={parent?.id ?? null}
              location={liveParent?.name ?? parent?.name ?? label ?? 'this server'}
              unavailable={
                !connected
                  ? 'Reconnect to this server to create a channel.'
                  : !canCreate
                    ? 'You no longer have permission to create channels.'
                    : parent && !liveParent
                      ? 'This category is no longer available.'
                      : ''
              }
              close={() => {
                setCreation(null)
                const { opener } = creation
                const target =
                  opener.isConnected && !opener.disabled ? opener : navigationButton.current
                target?.focus()
              }}
              complete={(id) => {
                setCreation(null)
                if (parent)
                  setCollapsed((old) => {
                    const expanded = new Set(old)
                    expanded.delete(parent.id)
                    return expanded
                  })
                setShowChannels(false)
                select(server, id)
                void refreshVoice(server)
              }}
            />
          )}
          {dmDialog && (dmDialog === 'create' || currentDm) && (
            <DmDialog
              key={`${dmDialog}:${currentDm?.id ?? ''}`}
              server={server}
              view={view}
              conversation={currentDm}
              mode={dmDialog}
              connected={connected && !(timedOut && (dmDialog === 'create' || dmDialog === 'add'))}
              close={() => setDmDialog(null)}
              complete={(result) => {
                const leaving = dmDialog === 'leave'
                setDmDialog(null)
                setDmWarning(result.warning ?? '')
                select(server, leaving ? inboxPage : result.channelId)
                void refreshVoice(server)
              }}
            />
          )}
          {summary && connected && view.canManageServer && !administering && (
            <RetentionPrompt key={server + ':' + view.ownUserId} server={summary} view={view} />
          )}
          <aside
            className="live-channels"
            aria-label="Channel tree"
            id="channel-tree"
            ref={channelTree}
            data-dragging={liveDrag ? '' : undefined}
            onKeyDown={(event) => {
              if (event.key === 'Escape' && showChannels && channelsButton.current?.offsetWidth) {
                event.preventDefault()
                dismissChannels()
              }
            }}
          >
            {serverHeader}
            <div className="live-channel-scroll" data-menu-boundary="" onDragOver={reorder.scroll}>
              <button
                className={`live-channel welcome-link ${welcome ? 'selected' : ''}`}
                aria-current={welcome ? 'page' : undefined}
                onClick={() => openDestination('')}
              >
                <House size={18} aria-hidden="true" /> Welcome
              </button>
              <button
                className={`live-channel inbox-link ${inbox ? 'selected' : ''}`}
                aria-current={inbox ? 'page' : undefined}
                aria-label="Direct messages"
                aria-description={
                  unread === null
                    ? 'Unread messages'
                    : unread
                      ? (view.olderDmUnread === 100 ? 'At least ' : '') + unreadLabel(unread)
                      : undefined
                }
                onClick={() => openDestination(inboxPage)}
              >
                <MessageCircle size={18} aria-hidden="true" /> Direct messages
                {unread === null ? (
                  <span className="unread-marker" />
                ) : (
                  !!unread && <span className="unread-count">{unreadBadge(unread)}</span>
                )}
              </button>
              <h3 className="channels-label">Channels</h3>
              {/* The native view supplies the visible tree in server order.
                Categories are top-level and cannot contain other categories. */}
              {rows.map((channel) => {
                if (channel.parentId && collapsed.has(channel.parentId)) return null
                const participants = participantsByRoom.get(channel.id) ?? []
                // A folded category speaks for the channels it hides.
                const folded = collapsed.has(channel.id) && unreadIn(rows, channel.id)
                const verdict = liveDrag ? dropVerdict(liveDrag, channel, connected) : null
                return (
                  <div
                    key={channel.id}
                    data-channel-drop={reorder.marker(channel)}
                    data-channel-moving={
                      reorder.movingId === channel.id ||
                      reorder.movingId === channel.parentId ||
                      undefined
                    }
                    className={
                      verdict
                        ? verdict.allowed
                          ? `drop-room ${dropRoom === channel.id ? 'drop-over' : ''}`
                          : 'drop-room drop-blocked'
                        : undefined
                    }
                    data-drop-room={verdict ? channel.id : undefined}
                    onDragOver={(event) => {
                      if (!verdict) return
                      // Allowing the drop is what lets it land; a refusal keeps
                      // the room's not-allowed state.
                      if (verdict.allowed) event.preventDefault()
                      event.dataTransfer.dropEffect = verdict.allowed ? 'move' : 'none'
                    }}
                    onDrop={(event) => {
                      if (!liveDrag || !verdict?.allowed) return
                      event.preventDefault()
                      setDrag(null)
                      void dropMember(liveDrag, channel)
                    }}
                  >
                    {channel.kind === 1 ? (
                      <div className="channel-category-row" {...reorder.target(channel)}>
                        <button
                          className="live-category"
                          {...reorder.source(channel)}
                          aria-expanded={!collapsed.has(channel.id)}
                          aria-describedby={folded ? 'unread-' + channel.id : undefined}
                          onClick={() =>
                            setCollapsed((old) => {
                              const next = new Set(old)
                              if (next.has(channel.id)) next.delete(channel.id)
                              else next.add(channel.id)
                              return next
                            })
                          }
                        >
                          <ChevronDown size={16} aria-hidden="true" /> {channel.name}
                          {folded && <UnreadMark id={'unread-' + channel.id} {...folded} />}
                        </button>
                        {canCreate && (
                          <button
                            className="channel-category-create"
                            aria-label={`Create channel in ${channel.name}`}
                            title={`Create channel in ${channel.name}`}
                            aria-haspopup="dialog"
                            disabled={!connected}
                            onClick={(event) => startCreation(event.currentTarget, channel)}
                          >
                            <Plus size={16} aria-hidden="true" />
                          </button>
                        )}
                      </div>
                    ) : (
                      <div
                        className="room-channel-row"
                        {...reorder.source(channel)}
                        {...reorder.target(channel)}
                      >
                        <ChannelActions
                          channel={channel}
                          connected={connected}
                          server={server}
                          selected={current?.id === channel.id}
                          joined={activeRoom === channel.id}
                          busy={busy}
                          compact={drawer}
                          occupants={participants.length}
                          open={() => openDestination(channel.id)}
                          openChat={() => openRoomChat(channel.id)}
                          manage={(opener) => manageRoom(channel, opener)}
                        />
                      </div>
                    )}
                    {verdict &&
                      !verdict.allowed &&
                      dropRoom === channel.id &&
                      channel.id !== liveDrag?.from && (
                        <p className="drop-reason">{verdict.reason}</p>
                      )}
                    {participants.map((participant) => {
                      const member = members.get(participant.userId)
                      return member ? (
                        <MemberRow
                          key={participant.connectionId}
                          server={server}
                          member={member}
                          participant={participant}
                          onMenu={setMenu}
                          ownUserId={view.ownUserId}
                          onDrag={setDrag}
                          dragging={liveDrag?.user === member.id}
                        />
                      ) : null
                    })}
                  </div>
                )
              })}
              <AppList server={server} apps={apps} selected={currentApp?.id} open={openApp} />
            </div>
            {!compact && (
              <PanelDivider
                edge="right"
                label="Channels"
                storageKey="channels"
                width={channelWidth}
                min={220}
                max={420}
                onWidth={setChannelWidth}
              />
            )}
          </aside>
          {reorder.notice && (
            <button className="channel-move-notice" onClick={reorder.dismiss}>
              <span role="alert">
                <strong>Couldn’t move {reorder.notice.name}</strong>
                {reorder.notice.reason}
              </span>
            </button>
          )}
          {inbox && (
            <DmList
              // Apart from the member menu's key, which can be your own id too.
              key={'inbox:' + view.ownUserId}
              hidden={compact && !!currentDm}
              inert={channelsOpen || (compact && !!panel)}
              label={label}
              heading={!currentDm ? destinationHeading : undefined}
              header={channelToggle}
              server={server}
              view={view}
              selected={currentDm?.id}
              connected={connected}
              select={openDestination}
              opener={dmOpener}
              canCreate={!timedOut}
              create={() => setDmDialog('create')}
            />
          )}
          <main
            className="live-channel-main text-workspace"
            inert={channelsOpen || (compact && !!panel && panel !== 'chat' && !watching)}
          >
            {(!inbox || currentDm) && (
              <header
                className="room-toolbar conversation-toolbar"
                data-welcome={welcome || undefined}
                data-voice={!!voiceRoom || undefined}
              >
                {currentDm && compact ? (
                  <button className="button secondary" onClick={() => openDestination(inboxPage)}>
                    Back
                  </button>
                ) : (
                  !inbox && channelToggle
                )}
                <div className="conversation-title">
                  <h1 ref={destinationHeading} tabIndex={-1} title={title}>
                    {currentApp ? (
                      <AppIcon app={currentApp} />
                    ) : !chatChannel ? (
                      <House aria-hidden="true" size={20} />
                    ) : bot ? (
                      <span
                        aria-hidden="true"
                        className="conversation-app"
                        data-tone={iconTone(title ?? '')}
                      >
                        <MemberPhoto server={server} user={bot.id} avatar={bot.avatarId ?? null}>
                          {Array.from((title ?? '').trim())[0]?.toLocaleUpperCase()}
                        </MemberPhoto>
                      </span>
                    ) : currentDm ? (
                      <MessageCircle aria-hidden="true" size={20} />
                    ) : voiceRoom ? (
                      <Volume2 aria-hidden="true" size={20} />
                    ) : (
                      <Hash aria-hidden="true" size={20} />
                    )}
                    <span>
                      {!welcome && (
                        <span aria-hidden="true" className="conversation-server">
                          {label}
                        </span>
                      )}
                      {title ?? 'Welcome'}
                    </span>
                    {currentDm && (
                      <small aria-hidden="true">
                        {dmDetail(currentDm, members, view.ownUserId)}
                      </small>
                    )}
                  </h1>
                </div>
                {chatChannel && !staged && (
                  <button
                    className="button secondary jump-composer"
                    onKeyDown={(event) => {
                      if (event.key === 'Escape') destinationHeading.current?.focus()
                    }}
                    onClick={(event) =>
                      event.currentTarget
                        .closest('main')
                        ?.querySelector<HTMLElement>('.chat-composer [aria-autocomplete="list"]')
                        ?.focus()
                    }
                  >
                    <ArrowRight size={18} /> Jump to message box
                  </button>
                )}
                {showJoin && (
                  <JoinButton server={server} channel={voiceRoom} connected={connected} />
                )}
                {staged && connected && panel !== 'chat' && (
                  <RoomPreview
                    key={activeRoom}
                    server={server}
                    channel={activeRoom}
                    user={view.ownUserId}
                    open={() => (chatBeside ? setPanel('chat') : openRoomChat(activeRoom))}
                  />
                )}
                {currentApp?.places.includes('beside') && (
                  <button
                    type="button"
                    className="workspace-panel-toggle"
                    aria-label={`Show ${currentApp.name} beside chat`}
                    title={`Show ${currentApp.name} beside chat`}
                    onClick={() => showBeside(currentApp)}
                  >
                    <PanelRight size={20} aria-hidden="true" />
                  </button>
                )}
                {currentApp && <AppChatButton server={server} app={currentApp} where="room" />}
                {inRoom && !viewing && (
                  <button
                    type="button"
                    className="workspace-panel-toggle"
                    aria-label="People in voice"
                    title={people ? 'Hide people in voice' : 'Show people in voice'}
                    aria-expanded={people}
                    onClick={() => {
                      setPeople(!people)
                      // Either the chat or the people. Chat opens beside them on request.
                      if (!people && roomPanel === 'chat') setRoomPanel(null)
                      if (people && !roomPanel) setRoomPanel('chat')
                    }}
                  >
                    <LayoutGrid size={20} aria-hidden="true" />
                  </button>
                )}
                <PanelButtons
                  panel={panel}
                  setPanel={setPanel}
                  connected={connected}
                  roomChat={chatBeside}
                  pins={!!current}
                  resumeDraft={
                    chatBeside && panel !== 'chat' && (hasDraft || hasUploadDraft(draftId))
                  }
                  unread={rows.find((c) => c.id === current?.id)?.unread}
                  mentions={current?.mentions}
                >
                  {current?.canManageRoom && !currentDm && (
                    <button
                      className="workspace-panel-toggle"
                      aria-label={`Room settings for ${current.name}`}
                      title={`Room settings for ${current.name}`}
                      aria-haspopup="dialog"
                      disabled={!connected}
                      onClick={(event) => manageRoom(current, event.currentTarget)}
                    >
                      <SlidersHorizontal size={18} aria-hidden="true" />
                    </button>
                  )}
                </PanelButtons>
              </header>
            )}
            {showJoin && <JoinGuidance server={server} channel={voiceRoom} connected={connected} />}
            {dmWarning && <p role="alert">{dmWarning}</p>}
            <ConnectionBanner
              reconnecting={status?.kind === 'reconnecting'}
              chat={!!chatChannel}
              serverName={label}
              recoveringVoice={recoveringVoice}
            />
            <ServerNotices server={server} />
            <div className={staged ? 'voice-stage' : 'floating-viewer-host'}>
              <ViewerStage
                key={server}
                server={server}
                channel={readingLink ? undefined : chatChannel?.id}
                members={members}
                connected={connected}
                onMember={setMenu}
              />
              {staged && !watching && (
                <People
                  server={server}
                  participants={occupants}
                  members={members}
                  user={view.ownUserId}
                  onMenu={setMenu}
                  invite={invite}
                />
              )}
            </div>
            {currentApp && (
              <InstalledPlace key={currentApp.id} server={server} app={currentApp} where="room" />
            )}
            {chatChannel
              ? !staged && chat
              : currentApp
                ? null
                : inbox
                  ? !compact && (
                      <div className="dm-placeholder">
                        <MessageCircle size={56} aria-hidden="true" />
                        <h2>
                          {view.directMessages.length ? 'Choose a conversation' : 'Direct messages'}
                        </h2>
                        <p>Your private conversations stay on {label ?? 'this server'}.</p>
                      </div>
                    )
                  : summary && (
                      <ServerWelcome
                        key={server + ':' + view.ownUserId}
                        view={view}
                        openChat={(id) => {
                          // Unlike a message link, a removed shortcut must never queue
                          // a pending selection that opens when access is restored.
                          const latest = useVoiceStore.getState().views[server]
                          if (
                            latest?.ownUserId === view.ownUserId &&
                            latest.channels.some((c) => c.id === id && (c.kind === 2 || c.roomChat))
                          )
                            openDestination(id, true)
                        }}
                        server={summary}
                        manage={
                          connected && view.canManageServer ? () => administer('server') : undefined
                        }
                        returnToRoom={(id) => {
                          const { active, views } = useVoiceStore.getState()
                          if (
                            active?.serverId === server &&
                            active.channelId === id &&
                            views[server]?.ownUserId === view.ownUserId
                          )
                            openDestination(id)
                        }}
                      />
                    )}
          </main>
          <WorkspacePanel
            compact={compact}
            inert={channelsOpen}
            server={server}
            view={view}
            panel={panel}
            staged={staged}
            setPanel={setPanel}
            connected={connected}
            members={
              currentDm ? (
                <DmHeader
                  conversation={currentDm}
                  server={server}
                  view={view}
                  onMenu={setMenu}
                  connected={connected}
                  canInvite={!timedOut}
                  manage={setDmDialog}
                />
              ) : (
                <ChatMembers server={server} view={view} onMenu={setMenu} />
              )
            }
            roomChat={chatBeside ? chat : null}
            pins={current?.id}
            app={besideApp}
            closeApp={() => {
              putBeside(server, view.ownUserId, null)
              destinationHeading.current?.focus({ preventScroll: true })
            }}
            openAppRoom={
              besideApp?.places.includes('room')
                ? () => openDestination(appPage(besideApp.id))
                : undefined
            }
          />
          {chosenMember && (
            <MemberMenu
              connected={connected}
              server={server}
              key={'member:' + chosenMember.id}
              timedOut={timedOut}
              serverName={label ?? 'This server'}
              member={chosenMember}
              view={view}
              close={() => setMenu(null)}
            />
          )}
        </section>
      </OpenProfile>
    </MemberAccess>
  )
}

function ConnectionBanner({
  reconnecting,
  chat,
  serverName,
  recoveringVoice,
}: {
  reconnecting: boolean
  chat: boolean
  serverName?: string
  recoveringVoice: boolean
}) {
  const [sawLoss, setSawLoss] = useState(reconnecting)
  if (reconnecting && !sawLoss) setSawLoss(true)
  useEffect(() => {
    if (!sawLoss || reconnecting) return
    const timer = window.setTimeout(() => setSawLoss(false), 5000)
    return () => window.clearTimeout(timer)
  }, [sawLoss, reconnecting])
  if (!sawLoss && !recoveringVoice) return null
  return (
    <p
      role="status"
      className={`connection-banner recovery-banner ${reconnecting ? 'lost' : 'restored'}`}
    >
      {reconnecting ? (
        <TriangleAlert aria-hidden="true" size={18} />
      ) : (
        <Check aria-hidden="true" size={18} />
      )}
      <strong>
        {chat
          ? reconnecting
            ? 'Connection lost · Your draft stays here.'
            : 'Chat is back. You can send messages.'
          : reconnecting
            ? `Reconnecting to ${serverName ?? 'the server'}.`
            : `Connected to ${serverName ?? 'the server'}.`}
      </strong>
    </p>
  )
}
