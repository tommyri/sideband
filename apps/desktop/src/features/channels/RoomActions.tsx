import { useRef } from 'react'
import { ActionMenu } from '../../components/ActionMenu'
import {
  Hash,
  Mic,
  MicOff,
  LockKeyhole,
  Headphones,
  Volume2,
  SlidersHorizontal,
} from 'lucide-react'
import type { ChannelView } from '../../lib/generated/ChannelView'
import { useJoinAudio } from '../voice/joinAudio'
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

function useJoinState(server: string, channel: ChannelView) {
  const active = useVoiceStore((s) => s.active)
  const previous = useVoiceStore(
    (s) =>
      active && s.views[active.serverId]?.channels.find((c) => c.id === active.channelId)?.name,
  )
  const joining = useVoiceStore(
    (s) => s.joining?.serverId === server && s.joining.channelId === channel.id,
  )
  const switching = !!active && (active.serverId !== server || active.channelId !== channel.id)
  return { joining, switching, previous }
}

export function JoinButton({ server, channel, connected }: RoomProps) {
  const busy = useVoiceStore((s) => s.busy)
  const { joining, switching } = useJoinState(server, channel)
  const label = joining ? 'Joining…' : switching ? 'Switch voice to ' + channel.name : 'Join voice'
  return (
    <button
      className="button primary join-voice"
      disabled={!connected || !channel.canJoin || busy}
      aria-describedby="join-guidance"
      title={label}
      onClick={() => join(server, channel)}
    >
      <Headphones size={18} />
      <span>{label}</span>
    </button>
  )
}

export function JoinGuidance({ server, channel, connected }: RoomProps) {
  const mic = useMicrophoneGuidance()
  const { joining, switching, previous } = useJoinState(server, channel)
  const muted = useJoinAudio((s) => s.muted || s.deafened)
  const notice = !connected
    ? 'Connect to the server to use voice in this channel.'
    : joining
      ? 'Joining ' + channel.name + '…'
      : !channel.canJoin
        ? 'You don’t have permission to join this room.'
        : !channel.canSpeak
          ? 'Listen only · You can hear this room but cannot speak.'
          : muted
            ? 'You’ll join with your mic off.'
            : mic.needsKey
              ? 'You’ll join with your mic off. Set up a key when you’re ready.'
              : mic.label === 'Voice activation'
                ? switching
                  ? 'Your mic transmits when you speak.'
                  : 'Voice activation · After joining, your mic transmits when you speak.'
                : mic.guidance
  const Icon = muted || mic.needsKey || !channel.canSpeak || !channel.canJoin ? MicOff : Mic
  return (
    <p role="status" id="join-guidance">
      <Icon size={18} />
      <span>
        {connected &&
          switching &&
          channel.canJoin &&
          !joining &&
          'Switching leaves ' + (previous ?? 'your current room') + '. '}
        {notice}
      </span>
    </p>
  )
}
