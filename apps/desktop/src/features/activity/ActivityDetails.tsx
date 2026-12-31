import { Gamepad2 } from 'lucide-react'
import { useState } from 'react'
import type { MemberView } from '../../lib/generated/MemberView'
import { useVoiceStore } from '../voice/store'
import { activityText, played, playingToo } from './text'
import './activity.css'

/** A member's activity with the time played and who else is in the game. */
export function ActivityDetails({ server, member }: { server: string; member: MemberView }) {
  const view = useVoiceStore((s) => s.views[server])
  const [now] = useState(() => Date.now())
  if (!member.activity) return null
  if (member.gameSince === undefined)
    return <div className="activity-details">{member.activity}</div>
  const time = played(member.gameSince, now)
  const too = view && playingToo(member, view.members, view.ownUserId)
  return (
    <div className="activity-details">
      <div className="playing">
        <Gamepad2 size={15} aria-hidden="true" />
        <span>
          {activityText(member)}
          {time && ` for ${time}`}
        </span>
      </div>
      {too && <div>{too}</div>}
    </div>
  )
}
