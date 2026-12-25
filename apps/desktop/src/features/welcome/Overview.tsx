import { useEffect, useState } from 'react'
import { ArrowRight, AudioLines, Hash, Headphones, MessageSquare } from 'lucide-react'
import type { SearchResult } from '../../lib/generated/SearchResult'
import type { ServerView } from '../../lib/generated/ServerView'
import { recentChannels } from './api'
import { onConversationChange, revisions } from '../../lib/view-revisions'
import { onChatEvent } from '../chat/api'
import { ParticipantAvatar } from '../channels/ParticipantAvatar'
import { useTime } from '../display/time'
import { useStreams, isBroadcasting } from '../stream/store'
import { currentVoice, seated, useVoiceStore } from '../voice/store'
import { generalChannel } from './model'
import './overview.css'

type Props = {
  server: string
  view: ServerView
  openChat?: (id: string) => void
  returnToRoom?: (id: string) => void
  connected?: boolean
  publishedShortcuts?: string[]
}

// Do not mount chat, fetch full histories, subscribe to typing, or advance read cursors.
// An invalidation during a read discards its result and queues just one new read.
function useRecent(server: string, channels: string, enabled: boolean) {
  const [rows, setRows] = useState<SearchResult[]>([])
  useEffect(() => {
    if (!enabled) return
    const visible = new Set<string>(JSON.parse(channels))
    if (!visible.size) return
    let live = true
    let dirty = false
    let running = false
    let timer: number | undefined
    async function refresh() {
      running = true
      dirty = false
      const results = await recentChannels(server).catch(() => [])
      running = false
      if (!live) return
      if (dirty) queue()
      else setRows(results)
    }
    function queue(channel?: string, revoked = false) {
      if (channel && !visible.has(channel)) return
      dirty = true
      if (revoked || !channel) setRows([])
      if (running || timer !== undefined) return
      timer = window.setTimeout(() => {
        timer = undefined
        void refresh()
      }, 300)
    }
    const stop = onConversationChange((id, channel, revoked) => {
      if (id === server) queue(channel, revoked)
    })
    const events = onChatEvent(({ serverId, event }) => {
      if (serverId !== server || revisions.scoped(server)) return
      if (event.kind === 'messagesChanged') queue(event.channel)
      if (event.kind === 'resynced' || event.kind === 'channelsChanged') queue()
    })
    void refresh()
    return () => {
      live = false
      stop()
      events()
      window.clearTimeout(timer)
    }
  }, [server, channels, enabled])
  return enabled ? rows : []
}

function RecentChat({
  server,
  view,
  openChat,
  connected,
  publishedShortcuts,
  hidden,
}: Props & { hidden: boolean }) {
  const { clock, dateTime } = useTime()
  const channels = view.channels.filter((c) => c.kind === 2)
  const recent = useRecent(
    server,
    JSON.stringify(channels.map((c) => c.id)),
    !!connected && !hidden,
  )
  const known = new Map(channels.map((c) => [c.id, c]))
  const general = generalChannel(channels)
  const rows = recent
    .flatMap((message) => {
      const channel = known.get(message.channelId)
      if (!channel) return []
      known.delete(channel.id)
      return [{ channel, message }]
    })
    .slice(0, 2)
  const items = rows.length
    ? rows
    : channels.slice(0, 2).map((channel) => ({ channel, message: null }))
  return (
    <section className="overview-column">
      <h3>Recent chat</h3>
      <div className="overview-rows">
        {items.map(({ channel, message }) => {
          const author =
            message?.authorId && view.members.find((m) => m.id === message.authorId && !m.deleted)
          const name = (author && (author.displayName || author.username)) || message?.authorName
          const at = Number(message?.createdAt)
          return (
            <button
              className="overview-row"
              key={channel.id}
              disabled={!openChat}
              onClick={() => openChat?.(channel.id)}
            >
              <span className="overview-faces">
                {message?.authorId && name ? (
                  <ParticipantAvatar
                    server={server}
                    user={message.authorId}
                    name={name}
                    avatar={author ? author.avatarId : null}
                  />
                ) : (
                  <MessageSquare size={22} />
                )}
              </span>
              <span className="overview-copy">
                <span className="overview-name">
                  <Hash size={16} />
                  <strong>{channel.name}</strong>
                  {Number.isFinite(at) && (
                    <time title={dateTime.format(at)}>{clock.format(at)}</time>
                  )}
                </span>
                <span className="overview-detail">
                  {message ? (
                    <>
                      <bdi>{name}</bdi> · {message.excerpt.trim() || 'Attachment'}
                    </>
                  ) : hidden ? (
                    'Previews hidden while sharing'
                  ) : (
                    'Say hello in #' + channel.name + '.'
                  )}
                </span>
              </span>
            </button>
          )
        })}
      </div>
      {general && !publishedShortcuts && (
        <button
          className="button primary"
          disabled={!openChat}
          onClick={() => openChat?.(general.id)}
        >
          <ArrowRight size={18} />
          Open #{general.name}
        </button>
      )}
    </section>
  )
}

