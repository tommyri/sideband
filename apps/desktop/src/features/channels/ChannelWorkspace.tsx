import { AdminDialog } from '../settings/AdminTools'
import { RetentionPrompt } from '../storage/RetentionPrompt'
import { adminTools, type AdminTool } from '../settings/adminPermissions'
import {
  House,
  ChevronDown,
  Hash,
  MessageCircle,
  PanelLeft,
  Plus,
  Search,
  SlidersHorizontal,
  Volume2,
} from 'lucide-react'
import { initials } from '../../lib/initials'
import { ActionMenu } from '../../components/ActionMenu'
import { disconnect } from '../../lib/api'
import { useStreamPolling, useStreams } from '../stream/store'
import { ViewerStage } from '../stream/ViewerStage'
import { SearchPanel } from '../search/SearchPanel'
import { DmList } from '../dm/DmList'
import { DmDialog, type DmMode } from '../dm/DmDialog'
import { RoomSettings } from './RoomSettings'
import { CreateChannelDialog } from './CreateChannelDialog'
import { ChatMembers } from './ChatMembers'
import { DmHeader } from '../dm/DmHeader'
import { dmName } from '../dm/model'
import { Chat } from '../chat/Chat'
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { useAppStore } from '../../store/app-store'
import type { ChannelView } from '../../lib/generated/ChannelView'
import type { ParticipantView } from '../../lib/generated/ParticipantView'
import { ChannelActions, JoinButton, RoomGuidance } from './RoomActions'
import { ServerWelcome } from './ServerLanding'
import { refreshVoice, runVoice, useVoiceStore } from '../voice/store'
import { MemberRow } from './MemberRow'
import { dropMember, dropVerdict, type MemberDrag } from './memberDrag'
import { usePostingStatus } from './usePostingStatus'
import { MemberMenu } from './MemberMenu'
import { openSettings } from '../settings/navigation'
import { DefaultProfileDialog } from '../onboarding/ServerProfiles'
import { RenameServerDialog } from '../onboarding/RenameServerDialog'
import { serverName as displayName } from '../../lib/serverName'
import { ServerHome } from '../onboarding/ServerHome'
import { ServerNotices } from '../onboarding/ServerNotices'

