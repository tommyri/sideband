import { useEffect, useState } from 'react'
import { isBroadcasting, useStreams } from '../stream/store'
import { useVoiceStore } from '../voice/store'
import { ParticipantAvatar } from './ParticipantAvatar'
import { onRoomMessage, type RoomMessage } from './roomMessages'

type Props = { server: string; channel: string; user: string; open: () => void }

export function RoomPreview(props: Props) {
  const hidden = useStreams(isBroadcasting)
  return hidden ? null : <Preview {...props} />
}

function Preview({ server, channel, user, open }: Props) {
  const [message, setMessage] = useState<RoomMessage | null>(null)
  const member = useVoiceStore(
    (s) => message && s.views[server]?.members.find((m) => m.id === message.author && !m.deleted),
  )
  const room = useVoiceStore((s) =>
    s.views[server]?.channels.find((c) => c.id === channel && c.roomChat),
  )
  useEffect(() => {
    let timer: number
    const stop = onRoomMessage((next) => {
      if (
        next &&
        (next.server !== server ||
          next.user !== user ||
          next.channel !== channel ||
          next.author === user ||
          isBroadcasting(useStreams.getState()))
      )
        return
      window.clearTimeout(timer)
      setMessage(next)
      if (next) timer = window.setTimeout(() => setMessage(null), 3000)
    })
    return () => {
      stop()
      window.clearTimeout(timer)
    }
  }, [server, user, channel])
  if (!message || message.user !== user || !member || !room) return null
  const name = member.displayName || member.username
  return (
    <button type="button" className="room-preview" onClick={open}>
      <ParticipantAvatar
        server={server}
        avatar={member.avatarId ?? null}
        user={member.id}
        name={name}
      />
      <span>
        <strong>
          {name} · {room.name}
        </strong>
        <span>{message.text || 'New message'}</span>
      </span>
    </button>
  )
}
