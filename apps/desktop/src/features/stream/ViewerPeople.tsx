import { AudioLines, HeadphoneOff, MicOff } from 'lucide-react'
import type { MemberView } from '../../lib/generated/MemberView'
import { MemberActions } from '../channels/MemberActions'
import { seatOrder } from '../channels/participants'
import { ParticipantAvatar } from '../channels/ParticipantAvatar'
import { useVoiceStore } from '../voice/store'
import { message } from './api'
import { openViewer, useStreams } from './store'

// People are independent of the video grid. Only another live participant can
// start a new watch. Never turn a click on our own avatar into a subscription.
export function ViewerPeople({
  server,
  channel,
  members,
  onMember,
  fail,
}: {
  server: string
  channel: string
  members: Map<string, MemberView>
  onMember: (user: string) => void
  fail: (reason: string) => void
}) {
  const room = useVoiceStore((s) => s.views[server])
  const speaking = useVoiceStore((s) => s.speaking[server])
  const view = useStreams((s) => s.views[server])
  const opening = useStreams((s) => s.opening)
  if (!room || !view) return null
  const participants = room.participants
    .filter((p) => p.channelId === channel && members.has(p.userId))
    .sort(seatOrder(room.ownUserId))
  if (!participants.length) return null
  return (
    <div className="viewer-people" role="group" aria-label="People in voice">
      {participants.map((p) => {
        const user = p.userId
        const member = members.get(user)!
        const name = member.displayName || member.username
        const share =
          user !== room.ownUserId &&
          view.tracks.find((t) => t.channel === channel && t.user === user)
        const muted = p.muted || p.serverMuted || p.deafened || member.localMuted
        const talking = !muted && speaking?.includes(user)
        const status = p.deafened ? 'Deafened' : muted ? 'Muted' : talking ? 'Speaking' : ''
        const className = muted ? 'viewer-muted' : talking ? 'viewer-speaking' : 'viewer-quiet'
        const content = (
          <>
            <ParticipantAvatar
              server={server}
              name={name}
              user={user}
              avatar={member.avatarId ?? null}
            />
            <span className="viewer-person-name" aria-hidden="true">
              {name}
            </span>
            {p.deafened ? <HeadphoneOff /> : muted ? <MicOff /> : talking && <AudioLines />}
          </>
        )
        if (share && !view.watching.some((item) => item.track === share.track))
          return (
            <button
              type="button"
              key={p.connectionId}
              className={className}
              aria-label={'Watch ' + name + (status ? ', ' + status : '')}
              title={'Watch ' + name}
              aria-busy={opening.has(server + ':' + share.track) || undefined}
              onClick={() => void openViewer(server, share.track).catch((e) => fail(message(e)))}
            >
              {content}
            </button>
          )
        return (
          <MemberActions
            key={p.connectionId}
            server={server}
            member={member}
            onMenu={onMember}
            className={className}
          >
            {content}
            <span className="sr-only">
              Member actions for {name} {status}
            </span>
          </MemberActions>
        )
      })}
    </div>
  )
}