export function Overview(props: Props) {
  const { server, view, openChat, returnToRoom } = props
  const hidden = useStreams(isBroadcasting)
  const active = useVoiceStore((s) => {
    const seat = currentVoice(s)
    return seat?.serverId === server ? seat.channelId : null
  })
  const vacated = useVoiceStore((s) => s.vacated)
  const channels = view.channels.filter((c) => c.kind === 3 && c.roomChat)
  const members = new Map(view.members.filter((m) => !m.deleted).map((m) => [m.id, m]))
  const seats = new Map<string, Set<string>>()
  for (const p of seated(view, server, vacated)) {
    if (!members.has(p.userId)) continue
    const ids = seats.get(p.channelId) ?? new Set<string>()
    ids.add(p.userId)
    seats.set(p.channelId, ids)
  }
  const rooms = channels
    .filter((c) => seats.has(c.id))
    .sort((a, b) => Number(b.id === active) - Number(a.id === active))
    .slice(0, 2)
  const current = channels.find((c) => c.id === active)
  const first = current ?? rooms[0] ?? channels[0]
  const text = view.channels.filter((c) => c.kind === 2).map((c) => c.id)
  const scope = JSON.stringify([
    server,
    view.stamp?.generation,
    view.ownUserId,
    props.connected,
    hidden,
    text,
  ])
  const visit = (id: string) =>
    id === current?.id && returnToRoom ? returnToRoom(id) : openChat?.(id)
  if (!text.length && !first) return null
  return (
    <div className="welcome-overview">
      {text.length > 0 && <RecentChat key={scope} {...props} hidden={hidden} />}
      {first && (
        <section className="overview-column overview-voice">
          <h3>In voice{!!rooms.length && <AudioLines size={20} />}</h3>
          <div className="overview-rows">
            {rooms.map((room) => {
              const users = Array.from(seats.get(room.id)!, (id) => members.get(id)!).sort(
                (a, b) => Number(b.id === view.ownUserId) - Number(a.id === view.ownUserId),
              )
              const names = users.map((m) =>
                m.id === view.ownUserId ? 'You' : m.displayName || m.username,
              )
              return (
                <button
                  className="overview-row"
                  disabled={!openChat}
                  key={room.id}
                  onClick={() => visit(room.id)}
                >
                  <span className="overview-faces">
                    {users.slice(0, 2).map((m) => (
                      <ParticipantAvatar
                        key={m.id}
                        server={server}
                        user={m.id}
                        name={m.displayName || m.username}
                        avatar={m.avatarId}
                      />
                    ))}
                  </span>
                  <span className="overview-copy">
                    <strong>{room.name}</strong>{' '}
                    <span className="overview-detail">
                      {names.length > 3
                        ? names.slice(0, 2).join(', ') + ' and ' + (names.length - 2) + ' more'
                        : new Intl.ListFormat('en-GB').format(names)}
                    </span>
                  </span>
                  <ArrowRight size={18} />
                </button>
              )
            })}
            {!rooms.length && (
              <div className="overview-empty">
                <Headphones size={24} />
                <strong>No one in voice yet</strong>
                <span>Open a room to read or start a call.</span>
              </div>
            )}
          </div>
          {(current || !props.publishedShortcuts?.includes(first.id)) && (
            <button
              className={'button ' + (current ? 'overview-return' : 'secondary')}
              disabled={!openChat}
              onClick={() => visit(first.id)}
            >
              {current ? <Headphones size={18} /> : <MessageSquare size={18} />}
              <span>
                {current
                  ? 'Return to room'
                  : rooms.length
                    ? first.name + ' chat'
                    : 'Open ' + first.name}
              </span>
            </button>
          )}
        </section>
      )}
    </div>
  )
}