function visibleChannels(channels: ChannelView[], collapsed: Set<string>) {
  const byId = new Map(channels.map((c) => [c.id, c]))
  return channels.flatMap((channel) => {
    let parent = channel.parentId
    let depth = 0
    const seen = new Set([channel.id])
    while (parent && byId.has(parent) && !seen.has(parent)) {
      if (collapsed.has(parent)) return []
      seen.add(parent)
      depth++
      parent = byId.get(parent)?.parentId ?? null
    }
    return [{ channel, depth }]
  })
}
export function ChannelWorkspace({ server }: { server: string }) {
  useStreamPolling(server)
  const view = useVoiceStore((s) => s.views[server])
  const selected = useVoiceStore((s) => s.selected[server])
  const select = useVoiceStore((s) => s.select)
  const busy = useVoiceStore((s) => s.busy)
  const activeRoom = useVoiceStore((s) =>
    s.active?.serverId === server ? s.active.channelId : undefined,
  )
  const current = view?.channels.find((c) => c.id === selected && (c.kind === 2 || c.roomChat))
  const currentDm = view?.directMessages.find((dm) => dm.id === selected)
  const chatChannel = currentDm ?? current
  const user = view?.ownUserId
  const summary = useAppStore((s) => s.servers.find((item) => item.id === server))
  const status = summary?.status
  const label = summary && displayName(summary)
  const recoveringVoice = useVoiceStore((s) => s.recovery?.serverId === server)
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
  const [adminTool, setAdminTool] = useState<AdminTool | null>(null)
  const [searchOpen, setSearchOpen] = useState(false)
  const [defaultOpen, setDefaultOpen] = useState(false)
  const [renameOpen, setRenameOpen] = useState(false)
  const [details, setDetails] = useState(false)
  const navigationButton = useRef<HTMLButtonElement>(null)
  const previousDetails = useRef(details)
  useEffect(() => {
    if (previousDetails.current !== details) navigationButton.current?.focus()
    previousDetails.current = details
  }, [details])
  const [showChannels, setShowChannels] = useState(false)
  const viewerRequest = useStreams((s) => (s.request?.server === server ? s.request.sequence : 0))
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
  const destination = chatChannel?.id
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
  useLayoutEffect(() => {
    if (showChannels) {
      const tree = channelTree.current
      const target =
        tree?.querySelector<HTMLElement>('[aria-current="page"]') ??
        tree?.querySelector<HTMLElement>('.live-channel')
      target?.focus()
    } else if (
      previousSelection.current !== destination &&
      !document.querySelector('dialog[open]')
    ) {
      destinationHeading.current?.focus({ preventScroll: true })
    }
    previousSelection.current = destination
  }, [showChannels, destination])
  function startCreation(button: HTMLButtonElement, category?: ChannelView) {
    if (!user) return
    button.focus()
    setCreation({ user, opener: button, category })
  }
  function openDestination(id: string) {
    setShowChannels(false)
    setDmDialog(null)
    setDmWarning('')
    select(server, id)
    if (selected === id) destinationHeading.current?.focus({ preventScroll: true })
  }
  const [dmDialog, setDmDialog] = useState<DmMode | null>(null)
  const [dmWarning, setDmWarning] = useState('')
  useEffect(() => {
    void refreshVoice(server)
    return () => {
      if (useAppStore.getState().selectedServerId !== server) select(server, '')
    }
  }, [server, select])
  const members = useMemo(() => new Map(view?.members.map((m) => [m.id, m])), [view?.members])
  const participantsByUser = useMemo(
    () => new Map(view?.participants.map((participant) => [participant.userId, participant])),
    [view?.participants],
  )
  const participantsByRoom = useMemo(() => {
    const rooms = new Map<string, ParticipantView[]>()
    for (const participant of view?.participants ?? []) {
      const room = rooms.get(participant.channelId)
      if (room) room.push(participant)
      else rooms.set(participant.channelId, [participant])
    }
    return rooms
  }, [view?.participants])
  const groups = useMemo(() => {
    const groups = new Map<
      string,
      {
        name: string
        color: string | null
        position: number
        users: NonNullable<typeof view>['members']
      }
    >()
    for (const member of view?.members ?? []) {
      // Deleted accounts stay in the view to name old messages, not in the roster.
      if (member.deleted) continue
      const key = `${member.rolePosition}:${member.roleName}`
      if (!groups.has(key))
        groups.set(key, {
          name: member.roleName,
          color: member.roleColor,
          position: member.rolePosition,
          users: [],
        })
      groups.get(key)!.users.push(member)
    }
    return [...groups.values()].sort((a, b) => b.position - a.position)
  }, [view?.members])
  const connected = status?.kind === 'connected'
  const posting = usePostingStatus(server, connected ? user : undefined, {
    channel: current?.id,
    interval: current?.slowModeSeconds,
  })
  const timedOut = !!posting.timeoutUntil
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
  const serverHeader = (
    <header>
      <h2>
        <ActionMenu
          ref={navigationButton}
          className="server-menu-trigger"
          label={`Server menu for ${label ?? 'server'}`}
          actions={[
            { label: 'Rename…', onSelect: () => setRenameOpen(true) },
            { label: 'Default profile…', onSelect: () => setDefaultOpen(true) },
            { label: 'Server details', onSelect: () => setDetails(true) },
            // Emoji is a page in Settings → Server administration only.
            ...adminTools(view)
              .filter(({ tool }) => tool !== 'emoji')
              .map(({ tool, label }) => ({
                label,
                disabled: !connected,
                onSelect: () => setAdminTool(tool),
              })),
            {
              label: 'Disconnect from server',
              divider: true,
              disabled: busy,
              onSelect: () => void runVoice(() => disconnect(server)),
            },
          ]}
        >
          <span>{label ?? 'Server'}</span>
          <ChevronDown size={16} aria-hidden="true" />
        </ActionMenu>
      </h2>
      {connected && <div className="channel-connection">Connected</div>}
      {defaultOpen && summary && (
        <DefaultProfileDialog server={summary} close={() => setDefaultOpen(false)} />
      )}
      {renameOpen && summary && (
        <RenameServerDialog server={summary} close={() => setRenameOpen(false)} />
      )}
    </header>
  )
  function openPersonalSettings(event: React.MouseEvent<HTMLButtonElement>) {
    event.currentTarget.focus()
    openSettings('profile')
  }
  const account = view?.ownIdentity?.displayName || view?.ownIdentity?.username
  const personalSettingsButton = (
    <footer className="channel-account">
      {account && (
        <div>
          <span aria-hidden="true">{initials(account)}</span>
          <strong>{account}</strong>
          <small>Your account</small>
        </div>
      )}
      <button className="personal-settings-sidebar" onClick={openPersonalSettings}>
        <SlidersHorizontal size={16} /> Personal settings
      </button>
    </footer>
  )
  if (!view)
    return (
      <section className="live-workspace">
        <aside className="live-channels" aria-label="Channel tree">
          {serverHeader}
          {personalSettingsButton}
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
  const title = currentDm ? dmName(currentDm, members, view.ownUserId) : current?.name
  const chosenMember = view.members.find((m) => m.id === menu)
  const voiceRoom = current?.kind === 3 ? current : undefined
  const showJoin = voiceRoom && activeRoom !== voiceRoom.id
  const rooms = view.channels.filter((c) => c.kind === 3)
  const showRoomHint = (!showJoin || showChannels) && rooms.some((room) => room.id !== activeRoom)
  const canCreate = view.canManageChannels || view.canCreateChannels
  const managedRoom = view.channels.find((room) => room.id === roomSettings?.room.id)
  const parent = creation?.category
  const liveParent =
    parent && view.channels.find((channel) => channel.id === parent.id && channel.kind === 1)
  const roster = groups.map((group) => (
    <section key={`${group.position}:${group.name}`}>
      <h3>
        {group.name} — {group.users.length}
      </h3>
      {group.users.map((member) => (
        <MemberRow
          key={member.id}
          server={server}
          inChatRoster
          member={member}
          participant={participantsByUser.get(member.id)}
          onMenu={setMenu}
        />
      ))}
    </section>
  ))
  return (
    <section className="live-workspace has-chat" data-channels-open={showChannels || undefined}>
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
              const row = document.getElementById(`room-row-${room.id}`)
              const target =
                opener.isConnected && !opener.disabled ? opener : (row ?? navigationButton.current)
              target?.focus()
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
      {searchOpen && connected && (
        <SearchPanel
          key={`${server}:${view.ownUserId}`}
          server={server}
          view={view}
          close={() => setSearchOpen(false)}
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
            select(server, leaving ? '' : result.channelId)
            void refreshVoice(server)
          }}
        />
      )}
      {summary && connected && view.canManageServer && !adminTool && (
        <RetentionPrompt key={server + ':' + view.ownUserId} server={summary} view={view} />
      )}
      <AdminDialog
        tool={adminTool}
        summary={summary}
        view={view}
        close={() => setAdminTool(null)}
      />
      <aside
        className="live-channels"
        aria-label="Channel tree"
        id="channel-tree"
        ref={channelTree}
        data-dragging={liveDrag ? '' : undefined}
        onKeyDown={(event) => {
          if (event.key === 'Escape' && showChannels && channelsButton.current?.offsetWidth) {
            event.preventDefault()
            setShowChannels(false)
            channelsButton.current.focus()
          }
        }}
      >
        {serverHeader}
        <div className="live-channel-scroll">
          <button
            className={`live-channel welcome-link ${!chatChannel ? 'selected' : ''}`}
            aria-current={!chatChannel ? 'page' : undefined}
            onClick={() => openDestination('')}
          >
            <House size={18} aria-hidden="true" /> Welcome
          </button>
          {canCreate && (
            <button
              className="button secondary channel-list-create"
              disabled={!connected}
              aria-haspopup="dialog"
              onClick={(event) => startCreation(event.currentTarget)}
            >
              <Plus size={16} aria-hidden="true" /> Create channel
            </button>
          )}
          {visibleChannels(view.channels, collapsed).map(({ channel, depth }, index, list) => {
            const sectionStart =
              !depth &&
              !channel.parentId &&
              channel.kind !== 1 &&
              list[index - 1]?.channel.kind !== channel.kind
            const participants = participantsByRoom.get(channel.id) ?? []
            const verdict = liveDrag ? dropVerdict(liveDrag, channel, connected) : null
            return (
              <div
                key={channel.id}
                style={{ paddingLeft: Math.min(depth, 5) * 12 }}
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
                {sectionStart && (
                  <h3 className="channel-group">
                    {channel.kind === 3 ? 'Voice rooms' : 'Text channels'}
                  </h3>
                )}
                {channel.kind === 1 ? (
                  <div className="channel-category-row">
                    <button
                      className="live-category"
                      aria-expanded={!collapsed.has(channel.id)}
                      onClick={() =>
                        setCollapsed((old) => {
                          const next = new Set(old)
                          if (next.has(channel.id)) next.delete(channel.id)
                          else next.add(channel.id)
                          return next
                        })
                      }
                    >
                      {collapsed.has(channel.id) ? '▸' : '▾'} {channel.name}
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
                  <div className="room-channel-row">
                    <ChannelActions
                      channel={channel}
                      connected={connected}
                      server={server}
                      selected={current?.id === channel.id}
                      joined={activeRoom === channel.id}
                      busy={busy}
                      occupants={participants.length}
                      open={() => openDestination(channel.id)}
                    />
                    {channel.canManageRoom && (
                      <button
                        className="channel-category-create"
                        aria-label={`Room settings for ${channel.name}`}
                        title={`Room settings for ${channel.name}`}
                        aria-haspopup="dialog"
                        disabled={!connected}
                        onClick={(event) =>
                          setRoomSettings({
                            user: view.ownUserId,
                            room: channel,
                            opener: event.currentTarget,
                          })
                        }
                      >
                        <SlidersHorizontal size={18} aria-hidden="true" />
                      </button>
                    )}
                  </div>
                )}
                {verdict &&
                  !verdict.allowed &&
                  dropRoom === channel.id &&
                  channel.id !== liveDrag?.from && <p className="drop-reason">{verdict.reason}</p>}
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
          {showRoomHint && (
            <RoomGuidance
              server={server}
              sidebar
              channel={rooms.length === 1 ? rooms[0] : undefined}
            />
          )}
          <DmList
            server={server}
            view={view}
            selected={selected}
            connected={connected}
            select={openDestination}
            canCreate={!timedOut}
            create={() => setDmDialog('create')}
          />
        </div>
        {personalSettingsButton}
      </aside>
      <main className="live-channel-main text-workspace">
        <header
          className="room-toolbar conversation-toolbar"
          data-welcome={!chatChannel || undefined}
          data-voice={!!voiceRoom || undefined}
        >
          <button
            ref={channelsButton}
            className="button secondary room-channels-toggle"
            aria-label="Channels"
            title="Channels"
            aria-controls="channel-tree"
            aria-expanded={showChannels}
            onClick={() => setShowChannels(!showChannels)}
          >
            <PanelLeft size={18} aria-hidden="true" />
            <span>Channels</span>
          </button>

          <div className="conversation-title">
            <small>{currentDm ? 'Direct messages' : label}</small>
            <h1 ref={destinationHeading} tabIndex={-1} title={title}>
              {!chatChannel ? (
                <House aria-hidden="true" size={20} />
              ) : currentDm ? (
                <MessageCircle aria-hidden="true" size={20} />
              ) : voiceRoom ? (
                <Volume2 aria-hidden="true" size={20} />
              ) : (
                <Hash aria-hidden="true" size={20} />
              )}
              <span>{title ?? 'Welcome'}</span>
            </h1>
          </div>
          {showJoin && <JoinButton server={server} channel={voiceRoom} connected={connected} />}
          <button
            className="button secondary"
            aria-label="Search messages"
            title="Search messages"
            disabled={!connected}
            onClick={(event) => {
              event.currentTarget.focus()
              setSearchOpen(true)
            }}
          >
            <Search size={16} /> <span>Search</span>
          </button>
          <ChatMembers key={`${chatChannel?.id ?? ''}:${viewerRequest}`}>
            {currentDm ? (
              <DmHeader
                conversation={currentDm}
                view={view}
                connected={connected}
                canInvite={!timedOut}
                manage={setDmDialog}
              />
            ) : (
              roster
            )}
          </ChatMembers>
          <button
            className="button secondary personal-settings-compact"
            aria-label="Personal settings"
            onClick={openPersonalSettings}
          >
            <SlidersHorizontal size={16} /> Settings
          </button>
          {showJoin && <RoomGuidance server={server} channel={voiceRoom} />}
        </header>
        {dmWarning && <p role="alert">{dmWarning}</p>}
        <ConnectionBanner
          reconnecting={status?.kind === 'reconnecting'}
          chat={!!chatChannel}
          serverName={label}
          recoveringVoice={recoveringVoice}
        />
        <ServerNotices server={server} />
        <ViewerStage
          key={server}
          server={server}
          channel={destination}
          members={members}
          connected={connected}
        />
        {chatChannel ? (
          <Chat
            acceptingSends={connected || status?.kind === 'restoring'}
            key={`${server}:${view.ownUserId}:${chatChannel.id}`}
            server={server}
            channel={chatChannel.id}
            direct={!!currentDm}
            posting={posting}
            slowMode={!!current?.slowModeSeconds}
            name={title ?? 'Conversation'}
            // Reactions name a DM “this conversation”, not by its people.
            place={
              currentDm
                ? 'this conversation'
                : voiceRoom
                  ? voiceRoom.name
                  : `#${title ?? 'channel'}`
            }
            connected={connected}
          />
        ) : (
          summary && (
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
                  openDestination(id)
              }}
              server={summary}
              openChannels={() => setShowChannels(true)}
            />
          )
        )}
      </main>
      {chosenMember && (
        <MemberMenu
          connected={connected}
          server={server}
          key={chosenMember.id}
          timedOut={timedOut}
          serverName={label ?? 'This server'}
          member={chosenMember}
          view={view}
          close={() => setMenu(null)}
        />
      )}
    </section>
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
      <strong>
        {reconnecting ? 'Connection lost' : chat ? 'Chat reconnected' : 'Server reconnected'}
      </strong>
      <span>
        {reconnecting
          ? `Reconnecting to ${serverName ?? 'the server'}. ${chat ? 'Your draft stays here.' : ''}`
          : recoveringVoice && chat
            ? 'Chat is available while voice recovers.'
            : `Connected to ${serverName ?? 'the server'}.`}
      </span>
    </p>
  )
}
