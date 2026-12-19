import { useRef } from 'react'
import { ActionMenu } from '../../components/ActionMenu'
import { Hash, LockKeyhole, Headphones, Volume2, SlidersHorizontal } from 'lucide-react'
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
  compact,
  manage,
}: RoomProps & {
  selected: boolean
  occupants: number
  joined: boolean
  busy: boolean
  compact: boolean
  manage: (opener: HTMLButtonElement) => void
  open: () => void
}) {
  const voice = channel.kind === 3
  const canJoin = voice && !joined && connected && channel.canJoin && !busy
  const label =
    (joined
      ? 'Show ' + channel.name
      : voice
        ? 'Open ' + channel.name + ' chat'
        : 'Open text channel ' + channel.name) + (channel.inviteOnly ? ' (invite only)' : '')
  const opener = useRef<HTMLButtonElement>(null)
  const id = 'room-row-' + channel.id
  const className = 'live-channel' + (joined ? ' in-voice' : '') + (selected ? ' selected' : '')
  const title = canJoin && !compact ? label + ' · Double-click to join voice' : label
  const trigger = {
    'aria-current': selected ? ('page' as const) : undefined,
    'aria-describedby': voice ? 'occupancy-' + channel.id : undefined,
    onDoubleClick: canJoin && !compact ? () => join(server, channel) : undefined,
  }
  const content = (
    <>
      {voice ? <Volume2 size={18} className="room-speaker" /> : <Hash size={18} />}
      <span className="channel-name">{channel.name}</span>
      {channel.inviteOnly && <LockKeyhole size={15} aria-hidden="true" />}
      {channel.unread && <span className="unread-marker" aria-label="Unread messages" />}
      {channel.mentions > 0 && (
        <span className="unread-count" aria-label={channel.mentions + ' mentions'}>
          {channel.mentions}
        </span>
      )}
      {voice && (
        <small
          className={!occupants && channel.userLimit == null ? 'sr-only' : undefined}
          id={'occupancy-' + channel.id}
        >
          {occupants}
          {channel.userLimit != null ? '/' + channel.userLimit : ''}{' '}
          <span className="sr-only">in voice</span>
        </small>
      )}
    </>
  )
  if (!connected || !channel.canManageRoom) {
    return (
      <button
        id={id}
        className={className}
        aria-label={label}
        title={title}
        {...trigger}
        onClick={open}
      >
        {content}
      </button>
    )
  }
  return (
    <ActionMenu
      ref={opener}
      triggerId={id}
      triggerProps={trigger}
      className={className}
      menuClassName="room-context-menu"
      title={title}
      label={label}
      onActivate={open}
      actions={[
        {
          label: 'Room settings',
          group: channel.name,
          icon: <SlidersHorizontal size={18} aria-hidden="true" />,
          onSelect: () => {
            if (opener.current) manage(opener.current)
          },
        },
      ]}
    >
      {content}
    </ActionMenu>
  )
}

export function JoinButton({ server, channel, connected }: RoomProps) {
  const busy = useVoiceStore((s) => s.busy)
  const joining = useVoiceStore(
    (s) => s.joining?.serverId === server && s.joining.channelId === channel.id,
  )
  const mic = useMicrophoneGuidance()
  const notice = joining
    ? 'Joining ' + channel.name + '…'
    : !channel.canJoin
      ? 'You don’t have permission to join this room.'
      : !channel.canSpeak
        ? 'Listen only · You can only listen in this channel.'
        : mic.label + ' · ' + mic.guidance
  return (
    <>
      <button
        className="button primary"
        disabled={!connected || !channel.canJoin || busy}
        aria-describedby="join-guidance"
        title={notice}
        onClick={() => join(server, channel)}
      >
        <Headphones size={18} /> {joining ? 'Joining…' : 'Join voice'}
      </button>
      <p
        role="status"
        id="join-guidance"
        className={!joining && channel.canJoin && channel.canSpeak ? 'sr-only' : undefined}
      >
        {notice}
      </p>
    </>
  )
}
