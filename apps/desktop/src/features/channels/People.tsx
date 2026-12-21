import { MemberActions } from './MemberActions'
import { AudioLines, HeadphoneOff, MicOff, UserPlus } from 'lucide-react'
import { memo, useMemo } from 'react'
import type { MemberView } from '../../lib/generated/MemberView'
import type { ParticipantView } from '../../lib/generated/ParticipantView'
import { useVoiceStore } from '../voice/store'
import { useStreams } from '../stream/store'
import { LocalPreview } from '../stream/LocalPreview'
import { WatchStream } from '../stream/StreamControls'
import { avatarColor, seatOrder } from './participants'
import { ParticipantAvatar } from './ParticipantAvatar'

type TileProps = {
  server: string
  participant: ParticipantView
  member: MemberView
  own: boolean
  onMenu: (id: string) => void
}

const Tile = memo(function Tile({ server, participant, member, own, onMenu }: TileProps) {
  const { userId, channelId, muted, deafened, serverMuted } = participant
  const speaking =
    useVoiceStore((s) => !!s.speaking[server]?.includes(userId)) &&
    !muted &&
    !deafened &&
    !serverMuted
  const track = useStreams((s) =>
    s.views[server]?.tracks.find((t) => t.channel === channelId && t.user === userId),
  )
  const local = useStreams((s) => (own ? s.views[server]?.share : null))
  const share =
    local?.server === server && local.channel === channelId && local.state !== 'stopped'
      ? local
      : null
  const name = member.displayName || member.username
  const status = deafened
    ? 'Deafened'
    : serverMuted
      ? 'Server muted'
      : muted
        ? 'Microphone muted'
        : member.localMuted
          ? 'Muted for you'
          : ''
  return (
    <li
      className="person-tile"
      data-color={avatarColor(userId)}
      data-speaking={speaking || undefined}
    >
      <MemberActions server={server} member={member} className="tile-member" onMenu={onMenu}>
        <ParticipantAvatar
          server={server}
          avatar={member.avatarId ?? null}
          name={name}
          user={userId}
        />
        <span className="tile-caption">
          {speaking && <AudioLines size={19} aria-label="Speaking" />}
          <strong title={name}>
            {name}
            {own && ' (you)'}
          </strong>
          {status &&
            (deafened ? (
              <HeadphoneOff size={18} aria-label={status} />
            ) : (
              <MicOff size={18} aria-label={status} />
            ))}
        </span>
      </MemberActions>
      {share ? (
        <>
          <span className="stream-live" data-paused={share.state !== 'sharing' || undefined}>
            {share.state === 'sharing' ? 'LIVE' : 'PAUSED'}
          </span>
          {share.state === 'sharing' && <LocalPreview key={share.id} share={share} />}
        </>
      ) : (
        track && <WatchStream server={server} share={track} name={name} />
      )}
    </li>
  )
})

export function People({
  server,
  participants,
  members,
  user,
  onMenu,
  invite,
}: {
  server: string
  participants: ParticipantView[]
  members: Map<string, MemberView>
  user: string
  onMenu: (id: string) => void
  invite?: () => void
}) {
  // Speaking events update only each affected tile. Membership order in the
  // server projection may change between snapshots.
  const seats = useMemo(
    () => participants.filter((p) => members.has(p.userId)).sort(seatOrder(user)),
    [participants, members, user],
  )
  const solo = seats.length === 1 && seats[0]?.userId === user
  return (
    <div className="room-people" data-count={Math.min(10, seats.length)}>
      <ul className="people-grid" aria-label="People in voice">
        {seats.map((p) => (
          <Tile
            key={p.connectionId}
            participant={p}
            server={server}
            member={members.get(p.userId)!}
            own={p.userId === user}
            onMenu={onMenu}
          />
        ))}
      </ul>
      {solo && invite && (
        <button className="button secondary" onClick={invite}>
          <UserPlus size={16} />
          Invite friends
        </button>
      )}
    </div>
  )
}
