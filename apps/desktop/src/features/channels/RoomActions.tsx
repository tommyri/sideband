import { Hash, LockKeyhole, MessageCircle, Volume2 } from 'lucide-react'
import type { ChannelView } from '../../lib/generated/ChannelView'
import { joinVoice } from '../voice/api'
import { useMicrophoneGuidance } from '../voice/microphone'
import { runVoice, useVoiceStore } from '../voice/store'

type RoomProps = {
  server: string
  channel: ChannelView
  connected: boolean
}

function join(server: string, channel: ChannelView) {
  void runVoice(() => joinVoice(server, channel.id), { serverId: server, channelId: channel.id })
}

export function ChannelActions({
  server,
  channel,
  connected,
  selected,
  occupants,
  joined,
  busy,
  open,
}: RoomProps & {
  selected: boolean
  occupants: number
  joined: boolean
  busy: boolean
  open: () => void
}) {
  const voice = channel.kind === 3
  const joinsVoice = voice && !joined
  const action = !voice ? 'Open text channel' : joined ? 'Show' : 'Join'
  const label = `${action} ${channel.name}${channel.inviteOnly ? ' (invite only)' : ''}`
  const highlight = voice ? joined && 'in-voice' : selected && 'selected'
  return (
    <>
      <button
        id={`room-row-${channel.id}`}
        className={`live-channel ${highlight || ''}`}
        aria-label={label}
        title={label}
        aria-current={!voice && selected ? 'page' : undefined}
        aria-describedby={voice ? `occupancy-${channel.id} room-guidance` : undefined}
        disabled={joinsVoice && (!connected || !channel.canJoin || busy)}
        onClick={() => {
          if (!voice || channel.roomChat) open()
          if (joinsVoice) join(server, channel)
        }}
      >
        {voice ? <Volume2 size={17} className="room-speaker" /> : <Hash size={17} />}
        <span className="channel-name">{channel.name}</span>
        {channel.inviteOnly && <LockKeyhole size={15} aria-hidden="true" />}
        {channel.unread && (
          <span className="unread-marker" aria-label="Unread messages">
            ●
          </span>
        )}
        {channel.mentions > 0 && (
          <span className="unread-count" aria-label={`${channel.mentions} mentions`}>
            {channel.mentions}
          </span>
        )}
        {voice && (
          <small id={`occupancy-${channel.id}`}>
            {occupants}
            {channel.userLimit != null ? `/${channel.userLimit}` : ''}{' '}
            <span className="sr-only">in voice</span>
          </small>
        )}
      </button>
      {voice && channel.roomChat && (
        <button
          className="room-bubble"
          aria-label={`Open ${channel.name} chat`}
          title={`Open ${channel.name} chat`}
          aria-current={selected ? 'page' : undefined}
          onClick={open}
        >
          <MessageCircle size={17} />
        </button>
      )}
    </>
  )
}

export function JoinButton({ server, channel, connected }: RoomProps) {
  const busy = useVoiceStore((s) => s.busy)
  const joining = useVoiceStore(
    (s) => s.joining?.serverId === server && s.joining.channelId === channel.id,
  )
  return (
    <button
      className="button primary"
      disabled={!connected || !channel.canJoin || busy}
      aria-describedby="join-guidance"
      onClick={() => join(server, channel)}
    >
      <Volume2 size={18} /> {joining ? 'Joining…' : 'Join voice'}
    </button>
  )
}

export function RoomGuidance({
  server,
  channel,
  sidebar = false,
}: {
  server: string
  channel?: ChannelView
  sidebar?: boolean
}) {
  const current = useVoiceStore((s) => s.active)
  const room = useVoiceStore(
    (s) =>
      current && s.views[current.serverId]?.channels.find((c) => c.id === current.channelId)?.name,
  )
  const joining = useVoiceStore(
    (s) => s.joining?.serverId === server && s.joining.channelId === channel?.id,
  )
  const mic = useMicrophoneGuidance()
  const mode = mic.label === 'Hold to talk' ? 'Push to talk' : mic.label
  const from = room ?? 'your current call'
  if (sidebar) {
    return (
      <div id="room-guidance" className="room-guidance">
        {current ? (
          `Switching rooms disconnects you from ${from}.`
        ) : channel && !channel.canJoin ? (
          <>
            <strong>Voice unavailable</strong>You don’t have permission to join this room.
          </>
        ) : channel && !channel.canSpeak ? (
          <>
            <strong>Listen only</strong>You can listen in {channel.name}. Your mic will stay off.
          </>
        ) : (
          <>
            <strong>{mode}</strong>
            {'sidebar' in mic ? mic.sidebar : mic.guidance}
          </>
        )}
      </div>
    )
  }
  if (!channel) return null
  const notice = joining
    ? `Joining ${channel.name}…`
    : !channel.canJoin
      ? 'You don’t have permission to join this room.'
      : current
        ? `Joining ${channel.name} will disconnect you from ${from}.`
        : !channel.canSpeak
          ? 'Listen only · You can only listen in this channel.'
          : `${mode} · ${mic.guidance}`
  return (
    <p role="status" id="join-guidance">
      {notice}
    </p>
  )
}
